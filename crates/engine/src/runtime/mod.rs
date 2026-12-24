//! The game runtime: loads a project and plays it.

mod achievements;
mod animations;
mod activities;
mod ai;
mod charwin;
mod chasms;
mod combat;
mod companion_ui;
mod companions;
mod companion_magic;
mod camera;
mod common;
mod cutscene;
mod decks;
mod dev;
mod effects;
mod equipment;
mod faith;
mod farm;
mod furniture;
mod gather;
mod healing;
mod inspiration;
mod housing;
mod doors;
mod formation;
mod formwin;
mod fx;
mod inventory_ui;
mod journal;
mod juice;
mod money;
mod skills;
mod spells;
mod speaker;
mod lights;
mod interiors;
mod magic_items;
mod mastery;
mod member_state;
mod member_use;
mod creator;
mod patrol;
mod portraits;
mod schedule;
mod scroll_text;
mod progression;
mod factions;
mod hooks;
mod races;
pub mod needs;
mod arrival;
mod loadsign;
mod lockmenu;
mod paperdoll;
mod npc_items;
mod occupancy;
mod npc_use;
mod shop_ui;
mod shown;
pub mod text;
mod crafting_ui;
mod locks;
mod menu;
mod minigame;
mod image;
mod orders;
mod captions;
mod battle;
mod bodies;
mod corpses;
mod dead_members;
mod parchment;
mod photo;
mod writer;
mod mapread;
mod minipre;
pub mod input;
pub mod hints;
pub mod skin;
mod script_hud;
mod pictures;
mod plugin_keys;
mod timers;
mod input_box;
mod rest;
mod routes;
mod turns;
mod classes;
mod levelup;
mod feats;
mod barks;
mod markers;
mod quests;
mod soundscape;
mod status;
mod stealth;
mod emotions;
mod mouse;
pub use mouse::Pointed;
mod movement;
mod survival;
mod actionbar;
mod objects;
mod traps;
mod poisons;
mod diseases;
mod curses;
mod hours;
mod checks;
mod shapes;
mod areas;
mod detect;
mod spawner;
mod rolls;
mod thumbs;
mod weather;
mod ui;
mod worldmap;
mod travel;
mod roadside;
mod vehicles;
mod walking;
mod waiting;
mod party_builder;
pub use roadside::RoadEncounters;
mod drawing;
use drawing::Drawn;
mod saves;
use saves::AUTOSAVE;
mod interact;
use interact::{drunk_as_bonus, HOLD_REPEAT};
mod firing;
pub use firing::{EventAt, EventOwner};
use firing::Source;
mod collide;
use collide::Mover;
mod entermap;
pub use entermap::Arrival;
use entermap::{Fade, FADE_TIME};
mod entity;
use entity::{Body, FIGHT_WALK, Loaded, RtEntity, step_towards};

/// Lets go of everything the game and the renderer keep on the graphics device between frames on
/// this thread (the 3D scene and its layers, the water's and the parchment's pictures, the blends,
/// the fonts, the skin's pictures), so that `gfx::close` after it destroys the device while the
/// process is still whole. The game calls it when it ends, the editor when its window has closed;
/// what draws afterwards makes them again (fonts and skin by installing them).
pub fn release_graphics() {
    render::release();
    parchment::release();
    pictures::release();
    text::release();
    skin::release();
}

use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{anyhow, Context, Result};
use gfx::prelude::*;

use crate::audio::Audio;
use crate::defs::{Behavior, Weapon};
use crate::entity::{EntityKind, Facing};
use input::Act;
use crate::events::runner::{conditions_met, ActionCtx, ActionHost, ActionRunner, Step};
use crate::events::{Action, GameEvent, Trigger};
use crate::map::{Edge, EdgeLink, Map, ZoneKind};
use crate::project::Project;
use crate::render::{self, Assets};
use crate::script::ScriptHost;
use crate::state::{EntityState, WorldState};
use combat::{PlayerCombat, Projectile};
use mouse::Order;
use spawner::SpawnerRt;
use ui::Ui;
use text::{draw_text};

/// Overrides where the game starts (used by the editor's play-test).
#[derive(Clone, Debug, Default)]
pub struct StartOptions {
    pub map: Option<String>,
    pub spawn: Option<String>,
    pub pos: Option<Vec2>,
    /// Play this cut-scene (an asset or a script function) right after arriving (instead of the
    /// map's *Map enter* triggers): previews from the editor.
    pub cutscene: Option<String>,
    /// … from this many seconds into it (a cut-scene asset; `--cutscene-at SECS`).
    pub cutscene_at: f32,
    /// Show the title screen (main menu) first.
    pub title: bool,
    /// Developer play-test (`--dev`, started by the editor): script hot reload and the F4
    /// console.
    pub dev: bool,
    /// Start in this language (`--lang CODE`), whatever the player's settings say.
    pub lang: Option<String>,
    /// Start from this save file (`--load FILE`): the editor's *Play from here* with a test
    /// setup writes one. Loaded like a saved game (no *Map enter* triggers).
    pub load: Option<std::path::PathBuf>,
    /// No sound at all, the project's sounds not even loaded (the editor's preview of the title
    /// screen: a game drawn beside the one being played, rebuilt as its settings change).
    pub silent: bool,
}

/// The longest step of the world (seconds): a slower frame moves it on by this much.
const MAX_STEP: f32 = 0.05;
/// The most steps a slow frame takes during a cut-scene (a fifth of a second: a longer hitch
/// slows it, it doesn't skip a part of the scene).
const SLOW_FRAME_STEPS: u32 = 4;

/// The steps a frame of `real` seconds takes: one of at most [`MAX_STEP`]; during a cut-scene as
/// many as keep real time, up to [`SLOW_FRAME_STEPS`]. (How many, and each one's seconds.)
fn frame_steps(real: f32, cutscene: bool) -> (u32, f32) {
    let real = real.max(0.0);
    if !cutscene || real <= MAX_STEP {
        return (1, real.min(MAX_STEP));
    }
    let n = ((real / MAX_STEP).ceil() as u32).clamp(1, SLOW_FRAME_STEPS);
    (n, (real / n as f32).min(MAX_STEP))
}

/// Frame timing since the last `status` (automated runs), and since the last `[perf]` line
/// (`RUSTPG_PERF=1` logs it every second; it doesn't start `status`'s window anew).
#[derive(Default)]
struct Perf {
    status: FrameWindow,
    second: FrameWindow,
    log: bool,
    /// The loading report (`RUSTPG_PERF`, kept across [`Perf::report`]): when the game was
    /// made, frames drawn since, and the poses made settling.
    load: LoadWatch,
    /// When the fight's current round began (ms since the start; `RUSTPG_PERF`).
    round_began: f64,
    /// Poses rendered in all at the last `[perf]` line.
    renders_seen: u64,
}

/// What the loading report watches after the game is made: the first frame, then the first
/// second in which at most [`SETTLED_RENDERS`] poses were made (live ones and pictures: every
/// pose in view drawn; idle animations still add one now and then), and the first second on each map entered.
#[derive(Default)]
struct LoadWatch {
    /// Milliseconds since the start when the game was made; 0: not yet (or the report is off).
    made_at: f64,
    frames: u32,
    /// When the last frame ended (ms since the start): a frame's time on the report's own clock
    /// (the frame clock's first `dt` after loading holds the loading).
    last_at: f64,
    /// The second being counted: when it began (ms since the start), the frames before it,
    /// the poses made in it.
    second: (f64, u32, u32),
    settled: bool,
    /// The first second on a map: its name, when it was entered (ms since the start), frames,
    /// the worst frame (ms), poses made.
    entered: Option<(String, f64, u32, f32, u32)>,
    /// The memory lines at `loaded` were said: the models loaded beside the frame were all in.
    loaded_said: bool,
    /// `load pipelines_ready` was said: every pipeline of the scene asked for ahead is made.
    pipelines_said: bool,
}

/// At most this many poses made in a second: the poses in view count as drawn.
const SETTLED_RENDERS: u32 = 3;
/// Seconds after which the report stops waiting for the poses to settle.
const SETTLE_GIVE_UP: f64 = 20.0;

/// Frames since a moment: how many, their real seconds (not the capped `dt`), the worst, and the
/// seconds of updating and drawing.
#[derive(Default)]
struct FrameWindow {
    frames: u32,
    secs: f32,
    worst: f32,
    update: f32,
    draw: f32,
}

impl FrameWindow {
    fn add(&mut self, real: f32, update: f32, draw: f32) {
        self.frames += 1;
        self.secs += real;
        self.worst = self.worst.max(real);
        self.update += update;
        self.draw += draw;
    }

    /// `fps=N frame_ms=avg/worst update_ms=N draw_ms=N gpu=calls/passes:ms` (`gpu=`: the last
    /// frame's draw calls and render passes, and the milliseconds sending them took); then
    /// starts afresh.
    fn take(&mut self) -> String {
        let n = self.frames.max(1) as f32;
        let gpu = gfx::window::frame_stats();
        let s = format!(
            "fps={:.0} frame_ms={:.1}/{:.1} update_ms={:.1} draw_ms={:.1} gpu={}/{}:{:.1}",
            n / self.secs.max(1e-6),
            self.secs * 1000.0 / n,
            self.worst * 1000.0,
            self.update * 1000.0 / n,
            self.draw * 1000.0 / n,
            gpu.draw_calls,
            gpu.passes,
            gpu.flush_ms
        );
        *self = FrameWindow::default();
        s
    }
}

impl Perf {
    fn sample(&mut self, real: f32, update: f32, draw: f32) {
        self.status.add(real, update, draw);
        self.second.add(real, update, draw);
    }

    /// `fps=N frame_ms=avg/worst update_ms=N draw_ms=N gpu=calls/passes:ms astar=searches/nodes`
    /// since the last report, which starts the next window.
    fn report(&mut self) -> String {
        let (calls, nodes) = crate::path::take_stats();
        format!("{} astar={calls}/{nodes}", self.status.take())
    }

    /// The loading report's lines after a frame that made `renders` poses.
    fn watch_load(&mut self, renders: u32, models: &render::model::Models) {
        let w = &mut self.load;
        if w.made_at <= 0.0 {
            return;
        }
        let now = crate::perf::since_start_ms();
        let took = now - if w.last_at > 0.0 { w.last_at } else { w.made_at };
        w.last_at = now;
        w.frames += 1;
        if w.frames == 1 {
            crate::perf::say(&format!("load first_frame ms={now:.1} took_ms={took:.1} made={renders}"));
        }
        if !w.pipelines_said && gfx::ready() {
            let (done, left) = gfx::scene::prepared();
            if left == 0 {
                w.pipelines_said = true;
                crate::perf::say(&format!("load pipelines_ready ms={now:.1} frames={} made={done} on_the_spot={}", w.frames, gfx::scene::made_on_the_spot()));
            }
        }
        if !w.settled {
            if w.second.0 <= 0.0 {
                w.second = (w.made_at, 0, 0);
            }
            w.second.2 += renders;
            let (at, frames, in_it) = w.second;
            if now - at >= 1000.0 && in_it <= SETTLED_RENDERS {
                w.settled = true;
                crate::perf::say(&format!("load poses_settled ms={at:.1} frames={frames} made={}", models.made().1));
                crate::perf::memory("poses_settled");
                crate::perf::say(&format!("poses {}", models.poses_report()));
            } else if now - w.made_at >= SETTLE_GIVE_UP * 1000.0 {
                w.settled = true;
                crate::perf::say(&format!("load poses_settled ms=never within_s={SETTLE_GIVE_UP} made={}", models.made().1));
                crate::perf::memory("poses_settled");
                crate::perf::say(&format!("poses {}", models.poses_report()));
            } else if now - at >= 1000.0 {
                w.second = (now, w.frames, 0);
            }
        }
        if let Some((map, at, frames, worst, poses)) = &mut w.entered {
            *frames += 1;
            *worst = worst.max(took as f32);
            *poses += renders;
            if now - *at >= 1000.0 {
                crate::perf::say(&format!("map first_second map={map} frames={frames} worst_ms={worst:.1} made={poses}"));
                w.entered = None;
            }
        }
    }
}

