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

/// Whether an item is drunk as a Bonus Action in a fight (SRD 5.2.1, *Using a Potion*: drinking a potion or giving it
/// takes one; Antitoxin likewise): the SRD's potions, elixirs, philters and antitoxin by their SRD id.
fn drunk_as_bonus(d: &crate::defs::ItemDef) -> bool {
    let srd = d.srd.as_str();
    d.consumable && (["potion-", "elixir-", "philter-"].iter().any(|p| srd.starts_with(p)) || srd.starts_with("antitoxin"))
}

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

/// Callback collecting `(once-key, triggers, owner)` while gathering event handlers.
type TriggerSink<'a> = dyn FnMut(String, &[Trigger], Option<u32>) + 'a;

/// Speed factor on ladders.
/// Tiles a second a walk in a fight goes at least.
const FIGHT_WALK: f32 = 5.0;
const CLIMB_SPEED: f32 = 0.6;
/// Seconds the player walks into a friendly character before it steps aside ([`Game::push_past`]).
const STEP_ASIDE_AFTER: f32 = 0.4;
/// How many recently left maps are kept in memory.
const MAP_CACHE: usize = 4;

/// Who moves: the player climbs ladders; a character keeps off them and doesn't block itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mover {
    Player,
    Npc(u32),
    /// A party member the player walks alone (`walking.rs`): it climbs ladders and walks over a drop's edge as the hero
    /// does (and jumps or falls).
    Walked(u32),
}

impl Mover {
    /// The uid of the moving character (its own body doesn't block it).
    fn ignore(self) -> Option<u32> {
        match self {
            Mover::Player => None,
            Mover::Npc(uid) | Mover::Walked(uid) => Some(uid),
        }
    }

    fn is_npc(self) -> bool {
        matches!(self, Mover::Npc(_) | Mover::Walked(_))
    }
}
const FADE_TIME: f32 = 0.25;
/// How black the fade has to be for a frame to count as covered (`render::model::Models::set_covered`):
/// a figure left out of it for a frame is not seen.
const COVERED: f32 = 0.9;

/// How dark the soft shadow under a figure is at its middle (the look study's stronger shadows).
const FIGURE_SHADOW: f32 = 0.55;
/// Save slot of the autosaves (after map changes and the `Autosave` action).
pub(super) const AUTOSAVE: &str = "autosave";

#[derive(Clone, Debug)]
pub enum Arrival {
    Spawn(String),
    /// Next to the named zone (the far end of a map transition).
    Beside(String),
    Pos(Vec2),
    Edge { edge: Edge, pos: Vec2, link: EdgeLink },
}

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

/// A moving thing: the player or a runtime entity.
#[derive(Clone, Debug)]
struct Body {
    pos: Vec2,
    facing: Facing,
    hitbox: Vec2,
    speed: f32,
    moving: bool,
    anim: f32,
    /// Scripted movement target (ignores collision).
    move_target: Option<Vec2>,
    /// The direction it last moved in (unit vector; for drawing it turned diagonally) and where
    /// it stood when the frame's update began.
    heading: Vec2,
    step_from: Vec2,
    /// The half walk cycle of the last footstep (`soundscape.rs`).
    step_half: u32,
    /// A prop turned freely: degrees beyond its facing ([`crate::entity::EntityInstance::angle`];
    /// 0 for everything else). Its hitbox turns about its middle ([`Body::turned_at`]).
    turned: f32,
}

impl Body {
    /// Advances the walk animation. Wrapped at a whole number of animation cycles (8 frames a
    /// second, up to 8 frames a cycle), so the timer keeps its precision in long sessions.
    fn animate(&mut self, dt: f32) {
        self.anim = (self.anim + dt) % 60.0;
    }

    /// Notes the last frame's step as the heading (jumps of two tiles or more, such as
    /// teleports, don't count) and starts measuring the next one.
    fn track_heading(&mut self) {
        let d = self.pos - self.step_from;
        if d.length_squared() > 1e-4 && d.length() < 64.0 {
            self.heading = d.normalize();
        }
        self.step_from = self.pos;
    }

    /// Its hitbox standing at `p`: the upright rectangle round it when it is turned by an angle.
    fn rect_at(&self, p: Vec2) -> Rect {
        match self.turned_at(p) {
            Some(t) => t.bounds(),
            None => Rect::new(p.x - self.hitbox.x / 2.0, p.y - self.hitbox.y, self.hitbox.x, self.hitbox.y),
        }
    }
    fn rect(&self) -> Rect {
        self.rect_at(self.pos)
    }

    /// Its hitbox at `p` turned by [`Body::turned`] about its middle; None when it isn't turned.
    fn turned_at(&self, p: Vec2) -> Option<crate::grid::Turned> {
        (self.turned != 0.0).then(|| crate::grid::Turned::of(Rect::new(p.x - self.hitbox.x / 2.0, p.y - self.hitbox.y, self.hitbox.x, self.hitbox.y), self.turned))
    }

    /// Whether its hitbox (turned, when it is) overlaps `r`.
    fn overlaps(&self, r: &Rect) -> bool {
        self.rect().overlaps(r) && self.turned_at(self.pos).is_none_or(|t| t.overlaps(*r))
    }
}

/// How see-through a prop is while it covers the hero, a companion or a foe (see `update_cover`).
const COVER_ALPHA: f32 = 0.35;
/// How much of someone to talk to a prop must hide to fade for them (the party's and foes' figures: a sixth is enough).
const COVER_TALKER: f32 = 0.5;
/// Seconds a prop takes to fade to see-through and back.
const COVER_FADE: f32 = 0.25;

/// What a raised thing stands on ([`Game::supports`]): the index among the frame's items of the
/// block or 3D prop under it, and whether it lies on that block's face rather than on its top
/// (its model's lowest point is more than [`ON_TOP_SLACK`] below the block's top: a window on a
/// wall): then it goes with the block while the block is cut down, instead of lying on the stub.
#[derive(Clone, Copy)]
struct Support {
    under: usize,
    face: bool,
}

/// How far (world pixels) a model's lowest point may lie below a block's top and still sit on it
/// ([`Support::face`]): wares on a counter rest on its top within it.
const ON_TOP_SLACK: f32 = 2.0;

/// What one step of the depth-sorted world drawing draws.
#[derive(Clone, Copy)]
enum Drawn {
    Player,
    Entity(usize),
    Projectile(usize),
    Fly(usize),
    /// A decoration (index in the map's `decor`).
    Decor(usize),
    /// A sector of a round room standing as a decoration: the decoration's index and the sector's
    /// ([`crate::building::Placed::sectors`]).
    Sector(usize, usize),
}

/// Seconds between two hits while E is held (Options › Accessibility › Hold to repeat).
const HOLD_REPEAT: f32 = 0.45;

struct RtEntity {
    uid: u32,
    kind: EntityKind,
    def: String,
    name: String,
    body: Body,
    home: Vec2,
    active: bool,
    /// Hidden by the game's design: placed inactive or switched off with *Set active*. Daily
    /// schedules only show / hide characters that aren't hidden (they move in and out of sight
    /// with `away`); `active` is what is drawn now.
    hidden: bool,
    /// Current state of a prop (index into its definition's states; 0 = default).
    state: usize,
    /// `state` is the one the clock shows (`hours.rs`), not one an event or a script set.
    by_hour: bool,
    solid: bool,
    /// A low prop (`PropDef::low`): while solid it stops walking but not shots.
    low: bool,
    /// A flat prop (`PropDef::flat`): drawn on the ground under everyone.
    flat: bool,
    /// The attack animation (a fight's attack): seconds left of it, and how long it lasts.
    strike: f32,
    strike_len: f32,
    /// The fight's attack it makes now is a melee one: with a ranged weapon in hand its clip is a swing, not a shot
    /// (`render::model::Gear::melee`).
    strike_melee: bool,
    /// Seconds it stays battle-ready (`battle.rs`): a stance, its weapon drawn.
    combat_t: f32,
    /// The emotion shown over its head (`emotions.rs`; not saved).
    emote: Option<Box<emotions::Emote>>,
    /// A line it is saying (`barks.rs`).
    bark: Option<Box<barks::Bark>>,
    behavior: Behavior,
    wander_timer: f32,
    wander_dir: Vec2,
    // Combat (max_hp 0 = can't be damaged: no combatant).
    hp: i32,
    max_hp: i32,
    hostile: bool,
    /// The prop it carries in both hands ("" = none; `Action::Carry` or as placed,
    /// `EntityInstance::carrying`; saved with the entity's state).
    carrying: String,
    /// Its faction (index into `Game::factions`).
    faction: Option<u16>,
    /// The placed character's own faction ("" = its definition's, else its race's).
    faction_placed: String,
    /// The faction a *Set faction* action gave it (saved; None = its own).
    faction_set: Option<String>,
    invuln: f32,
    flash: f32,
    /// Seconds it still shows its hurt frame (animation rows) after a hit.
    hurt: f32,
    /// Seconds its health bar still shows after a hit, and the HP share the bar's white "lost"
    /// part reaches down to (it drains towards the HP left).
    bar: f32,
    bar_lag: f32,
    /// What it does all day where it stands (`EntityInstance::activity`), the way it faces
    /// while doing it, seconds a talk still pauses it, the last work stroke (its sound).
    activity: Option<crate::entity::Activity>,
    act_facing: Facing,
    act_pause: f32,
    act_cycle: u32,
    /// Where it stood before it stepped to the work spot of what it works at (`activities.rs`):
    /// it goes on from there when the work ends.
    work_from: Option<Vec2>,
    /// Where its last work stroke landed, from its feet (the tool's head in the pose of that
    /// moment): its sparks, chips or dust fly from there (`activities.rs`).
    act_land: Option<Vec2>,
    /// Using furniture (a schedule stop with a prop; a member walked alone on a chair or in a bed).
    npc_seat: Option<furniture::NpcSeat>,
    /// The poison a party member coated its weapon or ammunition with (0.44: the hero's is `WorldState::coating`).
    /// Not saved.
    coating: Option<crate::srd::poisons::Coating>,
    /// A visitor from another map (its schedule brought it here).
    visitor: Option<Box<schedule::Visitor>>,
    /// A seed growing on a farm plot.
    planted: Option<crate::state::Planted>,
    /// When its prop state last changed (in-game hours; regrowing states).
    changed_at: Option<f64>,
    /// Hits a gathering prop has taken (and seconds since the last one).
    gather: Option<(u32, f32)>,
    /// The placed character's own portrait (`EntityInstance::portrait`).
    portrait: Option<String>,
    /// HP the last hit took (a character drinks a potion before the next one would fell it).
    last_hit: i32,
    /// Seconds before it uses another item it carries.
    item_cd: f32,
    /// The weapon in its hand (`npc_items::apply_gear`): fights' shots look like its projectile.
    weapon: Option<Weapon>,
    /// Spawner zone uid for characters created by a spawner (not saved).
    spawned_by: Option<u32>,
    /// In a beast's shape: the character it was (Polymorph).
    shape: Option<Box<shapes::NpcShape>>,
    /// A summoned creature (Find Familiar, Conjure Animals).
    summon: Option<shapes::Summoned>,
    /// A summoned creature that vanished: taken out of the list when the next frame starts
    /// (`Game::unsummon`), so entity indices stay right for the rest of this one.
    gone: bool,
    /// Stack size of item pickups.
    count: u32,
    /// Its key lock has been opened.
    unlocked: bool,
    /// A prop with object statistics: its hit points when damaged (None = whole; `objects.rs`).
    obj_hp: Option<i32>,
    /// Patrol route and progress (characters with a route).
    patrol: Option<patrol::Patrol>,
    /// Daily routine (placed characters with a schedule).
    schedule: Option<schedule::Schedule>,
    /// Gone indoors at a schedule stop: inactive until the next stop (saved as active).
    away: bool,
    /// It follows the player (where it is placed, its triggers, its way).
    companion: Option<Box<companions::Link>>,
    /// What the character drops when defeated.
    loot: Vec<crate::defs::LootEntry>,
    /// Light of this placed entity instead of its definition's.
    light: Option<crate::defs::LightSpec>,
    /// Characters: the model (its definition's, or the placed character's own).
    appearance: crate::defs::Appearance,
    /// Characters: what they wear and hold, and carry (dropped when defeated).
    equipment: crate::state::Equipment,
    inventory: Vec<crate::inventory::ItemStack>,
    /// Running status effects (not saved, like the HP).
    effects: Vec<crate::srd::ActiveCondition>,
    /// Chasing characters: hunting, returning home, fleeing (not saved).
    ai: ai::Ai,
    /// Knocked out in a fight: lies unconscious on 1 HP, saved as defeated (gone when the map is left before it wakes).
    knocked_out: bool,
    /// Knocked out: the world's hour it wakes (SRD 5.2.1, *Knocking Out a Creature*: at the end of a Short Rest, an
    /// hour) and whether it was hostile ([`Game::knocked_out_wake`]).
    wakes: Option<(f64, bool)>,
    /// At the bottom of a chasm it fell into: the rim tile it fell from (`chasms.rs`; saved).
    in_chasm: Option<crate::grid::TilePos>,
    /// Fallen: defeated (its body, while `active` is false), knocked out, downed, prone or
    /// unconscious; drawn in its model's `die` clip (`bodies.rs`; not saved).
    fall: Option<bodies::Fall>,
    /// Standing up again after lying: seconds since, and how far through its `die` clip the fall had come (`bodies.rs`;
    /// not saved).
    rise: Option<(f32, f32)>,
    /// A corpse (`corpses.rs`): the uid of the character it was (its body lies here, inactive,
    /// holding the loot in `WorldState::containers` under this entity's own uid).
    corpse: Option<u32>,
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

impl RtEntity {
    /// Whether `update_entities` moves it this frame: a character that is here and active. Only
    /// such a one gets to its `move_target`; one that is away (indoors on its schedule) or
    /// inactive keeps a target it never reaches, so a cut-scene's wait for the walkers
    /// (`blocked`) counts only these.
    fn walks(&self) -> bool {
        self.active && !self.away && self.kind == EntityKind::Character
    }
}

struct Loaded {
    map: Map,
    solid: Vec<bool>,
    /// Cells with a ladder tile (the player climbs them, characters keep off).
    ladder: Vec<bool>,
    /// Ladder cells of climbable walls and ropes with an Athletics DC (`PropDef::climb_dc`).
    climb_dc: std::collections::HashMap<(i32, i32), u32>,
    /// Cells whose tiles stop shots and sight (solid tiles that aren't low; props are in
    /// `occupancy`, see [`Game::blocks_shot`]).
    shot: Vec<bool>,
    entities: Vec<RtEntity>,
    /// Lights of light-giving tiles (computed when the map is entered).
    tile_lights: Vec<render::lighting::Light>,
    /// The scenery buildings' windows lit from inside at full strength: each one's light and its
    /// pane on a wall the view shows ([`crate::building::glows`], found when the map is entered).
    window_glows: Vec<crate::building::Glow>,
    /// The buildings whose windows stay dark at night: their door leads inside a building left
    /// with every light out (`WorldState::lit_inside`; found when the map is entered).
    dark_windows: Vec<lights::WindowsOf>,
    /// The tiles solid entities stand on, rebuilt every frame ([`Game::rebuild_occupancy`]).
    occupancy: occupancy::Occupancy,
    /// What the painted ground's materials do (walking, footsteps), by cell value.
    materials: crate::ground::MaterialTable,
    /// The chasm tiles and their cell value ([`crate::ground::MaterialTable::chasm_tiles`]);
    /// shared with the scripts (`is_chasm`).
    chasms: std::rc::Rc<std::collections::HashMap<crate::grid::TilePos, u8>>,
    /// Tiles painted solid in the collision layer (the painted ground is tested cell by cell).
    walls: Vec<bool>,
    /// The map's decorations by chunk, and what each `decor_defs` slot does.
    decor_index: crate::decor::DecorIndex,
    decor_looks: Vec<crate::decor::DecorLook>,
    /// Scenery whose state follows the clock, and its lights (`hours.rs`).
    hours: hours::Hours,
    /// Where each of the map's placed entities is in `map.entities`, by uid ([`Loaded::placed`]).
    placed: occupancy::ByUid,
    /// What is walked on above the ground (`decks.rs`): the scenery's, found when the map is
    /// entered, and with the placed props' ([`Game::refresh_decks`]).
    scenery_decks: crate::decks::Decks,
    decks: crate::decks::Decks,
    /// The tiles with chasm cells a deck carries over ([`Game::refresh_decks`], `chasms.rs`): no
    /// chasm in play there, and walked over the deck without any collision paint.
    bridged: std::rc::Rc<std::collections::HashSet<crate::grid::TilePos>>,
    /// Whether the project has props that are walked on: only then are placed ones looked for.
    deck_defs: bool,
    /// The map's rooms (`crate::rooms`), found when a map lit *Indoors* is entered (none on others).
    rooms: crate::rooms::Rooms,
    /// Where its windows stand on a map lit *Indoors*: the prop, its facing and feet (their
    /// openings are taken each frame: `Game::windows`, their models may still be loading).
    window_spots: Vec<(String, Facing, Vec2)>,
    /// The round rooms' windows (`render::interior::ring_windows`), found when an *Indoors* map is entered.
    ring_windows: Vec<crate::render::interior::Window>,
}

impl Loaded {
    /// The map's placed entity of `uid` (an index by uid instead of a search of every placed one;
    /// never wrong: see [`occupancy::ByUid`]).
    fn placed(&self, uid: u32) -> Option<&crate::entity::EntityInstance> {
        self.placed.find(&self.map.entities, uid, |e| e.uid)
    }

    /// The index of [`Loaded::placed`] made again (after `map.entities` changed).
    fn index_placed(&mut self) {
        self.placed = occupancy::ByUid::of(self.map.entities.iter().map(|e| e.uid));
    }

    /// About what the runtime holds for the map beside the map itself and the occupancy (bytes;
    /// `RUSTPG_PERF`'s memory lines): the walking and sight grids, the live entities, lights and
    /// windows, the decorations' index and what each decoration does. Lists count their length
    /// times their element's size; what an entity holds behind its own lists is not counted.
    fn runtime_bytes(&self) -> usize {
        use std::mem::size_of;
        self.solid.len() + self.ladder.len() + self.shot.len() + self.walls.len()
            + self.entities.len() * size_of::<RtEntity>()
            + self.tile_lights.len() * size_of::<render::lighting::Light>()
            + self.window_glows.len() * size_of::<crate::building::Glow>()
            + self.decor_index.bytes()
            + self.decor_looks.len() * size_of::<crate::decor::DecorLook>()
            + self.climb_dc.len() * size_of::<((i32, i32), u32)>()
    }
}

enum Fade {
    None,
    Out { t: f32, map: String, arrival: Arrival },
    In { t: f32 },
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

/// Whose event an editor raises ([`Game::raise`]): the map being played, or a thing or a zone
/// on it by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventOwner {
    Map,
    Entity(u32),
    Zone(u32),
}

/// One event of an owner by its place in its list, from 0 ([`Game::raise_one`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventAt {
    /// The owner's own events: those of a placed character, prop or item, of a zone, of the map.
    Own(usize),
    /// The events of a placed thing's definition.
    Definition(usize),
}

/// Which owner's triggers an event is delivered to.
#[derive(Clone, Debug)]
enum Source {
    Entity(u32),
    Zone(u32),
    Map,
    Item(String),
    /// Custom events: map, all zones and all active entities.
    Broadcast,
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

    /// A frame of the fade-out before a map change: the map ahead made ready a step a frame
    /// meanwhile; the screen stays black a little longer when that isn't done at the black point
    /// (`arrival::ARRIVAL_WAIT`), then the map is changed.
    fn fade_out(&mut self, dt: f32) {
        let hold = self.arrival_hold;
        let Fade::Out { t, .. } = &mut self.fade else { return };
        *t += dt;
        // (A hold asked for keeps the black at least that long: `loadsign.rs`.)
        let (black, held, late) = (*t >= FADE_TIME, *t < FADE_TIME + hold, *t >= FADE_TIME + arrival::ARRIVAL_WAIT.max(hold));
        // (A frame that made a step doesn't change the map too: the two would make one long frame.)
        let stepped = !self.arrival_ready() && !late;
        if stepped {
            self.prepare_arrival();
        }
        self.update_loading_sign(dt);
        if black && !held && ((self.arrival_ready() && !stepped) || late) {
            if let Fade::Out { map, arrival, .. } = std::mem::replace(&mut self.fade, Fade::In { t: FADE_TIME }) {
                self.finish_transition(map, arrival);
            }
        }
    }

    /// Starts making what drawing the game needs before its first frame, beside whatever comes
    /// next: the 3D scene's pipelines for the player's options (`render::scene3d::prepare_pipelines`,
    /// on threads). [`Game::new`] calls it.
    pub fn prepare_drawing(project: &Project) {
        let s = crate::settings::Settings::load(&project.config.name);
        render::scene3d::set_choices(s.shadows, s.smoothing, s.reflections);
        render::scene3d::prepare_pipelines();
    }

    fn ts(&self) -> f32 {
        self.assets.tile_size
    }

    /// Whether the HUD is drawn under the fade's black this frame: while a map change fades out
    /// and in (the black where the loading sign shows), so the HUD and its minimap fade with the
    /// map they belong to. Not on the title screen, nor while a window of its own is open (the
    /// inventory, the skills, a shop: they are drawn as before).
    pub(super) fn hud_under_fade(&self) -> bool {
        self.fade_cover() > 0.0 && !self.on_title() && self.no_window_open() && !self.inv.is_open() && !self.skills_open()
    }

    /// Whether none of the game's own windows that take the place of the inventory is open (the
    /// companion window, crafting, a shop, the journal, choosing whom to heal, the order menu).
    fn no_window_open(&self) -> bool {
        !(self.companion_win_open() || self.crafting_open() || self.shop_open() || self.journal_open() || self.heal_picking() || self.order_menu_open())
    }

    /// Whether a window that covers the screen's middle is open: what the game has to say there (toasts, an
    /// achievement's card) waits until it is closed.
    pub(super) fn full_window_open(&self) -> bool {
        self.menu_open() || self.world_map_open() || self.formation_win_open() || self.companion_win_open() || self.crafting_open() || self.shop_open() || self.journal_open() || self.inv.is_open() || self.skills_open()
    }

    /// The HUD: the portrait and bars, the companions' rows, the clock and date, the script's
    /// HUD elements (the minimap among them), the timers (not while the interface is hidden),
    /// and, under a map change's black, the action bar and the buttons too
    /// ([`Game::hud_under_fade`]; else the inventory's drawing draws them).
    fn draw_hud_layer(&self) {
        self.hud_right.set(0.0);
        if !self.ui_hidden {
            self.draw_hud();
            self.draw_companion_rows();
            self.draw_clock();
            self.draw_script_hud();
            self.draw_timers();
        }
        if self.hud_under_fade() {
            self.draw_bar_and_buttons();
        }
    }

    /// How black the fade makes the screen now (0..1).
    pub(super) fn fade_cover(&self) -> f32 {
        match &self.fade {
            Fade::None => 0.0,
            Fade::Out { t, .. } => (t / FADE_TIME).min(1.0),
            Fade::In { t } => (t / FADE_TIME).max(0.0),
        }
    }

    /// One "art pixel" of the classic 16px tile grid: world-space sizes of effects, markers
    /// and knockback are given in these so they keep their proportions at any tile size.
    fn u(&self) -> f32 {
        self.ts() / 16.0
    }

    // ---------------------------------------------------------------- maps

    fn take_map(&mut self, name: &str) -> Result<Map> {
        if let Some(i) = self.cache.iter().position(|m| m.name == name) {
            return Ok(self.cache.remove(i).unwrap());
        }
        // (Read while the screen faded out; one read for another map is let go.)
        if let Some(read) = self.map_read.take().filter(|r| r.name() == name) {
            let (map, grids) = read.take()?;
            self.map_grids = Some((name.to_string(), grids));
            return Ok(map);
        }
        self.project.load_map(name)
    }