pub struct Game {
    pub project: Project,
    /// The database as written (`project.db` is it translated into the current language).
    db_original: crate::defs::Database,
    /// The project's factions by index (who fights whom).
    factions: crate::factions::Table,
    /// The project's script hooks (`hooks.rs`) and how often each ran (`status` `hooks=`).
    hooks: crate::hooks::HookTable,
    hook_calls: std::collections::BTreeMap<String, u64>,
    /// The enabled plugins (`status` `plugins=`) and the HUD elements they bring (not saved).
    plugin_ids: Vec<String>,
    plugin_hud: std::collections::BTreeMap<String, crate::script_ui::HudElement>,
    /// The plugins' keys called while held last frame (by id: `plugins.rs`), each called once
    /// more when let go.
    plugin_held: std::collections::BTreeSet<String>,
    /// Calls of plugins' keys by id (`status` `plugin_keys=`).
    plugin_key_calls: std::collections::BTreeMap<String, u64>,
    /// Locks a pick failed on: (map, uid) -> the game hour (`WorldState::total_hours`) from which
    /// it can be tried again.
    lock_jams: HashMap<(String, u32), f64>,
    /// The player's merged race by id ([`Game::player_race`]).
    race_cache: std::cell::RefCell<Option<(String, Option<std::rc::Rc<crate::races::RaceDef>>)>>,
    /// Party members' races merged with their parent races, by id (`Game::member_race`: asked many times a frame).
    member_races: std::cell::RefCell<std::collections::HashMap<String, Option<std::rc::Rc<crate::races::RaceDef>>>>,
    /// Rolls already shown on screen (`WorldState::roll_count`).
    rolls_shown: u64,
    /// The languages the game offers (code, name) and the current one.
    languages: Vec<(String, String)>,
    lang_code: String,
    pub assets: Assets,
    pub audio: Audio,
    combat: PlayerCombat,
    /// The turn-based fight going on (`turns/`; not saved: saving waits for its end).
    fight: Option<Box<turns::Combat>>,
    /// The move that is starting a fight (an attack, a combat spell), its target and who makes it (the hero, or a
    /// party member who acts, 0.44): it waits, aimed, for that one's first turn (`turns::Combat::opening`).
    opening: Option<(turns::Aim, Option<u32>, turns::Who)>,
    /// The party member using an item of its own bag while its *Use item* triggers are collected (0.44,
    /// `member_use.rs`): they get it as `ActionCtx::subject`.
    item_user: Option<u32>,
    /// What items used gave this frame (used item, the member it went to or None for the hero, item, count): said in
    /// one toast at the frame's end (`member_use.rs`, `say_unpacked`).
    unpacked: Vec<(String, Option<u32>, String, u32)>,
    /// A spell being cast from an item (its DC; charges spent when cast).
    casting_item: Option<magic_items::ItemCast>,
    /// A monster's save action resolving: its DC (`turns/monster_actions.rs`).
    /// The spellcasting ability of the spell being cast by a race's trait or a feat (Magic
    /// Initiate): it counts instead of the class's while the spell resolves.
    cast_ability: std::cell::Cell<Option<crate::srd::Ability>>,
    /// The mode chosen for the next spell cast (`SpellPart::Mode`: the Cast window's or the action bar's
    /// choice, autoplay's `mode`); back to the first once it is cast.
    cast_mode: usize,
    /// A smite spell's rest after its hit (`smite_spell_rest`): its damage came with the hit, its parts don't
    /// deal it again (a `Repeat`'s burning still reads it).
    smite_rest: bool,
    action_dc: Option<i32>,
    /// The worn magic items and attunements last seen (their training is refreshed on a change).
    magic_key: u64,
    /// The level-up window (`levelup.rs`).
    levelup: Option<levelup::LevelUpWin>,
    /// The AI's turns without pauses (autoplay `turn fast`).
    fight_fast: bool,
    /// The AI plays the hero's turns too (autoplay `turn ai player on`: a test word for measuring fights, not saved).
    hero_ai: bool,
    /// Screen shake and the hurt flash.
    juice: juice::Juice,
    /// Photo mode (`photo.rs`).
    photo: photo::Photo,
    /// The player's combat state and the music (`battle.rs`).
    battle: battle::Battle,
    /// Sound captions (`captions.rs`).
    captions: captions::Captions,
    /// Script hot reload and the console (`--dev`).
    dev: dev::Dev,
    /// A save waits for its thumbnail (captured while drawing), and what waits for that.
    thumb_request: Option<String>,
    /// Save games, their thumbnails and photos written beside the frame (`writer.rs`).
    writer: writer::Writer,
    /// The next map, read beside the frame while the screen fades out (`mapread.rs`).
    map_read: Option<mapread::MapRead>,
    /// The map ahead made ready during the fade-out that leads there (`arrival.rs`).
    arrival_prep: Option<arrival::ArrivalPrep>,
    /// The tile grids made with the map read beside the frame, for entering it.
    map_grids: Option<(String, crate::ground::TileGrids)>,
    /// The screen was read back once (`thumbs.rs`, [`Game::warm_read_back`]).
    read_back_ready: bool,
    after_thumb: Option<thumbs::AfterThumb>,
    /// Seconds since the player was defeated (negative: the hero's fall still plays before the
    /// game-over screen, `bodies.rs`).
    game_over: Option<f32>,
    /// The option *Keep it* of Heroic Inspiration as the last frame saw it (`inspiration.rs`).
    inspiration_kept: bool,
    /// The hero fell: prone, unconscious or defeated (`bodies.rs`; not saved).
    player_fall: Option<bodies::Fall>,
    /// The hero standing up from lying (`bodies.rs`): seconds since, and the share of the `die` clip it rises from.
    player_rise: Option<(f32, f32)>,
    /// Short-lived visual effects: (position, age).
    effects: Vec<(Vec2, f32)>,
    projectiles: Vec<Projectile>,
    /// What is seen and heard of a fight's attack, waiting for the blow to land (`shown.rs`).
    shown: shown::Shown,
    /// Scripted effects (Fly / Effect actions).
    fx: Vec<fx::Fx>,
    /// Animation assets playing (`animations.rs`) and the target flashes they started.
    anims: Vec<animations::AnimRun>,
    tint_flashes: Vec<animations::TintFlash>,
    /// Lights at a point for a while (Light at point action).
    timed_lights: Vec<fx::TimedLight>,
    /// Click-to-move / click-to-act order (of whoever is walked: `walking.rs`).
    order: Option<Order>,
    /// Who the keys and clicks walk outside fights: the whole party, or one of it alone (`walking.rs`; not saved).
    walking: walking::Walking,
    /// The party's formation as it walks (`formation.rs`): the leader's heading and trail, the hero's own following
    /// when a member leads (not saved).
    formation: formation::FormationRt,
    /// The friendly character the player is walking into and for how long (it steps aside).
    bump: Option<(u32, f32)>,
    /// Where the last click landed (marker, age).
    click_marker: Option<(Vec2, f32)>,
    spawners: Vec<SpawnerRt>,
    /// The clock (`WorldState::total_hours`) when the spawners last counted down.
    spawner_clock: f64,
    next_spawn_uid: u32,
    mouse: mouse::MouseState,
    inv: inventory_ui::InvUi,
    /// The windows' long texts that scroll in their boxes (`ui::Scrolls`).
    scrolls: ui::Scrolls,
    shop: shop_ui::ShopUi,
    crafting: crafting_ui::CraftingUi,
    /// The player's achievements, their checks and toasts.
    ach: achievements::Achievements,
    /// Lockpicking / fishing in progress (pauses the world).
    minigame: Option<minigame::Minigame>,
    /// A picture of *Show image* (not saved).
    image: Option<image::ImageView>,
    /// The emotion over the player's head.
    player_emote: Option<emotions::Emote>,
    player_bark: Option<barks::Bark>,
    last_barks: barks::LastBarks,
    /// Whose portrait the open dialog shows.
    portrait: Option<portraits::Speaker>,
    /// The furniture the player uses, the sleep sequence, and the bed a Sleep action lies in.
    seat: Option<furniture::Seat>,
    /// The hero's run-up, climbing hold and last fall (`movement.rs`).
    moves: movement::Moves,
    /// A map change waiting for the answer to "Leave … behind?" (knocked-down companions).
    leaving: Option<(String, Arrival)>,
    /// Seconds before leaving the map may ask again (after "Stay").
    leave_hold: f32,
    /// A spell that brings back the dead without the body waiting for the answer to whom (`dead_members.rs`): the dead
    /// members offered, by key, and the hit points they come back with (0 = all).
    reviving: Option<(Vec<String>, i32)>,
    /// A companion window to open once the running event is over (`Action::OpenCompanion`).
    pending_companion: Option<u32>,
    /// Scheduled characters that visit other maps (found in all maps once).
    visitor_defs: Option<Vec<schedule::VisitorDef>>,
    /// Moods of characters' portraits (definition id -> mood) while an event runs.
    moods: std::collections::HashMap<String, String>,
    /// The open "Heal whom?" choice.
    heal_pick: Option<healing::HealPick>,
    /// Chips flying off gathered props.
    chips: Vec<gather::Chip>,
    /// The hero's gathering stroke playing now (`chop`, `mine`).
    stroke: Option<gather::Stroke>,
    /// Seconds to the next check of regrowing props.
    regrow_timer: f32,
    /// The world's time in a fight: rounds of six seconds (`srd::combat::RoundClock`).
    round_clock: crate::srd::combat::RoundClock,
    /// Frame timing for `status` (a cell: `status` takes `&self`).
    perf: std::cell::RefCell<Perf>,
    /// The light at the hero, worked out once a frame (`Game::light_at_feet`): where they
    /// stood, the hour and the light.
    light_here: std::cell::Cell<Option<((Vec2, f32), f32)>>,
    /// The isometric view of the frame being drawn (set while drawing, so overlays and the
    /// upright cameras agree with the world; `None` between frames), with the interface's scale
    /// it was made at (the view is the same in either: `View::rescaled`).
    frame_view: std::cell::Cell<Option<(render::iso::View, f32)>>,
    /// Blocks (walls, counters) drawn this frame and how many of them were cut down because they
    /// hide the hero (`status view=`, [`Game::block_cuts`]).
    blocks_drawn: std::cell::Cell<(u32, u32)>,
    /// The blocks that covered someone who must stay visible last frame (0 = a decoration, 1 = a
    /// placed prop, and its index; on the map named first), before their runs were added: held
    /// cut a little longer ([`render::iso::HOLD`]) so walking along a wall doesn't flicker.
    walls_cut: std::cell::RefCell<(String, std::collections::HashSet<(u8, usize)>)>,
    /// How see-through each prop and decoration in front of someone who must stay visible is now
    /// (fading in and out; by `cover_key`; absent = solid) and the alpha of the one being drawn.
    cover: std::cell::RefCell<std::collections::HashMap<(u8, usize), f32>>,
    cover_alpha: std::cell::Cell<f32>,
    /// Those of [`Self::cover`] that fade only for someone to talk to behind them (a market stall): still clicked
    /// themselves where nobody is seen through them.
    cover_talkers: std::cell::RefCell<std::collections::HashSet<(u8, usize)>>,
    /// What stands on something and follows it this frame (`status on_top=`): `PROP@X,Y>UNDER:stub`
    /// while drawn on a block's stub, `:hidden` while gone with the block it lies on the face of,
    /// `:ALPHA` while as see-through as the prop under it; `|` between them.
    on_top: std::cell::RefCell<Vec<String>>,
    /// The placed props not drawn this frame because they lie on the face of a block cut down
    /// ([`Game::supports`]): the pointer doesn't find them.
    gone_with_walls: std::cell::RefCell<Vec<usize>>,
    /// The room the hero was last in on this map (its name and rooms' key): held while the hero
    /// crosses a doorway ([`Game::hero_room`]).
    held_room: std::cell::RefCell<((String, u64), Option<u16>)>,
    /// The wall pieces drawn whole inside a building this frame (footprints, heights): what the
    /// pointer sees on their faces is their foot ([`Game::floor_seen`]).
    walls_standing: std::cell::RefCell<Vec<(Rect, f32)>>,
    /// Placed entities of other maps read from disk for companions (`placed_instance`), once
    /// per game: map files don't change while it runs.
    placed_cache: std::cell::RefCell<std::collections::HashMap<(String, u32), Option<crate::entity::EntityInstance>>>,
    /// The open companion orders menu (B).
    order_menu: Option<orders::OrderMenu>,
    /// The open lock menu: what can be tried on a locked door or chest (`lockmenu.rs`).
    lock_menu: Option<lockmenu::LockMenu>,
    /// Chasms in play: the jump and climb menu, a leap under way (`chasms.rs`).
    chasms: chasms::ChasmState,
    /// The popup over a locked thing a use just met (`lockmenu.rs`).
    lock_note: Option<lockmenu::LockNote>,
    /// The thing whose lock the lock menu just opened: its use goes on without locking it again.
    just_unlocked: Option<u32>,
    /// What Knock cast from the lock menu opens (else the nearest lock).
    knock_target: Option<u32>,
    /// The action bar outside fights: its focus and open list (`actionbar.rs`).
    bar: actionbar::ActionBar,
    /// A shape waiting for the hero's choice of beast.
    shape_pick: Option<shapes::ShapePick>,
    /// A travel spell's places waiting for the hero's choice (`SpellPart::Travel`: `travel.rs`).
    spell_places: Option<Vec<travel::SpellTrip>>,
    /// Lasting spell areas on the map (Fog Cloud, Spirit Guardians…).
    areas: Vec<areas::LiveArea>,
    /// Seconds to the next passive look for traps (`traps.rs`).
    trap_look: f32,
    /// A saving throw against poison is being rolled (`poisons.rs`: its advantages count).
    /// The condition a saving throw being rolled is against (Brave, Fey Ancestry) and whether it
    /// is against magic (Gnome Cunning).
    save_against: Option<crate::srd::Condition>,
    magic_save: bool,
    /// An opportunity attack is being made (Escape the Horde).
    opportunity: bool,
    poison_save: bool,
    /// A disease's fit is hurting the hero (`diseases.rs`: no fit of the fit).
    in_disease_fit: bool,
    /// The open companion window (its gear and bag).
    comp_win: Option<companion_ui::CompanionWin>,
    /// The open formation window (`formwin.rs`).
    form_win: Option<formwin::FormWin>,
    /// Bottom of the player's HUD panel as last drawn (the companions' rows go below it).
    hud_bottom: std::cell::Cell<f32>,
    /// Right edge of the player's HUD panel as last drawn (0 = none drawn): the fight's turn order bar stays
    /// right of it.
    hud_right: std::cell::Cell<f32>,
    /// Where the HUD's parts were drawn last frame (screen rectangles in the interface's points):
    /// the pointer over one of them belongs to the HUD ([`Game::hud_has_pointer`]).
    hud_parts: std::cell::RefCell<Vec<Rect>>,
    /// The HUD's parts of the last whole frame (what a popup placed beside a creature keeps clear of
    /// the same way in the update and in the drawing).
    hud_seen: std::cell::RefCell<Vec<Rect>>,
    sleeping: Option<furniture::Sleeping>,
    bed: Option<u32>,
    /// When the bed's question promised the hero would wake (the world's total hours, to the
    /// minute the question printed): the minutes the question stood open don't come on top.
    bed_wake: Option<f64>,
    /// The furniture question waiting for its answer, and furniture being used after it.
    furniture_ask: Option<housing::FurnitureAsk>,
    furniture_use: Option<u32>,
    /// Doors characters opened on their way (closed again behind them).
    npc_doors: Vec<doors::NpcDoor>,
    journal: journal::Journal,
    worldmap: worldmap::WorldMap,
    /// The travel screen of a world map, while it is open (`travel.rs`).
    travel: Option<travel::Travel>,
    /// Encounters and events on the way: what is pending (`roadside.rs`), not saved.
    roadside: roadside::Roadside,
    /// The window a script opened (`window_open`), not saved.
    script_window: Option<script_hud::WindowUi>,
    /// The window of *Input number* / *Input text* (the event waits for it).
    input_box: Option<input_box::InputBox>,
    /// The short rest's window (spending hit dice).
    rest: Option<rest::ShortRest>,
    /// Running move routes (not saved: they end with the map).
    routes: Vec<routes::RouteRun>,
    /// A camera move of an event (`None`: it follows the player).
    cam: Option<camera::CamMove>,
    /// *Scroll text* rolling (the event waits).
    scroll: Option<scroll_text::ScrollText>,
    /// The parallel common events running now (their own queues; not saved).
    common_runs: std::collections::BTreeMap<String, ActionRunner>,
    /// *Run alongside*: queues started by events and cut-scene cues that run beside the main one
    /// until they are done (not saved).
    side_runs: Vec<ActionRunner>,
    /// A cut-scene asset to start from a moment (`--cutscene ID --cutscene-at SECS`): id, seconds.
    cutscene_from: Option<(String, f32)>,
    creator: Option<creator::Creator>,
    /// The step *Your party* after the character creator (0.44, `party_builder.rs`).
    party_builder: Option<party_builder::Builder>,
    /// The members picked on *Your party*: they join once the new game's start map is entered.
    party_start: Option<Vec<party_builder::Pick>>,
    /// The members picked on *Your party* are joining (a new game's start): no toasts, `start` in the hook `party_join`.
    quiet_joins: bool,
    /// Every character placed on any map of the project (`waiting.rs`: joining from afar), read once.
    placed_chars: Option<Vec<waiting::PlacedChar>>,
    /// A waiting character asked whether it joins again: where it is placed (map, uid), until the answer.
    rejoin_ask: Option<(String, u32)>,
    menu: menu::Menu,
    pub world: WorldState,
    scripts: ScriptHost,
    runner: ActionRunner,
    /// Darkness and light renderer (created on first use).
    light_pass: Option<render::lighting::LightPass>,
    /// The colour grade over the world's picture.
    grade: render::grade::Grade,
    /// Draws the painted ground (shader, atlas, chunk textures).
    ground_draw: render::ground::GroundRenderer,
    /// Rain / snow / fog particles.
    weather_fx: render::weather::WeatherFx,
    skills: skills::Skills,
    /// Set while a saved game is being loaded (see `enter_map`).
    resuming: bool,
    /// An autosave is due (after a map change, or `Autosave`): written once no event runs.
    autosave_pending: bool,
    /// A save asked for while a loaded game's map wasn't entered yet (the fade after loading):
    /// its slot, written as soon as the map is entered (`write_save`, `finish_transition`).
    save_waiting: Option<String>,
    /// The time (day * 24 + hour) the map's *Time reached* triggers last looked at (None after
    /// loading or starting a game: nothing fires for the time before).
    clock_seen: Option<f64>,
    /// The player's options (Options menu), saved per game in the user's config folder.
    pub settings: crate::settings::Settings,
    /// Fullscreen state last applied (None = not yet).
    fullscreen: Option<bool>,
    loaded: Loaded,
    cache: VecDeque<Map>,
    player: Body,
    zones_inside: HashSet<u32>,
    fade: Fade,
    /// The map entered in the last update lets go of the models the maps left behind in the next
    /// (`needs.rs`, `Game::let_go_of_left_maps`).
    let_go_due: bool,
    /// How much of the sign on a long map change's black shows, 0..1 (`loadsign.rs`).
    loading_sign: f32,
    /// Seconds every map change's black lasts at least (`RUSTPG_ARRIVAL_HOLD`, [`Game::hold_arrival`]).
    arrival_hold: f32,
    ui: Ui,
    pub debug: bool,
    pending_events: Vec<(GameEvent, Source)>,
    /// Save slot the current game was last saved to / loaded from ("Save and quit" uses it).
    slot: Option<String>,
    /// The HUD is hidden (H, or a script / action); not saved.
    ui_hidden: bool,
    /// The player hid the interface themselves (H): the speech bubbles go with it then. Hidden by a
    /// script or a cut-scene, the scene's people still speak.
    ui_hidden_by_key: bool,
    cutscene: cutscene::CutsceneState,
    /// Quests described in the quest editor: the next check of Conditions steps, the next
    /// refresh of the offers, and the characters offering a quest now (uid, quest).
    quest_check_timer: f32,
    offer_check_timer: f32,
    offer_cache: Vec<(u32, String)>,
    /// Active quests whose current Talk step's conditions hold (refreshed with the offers).
    talk_ready: Vec<String>,
    /// The maps each map's exits lead to (read once per map, for routes), and per quest target
    /// map the first map on the way there from here (its exit gets the marker).
    map_links: HashMap<String, Vec<String>>,
    marker_hops: HashMap<String, String>,
}

impl Game {
    pub fn new(mut project: Project, start: StartOptions) -> Result<Game> {
        if project.config.tile_size != crate::project::TILE_SIZE {
            anyhow::bail!(
                "this project uses {}px tiles; open it once in the R(ust)PG editor to convert it to {}px tiles",
                project.config.tile_size,
                crate::project::TILE_SIZE
            );
        }
        // (`RUSTPG_PERF`: each step of making the game said.)
        let mut watch = crate::perf::Watch::start();
        // The textures' detail as the window and the player's options ask (`render::detail`): what
        // is loaded now is made with it.
        {
            let settings = crate::settings::Settings::load(&project.config.name);
            let dpi = dpi_scale().max(0.1);
            let scale = render::iso::normal_scale(screen_width() * dpi, screen_height() * dpi) * settings.view_size.factor();
            render::detail::set(render::detail::wanted(&settings, scale));
        }
        // The scene's pipelines are made beside the loading (the driver compiles them).
        Self::prepare_drawing(&project);
        // The enabled plugins join the project for this game (hooks, menus, definitions).
        let plugins = crate::plugins::apply(&mut project);
        watch.step("load", "plugins", &format!("n={}", plugins.ids.len()));
        // The title screen's own map behind it (unless a map to start on was given).
        let title_map = (start.title && start.map.is_none() && start.pos.is_none() && start.spawn.is_none()).then(|| title_map(&project.config)).flatten();
        // A save to start from (`--load`): its map and place.
        let save = match &start.load {
            Some(f) => Some(WorldState::from_ron(&crate::sys::read_to_string(f).with_context(|| format!("reading {}", f.display()))?).with_context(|| format!("reading the save {}", f.display()))?),
            None => None,
        };
        // (Read before the pictures and models: what it shows is loaded first.)
        let map_name = save.as_ref().map(|w| w.current_map.clone()).or(start.map.clone()).or(title_map.clone()).unwrap_or_else(|| project.config.start_map.clone());
        let map = project.load_map(&map_name)?;
        watch.step("load", "map_read", &format!("map={map_name} size={}x{} entities={} decor={}", map.width, map.height, map.entities.len(), map.decor.len()));
        let mut first = needs::Needs::default();
        first.map(&project.db, &map);
        if let Some(d) = project.db.character(&project.config.player) {
            let eq = save.as_ref().map_or(&d.equipment, |w| &w.equipment);
            first.look(&project.db, save.as_ref().and_then(|w| w.player_appearance.as_ref()).unwrap_or(&d.appearance), eq);
        }
        let first = first.into_list();
        // The sounds are decoded beside the pictures and models.
        let (assets, audio, atlas) = std::thread::scope(|s| {
            let sounds = (!start.silent).then(|| s.spawn(|| {
                let t0 = crate::sys::now_secs();
                let audio = Audio::load(&project);
                (audio, (crate::sys::now_secs() - t0) * 1000.0)
            }));
            // The first map's ground atlas is made on a thread of its own as soon as the ground's
            // pictures are loaded.
            let mut atlas = None;
            let assets = Assets::load_for_game_with(&project, &first, &mut |a| {
                if !map.ground.is_empty() {
                    let (materials, inputs) = (map.materials.clone(), render::ground::AtlasInputs::of(a, &project.db));
                    atlas = std::thread::Builder::new().name("rustpg-ground-atlas".into()).spawn(move || render::ground::build_atlas(&materials, &inputs)).ok();
                }
            });
            // (The sum of its steps: sheets, materials, models (the first map's, with its item models), buildings.)
            watch.step("load", "assets", "");
            let waited = crate::sys::now_secs();
            let audio = match sounds.map(|h| h.join()) {
                Some(Ok((audio, took))) => {
                    crate::perf::step("load", "sounds", took, &format!("n={} beside_the_models waited_ms={:.1}", project.db.sounds.len(), (crate::sys::now_secs() - waited) * 1000.0));
                    audio
                }
                // (A panic while decoding a file was caught there already; this is anything else.)
                Some(Err(_)) => {
                    eprintln!("[audio] the sounds could not be loaded: the game is silent");
                    Audio::silent()
                }
                None if start.silent => Audio::silent(),
                None => {
                    let t0 = crate::sys::now_secs();
                    let audio = Audio::load(&project);
                    crate::perf::step("load", "sounds", (crate::sys::now_secs() - t0) * 1000.0, &format!("n={}", project.db.sounds.len()));
                    audio
                }
            };
            watch.lap();
            (assets, audio, atlas)
        });
        text::install_project(&project);
        watch.step("load", "fonts", &format!("n={}", project.db.fonts.len()));
        let skin = (!project.config.skin.is_empty()).then(|| project.db.skin(&project.config.skin)).flatten();
        if skin.is_none() && !project.config.skin.is_empty() {
            eprintln!("[skin] the project's skin {:?} is not defined: using the built-in look", project.config.skin);
        }
        skin::install(skin, &|n| assets.sheets.get(&n.texture).filter(|s| n.frame < s.count.max(1)).map(|s| (s.texture().clone(), s.src_rect(n.frame))));
        let combat = PlayerCombat::new(project.db.character(&project.config.player));
        let mut scripts = ScriptHost::new();
        if start.dev {
            scripts.time_calls();
        }
        scripts.set_extra_dirs(plugins.script_dirs.clone());
        scripts.load_dir(&project.scripts_dir());
        scripts.set_plugin_params(plugins.params.clone());
        input::set_plugin_keys(&plugins.keys);
        scripts.set_srd_attribution(if project.config.srd { crate::srd::ATTRIBUTION } else { "" });
        watch.step("load", "scripts", "");
        let ts = assets.tile_size;
        let (hitbox, speed) = match project.db.character(&project.config.player) {
            Some(c) => (vec2(c.hitbox[0], c.hitbox[1]), c.speed),
            None => (vec2(ts * 0.75, ts * 0.5), 70.0),
        };
        let player = Body {
            pos: Vec2::ZERO,
            facing: Facing::Down,
            hitbox,
            speed,
            moving: false,
            anim: 0.0,
            move_target: None,
            heading: Vec2::ZERO,
            step_from: Vec2::ZERO,
            step_half: 0,
            turned: 0.0,
        };
        let languages = crate::lang::offered(&project.root, &project.config);
        let mut game = Game {
            db_original: project.db.clone(),
            factions: crate::factions::Table::new(&project.config.factions),
            hooks: crate::hooks::HookTable::new(&project.config.hooks),
            hook_calls: Default::default(),
            plugin_ids: plugins.ids.clone(),
            plugin_hud: plugins.hud.clone(),
            plugin_held: Default::default(),
            plugin_key_calls: Default::default(),
            lock_jams: HashMap::new(),
            race_cache: Default::default(),
            member_races: Default::default(),
            rolls_shown: 0,
            lang_code: project.config.language.clone(),
            languages,
            light_pass: None,
            grade: render::grade::Grade::new(),
            ground_draw: render::ground::GroundRenderer::new(),
            weather_fx: Default::default(),
            skills: Default::default(),
            resuming: false,
            autosave_pending: false,
            save_waiting: None,
            clock_seen: None,
            settings: crate::settings::Settings::default(),
            juice: Default::default(),
            photo: Default::default(),
            battle: Default::default(),
            captions: Default::default(),
            dev: dev::Dev::new(start.dev, &project.scripts_dir()),
            thumb_request: None,
            writer: Default::default(),
            map_read: None,
            arrival_prep: None,
            map_grids: None,
            read_back_ready: false,
            after_thumb: None,
            fullscreen: None,
            loaded: Loaded { map: Map::new("", 1, 1), solid: vec![], ladder: vec![], climb_dc: Default::default(), shot: vec![], entities: vec![], tile_lights: vec![], window_glows: vec![], dark_windows: vec![], occupancy: Default::default(), materials: Default::default(), chasms: Default::default(), walls: vec![], decor_index: Default::default(), decor_looks: vec![], hours: Default::default(), placed: Default::default(), scenery_decks: Default::default(), decks: Default::default(), bridged: Default::default(), deck_defs: false, rooms: Default::default(), window_spots: Vec::new(), ring_windows: Vec::new() },
            project,
            assets,
            audio,
            combat,
            game_over: None,
            inspiration_kept: false,
            player_fall: None,
            player_rise: None,
            effects: Vec::new(),
            projectiles: Vec::new(),
            shown: Default::default(),
            fight: None,
            opening: None,
            item_user: None,
            unpacked: Vec::new(),
            casting_item: None,
            action_dc: None,
            cast_ability: Default::default(),
            cast_mode: 0,
            smite_rest: false,
            magic_key: 0,
            levelup: None,
            fight_fast: false,
            hero_ai: false,
            fx: Vec::new(),
            anims: Vec::new(),
            tint_flashes: Vec::new(),
            timed_lights: Vec::new(),
            order: None,
            walking: Default::default(),
            formation: Default::default(),
            bump: None,
            click_marker: None,
            spawners: Vec::new(),
            spawner_clock: 0.0,
            next_spawn_uid: spawner::SPAWN_UID_BASE,
            mouse: Default::default(),
            inv: Default::default(),
            scrolls: Default::default(),
            shop: Default::default(),
            crafting: Default::default(),
            ach: Default::default(),
            minigame: None,
            image: None,
            player_emote: None,
            player_bark: None,
            last_barks: Default::default(),
            portrait: None,
            seat: None,
            moves: Default::default(),
            leaving: None,
            reviving: None,
            leave_hold: 0.0,
            pending_companion: None,
            visitor_defs: None,
            moods: Default::default(),
            heal_pick: None,
            chips: Vec::new(),
            stroke: None,
            regrow_timer: 0.0,
            round_clock: Default::default(),
            perf: std::cell::RefCell::new(Perf { log: crate::perf::on(), ..Perf::default() }),
            light_here: std::cell::Cell::new(None),
            frame_view: std::cell::Cell::new(None),
            blocks_drawn: std::cell::Cell::new((0, 0)),
            walls_cut: Default::default(),
            cover: Default::default(),
            cover_alpha: std::cell::Cell::new(1.0),
            cover_talkers: Default::default(),
            on_top: Default::default(),
            gone_with_walls: Default::default(),
            held_room: Default::default(),
            walls_standing: Default::default(),
            placed_cache: Default::default(),
            order_menu: None,
            lock_menu: None,
            chasms: Default::default(),
            lock_note: None,
            just_unlocked: None,
            knock_target: None,
            bar: Default::default(),
            shape_pick: None,
            spell_places: None,
            areas: Vec::new(),
            trap_look: 0.0,
            poison_save: false,
            save_against: None,
            magic_save: false,
            opportunity: false,
            in_disease_fit: false,
            comp_win: None,
            form_win: None,
            hud_bottom: std::cell::Cell::new(80.0),
            hud_right: std::cell::Cell::new(0.0),
            hud_parts: Default::default(),
            hud_seen: Default::default(),
            sleeping: None,
            bed: None,
            bed_wake: None,
            furniture_ask: None,
            furniture_use: None,
            npc_doors: Vec::new(),
            journal: Default::default(),
            worldmap: Default::default(),
            travel: None,
            roadside: Default::default(),
            script_window: None,
            input_box: None,
            rest: None,
            routes: Vec::new(),
            common_runs: Default::default(),
            side_runs: Vec::new(),
            cutscene_from: None,
            cam: None,
            scroll: None,
            creator: None,
            party_builder: None,
            party_start: None,
            quiet_joins: false,
            placed_chars: None,
            rejoin_ask: None,
            menu: Default::default(),
            world: WorldState::default(),
            scripts,
            runner: ActionRunner::default(),
            cache: VecDeque::new(),
            player,
            zones_inside: HashSet::new(),
            fade: Fade::In { t: FADE_TIME },
            let_go_due: false,
            loading_sign: 0.0,
            arrival_hold: Game::arrival_hold_from_env(),
            ui: Ui::default(),
            debug: false,
            pending_events: Vec::new(),
            slot: None,
            ui_hidden: false,
            ui_hidden_by_key: false,
            cutscene: Default::default(),
            quest_check_timer: 0.0,
            offer_check_timer: 0.0,
            offer_cache: Vec::new(),
            talk_ready: Vec::new(),
            map_links: HashMap::new(),
            marker_hops: HashMap::new(),
        };
        let arrival = match (start.pos, start.spawn) {
            _ if save.is_some() => Arrival::Pos(save.as_ref().map_or(Vec2::ZERO, |w| vec2(w.player_pos.0, w.player_pos.1))),
            _ if title_map.is_some() => Arrival::Spawn(String::new()),
            (Some(p), _) => Arrival::Pos(p),
            (None, Some(s)) => Arrival::Spawn(s),
            (None, None) if start.map.is_some() => Arrival::Spawn(String::new()),
            _ => Arrival::Spawn(game.project.config.start_spawn.clone()),
        };
        game.scripts.set_recipes(game.project.db.recipes.clone(), game.project.db.tool_kinds());
        game.scripts.set_quests(&game.db_original.quests);
        game.scripts.set_world_maps(game.project.db.world_maps.clone());
        game.scripts.set_vehicles(game.project.db.vehicles.clone());
        game.scripts.set_gods(&game.project.db.gods);
        game.scripts.set_consumables(game.project.db.items.iter().filter(|d| d.consumable).map(|d| d.id.clone()).collect());
        game.scripts.set_item_charges(game.project.db.items.iter().filter(|d| d.max_charges() > 0).map(|d| (d.id.clone(), d.max_charges())).collect());
        game.scripts.set_cursed_items(game.project.db.items.iter().filter(|d| d.magic.as_ref().is_some_and(|m| m.cursed)).map(|d| d.id.clone()).collect());
        game.scripts.set_factions(game.project.config.factions.clone());
        game.load_achievements();
        game.settings = crate::settings::Settings::load(&game.project.config.name);
        // The language: --lang, else the player's choice, else the system's if the game has it.
        // (--lang also takes a language the engine has built in that the game doesn't offer: the
        // runtime's own texts in it, the game's content as written.)
        let offered = |c: &str| game.languages.iter().any(|(o, _)| o == c);
        let lang = start.lang.clone().filter(|c| offered(c) || crate::lang::is_builtin(c)).or_else(|| game.settings.language.clone().filter(|c| offered(c))).or_else(|| crate::lang::system_language().filter(|c| offered(c)));
        // (Else the game's own language: its units, metric unless it is English, and the runtime's
        // texts in it when the engine has them.)
        let code = lang.unwrap_or_else(|| game.project.config.language.clone());
        game.set_language(&code);
        game.apply_settings();
        game.world.player_hp = Some(if game.combat.enabled() { game.player_max_hp() } else { 0 });
        game.world.hour = game.project.config.start_hour;
        game.prepare_world();
        if let Some(world) = save {
            // (As a loaded game: no Map enter triggers.)
            game.adopt_world(world);
            game.resuming = true;
        }
        if start.title {
            game.open_title();
        }
        if let Some(f) = &start.cutscene {
            // A preview: the cut-scene instead of the map's Map enter triggers (an asset from a
            // moment on, for the editor's *Play from here*).
            game.resuming = true;
            if start.cutscene_at > 0.0 {
                game.cutscene_from = Some((f.clone(), start.cutscene_at));
            }
            game.runner.push(&[Action::Cutscene { function: f.clone() }], &ActionCtx::default());
        }
        watch.step("load", "setup", "");
        // (The atlas made beside the loading, waited for if it isn't done.)
        if let Some(made) = atlas.and_then(|t| t.join().ok()) {
            game.ground_draw.adopt(made);
            watch.step("load", "ground_atlas", "");
        }
        game.enter_map(map, arrival);
        // (Its water field, made on a thread since the map was entered, waited for behind the
        // loading.)
        let name = game.loaded.map.name.clone();
        game.ground_draw.water_finish(&name);
        // (Its minimap's picture begun beside the loading: the map out of the game for a moment.)
        let map = std::mem::replace(&mut game.loaded.map, Map::new("", 1, 1));
        game.start_minimap_pre(&map);
        game.loaded.map = map;
        // (At the start the let-go is done at once: nothing is loaded yet that it could let go of,
        // while in the first update it would let go of the models that arrived beside the frame.)
        if std::mem::take(&mut game.let_go_due) {
            game.let_go_of_left_maps();
        }
        if start.cutscene.is_some() {
            // (Its cut-scene played instead of the map's Map enter triggers: those that run once
            // count as run, or the start map's intro plays when the party comes back.)
            game.map_enter_once_counted();
        }
        if start.title {
            game.title_scene();
            // (The title's own view: what its first frame draws.)
            game.prepare_view();
        }
        watch.step("load", "enter_map", &format!("entities={}", game.loaded.entities.len()));
        game.warm_read_back();
        game.draw_ahead();
        crate::perf::step("load", "game_made", watch.total(), &format!("at_ms={:.1}", crate::perf::since_start_ms()));
        game.perf_memory("game_made");
        if crate::perf::on() {
            game.perf.borrow_mut().load.made_at = crate::perf::since_start_ms();
        }
        Ok(game)
    }