    /// Builds the runtime state of an entity from its definition.
    #[allow(clippy::too_many_arguments)]
    fn new_rt_entity(
        &self,
        kind: EntityKind,
        def: &str,
        uid: u32,
        name: &str,
        pos: Vec2,
        facing: Facing,
        active: bool,
    ) -> RtEntity {
        let ts = self.ts();
        let low = kind == EntityKind::Prop && self.project.db.prop(def).is_some_and(|d| d.low);
        let flat = kind == EntityKind::Prop && self.project.db.prop(def).is_some_and(|d| d.flat);
        let (hitbox, speed, solid, behavior) = match kind {
            EntityKind::Prop => match self.project.db.prop(def) {
                Some(d) => (Vec2::from(d.hitbox_facing(facing)), 0.0, d.solid, Behavior::Static),
                None => (vec2(ts, ts), 0.0, false, Behavior::Static),
            },
            // (Bigger races have bigger hitboxes.)
            EntityKind::Character => match self.project.db.character(def) {
                Some(d) => (vec2(d.hitbox[0], d.hitbox[1]) * self.look_size(&d.appearance), d.speed, true, d.behavior.clone()),
                None => (vec2(ts * 0.75, ts * 0.5), 50.0, true, Behavior::Static),
            },
            EntityKind::Item => (vec2(ts * 0.75, ts * 0.75), 0.0, false, Behavior::Static),
        };
        let (max_hp, hostile) = match (kind, self.project.db.character(def)) {
            // (SRD hit points: a combatant has its stat block's, without one a commoner's.)
            (EntityKind::Character, Some(d)) => {
                let hp = if d.combatant { d.stats.as_ref().map_or_else(|| crate::srd::commoner().hp, |s| s.hp).max(1) } else { 0 };
                (hp, self.hostile_to_player(def, &self.project.db.faction_of(def)))
            }
            _ => (0, false),
        };
        let mut rt = RtEntity {
            uid,
            kind,
            def: def.to_string(),
            name: name.to_string(),
            body: Body { pos, facing, hitbox, speed, moving: false, anim: 0.0, move_target: None, heading: Vec2::ZERO, step_from: pos, step_half: 0, turned: 0.0 },
            home: pos,
            active,
            hidden: false,
            solid,
            low,
            flat,
            strike: 0.0,
            strike_len: 0.5,
            strike_melee: false,
            combat_t: 0.0,
            emote: None,
            bark: None,
            behavior,
            wander_timer: rand::gen_range(0.5, 2.0),
            wander_dir: Vec2::ZERO,
            hp: max_hp,
            max_hp,
            hostile,
            carrying: String::new(),
            faction: if kind == EntityKind::Character { self.factions.index(&self.project.db.faction_of(def)) } else { None },
            faction_placed: String::new(),
            faction_set: None,
            invuln: 0.0,
            last_hit: 0,
            portrait: None,
            changed_at: None,
            gather: None,
            planted: None,
            npc_seat: None,
            coating: None,
            visitor: None,
            activity: None,
            act_facing: facing,
            act_pause: 0.0,
            act_cycle: 0,
            work_from: None,
            act_land: None,
            item_cd: 0.0,
            flash: 0.0,
            hurt: 0.0,
            bar: 0.0,
            bar_lag: 0.0,
            weapon: None,
            spawned_by: None,
            shape: None,
            summon: None,
            gone: false,
            count: 1,
            unlocked: false,
            obj_hp: None,
            state: 0,
            by_hour: false,
            patrol: None,
            schedule: None,
            away: false,
            companion: None,
            loot: match (kind, self.project.db.character(def)) {
                (EntityKind::Character, Some(d)) => d.loot.clone(),
                _ => Vec::new(),
            },
            light: None,
            appearance: self.project.db.character(def).filter(|_| kind == EntityKind::Character).map(|d| d.appearance.clone()).unwrap_or_default(),
            equipment: self.project.db.character(def).filter(|_| kind == EntityKind::Character).map(|d| d.equipment.clone()).unwrap_or_default(),
            inventory: self.project.db.character(def).filter(|_| kind == EntityKind::Character).map(|d| d.inventory.clone()).unwrap_or_default(),
            effects: Vec::new(),
            ai: ai::Ai::default(),
            knocked_out: false,
            wakes: None,
            in_chasm: None,
            fall: None,
            rise: None,
            corpse: None,
        };
        npc_items::apply_gear(&self.project.db, &mut rt);
        rt
    }

    /// Switches prop `i` to the named state (look + solidity) and saves it.
    fn set_prop_state(&mut self, i: usize, name: &str) -> bool {
        let e = &self.loaded.entities[i];
        let Some(d) = self.project.db.prop(&e.def) else { return false };
        let Some(idx) = d.state_index(name) else {
            eprintln!("[game] prop '{}' has no state '{name}'", e.def);
            return false;
        };
        let solid = d.state_look(idx).1;
        let now = self.world.total_hours();
        let e = &mut self.loaded.entities[i];
        e.state = idx;
        e.by_hour = false;
        e.solid = solid;
        e.changed_at = Some(now);
        self.persist(i);
        true
    }

    fn build_entities(&mut self, map: &Map) -> Vec<RtEntity> {
        let mut watch = crate::perf::Watch::start();
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        let mut out = self.build_map_entities(map);
        part(&mut watch, "entities_placed");
        self.world.number_members();
        out.extend(self.build_companions());
        part(&mut watch, "entities_companions");
        out.extend(self.build_visitors(&map.name));
        part(&mut watch, "entities_visitors");
        out.extend(self.build_waiting(map));
        out.extend(self.build_corpses(map));
        part(&mut watch, "entities_corpses");
        // Items the player dropped here earlier (and loot left behind).
        for p in self.world.dropped.get(&map.name).into_iter().flatten() {
            let mut rt = self.new_rt_entity(EntityKind::Item, &p.item, p.uid, "", vec2(p.x, p.y), Facing::Down, true);
            rt.count = p.count;
            out.push(rt);
        }
        out
    }

    fn build_map_entities(&self, map: &Map) -> Vec<RtEntity> {
        // Recruited companions are built apart (they follow the player).
        // (So are those waiting for the party elsewhere: `waiting.rs`.)
        map.entities.iter().filter(|e| !self.world.with_party(&map.name, e.uid) && !self.world.waits_away(&map.name, e.uid)).map(|e| self.build_placed(&map.name, e)).collect()
    }

    /// The runtime entity of placed entity `e` of map `map`, with what changed in this game.
    fn build_placed(&self, map: &str, e: &crate::entity::EntityInstance) -> RtEntity {
        let st = self.world.entity_state(map, e.uid);
        let pos = st.map_or(vec2(e.x, e.y), |s| vec2(s.x, s.y));
        let count = st.and_then(|s| s.count).unwrap_or(e.count);
        let mut rt = self.new_rt_entity(
            e.kind,
            &e.def,
            e.uid,
            &e.name,
            pos,
            st.map_or(e.facing, |s| s.facing),
            st.map_or(e.active, |s| s.active),
        );
        rt.count = count;
        // Placed inactive (or switched off and saved so): hidden until *Set active* shows it.
        rt.hidden = e.kind == EntityKind::Character && !st.map_or(e.active, |s| s.active);
        rt.changed_at = st.and_then(|s| s.changed_at);
        rt.planted = st.and_then(|s| s.planted.clone());
        rt.light = e.light.clone();
        rt.portrait = e.portrait.clone();
        rt.activity = e.activity.clone();
        rt.carrying = st.and_then(|s| s.carrying.clone()).unwrap_or_else(|| e.carrying.clone());
        rt.in_chasm = st.and_then(|s| s.in_chasm);
        // (Working all day, it faces the way it is placed, whatever it faced when saved.)
        rt.act_facing = e.facing;
        // A prop turned freely: its hitbox and model turned by the angle too.
        if e.kind == EntityKind::Prop && e.angle != 0 && self.project.db.prop(&e.def).is_some_and(|d| d.turns_freely()) {
            rt.body.turned = e.angle as f32;
        }
        // SRD hit points: the placed character's own stat block's (its definition's: `new_rt_entity`).
        if e.kind == EntityKind::Character && rt.max_hp > 0 {
            if let Some(hp) = e.stats.as_ref().map(|s| s.hp).filter(|hp| *hp > 0) {
                (rt.max_hp, rt.hp) = (hp, hp);
            }
        }
        // A bystander (no hit points: `combatant: false`) saved at the bottom of a chasm would lie there for good (only
        // fighters climb out, `chasms.rs`): it stands on the rim it fell from.
        if e.kind == EntityKind::Character && rt.max_hp <= 0 {
            if let Some(rim) = rt.in_chasm.take() {
                rt.body.pos = crate::grid::feet_spot(rim, self.ts());
            }
        }
        if e.kind == EntityKind::Character {
            if let Some(loot) = &e.loot {
                rt.loot = loot.clone();
            }
            rt.patrol = e.patrol.clone().map(patrol::Patrol::new);
            // How it moves: the placed character's own (a wanderer kept still at its counter).
            if let Some(b) = &e.behavior {
                rt.behavior = b.clone();
            }
            // Look and items: the placed NPC's own, then what changed in this game.
            if let Some(a) = &e.appearance {
                // (Its own looks; the size stays the definition's.)
                rt.appearance = crate::defs::Appearance { size: rt.appearance.size, ..a.clone() };
            }
            if let Some(eq) = &e.equipment {
                rt.equipment = eq.clone();
            }
            if let Some(inv) = &e.inventory {
                rt.inventory = inv.clone();
            }
            if let Some(saved) = self.world.npc_items.get(map).and_then(|m| m.get(&e.uid)) {
                rt.equipment = saved.equipment.clone();
                rt.inventory = saved.inventory.clone();
            }
            npc_items::apply_gear(&self.project.db, &mut rt);
            if let Some(ps) = st.and_then(|s| s.patrol.as_ref()) {
                let p = rt.patrol.get_or_insert_with(Default::default);
                p.restore(ps);
            }
            // Faction: the placed character's own, then what *Set faction* gave it.
            rt.faction_placed = e.faction.clone();
            rt.faction_set = st.and_then(|s| s.faction.clone());
            if !rt.faction_placed.is_empty() || rt.faction_set.is_some() {
                self.apply_faction(&mut rt);
            }
            if !e.schedule.is_empty() {
                let mut s = schedule::Schedule::new(e.schedule.clone(), map);
                s.on = !st.is_some_and(|s| s.schedule_off);
                rt.schedule = Some(s);
            }
        }
        rt.unlocked = st.is_some_and(|s| s.unlocked);
        rt.obj_hp = st.and_then(|s| s.hp);
        if let Some(d) = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten() {
            // The saved state, else the one it was placed in.
            let name = st.and_then(|s| s.state.clone()).unwrap_or_else(|| e.state.clone());
            if let Some(idx) = d.state_index(&name) {
                rt.state = idx;
                rt.solid = d.state_look(idx).1;
            }
        }
        rt
    }

    /// The map's *Map enter* triggers that run once and whose conditions hold now are recorded as
    /// run, without running them (a start with a cut-scene instead of them).
    fn map_enter_once_counted(&mut self) {
        let name = self.loaded.map.name.clone();
        let triggers = self.loaded.map.triggers.clone();
        for (i, t) in triggers.iter().enumerate() {
            if t.once && matches!(t.on, crate::events::TriggerOn::MapEnter) && conditions_met(self, &t.conditions, &ActionCtx::default()) {
                self.world.fired.insert(format!("{name}/map/{i}"));
            }
        }
    }

    fn enter_map(&mut self, map: Map, arrival: Arrival) {
        let watch = crate::perf::Watch::start();
        let mut parts = crate::perf::Watch::start();
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        // What it shows loaded side by side first (the rest of the models arrive beside the frame).
        let mut needs = needs::Needs::default();
        needs.map(&self.project.db, &map);
        if let Some(a) = self.player_appearance() {
            needs.look(&self.project.db, &a, &self.world.equipment);
        }
        self.assets.models.need(&needs.into_list());
        part(&mut parts, "enter_needs");
        self.enter_map_now(map, arrival);
        // (The models the maps left behind are let go of in the next update: 4 to 10 ms of a
        // debug build, kept out of the frame that enters it.)
        self.let_go_due = true;
        self.prepare_view();
        if crate::perf::on() {
            let name = self.loaded.map.name.clone();
            crate::perf::step("map", "enter", watch.total(), &format!("map={name} entities={}", self.loaded.entities.len()));
            self.perf_memory(&format!("map:{name}"));
            self.perf.borrow_mut().load.entered = Some((name, crate::perf::since_start_ms(), 0, 0.0, 0));
        }
    }

    fn enter_map_now(&mut self, mut map: Map, arrival: Arrival) {
        let mut leaving = crate::perf::Watch::start();
        // (Leaving the map ends a fight: those who fought stay behind, the party gets up and is
        // let go as when a fight ends; its events belong to the map left.)
        self.wind_down();
        // (For the map_enter hook: "" after loading or a new game, which clear it.)
        let from = self.loaded.map.name.clone();
        // The corpses of the map left go, their loot left on its ground (`corpses.rs`).
        if !from.is_empty() && from != map.name {
            self.corpses_left_behind(&from);
        }
        self.clear_routes();
        self.reset_camera();
        // Doors characters opened on the old map close behind them.
        self.close_npc_doors_now();
        // Furniture the player placed here joins the map's props (containers, states, locks).
        map.entities.extend(self.furniture_instances(&map.name));
        // Off any furniture (it belongs to the old map); pictures belong to the event before.
        self.seat = None;
        self.image = None;
        // A loot window left open shows a container of the old map: its uid is another thing's here.
        self.inv.leave_container();
        // Patrolling characters continue where they were when the player comes back.
        self.persist_patrols();
        let ts = self.ts();
        // (`RUSTPG_PERF`: the parts of entering, `[perf] map step=enter_PART`.)
        let part = |watch: &mut crate::perf::Watch, name: &str| if crate::perf::on() { watch.step("map", name, "") };
        part(&mut leaving, "enter_leave");
        let mut watch = crate::perf::Watch::start();
        // Tiles painted solid in the collision layer; the painted ground adds tiles with half
        // their cells blocked (for planning), decorations what they cover (occupancy).
        // (Made beside the frame with the map when it was read there.)
        let grids = self.map_grids.take().filter(|(name, _)| *name == map.name).map(|(_, g)| g).unwrap_or_else(|| crate::ground::TileGrids::of(&map, &self.project.db.materials));
        let crate::ground::TileGrids { solid, shot, walls, table: materials, chasms } = grids;
        let chasms = std::rc::Rc::new(chasms);
        let mut ladder = vec![false; solid.len()];
        let mut climb_dc = std::collections::HashMap::new();
        part(&mut watch, "enter_solid");
        let entities = self.build_entities(&map);
        part(&mut watch, "enter_entities");
        // What is walked on above the ground (piers, bridges).
        let scenery_decks = crate::decks::Decks::of_map(&map, &self.project.db);
        let deck_defs = self.project.db.props.iter().any(|p| p.walk_on.is_some());
        let mut tile_lights = Vec::new();
        let indoors = map.lighting.mode == crate::map::LightMode::Indoors;
        let mut occupancy = occupancy::Occupancy::new(map.width, map.height);
        // Decorations: solid ones are marked for good, ladders climbed, lamps lit.
        let decor_looks: Vec<crate::decor::DecorLook> = map.decor_defs.iter().map(|id| crate::decor::DecorLook::of(&self.project.db, id, 0)).collect();
        for d in &map.decor {
            let Some(look) = decor_looks.get(d.def as usize) else { continue };
            let (x, y, w, h) = look.rect_at(d);
            if let (true, Some(ring)) = (look.solid, look.ring_at(d)) {
                occupancy.add_ring(&ring, look.low, ts);
            } else if let (true, Some(t)) = (look.solid, look.turned_at(d)) {
                // (Turned by an angle: the tiles its turned hitbox covers; no thin edges.)
                occupancy.add_decor_on(t.bounds(), t.covered_tiles(ts).into_iter(), std::iter::empty(), look.low, ts);
            } else if look.solid {
                // (A thin piece along a tile's side doesn't take the tile from planning: it cuts the
                // edge it stands on, `decor::thin_sides`. With a room across, its tile still stops
                // sight and closes in fights, as before; with the map's edge or solid ground across,
                // nothing: `decor::on_closed_edge`.)
                let r = Rect::new(x, y, w, h);
                let closed = |cx: i32, cy: i32| !map.in_bounds(cx, cy) || solid[(cy as u32 * map.width + cx as u32) as usize];
                let thin = |tx: i32, ty: i32| !look.round && !crate::decor::thin_sides(r, tx, ty, ts).is_empty();
                let tiles = crate::decor::covered_tiles(r, look.round, ts).filter(|&(tx, ty)| !thin(tx, ty));
                let sight = crate::decor::covered_tiles(r, look.round, ts).filter(|&(tx, ty)| thin(tx, ty) && !crate::decor::on_closed_edge(r, tx, ty, ts, closed));
                occupancy.add_decor_on(r, tiles, sight, look.low, ts);
                if !look.round {
                    occupancy.cut_edges(r, closed, |tx, ty| map.in_bounds(tx, ty) && map.collision_at(tx as u32, ty as u32) == crate::map::CollisionOverride::Walkable);
                }
            }
            // Undergrowth and rubble (difficult in fights), bushes and tall grass (obscuring): the
            // tiles of its hitbox, at least the one at its feet.
            if look.difficult || look.obscures {
                let flags = if look.difficult { occupancy::OCC_ROUGH } else { 0 } | if look.obscures { occupancy::OCC_FOLIAGE } else { 0 };
                let mut tiles: Vec<(i32, i32)> = if w > 0.0 && h > 0.0 { crate::grid::tiles_of_rect(Rect::new(x, y, w, h), ts).collect() } else { Vec::new() };
                tiles.push(crate::grid::feet_tile(vec2(d.x as f32, d.y as f32), ts));
                for (tx, ty) in tiles {
                    occupancy.mark(tx, ty, flags);
                }
            }
            if look.climb {
                for (tx, ty) in crate::grid::tiles_of_rect(Rect::new(x, y, w, h), ts) {
                    if map.in_bounds(tx, ty) {
                        ladder[(ty as u32 * map.width + tx as u32) as usize] = true;
                        if look.climb_dc > 0 {
                            climb_dc.insert((tx, ty), look.climb_dc);
                        }
                    }
                }
            }
            // (Inside, a window's own light is not used: daylight comes through it, `render::interior`.)
            if let Some(p) = self.project.db.prop(&map.decor_defs[d.def as usize]).filter(|p| !p.has_hours() && !(indoors && p.window > 0.0)) {
                if let Some(l) = p.state_light(d.state_index()) {
                    let lift = self.assets.prop_lift(&self.project.db, p, d.state_index(), ts);
                    let feet = vec2(d.x as f32, d.y as f32);
                    let deck = if p.walk_on.is_some() { 0.0 } else { scenery_decks.height_at(crate::decks::prop_middle(p, feet, d.facing(), d.flip)) };
                    tile_lights.push(crate::decks::raised_light(render::lighting::Light::of(feet, lift, l), deck));
                }
            }
        }
        // Tiles painted walkable in the collision layer let everyone through.
        for (i, _) in map.collision.iter().enumerate().filter(|(_, &c)| c == crate::map::CollisionOverride::Walkable as u8) {
            occupancy.unmark((i as u32 % map.width) as i32, (i as u32 / map.width) as i32, occupancy::OCC_PROP | occupancy::OCC_HIGH);
        }
        // Drop zones: pits and ledges characters keep off.
        for z in map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Drop { .. })) {
            for ty in z.y..z.y + z.h {
                for tx in (z.x..z.x + z.w).filter(|&tx| z.has_tile(tx as i32, ty as i32)) {
                    occupancy.mark(tx as i32, ty as i32, occupancy::OCC_DROP);
                }
            }
        }
        occupancy.keep_as_base();
        part(&mut watch, "enter_decor");
        let decor_index = crate::decor::DecorIndex::build(&map.decor, map.width, map.height);
        part(&mut watch, "enter_decor_index");
        let hours = hours::Hours::of(&map, &self.project.db);
        part(&mut watch, "enter_hours");
        let dark_windows = self.dark_windows_of(&map, &entities);
        let window_glows = crate::building::map_glows(&map, &self.project.db, |_| true, |i| dark_windows.contains(&lights::WindowsOf::Decor(i)));
        // Inside: the rooms, and where the windows stand.
        let (rooms, window_spots) = if indoors { (crate::rooms::Rooms::of(&map, &self.project.db), self.window_spots_of(&map)) } else { Default::default() };
        let ring_windows = if indoors { crate::render::interior::ring_windows(&map, &self.project.db, &rooms) } else { Vec::new() };
        part(&mut watch, "enter_windows");
        let mut old = std::mem::replace(&mut self.loaded, Loaded { map, solid, ladder, climb_dc, shot, entities, tile_lights, window_glows, dark_windows, occupancy, materials, chasms, walls, decor_index, decor_looks, hours, placed: Default::default(), decks: scenery_decks.clone(), scenery_decks, bridged: Default::default(), deck_defs, rooms, window_spots, ring_windows });
        self.loaded.index_placed();
        old.hours.restore(&mut old.map);
        self.note_inside_ways();
        self.follow_the_hour();
        self.rebuild_occupancy();
        // Quest objects show only once their quest is under way; offers and the markers' routes
        // are found again for this map.
        self.apply_quest_objects();
        self.offer_check_timer = 0.0;
        // Scheduled characters are where their day has taken them.
        for i in 0..self.loaded.entities.len() {
            self.place_on_schedule(i);
        }
        self.rebuild_occupancy();
        part(&mut watch, "enter_placed");
        if !old.map.name.is_empty() && old.map.name != self.loaded.map.name {
            self.cache.push_front(old.map);
            self.cache.truncate(MAP_CACHE);
        }
        let pos = arrival::arrival_point(&self.loaded.map, Some(&arrival), ts, true);
        // Never inside something solid (a gate post at a map edge, a prop placed on a spawn); at
        // the bottom of a chasm (a loaded game) where it lies, anywhere else up on the ground.
        let ts_now = self.ts();
        if self.world.in_chasm.is_some() && self.chasm_below(crate::grid::feet_tile(pos, ts_now)).is_some() {
            self.player.pos = pos;
        } else {
            self.world.in_chasm = None;
            self.player.pos = self.free_spot(&self.player, pos, Mover::Player);
        }
        // (A map change ends walking alone: the whole party arrives, `walking.rs`.)
        self.walking = walking::Walking::Party;
        self.place_companions();
        self.player.move_target = None;
        self.world.current_map = self.loaded.map.name.clone();
        // Zones we arrive in don't fire Enter (avoids bouncing back through portals).
        self.zones_inside = self.zones_at(self.player.pos);
        self.effects.clear();
        self.projectiles.clear();
        self.forget_shown();
        self.fx.clear();
        self.anims.clear();
        self.tint_flashes.clear();
        self.timed_lights.clear();
        self.order = None;
        self.setup_spawners();
        // Veins and crops that regrew while the player was away.
        self.update_regrow();
        part(&mut watch, "enter_arrive");
        let music = self.loaded.map.music.clone();
        if !music.is_empty() {
            self.set_peace_music(&music);
        }
        part(&mut watch, "enter_music");
        // Loading a saved game resumes it: the player didn't enter the map, so its "Map enter"
        // triggers don't run again (their effects are part of the save).
        if std::mem::take(&mut self.resuming) {
            self.pending_events.retain(|(e, _)| !matches!(e, GameEvent::MapEnter));
        } else {
            self.pending_events.push((GameEvent::MapEnter, Source::Map));
        }
        // A character's own *Map enter* triggers run also when a save is loaded: what they do to
        // it (a lycanthrope's shape at night) isn't part of the save.
        let entering: Vec<u32> = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.listens(i, |t| matches!(t, crate::events::TriggerOn::MapEnter))).map(|i| self.loaded.entities[i].uid).collect();
        self.pending_events.extend(entering.into_iter().map(|uid| (GameEvent::MapEnter, Source::Entity(uid))));
        if self.hooked("map_enter") {
            let name = self.loaded.map.name.clone();
            self.hook("map_enter", crate::hooks::map([("map", name.into()), ("from", from.into())]));
        }
        // The world places this map is are known now.
        self.discover_places_here();
        // An encounter on the way: its monsters on its battle map (`roadside.rs`).
        self.road_map_entered();
        // Who lies here lies already (a downed companion, a hero loaded lying down).
        self.settle_bodies();
        part(&mut watch, "enter_events");
    }

    /// Starts a fade-out; the map switches when the screen is black.
    pub fn transition(&mut self, map: &str, arrival: Arrival) {
        if matches!(self.fade, Fade::Out { .. }) || self.leaving.is_some() {
            return;
        }
        // Knocked-down companions can't come along: ask first (once; "Stay" holds still a moment
        // so walking into the map's edge doesn't ask again at once).
        // (Loading a save isn't leaving: the companions come from the save.)
        let leaving_map = !map.is_empty() && map != self.loaded.map.name && !self.resuming;
        if leaving_map && !self.downed_companions().is_empty() {
            if self.leave_hold > 0.0 {
                return;
            }
            self.ask_leave_behind(map, arrival);
            return;
        }
        if leaving_map {
            self.companions_follow_again();
        }
        self.read_map_beside(map);
        self.start_arrival(map, &arrival);
        self.fade = Fade::Out { t: 0.0, map: map.to_string(), arrival };
    }

    /// Starts reading map `name` on a thread for the change at the end of the fade-out
    /// ([`Game::take_map`] takes it), unless it is the map here, kept in the cache, or read already.
    fn read_map_beside(&mut self, name: &str) {
        if name.is_empty() || name == self.loaded.map.name || self.cache.iter().any(|m| m.name == name) || self.map_read.as_ref().is_some_and(|r| r.name() == name) {
            return;
        }
        self.map_read = mapread::MapRead::start(name, self.project.map_path(name), self.project.db.materials.clone());
    }

    fn finish_transition(&mut self, map_name: String, arrival: Arrival) {
        if map_name.is_empty() || map_name == self.loaded.map.name {
            // Same map: just reposition.
            let ts = self.ts();
            let m = &self.loaded.map;
            // (A portal to another place of this map: the one walked alone goes, `walking.rs`.)
            let from = self.walked_body().pos;
            let to = match &arrival {
                Arrival::Pos(p) => *p,
                Arrival::Spawn(s) => m.spawn_point(s).map_or(from, |z| z.arrival_point(ts)),
                Arrival::Beside(n) => m.zones.iter().find(|z| z.name == *n).map_or(from, |z| z.beside_point(m.width, m.height, ts)),
                Arrival::Edge { .. } => from,
            };
            match self.walked() {
                // (A member who leads the whole party: the party goes along, in formation, `formation.rs`.)
                Some(_) if self.walking == walking::Walking::Party => {
                    self.player.pos = self.free_spot(&self.player, to, Mover::Player);
                    self.place_companions();
                }
                Some(i) => {
                    let body = self.loaded.entities[i].body.clone();
                    self.loaded.entities[i].body.pos = self.free_spot(&body, to, Mover::Walked(self.loaded.entities[i].uid));
                    self.occupy(i);
                }
                None => {
                    self.player.pos = to;
                    // (The whole party comes along, in formation.)
                    if self.walking == walking::Walking::Party {
                        self.place_companions();
                    }
                }
            }
            self.zones_inside = self.zones_at(self.walked_body().pos);
            return;
        }
        // A real map change (not loading a save) is autosaved once its Map enter triggers ran.
        if !self.resuming && !self.on_title() {
            self.autosave_pending = true;
        }
        let mut watch = crate::perf::Watch::start();
        // (What the fade-out made ready and didn't send to the card yet goes there now.)
        self.finish_arrival();
        match self.take_map(&map_name) {
            Ok(map) => {
                watch.step("map", "read", &format!("map={map_name}"));
                self.enter_map(map, arrival);
                self.write_waiting_save();
                if crate::perf::on() {
                    crate::perf::step("map", "change", watch.total(), &format!("map={map_name}"));
                }
            }
            Err(e) => {
                eprintln!("[game] cannot load map '{map_name}': {e:#}");
                self.ui.toast(format!("Missing map: {map_name}"));
                // (Otherwise the next real map change would skip its Map enter triggers too.)
                self.resuming = false;
                if let Some(slot) = self.save_waiting.take() {
                    eprintln!("[game] the save {slot} asked for while loading is not written: the map {map_name} could not be read");
                    self.ui.toast(format!("Save failed: missing map {map_name}"));
                }
            }
        }
    }

    // ---------------------------------------------------------------- collision

    fn tile_solid(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        let k = (ty as u32 * m.width + tx as u32) as usize;
        // (A deck over a chasm is walked: its tiles stop no one, unless something raised a wall there.)
        self.loaded.solid.get(k).copied().unwrap_or(false) && !(self.loaded.bridged.contains(&(tx, ty)) && !self.loaded.walls.get(k).copied().unwrap_or(false))
    }

    /// Whether a solid decoration's hitbox overlaps `r` (world pixels).
    fn decor_blocks(&self, r: Rect) -> bool {
        let m = &self.loaded.map;
        self.loaded.decor_index.near(r.x, r.y, r.w, r.h, crate::project::TILE_SIZE as f32 * 2.0).any(|i| {
            let d = &m.decor[i as usize];
            self.loaded.decor_looks.get(d.def as usize).is_some_and(|l| {
                let (x, y, w, h) = l.rect_at(d);
                // (Only where the collision layer doesn't say walkable; a round building only
                // where its round wall is.)
                l.solid && Rect::new(x, y, w, h).intersect(r).is_some_and(|o| !self.all_walkable(o)) && (!(l.round || l.room.is_some() || l.turned_at(d).is_some()) || l.overlaps_at(d, r))
            })
        })
    }

    /// Whether every tile under `r` is painted walkable in the collision layer.
    fn all_walkable(&self, r: Rect) -> bool {
        let m = &self.loaded.map;
        crate::grid::tiles_of_rect(r, self.ts()).into_iter().all(|(tx, ty)| m.in_bounds(tx, ty) && m.collision_at(tx as u32, ty as u32) == crate::map::CollisionOverride::Walkable)
    }

    /// Draws the decorations of `layer` inside `view` (Flat and Above; Sorted ones go through
    /// the depth-sorted list of [`Game::draw`]).
    fn draw_decor_layer(&self, layer: crate::decor::DecorLayer, view: Rect) {
        self.draw_decor_layer_where(layer, view, |_| true);
    }

    /// [`Game::draw_decor_layer`] of the decorations whose feet's `y` `keep` likes (a band of the
    /// map's picture).
    fn draw_decor_layer_where(&self, layer: crate::decor::DecorLayer, view: Rect, keep: impl Fn(f32) -> bool) {
        let m = &self.loaded.map;
        use crate::decor::DecorLayer;
        let flat_too = |i: u32| layer == DecorLayer::Flat && m.decor[i as usize].layer == DecorLayer::Sorted && self.decor_flat(i as usize);
        let mut list: Vec<u32> = self.loaded.decor_index.near(view.x, view.y, view.w, view.h, crate::decor::REACH).filter(|&i| (m.decor[i as usize].layer == layer || flat_too(i)) && keep(m.decor[i as usize].y as f32)).collect();
        list.sort_by(|&a, &b| {
            let (a, b) = (&m.decor[a as usize], &m.decor[b as usize]);
            render::iso::depth(vec2(a.x as f32, a.y as f32)).total_cmp(&render::iso::depth(vec2(b.x as f32, b.y as f32)))
        });
        for i in list {
            let d = &m.decor[i as usize];
            if layer == DecorLayer::Flat {
                self.draw_decor(i as usize);
            } else {
                // (Above: canopies, roof edges, window glows stand like everything else.)
                let at = vec2(d.x as f32, d.y as f32);
                self.upright_from(at, self.deck_height(at), || self.draw_decor(i as usize));
            }
        }
    }

    /// Whether decoration `i` lies flat on the ground: its prop is *flat* (rugs, the black filler
    /// around rooms).
    fn decor_flat(&self, i: usize) -> bool {
        let m = &self.loaded.map;
        m.decor_defs.get(m.decor[i].def as usize).and_then(|id| self.project.db.prop(id)).is_some_and(|p| p.flat)
    }

    /// Draws prop `p` as a block at `feet` (window pixels: sets the default camera), cut down to a
    /// stub when `cut` ([`Game::block_cuts`]); counted for `status view=`.
    fn draw_block(&self, p: &crate::defs::PropDef, state: usize, facing: Facing, feet: Vec2, tint: Color, cut: bool) {
        let (n, c) = self.blocks_drawn.get();
        self.blocks_drawn.set((n + 1, c + cut as u32));
        set_default_camera();
        // (Inside a building a door in a near wall goes down to its threshold: a doorway in the low
        // course.)
        let low = if p.door && self.indoors() { render::iso::DOORWAY } else { render::iso::STUB };
        let height = if cut { p.block.min(low) } else { p.block };
        self.assets.draw_prop_block(&self.view(), p, state, facing, feet, height, tint);
    }

    /// The prop of decoration `i` when it is a round room, with how it stands
    /// ([`crate::building::Placed`]) and whether it is mirrored.
    fn room_of(&self, i: usize) -> Option<(&crate::defs::PropDef, crate::building::Placed<'_>, bool)> {
        let d = self.loaded.map.decor.get(i)?;
        let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id))?;
        let shape = p.building.as_ref().filter(|b| b.is_room() && !p.flat)?;
        let facing = if p.turns() { d.facing() } else { Facing::Down };
        Some((p, crate::building::Placed { shape, hitbox: p.hitbox, feet: vec2(d.x as f32, d.y as f32), facing }, d.flip))
    }

    /// The ground each sector of decoration `i` covers when it is a round room
    /// ([`crate::building::Placed::sectors`]); None for anything else.
    fn room_sectors(&self, i: usize) -> Option<Vec<Rect>> {
        self.room_of(i).map(|(_, placed, flip)| placed.sectors(flip))
    }

    /// Draws sector `k` of round room `i` (a decoration), whole or cut down to its kerb when
    /// `cut` ([`Game::block_cuts`]); counted with the blocks for `status view=`.
    fn draw_sector(&self, i: usize, k: usize, cut: bool) {
        let Some((p, placed, flip)) = self.room_of(i) else { return };
        let (n, c) = self.blocks_drawn.get();
        self.blocks_drawn.set((n + 1, c + cut as u32));
        if !p.shadow {
            render::scene3d::casts_no_shadow();
        }
        self.assets.draw_room_sector(p, self.loaded.map.decor[i].state_index(), placed.facing, placed.feet, flip, k, cut, WHITE);
    }

    /// Which of `items` are blocks cut down to a stub this frame: those whose drawn box covers
    /// the hero or, in a fight, the one whose turn it is ([`render::iso::hides`]; held a little
    /// longer once cut), with their neighbours in the same straight run of wall
    /// ([`render::iso::with_runs`]); inside a building also the near walls but for the inner walls
    /// of other rooms ([`Game::near_walls`]). Worked out once a frame, so the block, what stands on it and the
    /// status agree.
    fn block_cuts(&self, items: &[(Drawn, Vec2, render::iso::Footprint)]) -> Vec<bool> {
        let mut watched = Vec::new();
        if !self.on_title() {
            watched.push(self.player.pos);
            // (A member walked alone: the walls before it are cut too, `walking.rs`.)
            if let Some(i) = self.walked() {
                watched.push(self.loaded.entities[i].body.pos);
            }
            if let Some(who) = self.fight.as_ref().and_then(|f| f.order.get(f.current)).map(|f| f.who).filter(|w| *w != turns::Who::Player) {
                watched.push(self.who_pos(who));
            }
        }
        // The blocks among the items: their index, key and footprint (a round room's sectors among
        // them, keyed by the room and the sector).
        let blocks: Vec<(usize, (u8, usize), Rect, f32)> = items
            .iter()
            .enumerate()
            .filter_map(|(k, (drawn, _, print))| {
                let key = match *drawn {
                    Drawn::Decor(i) => (0u8, i),
                    Drawn::Entity(i) => (1u8, i),
                    Drawn::Sector(i, s) => {
                        let (p, ..) = self.room_of(i)?;
                        return Some((k, (2u8, (i << 10) | s), print.rect, p.building.as_ref().map_or(0.0, |b| b.height)));
                    }
                    _ => return None,
                };
                let (p, _, facing, feet) = self.drawn_prop(*drawn).filter(|(p, ..)| p.block > 0.0)?;
                let [w, h] = p.hitbox_facing(facing);
                Some((k, key, Rect::new(feet.x - w / 2.0, feet.y - h, w, h), p.block))
            })
            .collect();
        let mut held = self.walls_cut.borrow_mut();
        if held.0 != self.loaded.map.name {
            *held = (self.loaded.map.name.clone(), Default::default());
        }
        let bare: Vec<bool> = blocks.iter().map(|(_, key, r, height)| watched.iter().any(|feet| render::iso::hides(*r, *height, *feet, held.1.contains(key)))).collect();
        held.1 = blocks.iter().zip(&bare).filter(|(_, cut)| **cut).map(|((_, key, ..), _)| *key).collect();
        let rects: Vec<Rect> = blocks.iter().map(|b| b.2).collect();
        let may: Vec<bool> = rects.iter().map(|r| watched.iter().any(|feet| render::iso::in_front(*r, *feet))).collect();
        // (A round room's sectors don't run straight: their neighbours round the ring go down
        // with them instead, below.)
        let sector = |b: &(usize, (u8, usize), Rect, f32)| b.1 .0 == 2;
        let straight: Vec<bool> = blocks.iter().zip(&may).map(|(b, m)| *m && !sector(b)).collect();
        let mut cuts = vec![false; items.len()];
        for ((k, ..), cut) in blocks.iter().zip(render::iso::with_runs(&rects, &bare, &straight, render::iso::RUN)) {
            cuts[*k] = cut;
        }
        // Inside a building the near walls are low, but for the inner walls of other rooms.
        let walls: Vec<(Rect, bool, f32)> = blocks.iter().map(|(k, key, r, height)| (*r, key.0 != 2 && self.drawn_prop(items[*k].0).is_some_and(|(p, ..)| crate::rooms::is_wall(p)), *height)).collect();
        for ((k, ..), near) in blocks.iter().zip(self.near_walls(&walls)) {
            cuts[*k] |= near;
        }
        // A door that is the way out stands whole in its low wall, to be seen and clicked.
        for (k, _, r, _) in &blocks {
            if self.drawn_prop(items[*k].0).is_some_and(|(p, ..)| self.exit_door_at(p, *r)) {
                cuts[*k] = false;
            }
        }
        // The wall pieces standing whole inside a building: a click on their faces lands at their foot.
        *self.walls_standing.borrow_mut() = if self.indoors() { blocks.iter().zip(&walls).filter(|((k, ..), (_, wall, _))| *wall && !cuts[*k]).map(|(_, (r, _, h))| (*r, *h)).collect() } else { Vec::new() };
        let at: std::collections::HashMap<(u8, usize), usize> = blocks.iter().enumerate().filter(|(_, b)| sector(b)).map(|(j, b)| (b.1, j)).collect();
        for b in blocks.iter().zip(&bare).filter(|(b, cut)| sector(b) && **cut).map(|(b, _)| b) {
            let (room, s) = (b.1 .1 >> 10, b.1 .1 & 1023);
            let count = self.room_of(room).map_or(0, |(_, placed, _)| crate::building::room_sectors(placed.hitbox).len() - 1);
            for step in 1..=render::iso::RUN.min(count / 2) {
                for n in [(s + step) % count.max(1), (s + count - step) % count.max(1)] {
                    if let Some(&o) = at.get(&(2u8, (room << 10) | n)).filter(|&&o| may[o]) {
                        cuts[blocks[o].0] = true;
                    }
                }
            }
        }
        cuts
    }

    /// The prop drawn as `drawn` (a decoration or a placed prop), with its state, facing and feet.
    fn drawn_prop(&self, drawn: Drawn) -> Option<(&crate::defs::PropDef, usize, Facing, Vec2)> {
        match drawn {
            Drawn::Decor(i) => {
                let d = &self.loaded.map.decor[i];
                let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id))?;
                Some((p, d.state_index(), if p.turns() { d.facing() } else { Facing::Down }, vec2(d.x as f32, d.y as f32)))
            }
            Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => {
                let e = &self.loaded.entities[i];
                Some((self.project.db.prop(&e.def)?, e.state, e.body.facing, e.body.pos))
            }
            _ => None,
        }
    }

    /// What each of `items` stands on ([`Support`]): a prop that isn't solid whose 3D model is in
    /// the air (wares on a counter's top, on a stall; a window on a wall) stands on the block or
    /// the 3D prop on the ground whose footprint holds the middle of its own (where its model
    /// stands), and follows it: drawn on the stub while a block is cut down, as see-through as a
    /// prop that fades. One whose model reaches below its block's top ([`Support::face`]: a window
    /// on a wall piece, its hitbox's middle inside the piece whichever way it is turned) lies on
    /// the block's face, not on its top, and goes with it while it is cut.
    fn supports(&self, items: &[(Drawn, Vec2, render::iso::Footprint)]) -> Vec<Option<Support>> {
        let models = &self.assets.models;
        let mut on = vec![None; items.len()];
        // (Its index, the middle of its hitbox, how high its model's lowest point is.)
        let raised: Vec<(usize, Vec2, f32)> = items
            .iter()
            .enumerate()
            .filter_map(|(k, (drawn, _, _))| {
                let (p, state, facing, feet) = self.drawn_prop(*drawn)?;
                let model = p.model_at(state);
                (p.block <= 0.0 && !p.flat && !p.state_look(state).1 && models.in_the_air(&model)).then(|| (k, feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0), models.lowest(&model).unwrap_or(0.0)))
            })
            .collect();
        if raised.is_empty() {
            return on;
        }
        for (s, (drawn, _, _)) in items.iter().enumerate() {
            let Some((p, state, facing, feet)) = self.drawn_prop(*drawn) else { continue };
            let model = p.model_at(state);
            if !(p.block > 0.0 || (models.has(&model) && models.ground_rect(&model, facing).is_some())) {
                continue;
            }
            let [w, h] = p.hitbox_facing(facing);
            let r = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
            for &(k, mid, lowest) in &raised {
                if on[k].is_none() && k != s && r.contains(mid) {
                    on[k] = Some(Support { under: s, face: p.block > 0.0 && lowest < p.block - ON_TOP_SLACK });                }
            }
        }
        on
    }

    /// Draws decoration `i`; false when nothing could be drawn (a model not loaded yet).
    fn draw_decor(&self, i: usize) -> bool {
        let m = &self.loaded.map;
        let d = &m.decor[i];
        let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)) else { return false };
        let tint = Color { a: self.cover_alpha.get(), ..WHITE };
        self.assets.draw_prop(&self.project.db, p, d.state_index(), d.facing(), d.angle_for(p), vec2(d.x as f32, d.y as f32), d.flip, tint)
    }

    /// Draws decoration `i` as it stands in the world: [`Game::draw_decor`], a building with its
    /// windows lit from inside at night (not in the map's pictures: the light pass lights them).
    fn draw_decor_lit(&self, i: usize) {
        if !self.draw_decor(i) {
            return;
        }
        let m = &self.loaded.map;
        let d = &m.decor[i];
        if let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)).filter(|p| p.building.is_some()) {
            self.assets.draw_lit_windows(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip, self.windows_strength(lights::WindowsOf::Decor(i)), self.cover_alpha.get());
        }
    }

    /// For `status()`: the material under the player's feet ("-" = none) and how many the map
    /// paints with, e.g. `grass/3`.
    fn ground_status(&self) -> String {
        let m = &self.loaded.map;
        let c = crate::ground::CELL as f32;
        // (The feet point is the hitbox's bottom edge: the cell just above it.)
        let v = m.ground.get((self.player.pos.x / c).floor() as i32, ((self.player.pos.y - 1.0) / c).floor() as i32);
        format!("{}/{}", m.material_of(v).unwrap_or("-"), m.materials.len())
    }

    /// Whether `r` (world pixels) is blocked inside tile (tx, ty): by the tile grid's walls and
    /// collision overrides, else by painted ground cells under `r` (exact shores and rocks; the
    /// tile grid itself counts a tile blocked only when half its cells are).
    fn tile_solid_cells(&self, tx: i32, ty: i32, r: Rect) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        match m.collision_at(tx as u32, ty as u32) {
            crate::map::CollisionOverride::Solid => return true,
            crate::map::CollisionOverride::Walkable => return false,
            crate::map::CollisionOverride::Auto => {}
        }
        if self.loaded.walls.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) {
            return true;
        }
        let ts = self.ts();
        r.intersect(Rect::new(tx as f32 * ts, ty as f32 * ts, ts, ts)).is_some_and(|p| {
            if self.loaded.bridged.contains(&(tx, ty)) {
                // (A deck over a chasm: its chasm cells under the deck are walked over.)
                let decks = &self.loaded.decks;
                return self.loaded.materials.rect_blocked_where(&m.ground, p.x, p.y, p.w, p.h, |v, at| !(self.loaded.materials.chasm_of(v).is_some() && decks.covers(at)));
            }
            self.loaded.materials.rect_blocked(&m.ground, p.x, p.y, p.w, p.h)
        })
    }

    /// [`Self::tile_solid_cells`] for the hero flying: chasm cells and chasm tiles don't block.
    fn tile_solid_flying(&self, tx: i32, ty: i32, r: Rect) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        match m.collision_at(tx as u32, ty as u32) {
            crate::map::CollisionOverride::Solid => return true,
            crate::map::CollisionOverride::Walkable => return false,
            crate::map::CollisionOverride::Auto => {}
        }
        if self.loaded.walls.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) {
            return true;
        }
        let ts = self.ts();
        r.intersect(Rect::new(tx as f32 * ts, ty as f32 * ts, ts, ts)).is_some_and(|p| self.loaded.materials.rect_blocked_flying(&m.ground, p.x, p.y, p.w, p.h))
    }

    /// Whether shots and sight stop at (tx, ty): a solid tile that isn't low, a solid prop that
    /// isn't low, or the map's edge. Low obstacles (fences, water, barrels) stop only walking.
    pub(super) fn blocks_shot(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        if !m.in_bounds(tx, ty) {
            return true;
        }
        self.loaded.shot.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_HIGH)
    }

    /// A ladder tile at (tx, ty).
    fn tile_ladder(&self, tx: i32, ty: i32) -> bool {
        let m = &self.loaded.map;
        m.in_bounds(tx, ty) && self.loaded.ladder.get((ty as u32 * m.width + tx as u32) as usize).copied().unwrap_or(false)
    }

    /// Tiles characters don't walk onto: solid ones, ladders (only the player climbs) and drops.
    fn tile_blocks_npc(&self, tx: i32, ty: i32) -> bool {
        self.tile_solid(tx, ty) || self.tile_ladder(tx, ty) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_DROP)
    }

    /// The one walked (the hero, a member walked alone) stands on a ladder (feet on a ladder tile).
    pub(super) fn climbing(&self) -> bool {
        let t = self.walked_tile();
        let seated = match self.walked() {
            Some(i) => self.loaded.entities[i].npc_seat.is_some(),
            None => self.seat.is_some(),
        };
        !seated && self.tile_ladder(t.0, t.1)
    }

    /// Marks the tiles every active solid entity stands on (once per frame, and when a map is
    /// entered): planning and collision read [`Loaded::occupancy`] instead of scanning entities.
    fn rebuild_occupancy(&mut self) {
        let ts = self.ts();
        let db = &self.project.db;
        let Loaded { entities, occupancy, .. } = &mut self.loaded;
        occupancy.clear();
        for e in entities.iter().filter(|e| e.active && e.solid) {
            if let Some(t) = e.body.turned_at(e.body.pos) {
                occupancy.add_turned(&t, e.low, ts);
                continue;
            }
            occupancy.add(e.kind, e.body.rect(), ts);
            if e.kind == EntityKind::Prop && !e.low {
                occupancy.add_high(e.body.rect(), ts);
            }
        }
        // Who stands near each block of tiles, for collision's narrow phase: everyone, since a
        // door may close (turn solid) before the next rebuild.
        for (i, e) in entities.iter().enumerate() {
            occupancy.list(i, e.uid, e.body.rect(), ts);
        }
        occupancy.listed_all(entities.len(), entities.last().map_or(0, |e| e.uid));
        // Placed props that are difficult terrain or obscure (a bush to gather): their tile.
        for e in entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(d) = db.prop(&e.def).filter(|d| d.difficult || d.obscures) else { continue };
            let (x, y) = crate::grid::feet_tile(e.body.pos, ts);
            occupancy.mark(x, y, if d.difficult { occupancy::OCC_ROUGH } else { 0 } | if d.obscures { occupancy::OCC_FOLIAGE } else { 0 });
        }
        self.refresh_decks();
    }

    /// Marks entity `i` after it appeared or was moved by more than a tile within a frame
    /// (spawned, dropped, teleported, placed, got up), so collision sees it before the next
    /// rebuild. Steps through `try_move` don't need it.
    pub(super) fn occupy(&mut self, i: usize) {
        let ts = self.ts();
        let Loaded { entities, occupancy, .. } = &mut self.loaded;
        if let Some(e) = entities.get(i) {
            occupancy.list(i, e.uid, e.body.rect(), ts);
        }
        if let Some(e) = entities.get(i).filter(|e| e.active && e.solid) {
            if let Some(t) = e.body.turned_at(e.body.pos) {
                occupancy.add_turned(&t, e.low, ts);
                return;
            }
            occupancy.add(e.kind, e.body.rect(), ts);
            if e.kind == EntityKind::Prop && !e.low {
                occupancy.add_high(e.body.rect(), ts);
            }
        }
    }

    /// A solid prop stands on the tile (routes go round it).
    pub(super) fn prop_blocks(&self, x: i32, y: i32) -> bool {
        self.loaded.occupancy.has(x, y, occupancy::OCC_PROP)
    }

    fn rect_blocked(&self, r: Rect, mover: Mover, check_player: bool) -> bool {
        self.rect_blocked_by(r, mover, check_player, None)
    }

    /// `rect_blocked`, except by entities overlapping `from` (where the mover stands now).
    fn rect_blocked_by(&self, r: Rect, mover: Mover, check_player: bool, from: Option<Rect>) -> bool {
        let ts = self.ts();
        let (npc, ignore) = (mover.is_npc(), mover.ignore());
        let x0 = (r.x / ts).floor() as i32;
        let y0 = (r.y / ts).floor() as i32;
        let x1 = ((r.x + r.w - 0.001) / ts).floor() as i32;
        let y1 = ((r.y + r.h - 0.001) / ts).floor() as i32;
        // (The hero flying crosses chasms: `chasms.rs`.)
        // (A member walked alone flying too.)
        let over = !self.loaded.chasms.is_empty()
            && match mover {
                Mover::Player => self.who_flies(turns::Who::Player),
                Mover::Walked(uid) => self.who_flies(turns::Who::Npc(uid)),
                Mover::Npc(_) => false,
            };
        // Characters keep off ladders and drops; the player climbs and falls.
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let cells = if over { self.tile_solid_flying(tx, ty, r) } else { self.tile_solid_cells(tx, ty, r) };
                if cells || (npc && !matches!(mover, Mover::Walked(_)) && (self.tile_ladder(tx, ty) || self.loaded.occupancy.has(tx, ty, occupancy::OCC_DROP))) {
                    return true;
                }
            }
        }
        if check_player && self.player.rect().overlaps(&r) {
            return true;
        }
        if self.loaded.occupancy.any_in(r, ts, occupancy::OCC_DECOR) && self.decor_blocks(r) {
            return true;
        }
        // Broad phase: no solid entity near any tile of `r` means none can overlap it.
        if !self.loaded.occupancy.any_in(r, ts, occupancy::OCC_NEAR) {
            return false;
        }
        self.any_near(r, |e| e.active && e.solid && Some(e.uid) != ignore && e.body.overlaps(&r) && !from.is_some_and(|f| e.kind == EntityKind::Character && e.body.rect().overlaps(&f)))
    }

    /// Whether an entity that may overlap `r` (one listed near it by the occupancy, or added to
    /// the list since) is one `blocks` says yes to: collision's narrow phase without a look at
    /// every entity of the map. Every entity is asked when the list was cut since the occupancy
    /// listed it.
    fn any_near(&self, r: Rect, blocks: impl Fn(&RtEntity) -> bool) -> bool {
        let entities = &self.loaded.entities;
        let Some(listed) = self.loaded.occupancy.listed(|i| entities.get(i).map(|e| e.uid)) else {
            return entities.iter().any(blocks);
        };
        self.loaded.occupancy.near(r, self.ts()).any(|(i, _)| entities.get(i).is_some_and(&blocks)) || entities.get(listed..).is_some_and(|new| new.iter().any(&blocks))
    }

    /// For tests: the indexes the update keeps instead of searching every entity agree with the
    /// search. For every entity's hitbox (and the hitbox a tile further each way, where it may be
    /// by the next frame), the entities overlapping it that the occupancy finds are those a
    /// search of every entity finds; every entity's placed instance found by uid is the one a
    /// search of the map's placed entities finds. The error says the first that doesn't.
    #[doc(hidden)]
    pub fn indexes_agree(&self) -> Result<(), String> {
        let ts = self.ts();
        for e in &self.loaded.entities {
            let r = e.body.rect();
            for (dx, dy) in [(0.0, 0.0), (ts * 0.9, 0.0), (-ts * 0.9, 0.0), (0.0, ts * 0.9), (0.0, -ts * 0.9)] {
                let at = Rect::new(r.x + dx, r.y + dy, r.w, r.h);
                for other in &self.loaded.entities {
                    let it = |o: &RtEntity| o.uid == other.uid && o.body.rect().overlaps(&at);
                    if self.any_near(at, it) != self.loaded.entities.iter().any(it) {
                        return Err(format!("near {} ({} at {:.0},{:.0}): the occupancy and a search disagree about {} ({})", e.uid, e.def, at.x, at.y, other.uid, other.def));
                    }
                }
            }
            let (found, searched) = (self.loaded.placed(e.uid).map(|p| p as *const _), self.loaded.map.entities.iter().find(|p| p.uid == e.uid).map(|p| p as *const _));
            if found != searched {
                return Err(format!("the placed entity of {} ({}): the index and a search disagree", e.uid, e.def));
            }
        }
        Ok(())
    }

    /// Where `mover` (hitbox `body`) can stand near `pos`: `pos` itself if the hitbox is free
    /// there, else the nearest spot whole tiles away (searching rings around it) that is free.
    /// Characters are kept off ladders (a character put on one couldn't move again).
    fn free_spot(&self, body: &Body, pos: Vec2, mover: Mover) -> Vec2 {
        let ts = self.ts();
        let fits = |p: Vec2| !self.rect_blocked(body.rect_at(p), mover, false);
        if fits(pos) {
            return pos;
        }
        for r in 1..=12i32 {
            let mut ring: Vec<Vec2> = (-r..=r)
                .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                .filter(|(dx, dy)| dx.abs().max(dy.abs()) == r)
                .map(|(dx, dy)| pos + vec2(dx as f32, dy as f32) * ts)
                .collect();
            ring.sort_by(|a, b| a.distance_squared(pos).total_cmp(&b.distance_squared(pos)));
            if let Some(p) = ring.into_iter().find(|p| fits(*p)) {
                if mover == Mover::Player {
                    eprintln!("[game] arrival at {:.0},{:.0} on {} is blocked; moved to {:.0},{:.0}", pos.x, pos.y, self.loaded.map.name, p.x, p.y);
                }
                return p;
            }
        }
        eprintln!("[game] no free spot near {:.0},{:.0} on {}", pos.x, pos.y, self.loaded.map.name);
        pos
    }

    /// The player walks into a friendly character standing in the way (a guard in a gate, a
    /// villager in a doorway): after [`STEP_ASIDE_AFTER`] seconds it steps to a free tile beside
    /// it, or ahead out of a narrow passage, so no character can shut the player in.
    fn push_past(&mut self, dir: Vec2, before: Vec2, want: f32, dt: f32) {
        // (The one walked: a member walked alone too, `walking.rs`.)
        let blocked = self.walked_body().pos.distance(before) < want * 0.5;
        let probe = self.walked_body().rect_at(before + dir * 3.0);
        let blocker = if blocked {
            self.loaded.entities.iter().position(|e| {
                e.active && e.solid && e.kind == EntityKind::Character && !e.hostile && !e.away && e.body.move_target.is_none() && e.npc_seat.is_none() && e.body.rect().overlaps(&probe)
            })
        } else {
            None
        };
        let Some(i) = blocker else {
            self.bump = None;
            return;
        };
        let uid = self.loaded.entities[i].uid;
        let t = match self.bump {
            Some((u, t)) if u == uid => t + dt,
            _ => dt,
        };
        if t < STEP_ASIDE_AFTER {
            self.bump = Some((uid, t));
            return;
        }
        self.bump = None;
        if let Some(spot) = self.aside_spot(i, dir) {
            self.loaded.entities[i].body.move_target = Some(spot);
        }
    }

    /// A free tile for character `i` to step to out of the way of the player walking `dir`: to
    /// either side first, else straight ahead.
    fn aside_spot(&self, i: usize, dir: Vec2) -> Option<Vec2> {
        let e = &self.loaded.entities[i];
        let t = self.tile_of(e.body.pos);
        let fwd = if dir.x.abs() >= dir.y.abs() { (dir.x.signum() as i32, 0) } else { (0, dir.y.signum() as i32) };
        let side = (fwd.1, fwd.0);
        // The side nearer to where it stands within its tile first (less of a jump).
        let off = e.body.pos - self.tile_spot(t);
        let first = if off.x * side.0 as f32 + off.y * side.1 as f32 >= 0.0 { 1 } else { -1 };
        [(side.0 * first, side.1 * first), (-side.0 * first, -side.1 * first), fwd]
            .into_iter()
            .map(|(dx, dy)| self.tile_spot((t.0 + dx, t.1 + dy)))
            .find(|p| !self.rect_blocked(e.body.rect_at(*p), Mover::Npc(e.uid), true))
    }

    /// Moves along each axis separately so actors slide along walls.
    fn try_move(&self, body: &Body, delta: Vec2, mover: Mover, check_player: bool) -> Vec2 {
        // Characters it already overlaps don't block it (several leaving one door at once
        // start on the same spot: they can walk apart).
        let now = body.rect();
        let blocked = |r: Rect| self.rect_blocked_by(r, mover, check_player, Some(now));
        let mut p = body.pos;
        let nx = p + vec2(delta.x, 0.0);
        if delta.x != 0.0 && !blocked(body.rect_at(nx)) {
            p = nx;
        }
        let ny = p + vec2(0.0, delta.y);
        if delta.y != 0.0 && !blocked(body.rect_at(ny)) {
            p = ny;
        }
        p
    }

    fn zones_at(&self, p: Vec2) -> HashSet<u32> {
        let ts = self.ts();
        self.loaded
            .map
            .zones
            .iter()
            .filter(|z| z.contains(p, ts))
            .map(|z| z.uid)
            .collect()
    }

    // ---------------------------------------------------------------- events

    fn entity_index(&self, target: &str, owner: Option<u32>) -> Option<usize> {
        let uid = match target {
            "" | "self" => owner?,
            // Active ones first (a companion that left this map stays behind, inactive).
            name => return self.loaded.entities.iter().position(|e| e.name == name && e.active).or_else(|| self.loaded.entities.iter().position(|e| e.name == name)),
        };
        self.loaded.entities.iter().position(|e| e.uid == uid)
    }

    /// [`Self::entity_index`], else an active character of that definition (one placed without a
    /// name, as the spawners' are): what `place` and the conditions' actions aim at.
    fn character_index(&self, target: &str, owner: Option<u32>) -> Option<usize> {
        self.entity_index(target, owner).or_else(|| self.loaded.entities.iter().position(|e| e.active && e.kind == EntityKind::Character && !target.is_empty() && e.def == target))
    }

    /// Collects actions of all triggers reacting to `ev` from `source`.
    fn collect(&mut self, ev: &GameEvent, source: &Source) -> Vec<(Action, ActionCtx)> {
        self.collect_only(ev, source, None)
    }

    /// [`Game::collect`]; with `only`, of that one trigger of the source alone.
    fn collect_only(&mut self, ev: &GameEvent, source: &Source, only: Option<EventAt>) -> Vec<(Action, ActionCtx)> {
        let map = &self.loaded.map;
        let mut candidates: Vec<(String, Trigger, Option<u32>)> = Vec::new();
        let mut add = |key: String, triggers: &[Trigger], owner: Option<u32>| {
            // (A definition's triggers are those whose once-key names it: `…/def:…`.)
            let def = key.contains("/def:");
            for (i, t) in triggers.iter().enumerate() {
                let at = if def { EventAt::Definition(i) } else { EventAt::Own(i) };
                if t.on.matches(ev) && only.is_none_or(|o| o == at) {
                    candidates.push((format!("{key}/{i}"), t.clone(), owner));
                }
            }
        };
        let db = &self.project.db;
        let rt = &self.loaded.entities;
        let add_entity = |uid: u32, add: &mut TriggerSink| {
            if let Some(e) = rt.iter().find(|e| e.uid == uid) {
                // The once-key names something that lasts (saves keep it): companions and visitors
                // by where they are placed, spawned characters by their spawner and definition
                // (every spawn has a new runtime uid), placed entities by their uid.
                let key = if let Some(l) = &e.companion {
                    format!("{}/def:{}", l.map, l.uid)
                } else if let Some(v) = &e.visitor {
                    format!("{}/def:{}", v.map, v.uid)
                } else if let Some(z) = e.spawned_by {
                    format!("{}/spawn:{}/def:{}", map.name, z, e.def)
                } else if let Some(of) = e.corpse {
                    // A corpse: the placed character it was, else (spawned) its definition's on the map.
                    if map.entities.iter().any(|p| p.uid == of) {
                        format!("{}/def:{}", map.name, of)
                    } else {
                        format!("{}/corpse/def:{}", map.name, e.def)
                    }
                } else {
                    format!("{}/def:{}", map.name, e.uid)
                };
                add(key, db.def_triggers(e.kind, &e.def), Some(uid));
            }
            // (A corpse has the triggers of the placed character it was.)
            let placed = rt.iter().find(|e| e.uid == uid).and_then(|e| e.corpse).unwrap_or(uid);
            if let Some(e) = map.entities.iter().find(|e| e.uid == placed) {
                add(format!("{}/e:{}", map.name, e.uid), &e.triggers, Some(uid));
            }
            // A companion's own triggers come along from where it is placed; so do a visitor's (one that is both for a
            // moment, a member just gone home to another map, has them once: its *Left the party* ran twice).
            if let Some(l) = rt.iter().find(|e| e.uid == uid).and_then(|e| e.companion.as_ref()) {
                add(format!("{}/e:{}", l.map, l.uid), &l.triggers, Some(uid));
            } else if let Some(v) = rt.iter().find(|e| e.uid == uid).and_then(|e| e.visitor.as_ref()) {
                add(format!("{}/e:{}", v.map, v.uid), &v.triggers, Some(uid));
            }
        };
        match source {
            Source::Entity(uid) => add_entity(*uid, &mut add),
            Source::Zone(uid) => {
                if let Some(z) = map.zones.iter().find(|z| z.uid == *uid) {
                    add(format!("{}/z:{}", map.name, z.uid), &z.triggers, None);
                }
            }
            Source::Map => add(format!("{}/map", map.name), &map.triggers, None),
            Source::Item(id) => {
                if let Some(d) = db.item(id) {
                    add(format!("item:{id}"), &d.on_use, None);
                }
            }
            Source::Broadcast => {
                add(format!("{}/map", map.name), &map.triggers, None);
                for z in &map.zones {
                    add(format!("{}/z:{}", map.name, z.uid), &z.triggers, None);
                }
                let active: Vec<u32> =
                    self.loaded.entities.iter().filter(|e| e.active).map(|e| e.uid).collect();
                for uid in active {
                    add_entity(uid, &mut add);
                }
            }
        }

        let mut out = Vec::new();
        let subject = self.event_subject(ev);
        for (key, trigger, owner) in candidates {
            if trigger.once && self.world.fired.contains(&key) {
                continue;
            }
            let item = match ev {
                GameEvent::UseItem { item } => item.clone(),
                _ => String::new(),
            };
            let ctx = ActionCtx { owner, item, subject };
            if !conditions_met(self, &trigger.conditions, &ctx) {
                continue;
            }
            if trigger.once {
                self.world.fired.insert(key);
            }
            out.extend(trigger.actions.into_iter().map(|a| (a, ctx.clone())));
        }
        out
    }

    /// Fires the map's *Time reached* triggers whose hour the clock passed since the last
    /// frame (by running, sleeping or Set time); a jump back in time fires nothing.
    fn check_clock(&mut self) {
        let now = self.world.day as f64 * 24.0 + self.world.hour as f64;
        let Some(prev) = self.clock_seen.replace(now) else { return };
        let hour = |t: &crate::events::TriggerOn| matches!(t, crate::events::TriggerOn::Hour { .. });
        let characters: Vec<u32> = (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].active && self.listens(i, hour)).map(|i| self.loaded.entities[i].uid).collect();
        if now <= prev || now - prev >= 24.0 || (characters.is_empty() && !self.loaded.map.triggers.iter().any(|t| hour(&t.on))) {
            return;
        }
        let ev = GameEvent::Hour { from: prev.rem_euclid(24.0) as f32, to: self.world.hour };
        self.fire(ev.clone(), Source::Map);
        // (And the characters' own: a lycanthrope at dusk.)
        for uid in characters {
            self.fire(ev.clone(), Source::Entity(uid));
        }
    }

    /// Whether entity `i` has a trigger (its definition's or its own placed one's) on an event
    /// `on` matches.
    fn listens(&self, i: usize, on: impl Fn(&crate::events::TriggerOn) -> bool) -> bool {
        let e = &self.loaded.entities[i];
        let placed = self.loaded.placed(e.uid).map_or(&[][..], |p| p.triggers.as_slice());
        // (A visitor's, or one who waits here: its placement's, which came along.)
        let visiting = e.visitor.as_ref().map_or(&[][..], |v| v.triggers.as_slice());
        self.project.db.def_triggers(e.kind, &e.def).iter().chain(placed).chain(visiting).any(|t| on(&t.on))
    }

    /// Raises the event a trigger waits for as if it had just happened to `owner` (an editor's
    /// *Try it*): every trigger of the owner that waits for it runs, when its conditions hold.
    /// False when none ran.
    pub fn raise(&mut self, on: &crate::events::TriggerOn, owner: EventOwner) -> bool {
        let source = match (owner, on) {
            // (A raised event reaches the map, its zones and everything on it.)
            (_, crate::events::TriggerOn::Custom { .. }) => Source::Broadcast,
            _ => Self::source_of(owner),
        };
        self.fire(Self::event_of(on), source)
    }

    /// Plays one event of `owner` as if what it waits for (`on`) had just happened (an editor's
    /// *Try it* on one event): its conditions are checked, an event that plays once is kept as
    /// played, its actions queue as a raised event's do; the owner's other events wait. False
    /// when it didn't run (its conditions don't hold, it played once already, it is no event of
    /// the owner waiting for `on`).
    pub fn raise_one(&mut self, on: &crate::events::TriggerOn, owner: EventOwner, at: EventAt) -> bool {
        self.fire_only(Self::event_of(on), Self::source_of(owner), Some(at))
    }

    /// Puts a stand-in of definition `def` (a character, a prop or an item) on a free tile beside
    /// the hero, in the running game alone (no map file or save game knows it): an editor's *Try
    /// it* for a definition placed nowhere, whose events are then raised for it with
    /// [`Game::raise_one`] and [`EventOwner::Entity`] of the uid returned. In front of the hero
    /// when that tile is free, else the nearest free one within 3 tiles; it faces the hero. None
    /// when there is no such definition or no free tile.
    pub fn add_stand_in(&mut self, kind: EntityKind, def: &str) -> Option<u32> {
        let db = &self.project.db;
        let known = match kind {
            EntityKind::Character => db.character(def).is_some(),
            EntityKind::Prop => db.prop(def).is_some(),
            EntityKind::Item => db.item(def).is_some(),
        };
        if !known {
            eprintln!("[game] stand-in: no {} '{def}'", kind.label());
            return None;
        }
        let ts = self.ts();
        let hero = crate::grid::feet_tile(self.player.pos, ts);
        let free = |p: (i32, i32)| {
            p != hero && !self.tile_blocks_npc(p.0, p.1) && !self.prop_blocks(p.0, p.1) && !self.loaded.entities.iter().any(|e| e.active && !e.gone && crate::grid::feet_tile(e.body.pos, ts) == p)
        };
        let (fx, fy) = self.player.facing.dir();
        let front = (hero.0 + fx as i32, hero.1 + fy as i32);
        let ring = |r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))).filter(move |(dx, dy)| dx.abs().max(dy.abs()) == r);
        let tile = std::iter::once(front).chain((1..=3).flat_map(ring).map(|(dx, dy)| (hero.0 + dx, hero.1 + dy))).find(|p| free(*p))?;
        let facing = Facing::from_vec((hero.0 - tile.0) as f32, (hero.1 - tile.1) as f32).unwrap_or(Facing::Down);
        let uid = self.next_spawn_uid;
        self.next_spawn_uid += 1;
        let e = self.new_rt_entity(kind, def, uid, "", crate::grid::feet_spot(tile, ts), facing, true);
        self.loaded.entities.push(e);
        // (Pushed in by more than a tile: the occupancy grid learns of it now.)
        self.occupy(self.loaded.entities.len() - 1);
        Some(uid)
    }

    fn source_of(owner: EventOwner) -> Source {
        match owner {
            EventOwner::Map => Source::Map,
            EventOwner::Entity(uid) => Source::Entity(uid),
            EventOwner::Zone(uid) => Source::Zone(uid),
        }
    }

    /// The event a trigger waiting for `on` reacts to.
    fn event_of(on: &crate::events::TriggerOn) -> GameEvent {
        use crate::events::TriggerOn as T;
        match on {
            T::Interact => GameEvent::Interact,
            T::Enter => GameEvent::Enter,
            T::Leave => GameEvent::Leave,
            T::UseItem { item } => GameEvent::UseItem { item: item.clone() },
            T::MapEnter => GameEvent::MapEnter,
            T::Custom { name } => GameEvent::Custom { name: name.clone() },
            T::Defeat => GameEvent::Defeat,
            T::Unlock => GameEvent::Unlock,
            T::Lock => GameEvent::Lock,
            // (Just across the line the trigger watches.)
            T::HpBelow { percent } => GameEvent::HpBelow { from: 1.0, to: (*percent as f32 / 100.0 - 0.01).max(0.0) },
            T::Sleep => GameEvent::Sleep,
            T::Hour { hour } => GameEvent::Hour { from: hour.rem_euclid(24.0) - 0.01, to: hour.rem_euclid(24.0) },
            T::CombatStart => GameEvent::CombatStart,
            T::CombatEnd => GameEvent::CombatEnd,
            T::Search => GameEvent::Search,
            T::TrapSprung => GameEvent::TrapSprung,
            T::TrapDisarmed => GameEvent::TrapDisarmed,
            T::Looted => GameEvent::Looted,
            T::JoinedParty => GameEvent::JoinedParty,
            T::LeftParty => GameEvent::LeftParty,
            T::Fell => GameEvent::Fell,
        }
    }

    fn fire(&mut self, ev: GameEvent, source: Source) -> bool {
        self.fire_only(ev, source, None)
    }

    /// [`Game::fire`]; with `only`, that one trigger of the source alone.
    fn fire_only(&mut self, ev: GameEvent, source: Source, only: Option<EventAt>) -> bool {
        // Entering a zone may be where a quest step leads.
        if let (GameEvent::Enter, Source::Zone(uid)) = (&ev, &source) {
            if let Some(name) = self.loaded.map.zones.iter().find(|z| z.uid == *uid).map(|z| z.name.clone()) {
                self.quest_reach(&name);
            }
        }
        let actions = self.collect_only(&ev, &source, only);
        let any = !actions.is_empty();
        for (a, ctx) in actions {
            self.runner.push(&[a], &ctx);
        }
        any
    }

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

    /// The name a placed thing goes by: a party member placed with a name of its own goes by it, made readable
    /// ("dagny": Dagny, "old_finn": Old Finn); everything else by its definition's name.
    fn entity_display_name(&self, uid: u32) -> Option<String> {
        let e = self.loaded.entities.iter().find(|e| e.uid == uid)?;
        let db = &self.project.db;
        match e.kind {
            EntityKind::Character if e.companion.is_some() && !e.name.trim().is_empty() => Some(journal::display_name(e.name.trim())),
            EntityKind::Character => db.character(&e.def).map(|d| d.name.clone()),
            EntityKind::Prop => db.prop(&e.def).map(|d| d.name.clone()),
            EntityKind::Item => db.item(&e.def).map(|d| d.name.clone()),
        }
    }

    /// Replaces `{self}` (the trigger's owner) and `{uid:N}` (from `say(SELF, ...)` in
    /// scripts) with entity names, e.g. in dialog speakers.
    fn entity_names_in(&self, text: &str, owner: Option<u32>) -> String {
        if !text.contains('{') {
            return text.to_string();
        }
        let mut out = text.replace("{self}", &owner.and_then(|u| self.entity_display_name(u)).unwrap_or_default());
        let mut from = 0;
        while let Some(k) = out[from..].find("{uid:") {
            let i = from + k;
            let Some(j) = out[i..].find('}') else { break };
            let uid = out[i + 5..i + j].parse::<u32>().ok();
            let name = uid.and_then(|u| self.entity_display_name(u)).unwrap_or_default();
            out.replace_range(i..i + j + 1, &name);
            from = i + name.len(); // (a name itself may contain "{uid:")
        }
        out
    }

    fn persist(&mut self, idx: usize) {
        if self.loaded.map.name.is_empty() {
            return; // between maps (the fade-out of a loaded game): nothing to save it under
        }
        let e = &self.loaded.entities[idx];
        if e.spawned_by.is_some() || e.companion.is_some() || e.visitor.is_some() || e.corpse.is_some() {
            return; // spawner characters are not saved individually, companions in `companions`, visitors follow their schedule, corpses in `corpses`
        }
        if e.uid >= crate::state::DROPPED_UID_BASE {
            // Dropped items live in the world state's list of piles.
            let (map, uid, count) = (self.loaded.map.name.clone(), e.uid, if e.active { e.count } else { 0 });
            self.world.set_dropped_count(&map, uid, count);
            return;
        }
        // (A state the clock shows isn't saved: it decides again after loading.)
        let state = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten().map(|d| d.state_name(if e.by_hour { 0 } else { e.state }).to_string());
        let st = EntityState {
            // Indoors at a schedule stop is not inactive (the schedule brings it out again);
            // a hidden character stays hidden wherever its schedule is.
            active: (e.active || e.away) && !e.hidden && !e.knocked_out,
            x: e.body.pos.x,
            y: e.body.pos.y,
            facing: e.body.facing,
            count: (e.kind == EntityKind::Item).then_some(e.count),
            unlocked: e.unlocked,
            state,
            patrol: e.patrol.as_ref().map(|p| p.state()),
            schedule_off: e.schedule.as_ref().is_some_and(|s| !s.on),
            changed_at: e.changed_at,
            planted: e.planted.clone(),
            faction: e.faction_set.clone(),
            hp: e.obj_hp,
            carrying: (e.kind == EntityKind::Character).then(|| e.carrying.clone()),
            in_chasm: e.in_chasm,
        };
        let map = self.loaded.map.name.clone();
        let uid = e.uid;
        self.world.set_entity_state(&map, uid, st);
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

    fn update_player(&mut self, dt: f32, frozen: bool, key_consumed: bool) {
        let ts = self.ts();
        // A party member walked alone (`walking.rs`): the keys and the clicks move it instead of the hero, who stands where
        // they are (on furniture, in the air or walked by a script, as ever).
        let member = self.walked();
        if member.is_some() {
            self.player.moving = false;
        }
        // On furniture: stays there (frozen: dialogs) until a key stands the player up.
        if let Some(s) = &self.seat {
            if frozen {
                (self.player.pos, self.player.moving) = (s.pos, false);
                return;
            }
            if member.is_none() && self.update_seat(key_consumed) {
                return;
            }
        }
        // A member walked alone on furniture (`furniture.rs`): stays there until a key stands it up.
        if let Some(i) = member.filter(|&i| self.loaded.entities[i].npc_seat.is_some()) {
            if frozen || self.update_member_seat(i, key_consumed) {
                return;
            }
        }
        // In the air (a jump over a pit or a chasm): the hop's route moves the one walked.
        if self.route_jumping(self.walked_walker()) {
            return;
        }
        if let Some(target) = self.player.move_target {
            let speed = if self.fight.is_some() { self.player.speed.max(FIGHT_WALK * ts) } else { self.player.speed };
            let (pos, done) = step_towards(self.player.pos, target, speed * dt);
            self.player.facing = Facing::from_vec(target.x - pos.x, target.y - pos.y).unwrap_or(self.player.facing);
            self.player.pos = pos;
            self.player.moving = !done;
            self.player.animate(dt);
            if done {
                self.player.move_target = None;
            }
            // (A member walked alone walks on meanwhile.)
            if member.is_none() {
                return;
            }
        }
        // In a fight the turns move everyone (`turns/`); at the bottom of a chasm only climbing
        // out does (`chasms.rs`; a member walked alone down there too).
        let hero_down = self.fight.is_none() && self.in_chasm(self.actor());
        if frozen || self.fight.is_some() || hero_down {
            self.walked_body_mut().moving = false;
            if hero_down {
                self.order = None;
                // (E there offers climbing out again, after *Stay*.)
                if !frozen && self.fight.is_none() && !key_consumed && input::act_pressed(Act::Confirm) {
                    self.offer_climb();
                }
            }
            return;
        }
        // Stunned: no moving, attacking or interacting until it wears off (a member walked alone: its own conditions).
        let stunned = match member {
            Some(i) => !crate::srd::conditions::can_act(&self.loaded.entities[i].effects),
            None => self.player_stunned(),
        };
        if stunned {
            self.walked_body_mut().moving = false;
            self.order = None;
            return;
        }

        // The keys move along the screen: up is up the screen (the map's north-west); two keys along a row of tiles.
        let mut keys = Vec2::ZERO;
        if input::act_down(Act::Left) {
            keys.x -= 1.0;
        }
        if input::act_down(Act::Right) {
            keys.x += 1.0;
        }
        if input::act_down(Act::Up) {
            keys.y -= 1.0;
        }
        if input::act_down(Act::Down) {
            keys.y += 1.0;
        }
        let mut dir = render::iso::keys_to_world(keys);
        let mut run = if input::act_down(Act::Run) { 1.8 } else { 1.0 };
        if dir != Vec2::ZERO {
            // Keyboard movement cancels click-to-move.
            self.order = None;
        } else if self.order.is_some() {
            dir = self.steer_order(dt);
            run = 1.0;
            if self.fade_active() {
                return; // the order triggered a transition
            }
        }
        // Sneaking (the party's, one toggle for all): half speed, by keys and by click alike (sneaking doesn't run).
        if self.sneaking() {
            run = stealth::SNEAK_SPEED;
        }
        // On a ladder: only up and down, slower, facing the ladder; drawn towards its middle (the one walked: a member
        // walked alone climbs too, 0.44).
        let climbing = self.climbing();
        if climbing {
            // (Up and down the screen climb.)
            dir = vec2(0.0, if keys.y.abs() > 0.01 { keys.y.signum() } else if dir.y.abs() > 0.01 { dir.y.signum() } else { 0.0 });
            run = CLIMB_SPEED;
            self.walked_body_mut().facing = Facing::Up;
            let mid = (self.walked_tile().0 as f32 + 0.5) * ts;
            let dx = mid - self.walked_body().pos.x;
            if dx.abs() > 0.5 && dir != Vec2::ZERO {
                let step = dx.signum() * dx.abs().min(self.walked_speed() * dt);
                let pos = self.try_move(self.walked_body(), vec2(step, 0.0), self.walked_mover(), false);
                self.walked_body_mut().pos = pos;
            }
        }
        if dir != Vec2::ZERO {
            dir = dir.normalize();
            if let Some(f) = Facing::from_vec(dir.x, dir.y) {
                self.walked_body_mut().facing = if climbing { Facing::Up } else { f };
            }
            let delta = dir * self.walked_speed() * run * dt;
            let before = self.walked_body().pos;
            let after = self.try_move(self.walked_body(), delta, self.walked_mover(), false);
            // (A climbable wall with a DC: no hold, no step onto it; the one walked rolls.)
            let pos = if self.climb_hold(before, after) { after } else { before };
            self.walked_body_mut().pos = pos;
            self.push_past(dir, before, delta.length(), dt);
            let body = self.walked_body_mut();
            body.moving = true;
            body.animate(dt * run);
            let moved = body.pos.distance(before);
            self.walk_step(dir, moved, dt);
        } else {
            self.walked_body_mut().moving = false;
            self.walk_step(Vec2::ZERO, 0.0, dt);
        }
        let at = self.walked_body().pos;

        // Map edges (the whole party goes, `walking.rs`: the map change ends walking alone).
        let m = &self.loaded.map;
        if let Some(link) = m.edges.crossing(at, dir, m.width, m.height, ts).and_then(|edge| m.edges.get(edge).cloned().map(|l| (edge, l))) {
            let (edge, link) = link;
            let target = link.target_map.clone();
            self.transition(&target, Arrival::Edge { edge, pos: at, link });
            return;
        }

        // Zones (the walked one's: it is who steps into a trap, falls, goes through a portal).
        let now = self.zones_at(at);
        let entered: Vec<u32> = now.difference(&self.zones_inside).copied().collect();
        let left: Vec<u32> = self.zones_inside.difference(&now).copied().collect();
        self.zones_inside = now;
        for uid in left {
            self.fire(GameEvent::Leave, Source::Zone(uid));
        }
        let running = run > 1.0;
        for uid in entered {
            self.fire(GameEvent::Enter, Source::Zone(uid));
            // A trap there springs (found or not) unless disarmed.
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Trap { .. })) {
                self.enter_trap_zone(uid);
            }
            // A pit or a ledge: a jump over it, or a fall (the one walked: a member walked alone too).
            if self.loaded.map.zones.iter().any(|z| z.uid == uid && matches!(z.kind, ZoneKind::Drop { .. })) && self.enter_drop(uid, running) {
                return;
            }
            let portal = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::Portal { target_map, target_spawn, by_door: false } => Some((target_map.clone(), Arrival::Spawn(target_spawn.clone()))),
                ZoneKind::Transition { target_map, target_zone } if !target_map.is_empty() => Some((target_map.clone(), Arrival::Beside(target_zone.clone()))),
                _ => None,
            });
            if let Some((map, arrival)) = portal {
                self.audio.play(&self.project.config.sfx.portal);
                self.transition(&map, arrival);
                return;
            }
            // A way out to a world map: its travel screen.
            let exit = self.loaded.map.zones.iter().find(|z| z.uid == uid).and_then(|z| match &z.kind {
                ZoneKind::WorldExit { world, place } => Some((world.clone(), place.clone())),
                _ => None,
            });
            if let Some((world, place)) = exit {
                // (On an encounter's battle map it is the way on, or a flight: `roadside.rs`.)
                // (That fight over or fled from, the journey itself goes on: a battle map's exit names no world of its own.)
                let on_the_road = world.is_empty() && self.world.journey.is_some();
                if self.road_exit_entered() || (!on_the_road && self.open_travel(&world, &place, Some(uid))) {
                    return;
                }
            }
        }

        if !key_consumed && input::act_pressed(Act::Confirm) {
            self.interact();
            self.combat.hold_e = HOLD_REPEAT;
        } else if !key_consumed && self.settings.hold_repeat && input::act_down(Act::Confirm) && !self.ui.dialog_open() {
            // Options › Accessibility › Hold to repeat: E held keeps working a tree or a rock.
            self.combat.hold_e -= dt;
            if self.combat.hold_e <= 0.0 {
                self.combat.hold_e = HOLD_REPEAT;
                if let Some(i) = self.facing_entity().filter(|&i| self.gatherable(i).is_some()) {
                    self.interact_entity(i);
                }
            }
        }
    }

    /// The entity in front of the player, if any.
    /// A character two tiles away in a straight line with a solid tile in between (e.g. a
    /// merchant behind a counter) can be talked to across it.
    fn across_counter(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Character || !e.active || e.hostile {
            return false;
        }
        let ((px, py), (ex, ey)) = (self.walked_tile(), self.tile_of(e.body.pos));
        let (dx, dy) = (ex - px, ey - py);
        let straight = (dx.abs() == 2 && dy == 0) || (dy.abs() == 2 && dx == 0);
        let (mx, my) = (px + dx / 2, py + dy / 2);
        // The counter: a solid tile, or a solid prop (a market stall's counter).
        straight && self.counter_between(mx, my)
    }

    /// Whether tile (x, y) is a counter to talk across: a solid tile or a solid prop, but no
    /// wall or other scenery higher than a counter (a wall block, a building, a round room's
    /// ring: who stands behind it is walked round to). A stall someone keeps is placed, not
    /// scenery, and counts.
    pub(super) fn counter_between(&self, x: i32, y: i32) -> bool {
        let m = &self.loaded.map;
        let high = m.in_bounds(x, y) && self.loaded.shot.get((y as u32 * m.width + x as u32) as usize).copied().unwrap_or(false);
        (self.tile_solid(x, y) || self.prop_blocks(x, y)) && !high && !self.loaded.occupancy.base_has(x, y, occupancy::OCC_HIGH)
    }

    /// The friendly character standing right behind prop `c` (seen from the player) — on the far
    /// side of any of its tiles, the nearest to the player first.
    fn behind_counter(&self, c: usize) -> Option<usize> {
        let ts = self.ts();
        let (fx, fy) = self.walked_body().facing.dir();
        let (fx, fy) = (fx.round() as i32, fy.round() as i32);
        let r = self.loaded.entities[c].body.rect();
        let tiles: Vec<(i32, i32)> = ((r.y / ts).floor() as i32..=((r.y + r.h - 0.001) / ts).floor() as i32)
            .flat_map(|ty| ((r.x / ts).floor() as i32..=((r.x + r.w - 0.001) / ts).floor() as i32).map(move |tx| (tx, ty)))
            .collect();
        let behind: Vec<(i32, i32)> = tiles.iter().map(|&(x, y)| (x + fx, y + fy)).filter(|t| !tiles.contains(t)).collect();
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.kind == EntityKind::Character && e.active && !e.hostile && behind.contains(&self.tile_of(e.body.pos))
            })
            .min_by(|&a, &b| {
                let me = self.walked_body().pos;
                let (da, db) = (self.loaded.entities[a].body.pos.distance_squared(me), self.loaded.entities[b].body.pos.distance_squared(me));
                da.total_cmp(&db)
            })
    }

    /// The tiles entity `i`'s hitbox covers.
    fn entity_tiles(&self, i: usize) -> Vec<(i32, i32)> {
        let ts = self.ts();
        let r = self.loaded.entities[i].body.rect();
        ((r.y / ts).floor() as i32..=((r.y + r.h - 0.001) / ts).floor() as i32).flat_map(|ty| ((r.x / ts).floor() as i32..=((r.x + r.w - 0.001) / ts).floor() as i32).map(move |tx| (tx, ty))).collect()
    }

    /// Who a click on counter `c` (a market stall) is meant for: the friendly character nearest
    /// to its middle among those standing in it, or merchants (with a shop) right beside it or
    /// at most `reach` tiles straight in front of or behind it. Passers-by don't keep a stall.
    pub(super) fn counter_keeper(&self, c: usize, reach: i32) -> Option<usize> {
        if !self.counter_prop(c) {
            return None;
        }
        let tiles = self.entity_tiles(c);
        let mid = self.loaded.entities[c].body.rect().center();
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                let t = self.tile_of(e.body.pos);
                // Right beside it, or up to `reach` tiles straight in front of or behind it.
                let near = |&(x, y): &(i32, i32)| {
                    let (dx, dy) = ((x - t.0).abs(), (y - t.1).abs());
                    dx.max(dy) <= 1 || (dx == 0 && dy <= reach) || (dy == 0 && dx <= reach)
                };
                let merchant = || self.shop_spec(e.uid).is_some();
                e.kind == EntityKind::Character && e.active && !e.hostile && (tiles.contains(&t) || (tiles.iter().any(near) && merchant()))
            })
            .min_by(|&a, &b| self.loaded.entities[a].body.pos.distance_squared(mid).total_cmp(&self.loaded.entities[b].body.pos.distance_squared(mid)))
    }

    /// Whether character `i` keeps a stall: a merchant (with a shop) standing right beside (not
    /// diagonally) a solid counter at least a tile and a half wide. Players talk to them across it.
    pub(super) fn keeps_counter(&self, i: usize) -> bool {
        if self.shop_spec(self.loaded.entities[i].uid).is_none() {
            return false;
        }
        let t = self.tile_of(self.loaded.entities[i].body.pos);
        let ts = self.ts();
        (0..self.loaded.entities.len()).any(|c| {
            let e = &self.loaded.entities[c];
            c != i
                && e.active
                && e.solid
                && e.kind == EntityKind::Prop
                && e.body.hitbox.x.max(e.body.hitbox.y) >= ts * 1.5
                && self.counter_prop(c)
                && self.entity_tiles(c).iter().any(|&(x, y)| (x - t.0).abs() + (y - t.1).abs() == 1)
        })
    }

    /// A counter: a prop that does nothing itself (a crate) or one marked as a counter
    /// ([`crate::defs::PropDef::counter`], a market stall with a "No one is here" trigger): whoever
    /// keeps it is talked to instead of it.
    pub(super) fn counter_prop(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.kind == EntityKind::Prop && (self.inert_prop(i) || self.project.db.prop(&e.def).is_some_and(|d| d.counter))
    }

    /// A prop E does nothing with (a market stall, a crate): someone across it is talked to. Its
    /// events don't count unless they wait for it to be used (*Interact*, *Use item*): one that
    /// only waits for a search or a fight does nothing when it is clicked.
    fn inert_prop(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop || Self::is_placed_furniture(e.uid) {
            return false;
        }
        !mouse::prop_has_use(self.project.db.prop(&e.def), self.loaded.map.entities.iter().find(|m| m.uid == e.uid))
    }

    /// Whether a click or E does something with entity `i`: what the pointer marks (the yellow
    /// frame), what a right-click walks to and uses, and what E uses in front of the hero all ask
    /// this one rule. Characters and items on the ground always do; a prop does when it has
    /// something of its own to use (an event waiting for it, things in it, a door or a lock, a
    /// seat or a bed, something to gather, a farm plot: everything [`Self::inert_prop`] looks
    /// at), was made a thing to use by hand (its definition's *Interactive*, or a name given to
    /// it where it is placed: events, scripts and quest steps reach it by that), holds a trap the
    /// hero noticed (E disarms it), is something to climb, or is a counter someone keeps (they are
    /// talked to across it). Scenery and furniture without a use do nothing.
    pub(super) fn reacts(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if e.kind != EntityKind::Prop {
            return true;
        }
        let def = self.project.db.prop(&e.def);
        if !self.inert_prop(i) || mouse::prop_made_usable(def, &e.name) {
            return true;
        }
        let trap = def.and_then(|d| d.trap.as_ref()).is_some_and(|spec| {
            let st = self.trap_state(e.uid);
            st.found && st.armed(spec.reset, self.world.total_hours())
        });
        trap || self.counter_keeper(i, 2).is_some()
    }

    fn facing_entity(&self) -> Option<usize> {
        let near = self.facing_entity_near().map(|i| self.user_of(i).unwrap_or(i));
        if near.is_some_and(|i| !self.counter_prop(i)) {
            return near;
        }
        // A counter prop right in front (a market stall, several tiles wide): whoever stands
        // behind any part of it.
        if let Some(i) = near.and_then(|c| self.behind_counter(c)) {
            return Some(i);
        }
        // Nothing (or nothing to use) right in front: someone across a counter in the facing
        // direction? (The rule a click on the counter's tile asks too.)
        let (fx, fy) = self.walked_body().facing.dir();
        let at = self.walked_tile();
        self.talked_across(at, (at.0 + fx.round() as i32, at.1 + fy.round() as i32)).or(near)
    }

    /// Who is talked to across tile `c` from tile `from` straight beside it: E there, facing it,
    /// and a click on that tile ([`Self::counter_tile_keeper`]) both ask this one rule. `c` is what
    /// E reaches across (a solid tile, a solid prop or decoration: a counter), and on its far side
    /// stands a friendly character with something to say ([`Self::talker`]: a shop, an event,
    /// a part in a quest). Not across a wall ([`Self::counter_between`]).
    pub(super) fn talked_across(&self, from: (i32, i32), c: (i32, i32)) -> Option<usize> {
        let d = (c.0 - from.0, c.1 - from.1);
        if d.0.abs() + d.1.abs() != 1 || !self.counter_between(c.0, c.1) {
            return None;
        }
        let far = (c.0 + d.0, c.1 + d.1);
        let mid = vec2((far.0 as f32 + 0.5) * self.ts(), (far.1 as f32 + 0.5) * self.ts());
        (0..self.loaded.entities.len())
            .filter(|&i| {
                let e = &self.loaded.entities[i];
                e.kind == EntityKind::Character && !e.hostile && self.tile_of(e.body.pos) == far && self.talker(i)
            })
            .min_by(|&a, &b| self.loaded.entities[a].body.pos.distance_squared(mid).total_cmp(&self.loaded.entities[b].body.pos.distance_squared(mid)))
    }

    /// A click on tile `c` when it is a counter someone keeps ([`Self::talked_across`]): the keeper
    /// and the tile in front to talk from (free to stand on; the hero's own tile first, else the
    /// nearest to the hero).
    pub(super) fn counter_tile_keeper(&self, c: (i32, i32)) -> Option<(usize, (i32, i32))> {
        let at = self.walked_tile();
        [(0, 1), (0, -1), (1, 0), (-1, 0)]
            .into_iter()
            .map(|d| (c.0 - d.0, c.1 - d.1))
            .filter(|&f| f == at || (self.loaded.map.in_bounds(f.0, f.1) && !self.tile_solid(f.0, f.1) && !self.prop_blocks(f.0, f.1)))
            .filter_map(|f| self.talked_across(f, c).map(|i| (i, f)))
            .min_by_key(|&(_, f)| (f.0 - at.0).abs() + (f.1 - at.1).abs())
    }

    /// The character using furniture `i` (a bed's sleeper): talking to the furniture talks to it.
    fn user_of(&self, i: usize) -> Option<usize> {
        let uid = self.loaded.entities[i].uid;
        self.loaded.entities.iter().position(|e| e.active && e.npc_seat.as_ref().is_some_and(|s| s.uid == uid))
    }

    fn facing_entity_near(&self) -> Option<usize> {
        let ts = self.ts();
        let me = self.walked_body();
        let (dx, dy) = me.facing.dir();
        let center = me.pos + vec2(dx, dy) * ts * 0.6 - vec2(0.0, me.hitbox.y / 2.0);
        let mine = self.walked().map(|i| self.loaded.entities[i].uid);
        let probe = Rect::new(center.x - ts * 0.4, center.y - ts * 0.4, ts * 0.8, ts * 0.8);
        self.loaded
            .entities
            .iter()
            .enumerate()
            .filter(|(i, e)| (e.active || self.openable_corpse(*i)) && Some(e.uid) != mine && e.body.rect().overlaps(&probe))
            // (Not someone on the other side of a thin wall.)
            .filter(|(i, e)| e.kind != EntityKind::Character || !self.walled_off(*i))
            .min_by(|(_, a), (_, b)| {
                let da = a.body.pos.distance_squared(center);
                let db = b.body.pos.distance_squared(center);
                // (What stands on a rug before the rug.)
                a.flat.cmp(&b.flat).then(da.total_cmp(&db))
            })
            .map(|(i, _)| i)
    }

    fn fade_active(&self) -> bool {
        !matches!(self.fade, Fade::None)
    }

    /// The screen fades in or out (the start, a map change): the world is frozen and the keys
    /// that walk or use something do nothing. Autoplay's key presses wait for it.
    pub fn fading(&self) -> bool {
        self.fade_active()
    }

    /// What E uses right in front of the hero: only what does something ([`Self::reacts`], the
    /// rule the pointer's mark asks too); a counter that does nothing itself stands for whoever
    /// keeps it, as a right-click on it does.
    pub(super) fn front_used(&self) -> Option<usize> {
        self.facing_entity().map(|i| if self.inert_prop(i) { self.counter_keeper(i, 2).unwrap_or(i) } else { i }).filter(|&i| self.reacts(i))
    }

    fn interact(&mut self) {
        let front = self.front_used();
        // A found trap the hero stands in or beside: E disarms it.
        if front.is_none() && self.try_disarm(None) {
            return;
        }
        // Something to use right in front (a crate that does nothing gives way to who is near).
        if let Some(i) = front {
            self.interact_entity(i);
            return;
        }
        // Else who has something to say within reach: in front first, then beside (what the hero
        // stands in or fishes in comes before those beside).
        let (talker, ahead) = self.talker_near().map_or((None, false), |(i, ahead)| (Some(i), ahead));
        let here = self.zones_inside.iter().any(|&uid| self.loaded.map.zones.iter().any(|z| z.uid == uid && z.triggers.iter().any(|t| t.on.matches(&GameEvent::Interact))));
        if let Some(i) = talker.filter(|_| ahead || (!here && self.fishing_target().is_none())) {
            let d = self.loaded.entities[i].body.pos - self.walked_body().pos;
            let me = self.walked_body_mut();
            me.facing = Facing::from_vec(d.x, d.y).unwrap_or(me.facing);
            self.interact_entity(i);
            return;
        }
        for uid in self.zones_inside.clone() {
            self.fire(GameEvent::Interact, Source::Zone(uid));
        }
        // (A member walked alone fishes with its own rod, `minigame.rs`.)
        self.try_fish();
    }

    /// Whether entity `i` has something to say when used: a character with an *Interact* event,
    /// a shop or a part in a quest, a prop with an *Interact* event (a sign). Not companions
    /// (always at the hero's side) nor who can't answer now.
    fn talker(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        if !e.active || e.hidden || e.away || e.gone || e.companion.is_some() || e.knocked_out {
            return false;
        }
        let interact = self.listens(i, |t| matches!(t, crate::events::TriggerOn::Interact));
        match e.kind {
            EntityKind::Character => {
                let is_me = |who: &str| !who.is_empty() && (who == e.name || who == e.def);
                let quests = || self.project.db.quests.iter().any(|q| is_me(&q.giver) || (0..q.steps.len() as u32).any(|s| q.talk_to(s).is_some_and(is_me)));
                interact || (!e.hostile && (self.shop_spec(e.uid).is_some() || quests())) || self.waits_here(i)
            }
            EntityKind::Prop => interact && !self.counter_prop(i),
            EntityKind::Item => false,
        }
    }

    /// The nearest one with something to say ([`Self::talker`]) on a tile next to the hero's
    /// (diagonals too) with nothing between them that stops a look (a wall, a corner of two):
    /// those in front first, then those beside; never behind the hero. True = in front.
    fn talker_near(&self) -> Option<(usize, bool)> {
        let ts = self.ts();
        let at = self.walked_tile();
        let (fx, fy) = self.walked_body().facing.dir();
        let (fx, fy) = (fx.round() as i32, fy.round() as i32);
        let centre = |t: (i32, i32)| vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts);
        // (A look from tile to tile: nothing tall on the way, and no diagonal squeezed between two.)
        let clear = |to: (i32, i32)| {
            let mut prev = at;
            crate::grid::line_tiles(centre(at), centre(to), ts).all(|t| {
                let squeezed = t.0 != prev.0 && t.1 != prev.1 && self.blocks_shot(t.0, prev.1) && self.blocks_shot(prev.0, t.1);
                let ok = !squeezed && (t == to || !self.blocks_shot(t.0, t.1));
                prev = t;
                ok
            })
        };
        (0..self.loaded.entities.len())
            .filter(|&i| self.talker(i))
            .filter_map(|i| {
                // Its tile nearest to the hero's (a notice board is wide).
                let t = self.entity_tiles(i).into_iter().min_by_key(|t| (t.0 - at.0).abs().max((t.1 - at.1).abs()) * 4 + (t.0 - at.0).abs() + (t.1 - at.1).abs())?;
                let (dx, dy) = (t.0 - at.0, t.1 - at.1);
                let along = dx * fx + dy * fy;
                (dx.abs().max(dy.abs()) <= 1 && along >= 0 && clear(t) && !self.walled_off(i)).then(|| (i, along > 0, self.loaded.entities[i].body.pos.distance_squared(self.walked_body().pos)))
            })
            .min_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)))
            .map(|(i, ahead, _)| (i, ahead))
    }

    /// Whether something solid and tall stands between the hero's feet and entity `i`: a thin
    /// wall or a fence of the Build tool along a tile's edge, a closed door, a rack. Its hitbox
    /// crosses the line from the hero's feet to the nearest point of `i`'s. (A walk over tiles
    /// misses a wall inside the hero's or the other's tile; low things such as counters don't
    /// count: a shopkeeper is talked to across them.)
    pub(super) fn walled_off(&self, i: usize) -> bool {
        self.walled_off_from(self.walked_body().pos, i)
    }

    /// The furniture character `i` lies or sits on (its schedule's bed or seat), by index.
    pub(super) fn furniture_of(&self, i: usize) -> Option<usize> {
        let uid = self.loaded.entities[i].npc_seat.as_ref()?.uid;
        self.uid_index(uid)
    }

    /// [`Self::walled_off`] for feet standing at `from` (a spot a route may end on).
    pub(super) fn walled_off_from(&self, from: Vec2, i: usize) -> bool {
        // (Someone lying in a bed or seated: the nearest point of them or their furniture.)
        let furniture = self.furniture_of(i);
        let target = furniture.map_or(self.loaded.entities[i].body.rect(), |f| self.loaded.entities[i].body.rect().combine_with(self.loaded.entities[f].body.rect()));
        let to = vec2(from.x.clamp(target.x, target.x + target.w), from.y.clamp(target.y, target.y + target.h));
        let crosses = |r: Rect| crate::grid::segment_crosses(from, to, r);
        let props = self.loaded.entities.iter().enumerate().any(|(j, e)| j != i && Some(j) != furniture && e.active && e.solid && e.kind == EntityKind::Prop && !e.low && e.body.turned_at(e.body.pos).map_or_else(|| crosses(e.body.rect()), |t| t.crosses(from, to)));
        if props {
            return true;
        }
        let (x, y) = (from.x.min(to.x), from.y.min(to.y));
        let m = &self.loaded.map;
        self.loaded.decor_index.near(x, y, (from.x - to.x).abs(), (from.y - to.y).abs(), crate::project::TILE_SIZE as f32 * 2.0).any(|k| {
            let d = &m.decor[k as usize];
            self.loaded.decor_looks.get(d.def as usize).is_some_and(|l| {
                let (x, y, w, h) = l.rect_at(d);
                l.solid && !l.low && if l.round || l.room.is_some() || l.turned_at(d).is_some() { l.crossed_at(d, from, to) } else { crosses(Rect::new(x, y, w, h)) }
            })
        })
    }

    fn interact_entity(&mut self, i: usize) {
        // A corpse: its loot window (`corpses.rs`).
        if self.loaded.entities[i].corpse.is_some() {
            self.open_corpse(i);
            return;
        }
        if self.loaded.entities[i].knocked_out {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(crate::lang::tr_ui("{} is knocked out").replacen("{}", &name, 1));
            return;
        }
        if self.is_down(i) {
            let name = self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default();
            self.ui.toast(crate::lang::tr_ui("{} is out cold. Heal them to get them back up.").replacen("{}", &name, 1));
            return;
        }
        {
            let uid = self.loaded.entities[i].uid;
            match self.loaded.entities[i].kind {
                EntityKind::Item => {
                    let (def, count) = (self.loaded.entities[i].def.clone(), self.loaded.entities[i].count.max(1));
                    // (A dropped magic item keeps its used charges.)
                    let spent = self.world.dropped_spent(&self.loaded.map.name, uid);
                    let stack = crate::inventory::ItemStack { spent, ..crate::inventory::ItemStack::new(&def, count) };
                    // (A member walked alone picks it up into its own bag: `walking.rs`.)
                    if let Some(m) = self.walked() {
                        let left = self.member_takes(m, stack);
                        if left < count {
                            self.loaded.entities[i].count = left;
                            self.loaded.entities[i].active = left > 0;
                            self.persist(i);
                        }
                        return;
                    }
                    let left = self.world.inventory.add_stack(stack);
                    if left == count {
                        self.ui.toast("Inventory full".into());
                        return;
                    }
                    // What didn't fit stays on the ground.
                    self.loaded.entities[i].count = left;
                    self.loaded.entities[i].active = left > 0;
                    self.persist(i);
                    self.item_given(&def, count - left, 0);
                    if left > 0 {
                        self.ui.toast("Inventory full".into());
                    }
                }
                EntityKind::Character => {
                    let p = self.walked_body().pos;
                    let ent = &mut self.loaded.entities[i];
                    // A patrolling character stays a moment after being talked to; one at work
                    // stops for a moment.
                    if let Some(pt) = &mut ent.patrol {
                        pt.wait = pt.wait.max(1.5);
                    }
                    ent.act_pause = activities::TALK_PAUSE;
                    // (Someone on furniture keeps its pose.)
                    if ent.npc_seat.is_none() {
                        let e = &mut ent.body;
                        e.facing = Facing::from_vec(p.x - e.pos.x, p.y - e.pos.y).unwrap_or(e.facing);
                        e.moving = false;
                    }
                }
                EntityKind::Prop => {
                    // A trap on it: a found one is disarmed first, a hidden one springs.
                    if self.prop_trap_on_use(i) {
                        return;
                    }
                    // Placed furniture: use it or pick it up? A door: open or close it.
                    if self.ask_furniture(i) || self.use_door(i) {
                        return;
                    }
                    // Open gates / doors (not containers) can be locked again with their key (not the
                    // moment the lock menu opened it).
                    let fresh = self.just_unlocked == Some(uid);
                    if !fresh && self.loaded.entities[i].unlocked && !self.is_container(i) && self.try_relock(i, None) {
                        return;
                    }
                    // A locked prop: the lock menu, what the hero can try (`lockmenu.rs`).
                    if !self.use_locked(i) {
                        return;
                    }
                    if !self.loaded.entities[i].active {
                        return; // e.g. a gate that disappeared on unlocking
                    }
                    // Ore veins, trees...: E is a gathering hit; farm plots plant / harvest (the one who acts: its own tool,
                    // seeds and bag).
                    if self.gather_hit(i) || self.try_farm(i) {
                        return;
                    }
                }
            }
            // Quests: a step leading to this entity is done; after its own Interact triggers
            // (a greeting, what it says asleep) a character says what it has to say about a quest:
            // a Talk step waiting for it, else (not while it lies in bed) an offer or its line for
            // the current step.
            // (One who waits for the party, with nothing of its own to say: asked whether it joins again.)
            if self.loaded.entities[i].kind == EntityKind::Character && self.ask_rejoin(i) {
                return;
            }
            let name = self.loaded.entities[i].name.clone();
            self.quest_reach(&name);
            let own = self.fire(GameEvent::Interact, Source::Entity(uid));
            let awake = self.npc_pose(i) != "lie";
            let fired = self.quest_talk(i, awake) || own;
            match self.loaded.entities[i].kind {
                EntityKind::Prop => {
                    self.try_open_container(i);
                    self.try_use_furniture(i);
                }
                EntityKind::Character => {
                    // Asleep, and nothing to say about it (a Pose condition): just a toast.
                    if !fired && self.npc_pose(i) == "lie" {
                        let name = self.entity_display_name(uid).unwrap_or_default();
                        self.ui.toast(format!("{name} is asleep."));
                        return;
                    }
                    self.try_open_shop(i, true);
                }
                EntityKind::Item => {}
            }
        }
    }

    /// Gameplay is paused while a dialog or an inventory window is open.
    fn modal(&self) -> bool {
        self.ui.dialog_open() || self.inventory_open() || self.script_window_open() || self.input_open() || self.scroll_open() || self.rest_open() || self.bar.focus.is_some() || self.bar.list.is_some()
    }

    /// Applies project rules (inventory size, stack limits) to the world state, e.g. after loading.
    fn prepare_world(&mut self) {
        // (The dead members' bodies as the items they are while carried: the game's own, in no project's files.)
        self.sync_body_defs();
        // (The members the player made: their definitions are the game's, in no project's files.)
        self.sync_own_defs();
        self.world.coins = self.coin_kinds();
        // (Coins in the bag go into the purse.)
        self.world.bank_coins();
        // (The race's parent may have changed since the save: a race became a subrace.)
        self.world.player_race_parent = self.project.db.race(&self.world.player_race).map(|r| r.parent.clone()).unwrap_or_default();
        self.init_skills(self.world.play_time == 0.0 && self.world.current_map.is_empty());
        // Games started without the creator (or saved before it existed) get the default name.
        if self.world.player_name.trim().is_empty() {
            self.world.player_name = self.default_player_name();
        }
        // A game that fixes the player's sex always has it (new games, play-tests, saves).
        if let Some(sex) = self.project.config.creation.sex.fixed() {
            self.world.player_sex = sex;
        }
        let limits = self.project.db.stack_limits();
        // (A save whose backpack's slots hold items keeps them: the size never drops items.)
        let cap = self.player_capacity();
        self.world.inventory.resize(cap);
        self.world.inventory.set_limits(limits.clone());
        for inv in self.world.containers.values_mut().flat_map(|m| m.values_mut()) {
            inv.set_limits(limits.clone());
        }
        self.dress_player();
        // (A player definition may start with a backpack on.)
        let cap = self.player_capacity();
        self.world.inventory.resize(cap);
        // A new game is the player character's race (the creator may choose another).
        let fresh = self.world.play_time == 0.0 && self.world.current_map.is_empty();
        let player = self.project.db.character(&self.project.config.player);
        let mut race = player.map(|d| d.race.clone()).unwrap_or_default();
        // (Without the creator a race its look's body belongs to, when its form names none.)
        if race.is_empty() && !self.project.config.creation.enabled {
            race = player.and_then(|d| self.project.db.race_of_body(&d.appearance.model)).map(|r| r.id.clone()).unwrap_or_default();
        }
        if fresh && self.world.player_race.is_empty() && !race.is_empty() {
            self.begin_as_race(&race);
        }
        // Without the creator, the player character's class, level and stat block make the hero
        // (with it, the creator does).
        if fresh && !self.project.config.creation.enabled && self.world.class.is_none() && self.world.level == 0 {
            self.begin_as_player_definition();
        }
        self.refresh_player_size();
    }

    /// The player definition's equipment and carried items: a new game starts with them; a save
    /// from before clothing existed gets the clothing once (instead of showing the underwear).
    fn dress_player(&mut self) {
        if self.world.dressed {
            return;
        }
        self.world.dressed = true;
        let Some(d) = self.project.db.character(&self.project.config.player) else { return };
        let (eq, inv) = (d.equipment.clone(), d.inventory.clone());
        let fresh = self.world.play_time == 0.0 && self.world.current_map.is_empty();
        for slot in crate::defs::EquipSlot::ALL {
            let mine = self.world.equipment.slot_mut(slot);
            if mine.is_none() && (fresh || slot == crate::defs::EquipSlot::Clothing) {
                *mine = eq.get(slot).cloned();
            }
        }
        if fresh {
            for s in inv {
                self.world.give_item(&s.item, s.count);
            }
        }
    }

    /// Uses an item the hero carries as the inventory's Use does (autoplay `turn use`).
    pub(super) fn use_item_by_id(&mut self, item: &str) {
        self.use_item(item);
    }

    fn use_item(&mut self, item: &str) {
        // Script hook: a use can be stopped.
        if self.hooked("item_use") {
            let m = self.hook("item_use", crate::hooks::map([("item", item.into()), ("cancel", false.into())]));
            if crate::hooks::flag(&m, "cancel") {
                return;
            }
        }
        // An item that casts spells (a wand, a staff): its spell, with charges.
        if self.project.db.item(item).and_then(|d| d.magic.as_ref()).is_some_and(|m| !m.spells.is_empty()) {
            if self.fight.is_some() {
                self.open_item_casts(item);
            } else if let Err(why) = self.cast_from_item_now(item) {
                self.ui.toast(crate::lang::tr_ui(why).into_owned());
            }
            return;
        }
        if self.project.db.slot_of(item).is_some() {
            self.equip_item(item);
            return;
        }
        // Scrolls and spell books (the SRD's rule): a wizard copies the spell, another caster
        // whose list has it casts it once (in a fight it is aimed like Cast), anyone else can't.
        if let Some(spell) = self.project.db.item(item).map(|d| d.teaches.clone()).filter(|s| !s.is_empty()) {
            let consumable = self.project.db.item(item).is_some_and(|d| d.consumable);
            if self.read_scroll(&spell, consumable) && consumable {
                self.world.take_item(item, 1);
            }
            return;
        }
        // An injury or contact poison coats the weapon in hand.
        if self.coat_with(turns::Who::Player, item) {
            return;
        }
        // In a fight using an item is the action of the hero's turn (the Utilize action); a potion
        // (or antitoxin) is drunk as a Bonus Action (SRD 5.2.1, *Using a Potion*).
        let used = if self.project.db.item(item).is_some_and(drunk_as_bonus) { self.fight_bonus_item_use() } else { self.fight_item_use() };
        if let Err(why) = used {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
            return;
        }
        // Using the right key on a locked prop opens it.
        if let Some(i) = self.facing_entity() {
            if self.active_lock(i).is_some_and(|l| l.key == item) {
                if self.try_unlock(i, Some(item)) && self.loaded.entities[i].active {
                    self.try_open_container(i);
                }
                return;
            }
            // ... and using it on an opened one locks it again (also containers).
            if self.relockable(i).is_some_and(|l| l.key == item) && self.try_relock(i, Some(item)) {
                return;
            }
        }
        // Furniture is placed in front (in a home of the player's).
        if self.place_furniture(item) {
            return;
        }
        // Seeds are planted on the farm plot in front.
        if self.plant_on_facing(item, turns::Who::Player) {
            return;
        }
        // A healing item asks whom to heal while companions are around.
        if self.start_heal_pick(healing::HealSource::Item(item.to_string())) {
            return;
        }
        self.use_item_now(item);
    }

    /// Runs an item's own *on use* triggers.
    fn fire_item_use(&mut self, item: &str) -> bool {
        let actions = self.collect(&GameEvent::UseItem { item: item.to_string() }, &Source::Item(item.to_string()));
        let any = !actions.is_empty();
        for (a, ctx) in actions {
            self.runner.push(&[a], &ctx);
        }
        any
    }

    /// Uses an item on the player / the prop in front (its *UseItem* triggers).
    fn use_item_now(&mut self, item: &str) {
        let ev = GameEvent::UseItem { item: item.to_string() };
        // (Its animation on the hero when it does something.)
        let anim = self.project.db.item(item).map(|d| d.use_anim.clone()).unwrap_or_default();
        // A magic item's own effect (a potion's healing), then its triggers.
        let mut fired = self.use_magic_item(item, turns::Who::Player);
        if fired {
            self.animate_on(&anim, animations::AnimTarget::Player);
            self.fire_item_use(item);
            if self.project.db.item(item).is_some_and(|d| d.consumable) {
                self.world.take_item(item, 1);
            }
            return;
        }
        if let Some(i) = self.facing_entity() {
            fired = self.fire(ev.clone(), Source::Entity(self.loaded.entities[i].uid));
        }
        if !fired {
            fired = self.fire_item_use(item);
        }
        if !fired {
            self.ui.toast("Nothing happens.".into());
            return;
        }
        self.animate_on(&anim, animations::AnimTarget::Player);
        if self.project.db.item(item).is_some_and(|d| d.consumable) {
            self.world.take_item(item, 1);
        }
    }

    /// The characters' frame: `frame_dt` for those in a fight (their walks on screen), `wdt` the
    /// world's time for the others ([`crate::srd::combat::RoundClock`]: in a fight they stand
    /// still but for the six seconds each round gives them).
    fn update_entities(&mut self, frame_dt: f32, wdt: f32, frozen: bool) {
        let ts = self.ts();
        let look = self.frame_look();
        for i in 0..self.loaded.entities.len() {
            let e = &self.loaded.entities[i];
            let dt = if self.fight.is_some() && !self.fighting(e.uid) { wdt } else { frame_dt };
            if e.away && !frozen {
                // Indoors: only the clock brings it out.
                if dt > 0.0 {
                    let _t = crate::perf::span("schedule");
                    self.schedule_step(i, dt);
                }
                continue;
            }
            // (Away and frozen: inactive as well, so never moved either.)
            if !e.walks() {
                continue;
            }
            // Outside the fight while it has no world time to give: standing still.
            if dt <= 0.0 {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            if let Some(target) = e.body.move_target {
                // (A fight's walks go briskly: turns shouldn't wait for slow walkers.)
                let speed = if self.fighting(e.uid) { e.body.speed.max(FIGHT_WALK * ts) } else { e.body.speed.max(30.0) };
                let (pos, done) = step_towards(e.body.pos, target, speed * dt);
                let e = &mut self.loaded.entities[i];
                e.body.facing = Facing::from_vec(target.x - e.body.pos.x, target.y - e.body.pos.y)
                    .unwrap_or(e.body.facing);
                e.body.pos = pos;
                e.body.moving = !done;
                e.body.animate(dt);
                if done {
                    e.body.move_target = None;
                    e.home = pos;
                    self.persist(i);
                }
                continue;
            }
            // In a fight its turns move it (`turns/`); at the bottom of a chasm it only climbs out
            // (`chasms.rs`).
            if frozen || self.fighting(self.loaded.entities[i].uid) || self.loaded.entities[i].in_chasm.is_some() {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            // Characters drink a potion they carry when it's critical (and so on); not a party member, whose items
            // the player uses (0.44: a summoned creature still does by itself).
            if self.loaded.entities[i].companion.as_ref().is_none_or(|l| l.ai) {
                self.npc_use_items(i, dt);
            }
            // Slow / haste scale the time the character moves in; stunned ones stand still.
            let f = self.npc_speed_factor(i);
            if f <= 0.0 {
                self.loaded.entities[i].body.moving = false;
                continue;
            }
            let dt = dt * f;
            let t = crate::perf::span("chase");
            if self.companion_step(i, dt) || self.chase(i, dt, &look) {
                continue;
            }
            drop(t);
            let t = crate::perf::span("schedule");
            let sched = self.schedule_step(i, dt);
            drop(t);
            // At work (fishing, hammering...): stays where it is.
            if sched != Some(true) && self.activity_step(i, dt) {
                continue;
            }
            let t = crate::perf::span("patrol");
            match sched {
                Some(true) => continue,
                // At its stop: wander around it (or stand), patrol routes wait.
                Some(false) => {}
                None if self.patrol_step(i, dt) => continue,
                None => {}
            }
            drop(t);
            let _t = crate::perf::span("wander");
            let e = &self.loaded.entities[i];
            let radius = match e.behavior {
                Behavior::Wander { radius } => radius,
                Behavior::Chase { .. } => 3.0,
                Behavior::Static => continue,
            };
            let e = &mut self.loaded.entities[i];
            e.wander_timer -= dt;
            if e.wander_timer <= 0.0 {
                if e.wander_dir == Vec2::ZERO && rand::gen_range(0, 3) > 0 {
                    let dirs = [vec2(1., 0.), vec2(-1., 0.), vec2(0., 1.), vec2(0., -1.)];
                    e.wander_dir = dirs[rand::gen_range(0, 4)];
                    e.wander_timer = rand::gen_range(0.4, 1.4);
                } else {
                    e.wander_dir = Vec2::ZERO;
                    e.wander_timer = rand::gen_range(1.0, 3.0);
                }
            }
            if e.wander_dir == Vec2::ZERO {
                e.body.moving = false;
                continue;
            }
            let delta = e.wander_dir * e.body.speed * dt;
            let (home, body, uid) = (e.home, e.body.clone(), e.uid);
            let next = body.pos + delta;
            let within = next.distance(home) <= radius * ts || next.distance(home) < body.pos.distance(home);
            let new_pos = if within { self.try_move(&body, delta, Mover::Npc(uid), true) } else { body.pos };
            let e = &mut self.loaded.entities[i];
            if new_pos == e.body.pos {
                e.wander_dir = Vec2::ZERO; // bumped into something
            }
            e.body.facing = Facing::from_vec(delta.x, delta.y).unwrap_or(e.body.facing);
            e.body.pos = new_pos;
            e.body.moving = new_pos != body.pos;
            e.body.animate(dt);
        }
    }

    /// The player chose Quit in the pause menu (*Save and exit* first waits for a save asked
    /// for while a loaded game's map wasn't entered yet).
    pub fn wants_quit(&self) -> bool {
        self.menu.quit && self.save_waiting.is_none()
    }

    /// `talk=`: what E reaches now when nothing is right in front, `NAME@x,y:front|beside` (the
    /// definition id for one without a name; `-` = nobody).
    fn talk_status(&self) -> String {
        let ts = self.ts();
        self.talker_near().map_or("-".into(), |(i, ahead)| {
            let e = &self.loaded.entities[i];
            let who = if e.name.is_empty() { &e.def } else { &e.name };
            format!("{who}@{},{}:{}", (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor(), if ahead { "front" } else { "beside" })
        })
    }

    /// `moves=`: the placed characters here that move their own way instead of their
    /// definition's, `NAME:static|wander|chase@x,y` (tiles).
    fn moves_status(&self) -> Vec<String> {
        let ts = self.ts();
        let own: Vec<u32> = self.loaded.map.entities.iter().filter(|e| e.behavior.is_some()).map(|e| e.uid).collect();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && own.contains(&e.uid))
            .map(|e| {
                let how = match e.behavior {
                    Behavior::Static => "static",
                    Behavior::Wander { .. } => "wander",
                    Behavior::Chase { .. } => "chase",
                };
                let who = if e.name.is_empty() { &e.def } else { &e.name };
                format!("{who}:{how}@{},{}", (e.body.pos.x / ts).floor(), ((e.body.pos.y - 1.0) / ts).floor())
            })
            .collect()
    }

    /// `foes=`: the hostile characters on the map, `name:hp/max@x,y` (tiles; the definition id
    /// when unnamed), for scripted combat checks.
    fn foes_status(&self) -> Vec<String> {
        let ts = self.ts();
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active && e.hostile && e.max_hp > 0)
            .map(|e| {
                let t = crate::grid::feet_tile(e.body.pos, ts);
                format!("{}:{}/{}@{},{}", if e.name.is_empty() { &e.def } else { &e.name }, e.hp, e.max_hp, t.0, t.1)
            })
            .collect()
    }

    // ---------------------------------------------------------------- save / load

    fn sync_world(&mut self) {
        self.persist_patrols();
        self.world.current_map = self.loaded.map.name.clone();
        // On furniture, the spot it was used from (the furniture itself is solid).
        let pos = self.seat.as_ref().map_or(self.player.pos, |s| s.back);
        self.world.player_pos = (pos.x, pos.y);
        self.world.player_facing = self.player.facing;
        self.sync_spawners();
        self.road_sync();
    }

    /// Saves the game in `slot` and returns once its file is written (its thumbnail follows
    /// with the next frame drawn). Right after a load, before its map is entered (the fade), the
    /// save waits and is written as the map is entered ([`Game::save_waiting`]).
    pub fn save_game(&mut self, slot: &str) -> Result<()> {
        self.save_beside(slot)?;
        self.writer.wait();
        let mut failed = None;
        for done in self.writer.finished() {
            match done {
                writer::Done::Failed(e) => failed = Some(e),
                other => self.writer_said(other),
            }
        }
        failed.map_or(Ok(()), |e| Err(anyhow!(e)))
    }

    /// Saves the game in `slot`, its file written beside the frame (`writer.rs`): what the
    /// player's saves do (quick save, the menu's, *Save and quit*).
    pub(super) fn save_beside(&mut self, slot: &str) -> Result<()> {
        self.write_save(slot)?;
        self.slot = Some(slot.to_string());
        Ok(())
    }

    /// Whether a loaded game's map isn't entered yet (the fade after loading: the world's map
    /// and the hero's place are the save's, not yet the running game's).
    fn map_not_entered(&self) -> bool {
        self.loaded.map.name.is_empty()
    }

    /// Writes the save file of `slot` (the game keeps its own slot for *Save and quit*). Asked
    /// for while a loaded game's map isn't entered yet (a save taken then would name no map),
    /// it waits for that and is written then (`write_waiting_save`).
    fn write_save(&mut self, slot: &str) -> Result<()> {
        // (An event on the way too, to its last dialog: it isn't saved.)
        if self.runner.busy() || self.road_event_running() {
            return Err(anyhow!("can't save during an event"));
        }
        // (Fights aren't saved: the save waits for the end of the fight.)
        if self.fight.is_some() {
            return Err(anyhow!("can't save during a fight"));
        }
        if self.map_not_entered() {
            self.save_waiting = Some(slot.to_string());
            return Ok(());
        }
        self.sync_world();
        if self.hooked("save") {
            self.hook("save", crate::hooks::map([("slot", slot.into())]));
        }
        self.world.saved_at = menu::now_secs();
        let dir = self.project.saves_dir();
        let mut watch = crate::perf::Watch::start();
        let ron = self.world.to_ron()?;
        watch.step("save", "serialise", &format!("slot={slot} bytes={}", ron.len()));
        // (Written whole beside the frame, in order with its thumbnail; a failure is said when known.)
        self.writer.send(writer::Job::File { path: dir.join(format!("{slot}.ron")), bytes: ron.into_bytes(), what: format!("the save {slot}") });
        watch.step("save", "handed", &format!("slot={slot}"));
        self.request_thumbnail(slot);
        Ok(())
    }

    /// The slot of a save asked for while a loaded game's map isn't entered yet: written as
    /// soon as it is (`None` when no save waits).
    pub fn save_waiting(&self) -> Option<&str> {
        self.save_waiting.as_deref()
    }

    /// Writes the save asked for while a loaded game's map wasn't entered yet, now that it is.
    fn write_waiting_save(&mut self) {
        let Some(slot) = self.save_waiting.take() else { return };
        if let Err(e) = self.write_save(&slot) {
            eprintln!("[game] the save {slot} asked for while loading failed: {e:#}");
            self.ui.toast(format!("Save failed: {e}"));
        }
    }

    /// Takes what the writer finished: a save that could not be written is said (a toast and
    /// the log), a photo's place is kept for its line.
    fn writer_news(&mut self) {
        for done in self.writer.finished() {
            self.writer_said(done);
        }
    }

    fn writer_said(&mut self, done: writer::Done) {
        match done {
            writer::Done::Failed(e) => self.ui.toast(e),
            writer::Done::Photo(Ok(place)) => self.photo.last = place,
            writer::Done::Photo(Err(e)) => self.photo.last = format!("could not be saved ({e})"),
        }
    }

    /// Waits until the files handed to the writer are written (save games, thumbnails,
    /// photos): before the saves are read, and when the game ends (closing waits for a save in
    /// flight; dropping the game does too).
    pub fn finish_writes(&mut self) {
        self.writer.wait();
        self.writer_news();
    }

    /// Writes a due autosave once the game is calm: no event, cut-scene, dialog, fade or
    /// defeat in progress.
    fn update_autosave(&mut self) {
        if !self.autosave_pending || self.fight.is_some() || self.runner.busy() || self.ui.dialog_open() || self.game_over.is_some() || !matches!(self.fade, Fade::None) || self.on_title() || self.cutscene_active() {
            return;
        }
        // (A fight on the way won: it is saved once the way is clear, one autosave for both.)
        if self.road_fight_unsettled() {
            return;
        }
        self.autosave_pending = false;
        match self.write_save(AUTOSAVE) {
            Ok(()) => self.ui.toast("Autosaved".into()),
            Err(e) => {
                eprintln!("[game] autosave failed: {e:#}");
                self.ui.toast(format!("Autosave failed: {e}"));
            }
        }
    }

    /// For `status()`: "pending", "saved" (the file exists) or "none".
    fn autosave_status(&self) -> &'static str {
        // (What was handed to the writer is on disk first: the answer doesn't hang on its speed.)
        self.writer.wait();
        if self.autosave_pending {
            "pending"
        } else if crate::sys::exists(&self.project.saves_dir().join(format!("{AUTOSAVE}.ron"))) {
            "saved"
        } else {
            "none"
        }
    }

    /// Takes a loaded save's world over (a save, or `--load` at the start): the hero's derived
    /// state follows.
    fn adopt_world(&mut self, world: WorldState) {
        self.player.facing = world.player_facing;
        self.world = world;
        self.prepare_world();
        // (What the class adds to checks isn't saved: it follows from the class.)
        self.refresh_training();
        if self.world.player_hp.is_none_or(|hp| hp <= 0) {
            self.world.player_hp = Some(self.player_max_hp());
        }
    }

    pub fn load_game(&mut self, slot: &str) -> Result<()> {
        self.finish_writes();
        let s = crate::sys::read_to_string(&self.project.saves_dir().join(format!("{slot}.ron")))?;
        let world = WorldState::from_ron(&s)?;
        // The save's map first: if it can't be read, the running game stays as it is.
        let fresh = self.project.load_map(&world.current_map).with_context(|| format!("loading the save's map '{}'", world.current_map))?;
        self.slot = Some(slot.to_string());
        self.ui_hidden = false;
        self.reset_cutscene();
        let map = world.current_map.clone();
        let pos = vec2(world.player_pos.0, world.player_pos.1);
        self.adopt_world(world);
        self.runner.clear();
        // Events queued for the game left (a new game's map enter, its intro) don't run on the
        // loaded one: entering the save's map queues its own.
        self.pending_events.clear();
        self.reset_common_events();
        self.reset_roadside();
        self.reset_camera();
        self.scroll = None;
        self.travel = None;
        self.ui = Ui::default();
        self.inv = Default::default();
        // (A chasm's menu, a leap, a climb of the game left: the save's own come with its world.)
        self.chasms = Default::default();
        self.game_over = None;
        self.autosave_pending = false;
        self.clock_seen = None;
        self.combat.reset();
        // Rebuild the map from scratch so entity states from the save apply.
        self.cache.clear();
        self.cache.push_back(fresh);
        self.loaded.map.name.clear();
        self.resuming = true;
        // Loading wins over a fade-out or a "leave them behind?" question already running.
        self.leaving = None;
        self.leave_hold = 0.0;
        self.start_arrival(&map, &Arrival::Pos(pos));
        self.fade = Fade::Out { t: 0.0, map, arrival: Arrival::Pos(pos) };
        self.ui.toast("Game loaded".into());
        if self.hooked("load") {
            self.hook("load", crate::hooks::map([("slot", slot.into())]));
        }
        Ok(())
    }

    // ---------------------------------------------------------------- drawing

    /// The isometric view of the world: follows the player, its middle kept over the map
    /// (`render::iso`).
    pub(super) fn view(&self) -> render::iso::View {
        if let Some((v, at)) = self.frame_view.get() {
            return v.rescaled(at / ui_scale());
        }
        let ts = self.ts();
        let m = &self.loaded.map;
        if let Some((center, scale)) = self.photo_view() {
            // Photo mode: wherever the player moved it, at its zoom.
            return render::iso::View::new(center, scale);
        }
        let (mut focus, zoom) = self.camera_focus();
        let scale = self.view_scale() * zoom;
        if self.on_title() && self.title_drifts() {
            // The title screen slowly drifts over its map.
            let t = get_time() as f32;
            focus += vec2((t * 0.07).sin() * 12.0 * ts, (t * 0.05).cos() * 6.0 * ts);
        }
        let (mw, mh) = (m.width as f32 * ts, m.height as f32 * ts);
        let focus = vec2(focus.x.clamp(0.0, mw.max(0.0)), focus.y.clamp(0.0, mh.max(0.0)));
        render::iso::View::new(focus + self.shake_offset(), scale)
    }

    /// The camera of everything lying on the ground (the painted ground, flat decorations, the
    /// fight grid); `world_to_screen` / `screen_to_world` of it are those of the view.
    fn camera(&self) -> Camera2D {
        self.view().ground()
    }

    /// Runs `f` with the camera of something standing at `feet` (drawn upright: see
    /// `render::iso`; on a deck, on its top), then goes back to the ground camera.
    pub(super) fn upright<R>(&self, feet: Vec2, f: impl FnOnce() -> R) -> R {
        self.upright_from(feet, self.deck_height(feet) - self.sunk_at(feet), f)
    }

    /// [`Self::upright`] with its feet `h` world pixels up (a deck's top; below 0 a chasm's floor).
    fn upright_from<R>(&self, feet: Vec2, h: f32, f: impl FnOnce() -> R) -> R {
        let v = self.view();
        let cam = v.upright(feet);
        set_camera(&if h != 0.0 { Camera2D { target: cam.target + vec2(0.0, h * render::iso::HEIGHT), ..cam } } else { cam });
        let r = f();
        set_camera(&v.ground());
        r
    }

    /// Screen position of the center of a tile (used by automated play-throughs): on a deck, where
    /// its top shows it.
    pub fn tile_to_screen(&self, tx: f32, ty: f32) -> Vec2 {
        let ts = self.ts();
        let p = vec2((tx + 0.5) * ts, (ty + 0.5) * ts);
        self.camera().world_to_screen(p) - vec2(0.0, self.deck_px(p))
    }

    pub fn draw(&mut self) {
        // The world is drawn in the screen's own points (its passes' pictures at the screen's
        // resolution), the HUD and the windows after it at the interface's size.
        set_ui_scale(1.0);
        let full = self.full_window_open();
        self.ui.hold_toasts(full);
        self.light_here.set(None);
        // (The HUD's parts say again where they are as they are drawn; so do the scrolling texts.)
        *self.hud_seen.borrow_mut() = std::mem::take(&mut *self.hud_parts.borrow_mut());
        self.scrolls.begin_frame();
        // The view of this frame (kept until the next one: mouse picking and autoplay clicks
        // between frames see what is on the screen).
        self.frame_view.set(None);
        self.frame_view.set(Some((self.view(), ui_scale())));
        self.assets.models.begin_frame();
        // The game's figures are drawn live, in the world and its windows; under the black of a
        // map change's fade-in the first poses of a map's figures are spread over its frames.
        self.assets.models.set_live(true);
        self.assets.models.set_covered(self.fade_cover() >= COVERED);
        // (Renders into a texture: before any camera is set.)
        let t = crate::perf::span("draw_minimap_picture");
        self.prepare_minimap();
        drop(t);
        // Options › Accessibility: text size and high contrast, for everything drawn below.
        self.ui.text_scale = self.settings.text_scale();
        ui::set_contrast(self.settings.high_contrast);
        ui::set_text_scale(self.settings.text_scale());
        let ts = self.ts();
        let m = &self.loaded.map;
        let bg = m.background;
        clear_background(Color::from_rgba(bg[0], bg[1], bg[2], 255));

        let cam = self.camera();
        set_camera(&cam);
        let view = render::camera_view(&cam);

        let t = crate::perf::span("draw_ground");
        // Parallax layers behind the map (seen where nothing is painted and past its edge).
        render::parallax::draw(&self.assets, &m.parallax, false, view, get_time() as f32);
        // The painted ground is part of the scene, with what lies on it (drawn from here until the
        // scene is collected: `render::scene3d::flats_begin`).
        render::scene3d::ground(self.ground_draw.scene_ground(m, &self.project.db, &self.assets, view));
        render::scene3d::flats_begin();
        self.draw_decor_layer(crate::decor::DecorLayer::Flat, view);
        drop(t);
        // The map's border fades into the background (the isometric diamond's edge).
        render::iso::border_fade(m.width as f32 * ts, m.height as f32 * ts, ts, Color::from_rgba(bg[0], bg[1], bg[2], 255));
        // Fish shadows mark the fishing spots' water.
        let now = get_time() as f32;
        for z in m.zones.iter().filter(|z| matches!(z.kind, ZoneKind::FishingSpot { .. })) {
            let r = Rect::new(z.x as f32 * ts, z.y as f32 * ts, z.w as f32 * ts, z.h as f32 * ts);
            if r.overlaps(&view) {
                render::fish::draw_shadows(r, z.shape == crate::map::ZoneShape::Round, z.uid, now, ts);
            }
        }

        // Everything standing, in depth order (`render::iso::order`: by the feet, buildings and
        // other big footprints box to box), each drawn upright where its feet are; what flies
        // (arrows, flying spell sprites) by the ground under it, so a tree crown or a character in
        // front hides it. Flat props lie under everyone, with the Flat decorations.
        let iv = self.view();
        let big = ts * 1.25;
        let footprint = |feet: Vec2, hitbox: Option<[f32; 2]>| match hitbox {
            Some([w, h]) if w >= big || h >= big => render::iso::Footprint::at_feet(feet, w, h),
            _ => render::iso::Footprint::at_feet(feet, 0.0, 0.0),
        };
        // (Blocks are boxes whatever their size: a wall piece is ordered by its whole tile.)
        let block_print = |feet: Vec2, hitbox: [f32; 2]| render::iso::Footprint::at_feet(feet, hitbox[0], hitbox[1]);
        self.blocks_drawn.set((0, 0));
        // (Tall things reach far up the screen: look a few tiles beyond the ground in view.)
        let near = Rect::new(view.x - 6.0 * ts, view.y - 6.0 * ts, view.w + 8.0 * ts, view.h + 8.0 * ts);
        let t = crate::perf::span("draw_collect");
        let mut flats: Vec<(f32, usize)> = Vec::new();
        // (What, where its upright camera stands, its footprint.)
        let mut items: Vec<(Drawn, Vec2, render::iso::Footprint)> = Vec::new();
        // (A defeated character's body too, while it is drawn: `bodies.rs`.)
        for (i, e) in self.loaded.entities.iter().enumerate().filter(|(_, e)| e.active || e.fall.is_some() || self.held_figure(e)) {
            let p = e.body.pos;
            if !near.contains(p) {
                continue;
            }
            if e.flat {
                flats.push((p.y, i));
                continue;
            }
            // (The pointer asks the same: what is drawn in front is what it finds.)
            items.push((Drawn::Entity(i), p, self.entity_print(i)));
        }
        if !self.photo.hide_player || !self.photo_on() {
            let p = self.player.pos;
            items.push((Drawn::Player, p, footprint(vec2(p.x, self.player_sort_y()), None)));
        }
        // (What flies: in depth order by the ground point under it.)
        for (k, p) in self.projectiles.iter().enumerate() {
            let g = p.ground_point();
            items.push((Drawn::Projectile(k), g, footprint(g, None)));
        }
        for (k, g) in self.flying_fx() {
            items.push((Drawn::Fly(k), g, footprint(g, None)));
        }
        // Decorations sorted with everyone (those near the screen); flat ones lie on the ground.
        let dm = &self.loaded.map;
        for i in self.loaded.decor_index.near(near.x, near.y, near.w, near.h, crate::decor::REACH) {
            let d = &dm.decor[i as usize];
            if d.layer != crate::decor::DecorLayer::Sorted || self.decor_flat(i as usize) {
                continue;
            }
            let feet = vec2(d.x as f32, d.y as f32);
            let prop = dm.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id));
            let hitbox = prop.map(|p| if p.turns() { p.hitbox_facing(d.facing()) } else { p.hitbox });
            let print = match (prop, hitbox) {
                (Some(p), Some(hb)) if p.block > 0.0 => block_print(feet, hb),
                // (A building placed mirrored is boxed as it is drawn: width and depth swapped about its middle.)
                (Some(p), Some(_)) if d.flip && p.building.is_some() && self.loaded.decor_looks.get(d.def as usize).is_some() => {
                    let r = self.loaded.decor_looks[d.def as usize].rect_at(d);
                    footprint(vec2(r.0 + r.2 / 2.0, r.1 + r.3), Some([r.2, r.3]))
                }
                _ => footprint(feet, hitbox),
            };
            // (A round room stands as its sectors, each in the order by its own piece of wall.)
            if let Some(sectors) = self.room_sectors(i as usize) {
                for (k, r) in sectors.into_iter().enumerate() {
                    let at = vec2(r.center().x, r.bottom());
                    items.push((Drawn::Sector(i as usize, k), at, render::iso::Footprint::at_feet(at, r.w, r.h)));
                }
                continue;
            }
            // (A roof alone covers what stands under it.)
            let print = print.raised(prop.map_or(0.0, |p| p.raised_by()));
            items.push((Drawn::Decor(i as usize), feet, print));
        }
        drop(t);
        let t = crate::perf::span("draw_flat");
        flats.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in flats {
            self.draw_entity(i, get_time() as f32);
        }
        drop(t);
        let t = crate::perf::span("draw_shadows");
        // (Inside a building no sun casts: the patches under what stands keep their strength.)
        render::scene3d::set_indoors(self.indoors());
        // Soft shadows under the figures, on the ground under everything standing (in three
        // dimensions with the sun's shadows the figures cast their own, and these stay faint).
        set_camera(&self.camera());
        let share = render::scene3d::contact_share();
        for (drawn, _, _) in items.iter() {
            let (pos, hitbox) = match *drawn {
                Drawn::Player if !self.on_title() => (self.player.pos, self.player.hitbox),
                Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Character => (self.loaded.entities[i].body.pos, self.loaded.entities[i].body.hitbox),
                _ => continue,
            };
            // (On a deck its shadow would lie on the water under it: the sun's falls on the deck.)
            if self.deck_height(pos) > 0.0 {
                continue;
            }
            // (A body fading away takes its shadow with it.)
            let alpha = if let Drawn::Entity(i) = *drawn { self.body_shadow(&self.loaded.entities[i]) } else { 1.0 };
            render::iso::blob_shadow(pos - vec2(0.0, hitbox.y * 0.45), hitbox.x.max(ts * 0.5) * 0.85, FIGURE_SHADOW * alpha * share);
        }
        // The ground shadows of props: under 3D ones and blocks a soft patch where they stand (not
        // under those that cast no shadow, `PropDef::shadow`), under everything standing.
        let db = &self.project.db;
        let prop_of = |drawn: &Drawn| -> Option<(&crate::defs::PropDef, usize, Facing, f32, bool)> {
            match *drawn {
                Drawn::Decor(i) => {
                    let d = &self.loaded.map.decor[i];
                    let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id))?;
                    Some((p, d.state_index(), d.facing(), d.angle_for(p), d.flip))
                }
                Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => {
                    let e = &self.loaded.entities[i];
                    Some((db.prop(&e.def)?, e.state, e.body.facing, e.body.turned, false))
                }
                _ => None,
            }
        };
        for (drawn, feet, _) in &items {
            // (Not under what stands on a deck: it would lie on the ground under the deck.)
            if self.drawn_lift(*drawn, *feet) > 0.0 {
                continue;
            }
            if let Some((p, state, facing, angle, _)) = prop_of(drawn) {
                self.assets.draw_prop_contact(p, state, facing, angle, *feet, 1.0);
            }
            // (Items on the ground drawn from their 3D models too.)
            if let Drawn::Entity(i) = *drawn {
                let e = &self.loaded.entities[i];
                if let Some(d) = (e.kind == EntityKind::Item && !self.pile_waits(e.uid)).then(|| db.item(&e.def)).flatten() {
                    self.assets.draw_item_contact(db, d, e.body.facing, *feet, 1.0);
                }
            }
        }
        drop(t);
        let t = crate::perf::span("draw_sort");
        let prints: Vec<render::iso::Footprint> = items.iter().map(|it| it.2).collect();
        // What stands on something is drawn right after it (a window whose feet are its wall
        // piece's: by their footprints alone either may come first).
        let on = self.supports(&items);
        let order = render::iso::after_holders(&render::iso::order(&prints, 0.5), &on.iter().map(|s| s.map(|s| s.under)).collect::<Vec<_>>());
        drop(t);
        let t = crate::perf::span("draw_cover");
        let covered = self.update_cover(&items, &iv);
        // What stands on something follows it: on the stub of a block cut down in front of the
        // hero (drawn that much lower), as see-through as a prop fading over them. What lies on a
        // block's face goes with it instead: not drawn while it is cut.
        let cuts = self.block_cuts(&items);
        let mut on_top = Vec::new();
        let mut gone = Vec::new();
        let follow: Vec<Option<(f32, f32)>> = (0..items.len())
            .map(|k| {
                let Some(Support { under: s, face }) = on[k] else { return Some((covered[k], 0.0)) };
                let below = self.drawn_prop(items[s].0);
                let cut = below.is_some_and(|(p, ..)| p.block > 0.0) && cuts[s];
                let drop = below.filter(|_| cut && !face).map_or(0.0, |(p, ..)| p.block - p.block.min(render::iso::STUB));
                let alpha = covered[k].min(covered[s]);
                if cut || alpha < 1.0 {
                    let (what, under) = (self.drawn_prop(items[k].0).map_or("?", |(p, ..)| p.id.as_str()), below.map_or("?", |(p, ..)| p.id.as_str()));
                    let at = self.tile_of(items[k].1);
                    let how = if cut && face { "hidden".to_string() } else if cut { "stub".to_string() } else { format!("{alpha:.2}") };
                    on_top.push(format!("{what}@{},{}>{under}:{how}", at.0, at.1));
                }
                if cut && face {
                    if let Drawn::Entity(i) = items[k].0 {
                        gone.push(i);
                    }
                    return None;
                }
                Some((alpha, drop * render::iso::HEIGHT))
            })
            .collect();
        *self.on_top.borrow_mut() = on_top;
        *self.gone_with_walls.borrow_mut() = gone;
        drop(t);
        let standing = crate::perf::span("draw_standing");
        let t = get_time() as f32;
        // What stands is collected and drawn as a scene, with what is drawn flat among it (the
        // poses' material: a figure in a bed; the hit flash).
        render::scene3d::flats_end();
        let premul = self.assets.models.premultiplied_material();
        let mut kept = vec![(&premul, gfx::scene::Look::Premultiplied)];
        if let Some(white) = self.white_material() {
            kept.push((white, gfx::scene::Look::Silhouette));
        }
        render::scene3d::begin(iv, &kept);
        // What the pointer is on (or a fight's cursor) is outlined by the scene.
        let outline_now = self.outline_target();
        for k in order {
            let (drawn, anchor, _) = items[k];
            let Some((alpha, drop)) = follow[k] else { continue };
            let base = iv.upright(anchor);
            let base = if drop > 0.0 { Camera2D { target: base.target - vec2(0.0, drop), ..base } } else { base };
            set_camera(&base);
            render::scene3d::set_anchor(anchor);
            // On a pier's deck, a bridge: drawn standing on its top.
            render::scene3d::raise(self.drawn_lift(drawn, anchor));
            if let Some((_, kind)) = outline_now.filter(|(who, _)| match drawn {
                Drawn::Entity(i) => *who == Some(i),
                Drawn::Player => who.is_none(),
                _ => false,
            }) {
                render::scene3d::outline(skin::outline(kind));
            }
            if prop_of(&drawn).is_some_and(|(p, ..)| !p.shadow) {
                render::scene3d::casts_no_shadow();
            }
            self.cover_alpha.set(alpha);
            let idx = match drawn {
                Drawn::Projectile(k) => {
                    self.draw_projectile(k);
                    continue;
                }
                Drawn::Fly(k) => {
                    self.draw_one_fx(k);
                    continue;
                }
                Drawn::Sector(i, s) => {
                    self.draw_sector(i, s, cuts[k]);
                    continue;
                }
                Drawn::Decor(i) => {
                    let (m, db) = (&self.loaded.map, &self.project.db);
                    let d = &m.decor[i];
                    match m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| p.block > 0.0) {
                        Some(p) => {
                            let facing = if p.turns() { d.facing() } else { Facing::Down };
                            self.draw_block(p, d.state_index(), facing, vec2(d.x as f32, d.y as f32), WHITE, cuts[k]);
                            set_camera(&base);
                        }
                        None => self.draw_decor_lit(i),
                    }
                    continue;
                }
                Drawn::Player => None,
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    if let Some(p) = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten().filter(|p| p.block > 0.0) {
                        self.draw_block(p, e.state, e.body.facing, e.body.pos, WHITE, cuts[k]);
                        set_camera(&base);
                        continue;
                    }
                    Some(i)
                }
            };
            // A walker jumping on a move route: drawn higher (the camera shifted for it alone).
            let hop = self.route_hop(idx.map_or(routes::Walker::Player, |i| self.entity_walker(i)));
            if hop > 0.0 {
                set_camera(&Camera2D { target: base.target + vec2(0.0, hop), ..base });
            }
            match idx {
                None if self.on_title() => {}
                None => {
                    // Blink while invulnerable after being hit (not falling, nor while a menu holds
                    // the world: it would hold the hero unseen).
                    if self.combat.ran && self.combat.invuln > 0.0 && (self.combat.invuln * 12.0) as i32 % 2 == 0 && self.player_fall.is_none() {
                        continue;
                    }
                    // (The hero's cloth swings on from frame to frame.)
                    let _who = render::sway::owner(PLAYER_SWAY);
                    let anim = self.player_anim();
                    let mut tint = Self::effect_tint(&self.world.effects).unwrap_or(WHITE);
                    tint.a *= Self::effect_alpha(&self.world.effects);
                    let gear = self.player_gear();
                    // Fallen: its `die` clip, else (prone or unconscious) on its side; defeated
                    // without the clip it stands as before.
                    let lying = !self.world.effects.is_empty() && crate::srd::conditions::rules(&self.world.effects).lying;
                    // (Held standing until the blow that fells the hero lands: `shown.rs`; prone, they keep hold of what is in their hands.)
                    let holds = self.game_over.is_none() && bodies::holds_lying(&self.world.effects, self.hp());
                    let held = self.held(turns::Who::Player);
                    // (Standing up again: the fall played back, `bodies.rs`.)
                    let fallen = |a: &crate::defs::Appearance| !held && self.player_fall_t().is_some_and(|t| self.draw_fallen(a, gear.clone(), holds, self.player.facing, t, self.player.pos, tint, lying));
                    let drawn = self.draw_seated_player(tint) || self.player_appearance().is_some_and(|a| fallen(&a)) || self.player_appearance().is_some_and(|a| self.draw_character_turned(&a, &gear, (self.player.facing, anim), self.walk_turn(&self.player, anim), self.player.pos, tint));
                    if !drawn {
                        let r = self.player.rect();
                        draw_rectangle(r.x, r.y - ts * 0.5, r.w, r.h + ts * 0.5, YELLOW);
                    }
                    // Just hit in a fight: the white flash over the hero, as over a character; an animation's flash: the
                    // hero shines in its colour.
                    let hit = (self.combat.flash > 0.0 && self.player_fall.is_none()).then(|| Color::new(1.0, 1.0, 1.0, (self.combat.flash / juice::HIT_FLASH).min(1.0) * 0.85));
                    if let Some(c) = hit.or_else(|| self.tint_flash_of(animations::AnimTarget::Player)).filter(|_| drawn) {
                        self.draw_white(|| {
                            if let Some(a) = self.player_appearance() {
                                self.draw_character_turned(&a, &gear, (self.player.facing, anim), self.walk_turn(&self.player, anim), self.player.pos, c);
                            }
                        });
                    }
                }
                Some(i) => {
                    let _who = render::sway::owner(self.loaded.entities[i].uid as u64);
                    self.draw_entity(i, t)
                }
            }
        }

        // Darkness (map, time of day, cut-scene dimming), then the weather's tint on top.
        let mut dark = self.scene_ambient(render::lighting::ambient(self.loaded.map.lighting, self.world.hour));
        // A hero with darkvision sees dark places as dim ones (not during a cut-scene's dimming); a member walked alone
        // with its own (`walking.rs`).
        if self.actor_darkvision() > 0 && !self.scene_dimmed() {
            dark = render::lighting::darkvision(dark);
        }
        let scene_light = self.weather_ambient(dark);
        // Lights show only where it is dark: weather alone (by day) just tints the scene.
        let lights = if scene_light.is_some() && dark.is_some() { self.lights() } else { Vec::new() };
        // Inside a building: the daylight through the windows and the rooms it fills, and the
        // nearest lights that cast (`render::interior`).
        let inside = self.indoors().then(|| self.indoor_light());
        if render::scene3d::capturing() {
            // (The lamps light the scene's surfaces from their sides: `scene3d::lamps`; inside, over
            // the light of the hero's room.)
            if let Some(ambient) = scene_light {
                let base = match (&inside, self.scene_dimmed()) {
                    (Some(i), false) => if self.actor_darkvision() > 0 { render::lighting::darkvision(Some(i.fill)).unwrap_or(i.fill) } else { i.fill },
                    _ => ambient,
                };
                render::scene3d::lamps(base, &lights, ts, get_time());
            }
            if let Some(i) = &inside {
                let casters = if render::scene3d::casts() && !self.on_title() { render::interior::casters(self.player.pos, &self.standing_lamps(), &self.windows(), &i.patches, self.world.hour) } else { Vec::new() };
                render::scene3d::indoor(i.patches.clone(), casters);
            }
            let mut sky = render::scene3d::Sky::of(self.loaded.map.lighting, self.world.hour, self.project.config.shadow_softness);
            // (Rings on the water where it rains.)
            let w = self.weather();
            if w.active() && w.kind == crate::map::WeatherKind::Rain && sky.outdoor {
                sky.rain = w.intensity;
            }
            sky.wind = self.wind();
            render::scene3d::finish(&self.assets, sky);
        }
        drop(standing);
        let t = crate::perf::span("draw_overlays");
        self.cover_alpha.set(1.0);
        set_camera(&cam);
        // (Its parts timed one by one: `RUSTPG_PERF`'s `overlay_*`.)
        let part = crate::perf::span("overlay_combat");
        self.draw_combat_world();
        self.draw_areas();
        self.draw_detected();
        self.draw_fight_world();
        drop(part);
        let part = crate::perf::span("overlay_emotes");
        self.draw_emotes();
        drop(part);
        let part = crate::perf::span("overlay_activities");
        self.draw_gather();
        self.draw_activities();
        drop(part);
        let part = crate::perf::span("overlay_fx");
        self.draw_fx();
        self.draw_animations();
        drop(part);
        if !self.on_title() {
            let part = crate::perf::span("overlay_mouse");
            self.draw_mouse_world();
            self.draw_traps();
            drop(part);
        }

        let part = crate::perf::span("overlay_decor");
        self.draw_decor_layer(crate::decor::DecorLayer::Above, view);
        drop(part);
        // Parallax layers over the map (cloud shadows, mist), lit like the rest of the scene.
        let part = crate::perf::span("overlay_parallax");
        render::parallax::draw(&self.assets, &m.parallax, true, view, get_time() as f32);
        drop(part);

        drop(t);
        let t = crate::perf::span("draw_lights");
        if let Some(ambient) = scene_light {
            let panes = if dark.is_some() { self.window_panes() } else { Vec::new() };
            let (fills, patches) = inside.as_ref().map_or((&[][..], &[][..]), |i| (&i.fills[..], &i.patches[..]));
            self.light_pass.get_or_insert_with(render::lighting::LightPass::new).draw_indoors(&cam, ambient, fills, patches, &lights, &panes, ts, get_time());
            // The lamps' streaks on the water, after the light map: the night doesn't dim them.
            render::scene3d::draw_glow();
            set_camera(&cam);
        }
        drop(t);
        let t = crate::perf::span("draw_weather");
        // Rain, snow, fog over the lit scene (and in save thumbnails).
        self.draw_weather(view, scene_light);
        drop(t);
        // `RUSTPG_PERF`: the world's deferred drawing goes to the card under a span of its own; the
        // grade's screen copy would send it otherwise and be charged for it. (Off, the copy sends
        // it as before: no frame does anything more.)
        if crate::perf::on() {
            let _t = crate::perf::span("draw_submit");
            gfx::flush();
        }
        // The colour grade and the vignette over the world (saves' thumbnails and photos too).
        let t = crate::perf::span("draw_grade");
        self.grade.apply();
        set_camera(&cam);
        drop(t);
        // A save's thumbnail: the world as it is now, before overlays, HUD and menus.
        self.capture_thumbnail();
        if self.photo_on() {
            // Photo mode: the picture is the world alone; only the hint bar goes over it.
            self.capture_photo();
            self.interface_on();
            set_default_camera();
            self.draw_photo_hint();
            return;
        }

        if self.debug {
            self.draw_debug(view);
        }

        // The outline round what the pointer is on, over the finished world (the night and the
        // grade don't dim it; not in a save's picture nor a photo), in the scene's own pixels.
        set_default_camera();
        render::scene3d::draw_outline();
        if !self.on_title() {
            self.draw_door_outline();
        }
        self.interface_on();
        set_default_camera();
        let _hud = crate::perf::span("draw_hud");
        if !self.on_title() {
            self.draw_lock_popup();
            self.draw_barks(&cam);
            self.draw_quest_markers(&cam);
            self.draw_offer_marks(&cam);
            self.draw_damage_numbers(&cam);
        }
        // Picture layers: above the map, below the HUD (and under fades); the screen tint over
        // both, then a flash and the fade cover.
        self.draw_pictures(&cam);
        self.draw_screen_tint();
        self.draw_screen_cover();
        let alpha = self.fade_cover();
        // (The HUD goes under a map change's black, fading out and in with it.)
        let under = self.hud_under_fade();
        if under {
            self.draw_hud_layer();
        }
        if alpha > 0.0 {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0., 0., 0., alpha));
            self.draw_loading_sign(alpha);
        }
        self.draw_hurt_flash();
        self.draw_blinded();
        if !self.on_title() {
            if !under {
                self.draw_hud_layer();
            }
            self.draw_fight_hud(&cam);
            // (Under the windows an event on the way opens: a merchant's shop.)
            self.draw_travel();
            self.draw_minigame();
            self.draw_sleep();
            if self.formation_win_open() {
                self.draw_formation_window();
            } else if self.companion_win_open() {
                self.draw_companion_window();
            } else if self.crafting_open() {
                self.draw_crafting_ui();
            } else if self.shop_open() {
                self.draw_shop_ui();
            } else if self.journal_open() {
                self.draw_journal();
            } else if !self.heal_picking() && !self.order_menu_open() {
                // (While choosing whom to heal, the window steps aside for the map.)
                self.draw_window_frame();
                if self.skills_open() {
                    self.draw_skills_ui();
                } else {
                    self.draw_inventory_ui();
                }
            }
            self.draw_world_map();
            self.draw_heal_pick();
            self.draw_order_menu();
            self.draw_lock_menu();
            self.draw_chasm_menu();
        }
        if !self.on_title() {
            self.draw_aim_cursor();
        }
        self.draw_cutscene_bars();
        self.draw_fps();
        self.draw_image();
        self.draw_captions();
        // (One stack at the top middle: shown timers, "Achievement unlocked", then the toasts.)
        for r in self.ui.draw_toasts(self.toasts_top()) {
            self.hud_part(r);
        }
        // (Over the toasts: a level-up's "Level 5!" would cover its title.)
        if !self.on_title() {
            self.draw_levelup();
        }
        self.ui.draw_dialog();
        self.draw_dialog_portrait();
        for (id, r) in &self.ui.icon_spots {
            if let Some(d) = self.project.db.item(id) {
                self.assets.draw_icon_in(&d.icon, *r, WHITE);
            }
        }
        self.draw_game_over();
        if self.creator.is_some() {
            self.draw_creator();
        } else if self.party_builder.is_some() {
            self.draw_party_builder();
        } else {
            self.draw_menu();
        }
        self.draw_scroll_text();
        self.draw_script_window();
        self.draw_input_box();
        self.draw_rest();
        self.draw_achievement_toasts();
        self.draw_console();
        if self.debug {
            let p = self.player.pos / ts;
            draw_text(
                format!("{}  tile {:.0},{:.0}  fps {}", self.loaded.map.name, p.x.floor(), p.y.floor(), get_fps()),
                8.0,
                screen_height() - 8.0,
                20.0,
                WHITE,
            );
        }
    }

    /// Draws entity `i` (its index of this frame).
    /// The see-through cover: props and decorations in front of the hero, a companion or a
    /// hostile character near the hero, covering them as drawn, fade to [`COVER_ALPHA`] while they
    /// do and back afterwards; so do those hiding most of someone to talk to near the hero (a
    /// quest giver behind a market stall), buildings and the counter they keep aside. Returns each
    /// item's alpha this frame.
    fn update_cover(&self, items: &[(Drawn, Vec2, render::iso::Footprint)], iv: &render::iso::View) -> Vec<f32> {
        let ts = self.ts();
        let db = &self.project.db;
        let u = iv.upright_scale();
        let on_screen = |feet: Vec2, r: Rect| {
            let s = iv.to_screen(feet);
            Rect::new(s.x + (r.x - feet.x) * u, s.y + (r.y - feet.y) * u, r.w * u, r.h * u)
        };
        // Who must stay visible: their body on the screen (on a deck, that much higher).
        let body = |feet: Vec2| {
            let r = on_screen(feet, Rect::new(feet.x - ts * 0.3, feet.y - ts * 1.3, ts * 0.6, ts * 1.3));
            Rect { y: r.y - self.deck_px(feet), ..r }
        };
        // (Foes near the one walked: a member walked alone, else the hero.)
        let hero = self.walked_body().pos;
        let near = ts * 12.0;
        // (Whether each is falling or lying: then in three dimensions its pose's own box is asked.)
        let watched: Vec<(Rect, Vec2, bool)> = items
            .iter()
            .filter_map(|(drawn, at, _)| match *drawn {
                Drawn::Player if !self.on_title() => Some((body(*at), *at, self.player_fall.is_some())),
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    // (A body falling near the hero too: its fall is seen through the trees.)
                    let falling = !e.active && e.fall.is_some() && e.body.pos.distance(hero) < near;
                    let shown = e.kind == EntityKind::Character && (e.companion.is_some() || (e.hostile && e.hp > 0 && e.body.pos.distance(hero) < near) || self.fighting(e.uid) || falling);
                    shown.then(|| (body(e.body.pos), e.body.pos, e.fall.is_some()))
                }
                _ => None,
            })
            .collect();
        // What covers a figure is asked of what is drawn: its model's triangles or its picture's
        // pixels nearer the camera than the figure (the body above, as tall as it stands in the
        // world).
        let tall = ts * 1.3 / render::model::ELEVATION.to_radians().cos();
        // (A body falling or lying, as it was drawn last frame: someone in a bed is drawn on their back.)
        let bodies: Vec<render::scene3d::Body> = watched
            .iter()
            .map(|(_, at, fallen)| {
                let pose = render::scene3d::drawn_figure(*at).filter(|(_, lying)| *fallen || *lying).map(|(b, _)| b);
                render::scene3d::Body { pose, lift: self.deck_height(*at), ..render::scene3d::Body::standing(*at, ts * 0.6, tall) }
            })
            .collect();
        // Who else is there to talk to (whether they have something to say is asked last: `talker`).
        let quiet = self.on_title() || self.fight.is_some();
        let others: Vec<(usize, Rect, render::scene3d::Body)> = items
            .iter()
            .filter_map(|(drawn, ..)| match *drawn {
                Drawn::Entity(i) if !quiet => {
                    let e = &self.loaded.entities[i];
                    let there = e.active && e.kind == EntityKind::Character && e.companion.is_none() && !e.hostile && e.npc_seat.is_none() && e.body.pos.distance(hero) < near;
                    there.then(|| (i, body(e.body.pos), render::scene3d::Body { lift: self.deck_height(e.body.pos), ..render::scene3d::Body::standing(e.body.pos, ts * 0.6, tall) }))
                }
                _ => None,
            })
            .collect();
        let key = |d: Drawn| match d {
            Drawn::Decor(i) => Some((0u8, i)),
            Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => Some((1u8, i)),
            _ => None,
        };
        let mut want: std::collections::HashMap<(u8, usize), bool> = std::collections::HashMap::new();
        let mut for_talkers = self.cover_talkers.borrow_mut();
        for (drawn, _, _) in items {
            let Some(id) = key(*drawn) else { continue };
            let (prop, state, facing, angle, feet, flip) = match *drawn {
                Drawn::Decor(i) => {
                    let d = &self.loaded.map.decor[i];
                    let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id));
                    (p, d.state_index(), d.facing(), p.map_or(0.0, |p| d.angle_for(p)), vec2(d.x as f32, d.y as f32), d.flip)
                }
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    (db.prop(&e.def), e.state, e.body.facing, e.body.turned, e.body.pos, false)
                }
                _ => continue,
            };
            // (Walls are cut down instead; flat things lie under everyone.)
            let Some(p) = prop.filter(|p| p.block <= 0.0 && !p.flat) else { continue };
            // (Where it is really drawn: a 3D prop reaches beyond its hitbox, over who stands
            // behind its front, e.g. a market stall's awning over the tiles behind its counter.)
            // (On a deck: drawn that much higher, so asked with the bodies that much lower.)
            let lift = self.drawn_lift(*drawn, feet);
            let r = on_screen(feet, self.assets.prop_drawn_rect(p, state, facing, angle, feet, flip, ts));
            let r = if lift > 0.0 { Rect { y: r.y - lift * render::iso::HEIGHT * u, ..r } } else { r };
            let lowered = |b: &render::scene3d::Body| render::scene3d::Body { lift: b.lift - lift, pose: b.pose.map(|(lo, hi)| (lo - Vec3::Y * lift, hi - Vec3::Y * lift)), ..*b };
            let covers = watched.iter().zip(&bodies).any(|((b, ..), body)| (body.pose.is_some() || r.overlaps(b)) && self.assets.prop_cover(p, state, facing, angle, feet, flip, &lowered(body)) > 0.15);
            let hides_talker = !covers
                && p.building.is_none()
                && others.iter().any(|(who, b, body)| {
                    r.overlaps(b)
                        && self.assets.prop_cover(p, state, facing, angle, feet, flip, &lowered(body)) > COVER_TALKER
                        && self.talker(*who)
                        && !(id.0 == 1 && self.counter_keeper(id.1, 2) == Some(*who))
                });
            if covers {
                for_talkers.remove(&id);
            } else if hides_talker {
                for_talkers.insert(id);
            }
            want.insert(id, covers || hides_talker);
        }
        let step = get_frame_time().min(0.1) / COVER_FADE;
        let mut cover = self.cover.borrow_mut();
        for (id, covers) in &want {
            let a = cover.get(id).copied().unwrap_or(1.0);
            let a = if *covers { (a - step).max(COVER_ALPHA) } else { (a + step).min(1.0) };
            if a < 1.0 {
                cover.insert(*id, a);
            } else {
                cover.remove(id);
            }
        }
        cover.retain(|id, _| want.contains_key(id));
        for_talkers.retain(|id| cover.contains_key(id));
        items.iter().map(|(drawn, _, _)| key(*drawn).and_then(|id| cover.get(&id).copied()).unwrap_or(1.0)).collect()
    }

    /// `cover=N[def@x,y|…]`: how many props and decorations are see-through now, and which
    /// (their definitions and tiles, sorted; nothing in brackets when none).
    fn cover_status(&self) -> String {
        let on = self.on_top.borrow();
        let ts = self.ts();
        let mut faded: Vec<String> = self
            .cover
            .borrow()
            .keys()
            .filter_map(|&(kind, i)| {
                let (def, feet) = if kind == 0 {
                    let d = self.loaded.map.decor.get(i)?;
                    (self.loaded.map.decor_defs.get(d.def as usize)?.as_str(), vec2(d.x as f32, d.y as f32))
                } else {
                    let e = self.loaded.entities.get(i)?;
                    (e.def.as_str(), e.body.pos)
                };
                let (x, y) = crate::grid::feet_tile(feet, ts);
                Some(format!("{def}@{x},{y}"))
            })
            .collect();
        faded.sort();
        let named = if faded.is_empty() { String::new() } else { format!("[{}]", faded.join("|")) };
        format!("cover={}{named} on_top={}", faded.len(), if on.is_empty() { "-".to_string() } else { on.join("|") })
    }

    fn draw_entity(&self, i: usize, t: f32) {
        let ts = self.ts();
        let db = &self.project.db;
        let e = &self.loaded.entities[i];
        let mut tint = Self::effect_tint(&e.effects).unwrap_or(WHITE);
        tint.a *= Self::effect_alpha(&e.effects);
        // A foe the hero can't see in a fight (darkness, fog): drawn faded.
        if self.fight.is_some() && e.kind == EntityKind::Character && e.active && self.unseen_foe(e.uid) {
            tint.a *= 0.35;
        }
        let lying = !e.effects.is_empty() && crate::srd::conditions::rules(&e.effects).lying;
        let drawn = match e.kind {
            EntityKind::Prop => db.prop(&e.def).is_some_and(|d| {
                let ok = self.assets.draw_prop(db, d, e.state, e.body.facing, e.body.turned, e.body.pos, false, Color { a: self.cover_alpha.get(), ..WHITE });
                if ok {
                    self.assets.draw_lit_windows(d, e.body.facing, e.body.pos, false, self.windows_strength(lights::WindowsOf::Entity(e.uid)), self.cover_alpha.get());
                }
                if e.planted.is_some() {
                    self.draw_crop(i);
                }
                ok
            }),
            // Held standing until the blow that fells it lands (`shown.rs`).
            EntityKind::Character if self.held_figure(e) => self.draw_character_entity(i, tint),
            // A defeated character's body (`bodies.rs`).
            EntityKind::Character if !e.active => self.draw_body(e, tint),
            EntityKind::Character if e.companion.as_ref().is_some_and(|l| l.down.is_some()) => self.draw_downed(e),
            // Lying (prone, unconscious) or down at 0 HP in a fight (a troll regenerating): its
            // `die` clip, else (lying) its standing pose on its side.
            EntityKind::Character if lying || (e.fall.is_some() && self.die_len(&e.appearance).is_some()) => {
                let gear = self.character_gear(&e.equipment, &e.carrying, None);
                self.draw_fallen(&e.appearance, gear, bodies::holds_lying(&e.effects, e.hp), e.body.facing, e.fall.map_or(0.0, |f| f.t), e.body.pos, tint, true)
            }
            // Standing up again: its fall played back (`bodies.rs`), holding what it held.
            EntityKind::Character if self.rise_t(e).is_some() => {
                let gear = self.character_gear(&e.equipment, &e.carrying, None);
                self.rise_t(e).is_some_and(|t| self.draw_fallen(&e.appearance, gear, true, e.body.facing, t, e.body.pos, tint, false))
            }
            EntityKind::Character => {
                let ok = self.draw_character_entity(i, tint);
                // Just hit: the white flash over it.
                if ok && e.flash > 0.0 {
                    let a = (e.flash / juice::HIT_FLASH).min(1.0) * 0.85;
                    self.draw_white(|| {
                        self.draw_character_entity(i, Color::new(1.0, 1.0, 1.0, a));
                    });
                }
                // An animation's flash: the figure shines in its colour.
                if let Some(c) = self.tint_flash_of(animations::AnimTarget::Npc(e.uid)).filter(|_| ok) {
                    self.draw_white(|| {
                        self.draw_character_entity(i, c);
                    });
                }
                ok
            }
            // A thrown weapon's pile still in the air (`shown.rs`).
            EntityKind::Item if self.pile_waits(e.uid) => true,
            // Its 3D model lying on the ground; an icon (without one) bobs a little.
            EntityKind::Item => db.item(&e.def).is_some_and(|d| {
                let u = self.u();
                let bob = ((t * 3.0 + (e.uid % 1024) as f32).sin() * 1.5 * u).round();
                self.assets.draw_item(db, d, e.body.facing, e.body.pos, bob + 2.0 * u, WHITE)
            }),
        };
        if !drawn {
            let r = e.body.rect();
            draw_rectangle(r.x, r.y - ts * 0.5, r.w, r.h + ts * 0.5, MAGENTA);
        }
    }

    /// Draws character `i` (standing, walking, at work or on furniture) tinted `tint`.
    fn draw_character_entity(&self, i: usize, tint: Color) -> bool {
        let e = &self.loaded.entities[i];
        match (&e.npc_seat, self.current_activity(i)) {
            (Some(s), _) => {
                self.draw_on_furniture(&e.appearance, &self.character_gear(&e.equipment, &e.carrying, None), (s.pose, s.pos, s.facing), (&s.cover, s.prop_feet), tint);
                true
            }
            (None, Some((act, _))) => {
                // Models play the activity's clip ("fish", "farm"…) on its stroke clock, so a clip as
                // long as the stroke meets its effects; figures swing their arms.
                let col = self.activity_frame(i).unwrap_or(0);
                let pose = (e.body.facing, paperdoll::Anim::Extra(self.activity_anim(i, &act), col));
                let gear = self.character_gear(&e.equipment, &e.carrying, self.activity_tool(i).as_deref());
                self.draw_character_at(&e.appearance, &gear, pose, self.work_clock(i), e.body.pos, tint)
            }
            (None, None) => {
                self.project.db.character(&e.def).is_some() && {
                    let anim = self.npc_anim(i);
                    let gear = self.thrown_back(turns::Who::Npc(e.uid), render::model::Gear { ready: self.npc_in_combat(i), ..self.character_gear(&e.equipment, &e.carrying, None) });
                    self.draw_character_turned(&e.appearance, &gear, (e.body.facing, anim), self.walk_turn(&e.body, anim), e.body.pos, tint)
                }
            }
        }
    }

    fn draw_debug(&self, view: Rect) {
        let ts = self.ts();
        let m = &self.loaded.map;
        let x0 = (view.x / ts).floor().max(0.0) as u32;
        let y0 = (view.y / ts).floor().max(0.0) as u32;
        let x1 = ((view.x + view.w) / ts).ceil().min(m.width as f32) as u32;
        let y1 = ((view.y + view.h) / ts).ceil().min(m.height as f32) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * m.width + x) as usize;
                if self.loaded.solid[i] {
                    // Red: stops walking and shots; yellow: low, stops only walking.
                    let c = if self.loaded.shot.get(i).copied().unwrap_or(true) { Color::new(1., 0., 0., 0.25) } else { Color::new(1., 0.85, 0., 0.25) };
                    draw_rectangle(x as f32 * ts, y as f32 * ts, ts, ts, c);
                }
            }
        }
        for z in &m.zones {
            let r = z.pixel_rect(ts);
            match z.shape {
                crate::map::ZoneShape::Rectangle => draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, SKYBLUE),
                crate::map::ZoneShape::Round => draw_ellipse_lines(r.center().x, r.center().y, r.w / 2.0, r.h / 2.0, 0.0, 1.0, SKYBLUE),
            }
        }
        for e in Edge::ALL {
            if let Some(r) = m.edges.strip_rect(e, m.width, m.height, ts) {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0., 1., 0., 0.15));
            }
        }
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            let r = e.body.rect();
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, ORANGE);
        }
        let r = self.player.rect();
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, GREEN);
    }
}