    fn ts(&self) -> f32 {
        self.assets.tile_size
    }

    /// One "art pixel" of the classic 16px tile grid: world-space sizes of effects, markers
    /// and knockback are given in these so they keep their proportions at any tile size.
    fn u(&self) -> f32 {
        self.ts() / 16.0
    }

    // ---------------------------------------------------------------- events

    /// Display name of an entity on this map: its definition's name (character, prop, item).
    /// Switches the game's language: content (the database's names and descriptions, dialog
    /// texts through `expand_text`) and the runtime's own texts. The game's own language undoes
    /// any translation of its content; the runtime's texts are still said in it when the engine
    /// has them (a game written in German has German menus) or the project's file for it has a
    /// `ui` part.
    pub fn set_language(&mut self, code: &str) {
        let file = crate::lang::load_file(&self.project.root, code);
        crate::lang::set_units(crate::lang::metric_for(code, file.as_ref()));
        if code == self.project.config.language && file.is_none() && !crate::lang::is_builtin(code) {
            crate::lang::set(None);
        } else {
            // (The game's own language: its content stays as written, only the `ui` part counts.)
            let own = code == self.project.config.language;
            let file = file.map(|f| if own { crate::lang::LangFile { texts: Default::default(), ..f } } else { f });
            crate::lang::set(Some(crate::lang::Translations::new(code, file)));
        }
        self.lang_code = code.to_string();
        self.project.db = crate::lang::translate_db(&self.db_original);
    }

    /// `status()`: the current language's code.
    pub fn lang_status(&self) -> &str {
        &self.lang_code
    }

    /// `status()`: the units runtime texts show and the hero's speed as the sheet writes it
    /// (`metric:"9 m"`, `imperial:"30 ft"`).
    pub fn units_status(&self) -> String {
        format!("{}:{:?}", if crate::lang::metric() { "metric" } else { "imperial" }, crate::lang::feet(self.hero_speed_ft() as f32))
    }

    // ---------------------------------------------------------------- update