/// The hero's number among the owners of swaying cloth ([`render::sway::owner`]; entities go by their uid).
const PLAYER_SWAY: u64 = u64::MAX;

/// The map the title screen shows, when it is another map than the start map.
pub(super) fn title_map(c: &crate::project::ProjectConfig) -> Option<String> {
    match &c.title.background {
        crate::menus::TitleBackground::Map { map, .. } if !map.is_empty() && *map != c.start_map => Some(map.clone()),
        _ => None,
    }
}


fn step_towards(pos: Vec2, target: Vec2, step: f32) -> (Vec2, bool) {
    let d = target - pos;
    if d.length() <= step {
        (target, true)
    } else {
        (pos + d.normalize() * step, false)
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
mod potion_tests {
    #[test]
    fn potions_and_antitoxin_are_drunk_as_a_bonus_action() {
        // (SRD 5.2.1, *Using a Potion*: drinking a potion takes a Bonus Action; other items the Utilize action.)
        let item = |srd: &str, consumable: bool| crate::defs::ItemDef { srd: srd.into(), consumable, ..crate::defs::ItemDef::fresh("x") };
        assert!(super::drunk_as_bonus(&item("potion-of-healing-greater", true)));
        assert!(super::drunk_as_bonus(&item("antitoxin-vial", true)) && super::drunk_as_bonus(&item("elixir-of-health", true)) && super::drunk_as_bonus(&item("philter-of-love", true)));
        assert!(!super::drunk_as_bonus(&item("rations", true)) && !super::drunk_as_bonus(&item("potion-of-healing", false)));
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