    /// Runs one frame: update and draw.
    pub fn frame(&mut self) {
        let real = get_frame_time();
        self.follow_detail();
        let systems = if crate::perf::on() { crate::perf::systems_now() } else { Vec::new() };
        let t0 = get_time();
        self.step(real);
        let t1 = get_time();
        self.draw();
        let t2 = get_time();
        // (A frame over its budget says where its time went, before the second's report starts
        // its systems afresh.)
        if crate::perf::on() && t2 - t0 > 1.0 / 60.0 {
            crate::perf::say(&format!("frame slow ms={:.1} update_ms={:.1} draw_ms={:.1} map={} {}", (t2 - t0) * 1000.0, (t1 - t0) * 1000.0, (t2 - t1) * 1000.0, self.loaded.map.name, crate::perf::systems_since(&systems, 1.0)));
        }
        self.perf_sample(real, (t1 - t0) as f32, (t2 - t1) as f32);
    }

    /// Moves the game on by `real` seconds (at most a twentieth of a second at once): what
    /// [`Game::frame`] does before it draws. Whoever shows the game itself (an editor's Play
    /// panel) calls it by hand: more than once a frame to fast-forward, with a part of the time
    /// for slow motion, once for a single step.
    /// Holding Space during a cut-scene runs it [`cutscene::FAST_FORWARD`] steps at once (the
    /// steps after the first don't see this frame's presses again).
    /// A cut-scene keeps real time in a slow frame: it takes up to [`SLOW_FRAME_STEPS`] steps of at
    /// most a twentieth of a second ([`frame_steps`]).
    pub fn step(&mut self, real: f32) {
        let fast = self.cutscene_fast_forward();
        self.ui.fast_forward = fast;
        let (steps, dt) = frame_steps(real, self.cutscene_active());
        self.update(dt);
        for k in 1..if fast { cutscene::FAST_FORWARD * steps } else { steps } {
            if !self.cutscene_active() {
                break;
            }
            // (Presses count once, in the frame's first step.)
            input::hush_presses(true);
            self.update(if k < steps { dt } else { real.min(MAX_STEP) });
            input::hush_presses(false);
        }
        if !fast {
            self.ui.fast_forward = false;
        }
    }

    /// `RUSTPG_PERF`: fight round `round` of `fighters` is over: `[perf] fight round=N
    /// fighters=N ms=N` (the real time since the fight or the round before began).
    fn perf_round(&self, round: u32, fighters: usize) {
        if crate::perf::on() {
            let now = crate::perf::since_start_ms();
            let mut p = self.perf.borrow_mut();
            if p.round_began > 0.0 {
                crate::perf::say(&format!("fight round={round} fighters={fighters} ms={:.0}", now - p.round_began));
            }
            p.round_began = now;
        }
    }

    /// `RUSTPG_PERF`'s memory lines at `at`: `mem`, `held` (the pictures and models) and
    /// `held_more` (the rest that can be sized, [`Game::held_more`]). Nothing when the report is off.
    fn perf_memory(&self, at: &str) {
        if !crate::perf::on() {
            return;
        }
        crate::perf::memory(at);
        crate::perf::say(&format!("held at={at} {}", self.assets.held()));
        crate::perf::say(&format!("held_more at={at} {}", self.held_more()));
    }

    /// What the game holds besides the pictures and models of `held`, in MB (estimates from the
    /// lengths of what is held): the map and the runtime's data for it, the maps kept for the way
    /// back, the ground and the water on the card and in memory, the map screen's and the
    /// minimap's pictures, the fonts' glyph atlases, the sounds, and every texture alive on the
    /// card (everything above that is on the card included). Not sized: the scripts compiled
    /// (rhai's), the fonts' outlines (fontdue's), the mixer's own buffers (kira's).
    fn held_more(&self) -> String {
        let mb = crate::perf::mb;
        let l = &self.loaded;
        let kept: usize = self.cache.iter().map(Map::held_bytes).sum();
        let g = self.ground_draw.held();
        let (textures, textures_gpu) = gfx::texture::textures_held();
        format!(
            "map_mb={:.1} map_runtime_mb={:.1} occupancy_mb={:.1} maps_kept={} maps_kept_mb={:.1} ground_gpu_mb={:.1} water_cpu_mb={:.1} water_gpu_mb={:.1} mapscreen_gpu_mb={:.1} {} {} textures={textures} textures_gpu_mb={:.1} detail={}",
            mb(l.map.held_bytes()),
            mb(l.runtime_bytes()),
            mb(l.occupancy.bytes()),
            self.cache.len(),
            mb(kept),
            mb(g.ground_gpu),
            mb(g.water_cpu),
            mb(g.water_gpu),
            mb(self.worldmap.gpu_bytes()),
            text::held(),
            self.audio.held(),
            mb(textures_gpu),
            render::detail::plan().said()
        )
    }

    fn perf_sample(&self, real: f32, update: f32, draw: f32) {
        let mut p = self.perf.borrow_mut();
        p.sample(real, update, draw);
        if p.log {
            p.watch_load(self.assets.models.made().0, &self.assets.models);
            // Once the models loaded beside the frame are all in: what the game holds then.
            if !p.load.loaded_said && p.load.made_at > 0.0 && self.assets.models.loading() == 0 {
                p.load.loaded_said = true;
                drop(p);
                self.perf_memory("loaded");
                p = self.perf.borrow_mut();
            }
        }
        if p.log && p.second.secs >= 1.0 {
            let frames = p.second.frames;
            let line = p.second.take();
            let (fighters, round) = self.fight.as_ref().map_or((0, 0), |f| (f.order.len(), f.round));
            let total = self.assets.models.made().1;
            let poses = total.saturating_sub(std::mem::replace(&mut p.renders_seen, total));
            crate::perf::say(&format!("{line} poses={poses} entities={} fight={fighters} round={round} map={}", self.loaded.entities.iter().filter(|e| e.active).count(), self.loaded.map.name));
            let systems = crate::perf::systems_report(frames);
            if !systems.is_empty() {
                crate::perf::say(&format!("systems {systems}"));
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        // (Until the timers run: a menu holding the world stops the hero's blink, `combat.rs`.)
        self.combat.ran = false;
        // The map entered in the update before lets go of what the maps left behind need no more
        // (not in the frame that entered it).
        if std::mem::take(&mut self.let_go_due) {
            self.let_go_of_left_maps();
        }
        // The windows, the HUD and the pointer count in points of the interface's size (the
        // world's view is the same in any: `render::iso::View::rescaled`).
        self.interface_on();
        // The windows' scrolling texts drawn last frame: the wheel over them, their bars, Page Up / Page Down.
        self.scrolls.input();
        // (Until the world takes the clicks below: `handle_mouse`.)
        self.mouse.world = false;
        // What the writer finished: a failed save is said, a photo says where it went.
        self.writer_news();
        // Summoned creatures that vanished last frame leave the list here, where nothing holds
        // an entity's index.
        self.loaded.entities.retain(|e| !e.gone);
        self.light_here.set(None);
        self.follow_the_hour();
        self.note_lit_inside();
        // The screen held black after the fade-out while the map ahead is made ready
        // (`arrival::ARRIVAL_WAIT`): only that goes on, as behind a loading screen (no key opens a
        // window that would hold the change up).
        if matches!(self.fade, Fade::Out { t, .. } if t >= FADE_TIME) {
            self.fade_out(dt);
            return;
        }
        let t = crate::perf::span("occupancy");
        self.rebuild_occupancy();
        drop(t);
        // Coins that reached the bag (picked up, from a chest, a script's) go into the purse.
        self.world.bank_coins();
        // (Before anything that pauses the world: a level-up window a lowered class opened.)
        self.keep_hp_within_max();
        // (Exhaustion 6 is death however it came: a script's set_exhaustion, a disease, a rage's frenzy. SRD 5.2.1.)
        self.exhaustion_death_check();
        self.inspiration_frame();
        self.player.track_heading();
        for e in &mut self.loaded.entities {
            e.body.track_heading();
        }
        let t = crate::perf::span("sound");
        self.footsteps();
        self.update_soundscape(dt);
        drop(t);
        self.update_juice(dt);
        self.update_pictures(dt);
        self.update_routes(dt);
        self.update_camera(dt);
        // The world outside a fight runs on the fight's clock while one runs: what the rounds'
        // ends gave it (six seconds each, `srd::combat::RoundClock`), a frame at a time; else the
        // frame's time. (Animations, the fight's own walks and the windows run on the frame's.)
        // A fight just over: what its last rounds gave and wasn't played yet, timers take at once
        // (they have no picture to jump); the characters walk on from where they stand. (Spawners
        // count by the clock itself: `update_spawners`.)
        let (wdt, caught_up) = if self.fight.is_some() { (self.round_clock.take(dt), 0.0) } else { (dt, std::mem::take(&mut self.round_clock.owed)) };
        self.update_timers(wdt + caught_up);
        self.show_new_rolls();
        self.update_battle(dt);
        self.update_captions(dt);
        self.after_thumbnail();
        // Esc opens the pause menu (unless a window or dialog uses Esc); it pauses everything.
        // (While a bolt spell is being aimed, Esc cancels the spell instead.)
        let can_open = !self.inventory_open() && !self.ui.dialog_open() && self.game_over.is_none() && matches!(self.fade, Fade::None) && !self.aiming() && !self.world_map_open() && !self.travel_open() && self.world.journey.as_ref().is_none_or(|j| j.fight.is_some()) && !self.fight_menu_open() && !self.fight_aiming();
        if self.on_title() {
            // The start fade-in still plays behind the title screen.
            if let Fade::In { t } = &mut self.fade {
                *t -= dt;
                if *t <= 0.0 {
                    self.fade = Fade::None;
                }
            }
        }
        // The developer console pauses everything while open.
        if self.update_dev(dt) {
            return;
        }
        // Photo mode: the world stands still, only the camera moves.
        if self.photo_on() {
            self.update_photo(dt);
            return;
        }
        if self.update_creator(dt) {
            return;
        }
        if self.update_party_builder(dt) {
            return;
        }
        // The plugins' keys (`plugin_keys.rs`), before the windows that take the keys.
        self.update_plugin_keys();
        // A picture the event waits for pauses the world until the player closes it.
        if self.update_image(dt) {
            return;
        }
        // Lockpicking and fishing pause the world (Esc gives up instead of opening the menu).
        if self.update_minigame(dt) {
            return;
        }
        // Sleeping: the night passes behind a dark screen.
        if self.update_sleep(dt) {
            return;
        }
        // Choosing whom to heal pauses the world (Esc cancels it instead of opening the menu).
        if self.update_heal_pick() {
            return;
        }
        // So does the companions' orders menu (B).
        if self.update_order_menu() {
            return;
        }
        // And the lock menu of a locked door or chest.
        if self.update_lock_menu() {
            return;
        }
        // And the chasm's menu: a jump across, a climb out.
        if self.update_chasm_menu() {
            return;
        }
        // And the action bar while it has the focus or a list is open.
        if self.update_action_bar_modal() {
            return;
        }
        // A script's window pauses everything, the menus too.
        self.take_window_request();
        if self.update_script_window() {
            return;
        }
        // Asking for a number or a text pauses everything too.
        if self.update_input_box() {
            return;
        }
        // And the short rest's window.
        if self.update_rest() {
            return;
        }
        // And the level-up window (between fights and dialogs).
        if self.update_levelup() {
            return;
        }
        // So does text rolling up the screen (also over the title screen).
        if self.update_scroll_text(dt) {
            return;
        }
        if self.update_menu(can_open) {
            return;
        }
        // So does the travel screen of a world map (and a journey loaded with a game opens it).
        if self.update_travel(dt) {
            return;
        }
        // The map screen pauses the game like the menu.
        if self.update_world_map(dt) {
            return;
        }
        self.world.play_time += dt as f64;
        // (The play-time minute of Revivify: real seconds outside fights, a fight's rounds count six each, `round_passed`.)
        if self.fight.is_none() {
            self.world.play_clock += dt as f64;
        }
        // (What is seen of a fight's attacks comes at their blows, a killing one under the game-over screen too.)
        self.update_shown(dt);
        self.update_bodies(dt);
        self.update_achievements(dt);
        // (In a fight the clock stands still: each round's end moves it on, `round_passed`.)
        if !self.on_title() && self.project.config.day_minutes > 0.0 && self.fight.is_none() && !self.travel_open() {
            let hours = dt * 24.0 / (self.project.config.day_minutes * 60.0);
            self.world.advance_hours(hours);
            self.water_crops(hours);
        }
        let t = crate::perf::span("clock");
        self.check_clock();
        // Corpses and left-behind loot go by the clock.
        self.update_corpses();
        // Chasms: a leap under way, a climb out, the rounds at the bottom, falls (`chasms.rs`).
        self.update_chasms(dt);
        drop(t);
        self.update_survival();
        self.update_upkeep();
        // Once a second the hero's passive Perception looks for traps nearby.
        self.trap_look -= dt;
        if self.trap_look <= 0.0 && !self.on_title() && self.fight.is_none() {
            self.trap_look = 1.0;
            self.notice_traps();
        }
        if input::act_pressed(Act::Debug) {
            self.debug = !self.debug;
        }
        if input::act_pressed(Act::QuickSave) {
            match self.save_beside("quick") {
                Ok(()) => self.ui.toast("Game saved".into()),
                Err(e) => self.ui.toast(format!("Save failed: {e}")),
            }
        }
        if input::act_pressed(Act::QuickLoad) {
            if let Err(e) = self.load_game("quick") {
                self.ui.toast(format!("Load failed: {}", crate::lang::tr_ui(&e.to_string())));
            }
        }

        // Fades / map transitions.
        match &mut self.fade {
            Fade::None => {}
            Fade::Out { .. } => self.fade_out(dt),
            Fade::In { t } => {
                *t -= dt;
                if *t <= 0.0 {
                    self.fade = Fade::None;
                }
                self.update_loading_sign(dt);
            }
        }

        for (ev, src) in std::mem::take(&mut self.pending_events) {
            self.fire(ev, src);
        }

        self.update_autosave();
        if self.update_game_over(dt) {
            return;
        }
        // An encounter on the way: its fight starts (after the arrival's autosave), is won or fled.
        self.update_roadside();

        // UI gets input first; a key that closes a dialog must not also interact.
        let allow_inventory = !self.runner.busy() && matches!(self.fade, Fade::None);
        self.ui.text_speed = self.settings.text_speed;
        let input = self.ui.update(dt, &mut self.world);
        let allow_windows = allow_inventory && !self.ui.dialog_open() && self.game_over.is_none();
        // The companion window takes all input while open.
        let comp = allow_windows && self.update_companion_window();
        // So does the formation window.
        let comp = comp || (allow_windows && self.update_formation_window());
        let (shop_key, shop_mouse) = self.update_shop_ui(allow_windows && !comp);
        let (shop_key, shop_mouse) = (shop_key || comp, shop_mouse || comp);
        // The crafting window works like the trade window (they never are open together).
        let (craft_key, craft_mouse) = self.update_crafting_ui(allow_windows && !self.shop.is_open());
        let (shop_key, shop_mouse) = (shop_key || craft_key, shop_mouse || craft_mouse);
        // The character window's tabs (C / I, K, L, Tab, tab clicks) before the tabs' contents.
        let (win_key, win_mouse) = self.update_window_tabs(allow_windows && !input.consumed, input.consumed || shop_key);
        let (shop_key, shop_mouse) = (shop_key || win_key, shop_mouse || win_mouse);
        let allow_windows = allow_windows && !win_mouse;
        // H hides / shows the HUD.
        let hide_key = allow_windows && !input.consumed && !shop_key && input::act_pressed(Act::HideUi);
        if hide_key {
            self.ui_hidden = !self.ui_hidden;
            self.ui_hidden_by_key = self.ui_hidden;
            if self.ui_hidden {
                self.ui.toast("Interface hidden - press H to show it".into());
            }
        }
        // P: photo mode (from the next frame on).
        if allow_windows && !input.consumed && !shop_key && !hide_key && input::act_pressed(Act::Photo) && !self.modal() && self.can_photo() {
            self.start_photo();
            return;
        }
        // B: the companions' orders (only while nothing else is open).
        let cmd_key = self.maybe_open_order_menu(allow_windows && !input.consumed && !shop_key && !hide_key && !self.modal() && !self.aiming());
        // R / Z: the whole party walks again, the next one of it walks alone (`walking.rs`).
        let walk_allowed = allow_windows && !input.consumed && !shop_key && !hide_key && !cmd_key && !self.modal() && !self.aiming();
        let walk_key = self.update_walking_keys(walk_allowed);
        // Y: the next formation (`formation.rs`).
        let walk_key = walk_key || self.update_formation_key(walk_allowed && !walk_key);
        // G: the formation window (`formwin.rs`).
        let walk_key = walk_key || self.update_formation_window_key(walk_allowed && !walk_key);
        // A click on a party row: left walks that one alone (or the whole party again), right opens its window.
        let row_click = !shop_mouse && allow_windows && !self.modal() && !self.aiming() && self.click_companion_row();
        let (shop_key, shop_mouse) = (shop_key, shop_mouse || row_click);
        let (shop_key, shop_mouse) = (shop_key || hide_key || cmd_key || walk_key, shop_mouse);
        let (j_key, j_mouse) = self.update_journal(allow_windows && !self.shop_open() && !self.inv.is_open() && !self.skills_open(), input.consumed || shop_key);
        let (k_key, k_mouse) = self.update_skills_ui(allow_windows && !self.shop_open() && !self.inv.is_open() && !self.journal_open(), input.consumed || shop_key || j_key);
        let (j_key, j_mouse) = (j_key || k_key, j_mouse || k_mouse);
        let others = self.shop_open() || self.journal_open() || self.skills_open();
        let (inv_key, inv_mouse) = self.update_inventory_ui(allow_windows && !others, input.consumed || shop_key || j_key);
        let (inv_key, inv_mouse) = (inv_key || shop_key || j_key, inv_mouse || shop_mouse || j_mouse);
        let (aim_key, aim_mouse) = self.update_aim(input.consumed || inv_key, input.mouse_consumed || inv_mouse);
        let consumed = input.consumed || inv_key || aim_key;
        // (In a fight the turns take the clicks: `turns/ui.rs`.)
        if !input.mouse_consumed && !inv_mouse && !aim_mouse && allow_inventory && !self.modal() && self.fight.is_none() && !self.travel_open() {
            self.handle_mouse();
            self.mouse_hold_repeat(dt);
        }

        let t = crate::perf::span("events");
        let mut runner = std::mem::take(&mut self.runner);
        runner.update(self, dt);
        // Actions queued while it ran (triggers fired by an action, e.g. the 'Defeated' triggers
        // of characters a 'Damage area' defeats) went to the stand-in runner: keep them.
        let queued = std::mem::replace(&mut self.runner, runner);
        self.runner.append(queued);
        self.say_unpacked();
        // (The event is over: `{speaker}` is the hero's again.)
        if !self.runner.busy() {
            self.world.speaker.clear();
            self.world.speaker_sex = None;
        }
        self.update_side_runs(dt);
        self.update_common_events(dt);
        drop(t);
        self.take_window_request();
        self.furniture_answered();
        if !self.on_title() {
            let _t = crate::perf::span("quests");
            self.check_quest_steps(dt);
            self.refresh_quest_offers(dt);
        }
        self.update_leaving(dt);
        self.update_reviving();
        self.update_waiting();
        self.update_party_start();
        // Moods last as long as the event that set them; so do pictures that don't wait.
        if !self.moods.is_empty() && !self.runner.busy() && !self.ui.dialog_open() {
            self.moods.clear();
        }
        self.end_image_with_event();
        self.update_cutscene(dt);

        let frozen = self.runner.busy() || !matches!(self.fade, Fade::None) || self.modal() || self.travel_open();
        if !frozen && !self.on_title() {
            // (The glow of a light spell lasts world time: in a fight the rounds give it.)
            self.update_skills(wdt);
            // (In a fight conditions run by rounds, on each fighter's turn: `turns/`.)
            self.update_diseases();
            if self.fight.is_none() {
                self.tick_effects(dt);
                self.tick_coating(dt);
                self.tick_member_coatings(dt);
            }
        }
        if self.fight.is_some() && !frozen {
            let _t = crate::perf::span("fight");
            self.update_turns(dt, consumed);
        }
        let t = crate::perf::span("player");
        self.check_walked();
        self.update_player(dt, frozen, consumed);
        // (After the one in front moved: its trail and heading, the hero following a member who leads.)
        self.update_formation(dt, frozen);
        self.reveal_fog();
        drop(t);
        let t = crate::perf::span("entities");
        self.update_entities(dt, wdt, frozen);
        self.knocked_out_wake();
        drop(t);
        if !frozen {
            let _t = crate::perf::span("npc_doors");
            self.update_npc_doors(wdt);
        }
        let t = crate::perf::span("combat");
        self.update_combat(dt, frozen, consumed);
        drop(t);
        let t = crate::perf::span("barks");
        self.update_emotes(dt);
        self.update_barks(dt);
        drop(t);
        if !frozen {
            let _t = crate::perf::span("spawners");
            self.update_projectiles(dt);
            self.update_spawners();
        }
        // Effects and timed lights also play on during cut-scenes (they are part of the show).
        if !frozen || self.cutscene_active() {
            let _t = crate::perf::span("fx");
            self.update_fx(dt);
            self.update_animations(dt);
            self.update_weather(dt);
        }
        if !frozen {
            let _t = crate::perf::span("gather");
            self.update_gather(dt);
        }
        if let Some(m) = &mut self.click_marker {
            m.1 += dt;
            if m.1 > 0.6 {
                self.click_marker = None;
            }
        }
    }

    /// Gameplay is paused while a dialog or an inventory window is open.
    fn modal(&self) -> bool {
        self.ui.dialog_open() || self.inventory_open() || self.script_window_open() || self.input_open() || self.scroll_open() || self.rest_open() || self.bar.focus.is_some() || self.bar.list.is_some()
    }

    /// The player chose Quit in the pause menu (*Save and exit* first waits for a save asked
    /// for while a loaded game's map wasn't entered yet).
    pub fn wants_quit(&self) -> bool {
        self.menu.quit && self.save_waiting.is_none()
    }
}

/// The map the title screen shows, when it is another map than the start map.
pub(super) fn title_map(c: &crate::project::ProjectConfig) -> Option<String> {
    match &c.title.background {
        crate::menus::TitleBackground::Map { map, .. } if !map.is_empty() && *map != c.start_map => Some(map.clone()),
        _ => None,
    }
}

impl ActionHost for Game {
    fn world(&mut self) -> &mut WorldState {
        &mut self.world
    }

    fn execute(&mut self, action: &Action, ctx: &ActionCtx) -> Step {
        let ts = self.ts();
        self.world.speaker = self.answerer(ctx);
        self.world.speaker_sex = ctx.subject.member().and_then(|uid| self.member_sex(uid));
        match action {
            Action::Dialog { speaker: raw, text } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_dialog(&speaker, &text);
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::Choice { speaker: raw, text, options, var, .. } => {
                self.audio.play(&self.project.config.sfx.dialog);
                let speaker = self.entity_names_in(raw, ctx.owner);
                let (at, text) = crate::dialog_codes::split_box_at(text);
                let (speaker, text) = (self.world.expand_text(&speaker), format!("{at}{}", self.world.expand_text(text)));
                let options: Vec<String> = options.iter().map(|o| self.world.expand_text(o)).collect();
                self.world.log_dialog(&crate::dialog_codes::name_override(&text).unwrap_or_else(|| speaker.clone()), &crate::dialog_codes::plain(&text), false);
                self.ui.show_choice(&speaker, &text, &options, var);
                // (A party member answers: the box says so before the answers.)
                self.ui.set_answerer(&self.answerer(ctx));
                self.set_dialog_portrait(raw, &speaker, ctx.owner);
                Step::Block
            }
            Action::Teleport { map, spawn } => {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(map, Arrival::Spawn(spawn.clone()));
                Step::Block
            }
            Action::PlaySound { sound, volume, pitch, pan } => {
                let plain = (*volume - 1.0).abs() < 0.001 && (*pitch - 1.0).abs() < 0.001 && pan.abs() < 0.001;
                // From the character or prop whose trigger plays it: its caption names the side.
                match ctx.owner.and_then(|u| self.loaded.entities.iter().find(|e| e.uid == u)).map(|e| e.body.pos) {
                    Some(at) if plain => self.sound_from(sound, at),
                    _ if plain => self.audio.play(sound),
                    _ => self.audio.play_with(sound, *volume, *pitch, *pan),
                }
                Step::Continue
            }
            Action::PlayMusic { sound, fade } => {
                self.set_peace_music_fade(sound, *fade);
                Step::Continue
            }
            Action::PlayMusicEffect { sound, wait } => {
                let secs = self.audio.play_music_effect(sound);
                if *wait && secs > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::Heal { amount } => {
                // (Whoever set the event off: a party member who talks to the healer is healed, 0.44.)
                match ctx.subject.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => self.heal_entity(i, *amount),
                    None => self.heal(*amount),
                }
                Step::Continue
            }
            Action::HealCharacter { target, amount } => {
                self.heal_character(target, *amount, ctx.owner);
                Step::Continue
            }
            Action::CompanionOrder { target, order } => {
                self.order_companion(target, order, ctx.owner);
                Step::Continue
            }
            Action::ShowPicture { layer, texture: sheet, frame, anchor, on_map, x, y, scale, opacity, rotation, tint, blend } => {
                let look = crate::pictures::PictureLook { x: *x, y: *y, scale: *scale, opacity: *opacity, rotation: *rotation, tint: *tint };
                self.show_picture(*layer, sheet, *frame, *anchor, *on_map, *blend, look);
                Step::Continue
            }
            Action::MovePicture { layer, to, seconds, easing, wait } => {
                if self.move_picture(*layer, to, *seconds, *easing) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ErasePicture { layer } => {
                self.erase_picture(*layer);
                Step::Continue
            }
            Action::CallCommon { id } => Step::Insert(self.common_actions(id, ctx)),
            Action::Camera { aim, seconds, easing, zoom, wait } => {
                if self.start_camera(aim, ctx.owner, *seconds, *easing, *zoom) && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ScrollText { text, speed, background } => {
                self.open_scroll_text(text, *speed, *background);
                Step::Block
            }
            Action::MoveRoute { target, steps, repeat, skip_blocked, wait } => {
                if self.start_route(target, ctx.owner, steps, *repeat, *skip_blocked, *wait) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::InputNumber { text, var, digits, min, max } => {
                self.open_input(input_box::Ask::Number { min: *min, max: *max, digits: *digits }, text, var);
                Step::Block
            }
            Action::InputText { text, var, max_len } => {
                self.open_input(input_box::Ask::Text { max_len: (*max_len).max(1) }, text, var);
                Step::Block
            }
            Action::StartTimer { name, seconds, shown, function, event } => {
                self.start_timer(name, *seconds, *shown, function, event);
                Step::Continue
            }
            Action::StopTimer { name } => {
                self.world.timers.remove(name);
                Step::Continue
            }
            Action::TintScreen { color, seconds, wait } => {
                self.world.screen.tint_to(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FlashScreen { color, seconds } => {
                self.flash_screen(*color, *seconds);
                Step::Continue
            }
            Action::FadeOut { seconds, color, wait } => {
                self.world.screen.fade_out(color.map(|v| v as f32 / 255.0), *seconds);
                if *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::FadeIn { seconds, wait } => {
                let covered = self.world.screen.cover.is_some();
                self.world.screen.fade_in(*seconds);
                if covered && *wait && *seconds > 0.0 {
                    Step::Insert(vec![(Action::Wait { seconds: *seconds }, ctx.clone())])
                } else {
                    Step::Continue
                }
            }
            Action::ShowImage { texture: sheet, wait, scroll, speed, scale } => {
                if self.show_image(sheet, *wait, *scroll, *speed, *scale) && *wait {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Bark { target, lines, seconds } => {
                // (A character who isn't here, e.g. elsewhere on its daily routine, says nothing.)
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.start_bark(who, lines, *seconds);
                }
                Step::Continue
            }
            Action::RushTo { target, to } => {
                match (self.emote_target(target, ctx.owner), self.emote_target(to, ctx.owner)) {
                    (Some(emotions::Who::Entity(i)), Some(dest)) => self.rush_to(i, dest),
                    (Some(_), Some(_)) => eprintln!("[events] Rush to: the player can't be sent ('{target}')"),
                    _ => eprintln!("[events] Rush to: no character '{target}' or '{to}'"),
                }
                Step::Continue
            }
            Action::Emote { target, emotion, seconds, wait } => {
                match self.emote_target(target, ctx.owner) {
                    Some(who) if self.start_emote(who, emotion, *seconds) && *wait => {
                        let secs = if *seconds > 0.0 { *seconds } else { emotions::DEFAULT_SECONDS };
                        Step::Insert(vec![(Action::Wait { seconds: secs }, ctx.clone())])
                    }
                    Some(_) => Step::Continue,
                    None => {
                        eprintln!("[events] Show emotion: no character '{target}'");
                        Step::Continue
                    }
                }
            }
            Action::ClearEmote { target } => {
                if let Some(who) = self.emote_target(target, ctx.owner) {
                    self.clear_emote(who);
                }
                Step::Continue
            }
            Action::Carry { target, prop } => {
                if target.eq_ignore_ascii_case("player") {
                    self.world.player_carrying = prop.clone();
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.loaded.entities[i].carrying = prop.clone();
                    // (Kept with the game: a loaded save shows it without the trigger running again.)
                    self.persist(i);
                }
                Step::Continue
            }
            Action::SetFaction { target, faction } => {
                self.set_faction(target, faction, ctx.owner);
                Step::Continue
            }
            Action::ChangeStanding { faction, amount } => {
                self.change_standing(faction, *amount);
                Step::Continue
            }
            Action::HideImage => {
                self.image = None;
                Step::Continue
            }
            Action::TeachSpell { target, spell } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.teach_character(i, spell);
                }
                Step::Continue
            }
            Action::ShopStock { target, item, op, count, price } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.change_stock(i, item, *op, *count, *price);
                }
                Step::Continue
            }
            Action::Mood { target, mood } => {
                self.set_mood(target, mood, ctx.owner);
                Step::Continue
            }
            Action::OpenCompanion { target } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.loaded.entities[i].companion.is_some()) {
                    Some(i) => self.pending_companion = Some(self.loaded.entities[i].uid),
                    None => eprintln!("[events] Open companion window: '{target}' is no companion here"),
                }
                Step::Continue
            }
            Action::SetLocked { target, locked } => {
                let Some(i) = self.entity_index(target, ctx.owner) else { return Step::Continue };
                if *locked {
                    if !self.loaded.entities[i].unlocked {
                        return Step::Continue;
                    }
                    self.apply_lock(i);
                    let uid = self.loaded.entities[i].uid;
                    return Step::Insert(self.collect(&GameEvent::Lock, &Source::Entity(uid)));
                }
                let Some(lock) = self.active_lock(i) else { return Step::Continue };
                if self.is_door(i) {
                    // (An unlocked door stays shut until someone opens it.)
                    self.loaded.entities[i].unlocked = true;
                    self.persist(i);
                } else {
                    self.apply_unlock(i, &lock.on_unlock);
                }
                let uid = self.loaded.entities[i].uid;
                // Unlock triggers run before the rest of this sequence.
                Step::Insert(self.collect(&GameEvent::Unlock, &Source::Entity(uid)))
            }
            Action::SetActive { target, active } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    let e = &mut self.loaded.entities[i];
                    e.active = *active;
                    e.hidden = !*active;
                    e.away = false;
                    // Shown, a character with a daily routine goes where the hour wants it
                    // (another map's stop keeps it out of sight here).
                    if *active && e.schedule.as_ref().is_some_and(|s| s.on) {
                        self.place_on_schedule(i);
                    }
                    self.persist(i);
                }
                Step::Continue
            }
            Action::SetState { target, state } => {
                if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.set_prop_state(i, state);
                }
                Step::Continue
            }
            Action::Patrol { target, active, points } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.loaded.entities[i].kind == EntityKind::Character => self.set_patrol(i, *active, points),
                    _ => eprintln!("[events] Patrol: '{target}' is not a character on this map"),
                }
                Step::Continue
            }
            Action::Quest { quest, op, stage } => {
                // What the quest editor describes around it (step actions, rewards) runs next.
                let follow = self.quest_changed(quest, *op, *stage, ctx.subject);
                if follow.is_empty() {
                    Step::Continue
                } else {
                    Step::Insert(follow)
                }
            }
            Action::Companion { target, join } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if *join => self.recruit(i),
                    Some(i) => self.dismiss(i, false),
                    // (0.44: one who waits elsewhere, a member the player made, or one placed on another map comes.)
                    None if *join && self.join_anywhere(target) => {}
                    None => eprintln!("[events] Companion: '{target}' is not a character on this map"),
                }
                Step::Continue
            }
            Action::Schedule { target, active } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.loaded.entities[i].schedule.is_some() => self.set_schedule(i, *active),
                    _ => eprintln!("[events] Schedule: '{target}' is not a character with a schedule on this map"),
                }
                Step::Continue
            }
            Action::SetTime { hour } => {
                self.world.hour = hour.rem_euclid(24.0);
                Step::Continue
            }
            Action::SetSkill { skill, level } => {
                self.world.set_proficient(skill, *level > 0);
                Step::Continue
            }
            Action::LearnSpell { spell } => {
                match ctx.subject.member().and_then(|uid| self.uid_index(uid)) {
                    Some(i) => {
                        self.teach_character(i, spell);
                    }
                    None => {
                        self.learn_spell(spell);
                    }
                }
                Step::Continue
            }
            Action::DamageAround { damage, radius, damage_type } => {
                self.damage_around(*damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::PlayerLight { radius, seconds, color, flicker } => {
                self.player_light_for(*radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::Aim { function } => {
                self.start_aim(function);
                Step::Continue
            }
            Action::Fly { sprite, x, y, speed, function } => {
                self.spawn_fly(sprite.clone(), vec2(*x, *y), *speed, function.clone());
                Step::Continue
            }
            Action::Effect { sprite, x, y } => {
                self.spawn_effect(sprite.clone(), vec2(*x, *y));
                Step::Continue
            }
            Action::DamageArea { x, y, radius, damage, damage_type } => {
                let ts = self.ts();
                self.damage_at(vec2(*x, *y) * ts, *damage, *radius, false, *damage_type);
                Step::Continue
            }
            Action::LightAt { x, y, radius, seconds, color, flicker } => {
                let ts = self.ts();
                self.light_at(vec2(*x, *y) * ts, *radius, *seconds, *color, *flicker);
                Step::Continue
            }
            Action::HealArea { x, y, radius, amount } => {
                let ts = self.ts();
                self.heal_area(vec2(*x, *y) * ts, *radius, *amount);
                Step::Continue
            }
            Action::Equip { target, item, slot } => {
                if let Some(why) = slot.and_then(|s| crate::hands::slot_refusal(&self.project.db, s, item)) {
                    eprintln!("[events] Equip: {why}");
                } else if target == "player" {
                    if self.world.item_count(item) == 0 {
                        self.world.give_item(item, 1);
                    }
                    self.equip_item_to(item, *slot);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.npc_equip_to(i, item, *slot);
                } else {
                    eprintln!("[events] Equip: no character '{target}' on this map");
                }
                Step::Continue
            }
            Action::Unequip { target, slot } => {
                if target == "player" {
                    self.unequip(*slot, None);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.npc_unequip(i, *slot);
                }
                Step::Continue
            }
            Action::GiveItemTo { target, item, count } | Action::TakeItemFrom { target, item, count } => {
                let give = matches!(action, Action::GiveItemTo { .. });
                if target == "player" {
                    if give {
                        self.world.give_item(item, *count);
                    } else {
                        self.world.take_item(item, *count);
                    }
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    // (A party member's bag holds what fits, as its other ways in: the rest falls at its feet; coins go
                    // into the party's purse.)
                    let member = give && self.loaded.entities[i].companion.is_some();
                    if member && self.world.coin_worth(item).is_some() {
                        self.world.give_item(item, *count);
                    } else if member {
                        let fits = self.member_bag(i).space_for(item).min(*count);
                        if fits > 0 {
                            self.npc_give(i, item, fits as i64);
                        }
                        if fits < *count {
                            let name = self.display_name(i);
                            self.ui.toast(crate::lang::tr_ui("{}'s bag is full.").replacen("{}", &name, 1));
                            let at = self.loaded.entities[i].body.pos;
                            self.place_drop(item, *count - fits, at);
                        }
                    } else {
                        self.npc_give(i, item, if give { *count as i64 } else { -(*count as i64) });
                    }
                } else {
                    eprintln!("[events] {}: no character '{target}' on this map", action.label());
                }
                Step::Continue
            }
            Action::SetUiVisible { visible } => {
                self.ui_hidden = !*visible;
                self.ui_hidden_by_key = false;
                Step::Continue
            }
            Action::Cutscene { function } => {
                self.begin_cutscene(function);
                // A cut-scene asset of that id (from a moment, for a preview), else the script function.
                let from = match &self.cutscene_from {
                    Some((id, at)) if id == function => *at,
                    _ => 0.0,
                };
                let body = match self.project.db.cutscene(function) {
                    Some(d) => {
                        self.cutscene_from = None;
                        d.actions(from)
                    }
                    None => vec![Action::RunScript { function: function.clone() }],
                };
                let mut steps: Vec<(Action, ActionCtx)> = body.into_iter().map(|a| (a, ctx.clone())).collect();
                steps.push((Action::EndCutscene, ctx.clone()));
                Step::Insert(steps)
            }
            Action::Parallel { actions } => {
                if !actions.is_empty() {
                    let mut r = ActionRunner::default();
                    r.push(actions, ctx);
                    self.side_runs.push(r);
                }
                Step::Continue
            }
            Action::EndCutscene => {
                self.end_cutscene();
                Step::Continue
            }
            Action::WalkTo { target, x, y } => {
                if self.walk_to(target, ctx, *x, *y) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Approach { target, to } => {
                if self.approach(target, to, ctx) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::Place { target, x, y } => {
                self.place(target, ctx, *x, *y);
                Step::Continue
            }
            Action::Dim { amount, seconds } => {
                self.dim_to(*amount, *seconds);
                Step::Continue
            }
            Action::SetSpawners { map, zone, active } => {
                self.set_spawners(map, zone, *active);
                Step::Continue
            }
            Action::DefeatEnemies => {
                self.defeat_enemies();
                Step::Continue
            }
            Action::Autosave => {
                // The event that queued it is still running; it saves once that is done.
                self.autosave_pending = true;
                Step::Continue
            }
            Action::GiveXp { amount, target } => {
                if target.is_empty() || target.eq_ignore_ascii_case("player") {
                    self.give_xp(*amount);
                } else {
                    self.give_member_xp(target, ctx.owner, *amount);
                }
                Step::Continue
            }
            Action::ApplyEffect { target, effect } => {
                self.apply_effect(target, ctx.owner, effect);
                Step::Continue
            }
            Action::CureEffect { target, kind } => {
                self.cure_effect(target, ctx.owner, *kind);
                Step::Continue
            }
            Action::Shake { seconds, strength } => {
                self.shake_screen(*seconds, *strength);
                Step::Continue
            }
            Action::SetWeather { map, weather } => {
                let map = if map.is_empty() { self.loaded.map.name.clone() } else { map.clone() };
                match weather {
                    Some(w) => self.world.weather.insert(map, crate::map::Weather::new(w.kind, w.intensity)),
                    None => self.world.weather.remove(&map),
                };
                Step::Continue
            }
            Action::SetWind { map, wind } => {
                let map = if map.is_empty() { self.loaded.map.name.clone() } else { map.clone() };
                match wind {
                    Some(w) => self.world.wind.insert(map, crate::map::Wind { toward: w.toward.rem_euclid(360.0), strength: w.strength.clamp(0.0, 1.0) }),
                    None => self.world.wind.remove(&map),
                };
                Step::Continue
            }
            Action::Sleep { hours } | Action::LongRest { hours } => {
                if self.start_sleep(*hours) {
                    Step::Block
                } else {
                    Step::Continue
                }
            }
            Action::ShortRest => {
                self.open_short_rest();
                Step::Continue
            }
            Action::StartCombat => {
                self.start_combat(false, false);
                Step::Continue
            }
            Action::SetClass { target, class, level } => {
                self.set_class_of(target, class, *level, ctx.owner);
                Step::Continue
            }
            Action::CastSpell { spell, target, free } => {
                self.cast_spell_action(spell, target, *free, ctx.owner, Self::subject_as_who(ctx.subject));
                Step::Continue
            }
            Action::GiveMoney { cp } => {
                self.give_money_action(*cp);
                Step::Continue
            }
            Action::TakeMoney { cp } => {
                self.take_money_action(*cp);
                Step::Continue
            }
            Action::Fall { feet } => {
                self.fall(*feet, "", "", None);
                Step::Continue
            }
            Action::Nourish { food, water } => {
                // (A party member eating or drinking from its own bag feeds itself, 0.44.)
                match ctx.subject.member() {
                    Some(uid) => self.nourish_member(uid, *food, *water),
                    None => self.nourish(*food, *water),
                }
                Step::Continue
            }
            Action::OpenWorldMap { world, place, travel_to, by } => {
                self.open_world_map_action(world, place, travel_to, by);
                Step::Continue
            }
            Action::GiveVehicle { vehicle, world, place } => {
                self.give_vehicle_action(vehicle, world, place);
                Step::Continue
            }
            Action::TakeVehicle { vehicle } => {
                self.take_vehicle_action(vehicle);
                Step::Continue
            }
            Action::HeroicInspiration => {
                match ctx.subject.member() {
                    Some(uid) => self.give_member_inspiration(uid),
                    None => {
                        self.world.give_inspiration();
                    }
                }
                Step::Continue
            }
            Action::GiveFeat { feat } => {
                self.give_feat(feat);
                Step::Continue
            }
            Action::LiftCurse { target } => {
                self.curse_named(target, ctx.owner, None);
                Step::Continue
            }
            Action::ClimbOut { target } => {
                let who = if target == "player" { Some(turns::Who::Player) } else { self.entity_index(target, ctx.owner).map(|i| turns::Who::Npc(self.loaded.entities[i].uid)) };
                match who {
                    Some(w) => {
                        if let Err(why) = self.climb_out(w) {
                            eprintln!("[events] Climb out: {target}: {why}");
                        }
                    }
                    None => eprintln!("[events] Climb out: no character '{target}' on this map"),
                }
                Step::Continue
            }
            Action::SetAlignment { law, morality } => {
                self.set_alignment_axes(*law, *morality);
                Step::Continue
            }
            Action::SetGod { god } => {
                self.set_god(god);
                Step::Continue
            }
            Action::DisarmTrap { target } => {
                self.disarm_named_trap(target);
                Step::Continue
            }
            Action::Poison { target, item } => {
                self.poison_named(target, ctx.owner, item);
                Step::Continue
            }
            Action::ChangeShape { who, form, keep_hp } => {
                match self.entity_index(who, ctx.owner).filter(|&i| self.loaded.entities[i].kind == EntityKind::Character) {
                    Some(i) => self.change_shape(i, form, *keep_hp),
                    None => eprintln!("[events] Change shape: no character '{who}' here"),
                }
                Step::Continue
            }
            // (Set off by a party member: that member catches it, or is cured; 0.44.)
            Action::ExposeDisease { disease, save } => {
                self.expose_disease(Self::subject_as_who(ctx.subject), disease, *save);
                Step::Continue
            }
            Action::CureDisease { disease } => {
                self.cure_disease(Self::subject_as_who(ctx.subject), disease);
                Step::Continue
            }
            // (The runner skips it; here for anything that executes actions on its own.)
            Action::Off { .. } => Step::Continue,
            Action::DamageProp { target, amount, damage_type } => {
                match self.entity_index(target, ctx.owner).filter(|&i| self.object_of(i).is_some()) {
                    Some(i) => {
                        let n = self.object_of(i).map_or(0, |o| o.damage_taken(*amount, *damage_type));
                        self.damage_object(i, n);
                    }
                    None => eprintln!("[events] Damage prop: no prop '{target}' with object statistics here"),
                }
                Step::Continue
            }
            Action::GroupCheck { what, dc, then, otherwise } => {
                let branch = if self.group_check(what, *dc) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            Action::Contest { what, target, against, then, otherwise } => {
                let branch = if self.contest(what, target, against, ctx.owner) { then } else { otherwise };
                Step::Insert(branch.iter().cloned().map(|a| (a, ctx.clone())).collect())
            }
            Action::Lockpick { difficulty, var } => {
                let picked = self.pick_check(*difficulty).is_some_and(|r| r.success == Some(true));
                if !var.trim().is_empty() {
                    self.world.set_var(var, picked as i64);
                }
                Step::Continue
            }
            Action::UnlockAchievement { id } => {
                self.unlock_achievement(id);
                Step::Continue
            }
            Action::OpenCrafting { station, title } => {
                self.open_crafting(station, title, ctx.owner);
                Step::Continue
            }
            Action::OpenShop { target } => {
                match self.entity_index(target, ctx.owner) {
                    Some(i) if self.try_open_shop(i, false) => {}
                    _ => eprintln!("[events] Open shop: '{target}' is not a merchant on this map"),
                }
                Step::Continue
            }
            Action::Move { target, dx, dy } => {
                let delta = vec2(*dx as f32, *dy as f32) * ts;
                if target == "player" {
                    self.player.move_target = Some(self.player.pos + delta);
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    let b = &mut self.loaded.entities[i].body;
                    b.move_target = Some(b.pos + delta);
                }
                Step::Block
            }
            Action::Face { target, facing } => {
                if target == "player" {
                    self.player.facing = *facing;
                } else if let Some(i) = self.entity_index(target, ctx.owner) {
                    self.loaded.entities[i].body.facing = *facing;
                }
                Step::Continue
            }
            Action::Emit { name } => {
                Step::Insert(self.collect(&GameEvent::Custom { name: name.clone() }, &Source::Broadcast))
            }
            Action::RunScript { function } => {
                self.sync_script_player();
                self.script_event(ctx);
                self.enter_subject(ctx);
                let actions = self.scripts.call(&mut self.world, function, ctx.owner);
                self.scripts.set_speaker(None);
                Step::Insert(actions.into_iter().map(|a| (a, ctx.clone())).collect())
            }
            // Handled by the runner itself.
            Action::GiveItem { .. }
            | Action::TakeItem { .. }
            | Action::SetFlag { .. }
            | Action::SetVar { .. }
            | Action::Wait { .. }
            | Action::If { .. }
            | Action::Check { .. }
            | Action::Roll { .. } => Step::Continue,
        }
    }

    fn blocked(&mut self) -> bool {
        // (Only those that really move: a stale target of one away or inactive would hold it for ever.)
        let walking = self.player.move_target.is_some() || self.loaded.entities.iter().any(|e| e.walks() && e.body.move_target.is_some());
        if !walking {
            // Characters that walked up to someone turn to face them.
            self.apply_face_after();
        }
        self.ui.dialog_open() || !matches!(self.fade, Fade::None) || walking || self.minigame_open() || self.sleeping() || self.image_waiting() || self.input_open() || self.route_waiting() || self.scroll_open() || self.rest_open()
    }

    fn script_condition(&mut self, function: &str, ctx: &ActionCtx) -> bool {
        self.sync_script_player();
        self.script_event(ctx);
        self.enter_subject(ctx);
        let holds = self.scripts.condition(&mut self.world, function, ctx.owner);
        self.scripts.set_speaker(None);
        holds
    }

    fn standing(&mut self, faction: &str) -> i32 {
        Game::standing(self, faction)
    }

    fn pose(&mut self, target: &str, ctx: &ActionCtx) -> String {
        if target.eq_ignore_ascii_case("player") {
            return self.pose_name().to_string();
        }
        self.entity_index(target, ctx.owner).map_or(String::new(), |i| self.npc_pose(i).to_string())
    }

    fn prop_state(&mut self, target: &str, ctx: &ActionCtx) -> Option<String> {
        let i = self.entity_index(target, ctx.owner)?;
        let e = &self.loaded.entities[i];
        self.project.db.prop(&e.def).map(|d| d.state_name(e.state).to_string())
    }

    fn item_given(&mut self, item: &str, count: u32, lost: u32) {
        let name = self.project.db.item(item).map_or(item.to_string(), |d| d.name.clone());
        if count > 0 {
            self.audio.play(&self.project.config.sfx.pickup);
            self.ui.toast(if count > 1 { format!("Got {name} x{count}") } else { format!("Got {name}") });
        }
        if lost > 0 {
            self.say_lost(item, lost);
        }
    }

    fn give_event_item(&mut self, ctx: &ActionCtx, item: &str, count: u32) {
        // (What an item used gives: said in one line at the frame's end.)
        if !ctx.item.is_empty() {
            self.give_unpacked(ctx, item, count);
            return;
        }
        match ctx.subject.member() {
            Some(m) => self.give_member(m, item, count),
            None => {
                let lost = self.world.give_item(item, count);
                self.item_given(item, count - lost, lost);
            }
        }
    }

    fn give_to_member(&mut self, member: u32, item: &str, count: u32) {
        self.give_member(member, item, count);
    }

    fn take_from_member(&mut self, member: u32, item: &str, count: u32) {
        self.bag_take(turns::Who::Npc(member), item, count);
    }

    fn member_condition(&mut self, member: u32, cond: &crate::events::Cond) -> Option<bool> {
        self.member_cond(member, cond)
    }

    fn event_check(&mut self, ctx: &ActionCtx, what: &str, save: bool, dc: i32, mode: crate::srd::Mode) -> bool {
        self.check_by_subject(ctx.subject, what, save, dc, mode)
    }
}

#[cfg(test)]
mod food_tests {
    #[test]
    fn recipes_and_items_from_before_cooking_load() {
        let r: crate::crafting::RecipeDef = ron::from_str("(id: \"a\", result: \"b\")").unwrap();
        assert_eq!(r.station_state, "");
        let it: crate::defs::ItemDef = ron::from_str(r#"(id: "apple", name: "Apple", icon: "icons/items/items_3.png")"#).unwrap();
        assert!(!it.food);
    }
}

#[cfg(test)]
mod step_tests {
    use super::{frame_steps, MAX_STEP, SLOW_FRAME_STEPS};

    #[test]
    fn a_cutscene_keeps_real_time_in_a_slow_frame() {
        // A frame at 60 fps or 20 fps: one step, cut-scene or not.
        assert_eq!(frame_steps(1.0 / 60.0, true), (1, 1.0 / 60.0));
        assert_eq!(frame_steps(0.05, true), (1, 0.05));
        // 10 fps: the world one twentieth (slowed), a cut-scene two of them (real time).
        assert_eq!(frame_steps(0.1, false), (1, MAX_STEP));
        let (n, dt) = frame_steps(0.1, true);
        assert!(n == 2 && (dt * n as f32 - 0.1).abs() < 1e-6);
        // 7 fps: three steps of a 21st.
        let (n, dt) = frame_steps(1.0 / 7.0, true);
        assert!(n == 3 && dt <= MAX_STEP && (dt * 3.0 - 1.0 / 7.0).abs() < 1e-6);
        // A hitch of two seconds: at most a fifth of a second of the scene goes by.
        assert_eq!(frame_steps(2.0, true), (SLOW_FRAME_STEPS, MAX_STEP));
        assert_eq!(frame_steps(-1.0, true), (1, 0.0));
    }
}
