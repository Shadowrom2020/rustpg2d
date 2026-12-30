//! The game runtime: loads a project and plays it.

mod achievements;
mod animations;
mod activities;
mod ai;
mod charwin;
mod chasms;
mod combat;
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
mod hud_buttons;
mod doors;
mod formation;
mod formwin;
mod fx;
mod inventory_draw;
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

mod creator;
mod patrol;
mod attackask;
mod portraits;
mod schedule;
mod scroll_text;
mod progression;
mod factions;
mod hitpoints;
mod max_hp;
mod hooks;
mod races;
pub mod needs;
mod arrival;
mod loadsign;
mod look;
pub use gather::stroke_clip;
pub use look::InPlace;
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
mod overlays;
pub use overlays::Overlays;
mod captions;
mod battle;
mod bodies;
mod burning;
mod corpses;
mod dead_members;
mod parchment;
mod photo;
mod nerve;
mod pickpocket;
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
mod area_ways;
mod areas;
mod detect;
mod spawner;
mod record;
pub use record::{quest_said, Cause, Change, Did, Event, What, Whose};
mod rolls;
mod things;
mod thumbs;
mod weather;
mod ui;
mod worldmap;
mod travel;
mod roadside;
mod vehicles;
mod walking;
mod who;
mod undying;
mod waiting;
mod party_builder;
pub use roadside::RoadEncounters;
mod collide;
use collide::Mover;
mod drawing;
use drawing::Drawn;
mod screens;
use screens::{Layer, Rule};
mod entermap;
pub use entermap::Arrival;
use entermap::{Fade, FADE_TIME};
mod entity;
use entity::{Body, FIGHT_WALK, Loaded, RtEntity, step_towards};
use who::{Entities, Who};
mod execute;
mod firing;
pub use firing::{EventAt, EventOwner};
use firing::Source;
mod interact;
mod item_use;
use interact::{drunk_as_bonus, HOLD_REPEAT};
mod saves;
use saves::AUTOSAVE;
#[cfg(test)]
mod screens_tests;
#[cfg(test)]
mod changes_tests;
#[cfg(test)]
mod record_tests;
mod timing;
use timing::Perf;

/// Lets go of everything the game and the renderer keep on the graphics device between frames on
/// this thread (the 3D scene of what no game drew, the water's and the parchment's pictures, the blends),
/// so that `gfx::close` after it destroys the device while the process is still whole. A game's own
/// pictures, fonts, skin and 3D scene go with the game. The game calls it when it ends, the editor when its
/// window has closed; what draws afterwards makes them again.
pub fn release_graphics() {
    render::release();
    parchment::release();
    pictures::release();
}

use std::collections::{HashSet, VecDeque};

use anyhow::{anyhow, Context, Result};
use gfx::prelude::*;

use crate::audio::Audio;
use crate::defs::Behavior;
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

/// What the last frame saw of the world: the systems notice by it what changed since.
#[derive(Default)]
struct Seen {
    /// Rolls already shown on screen (`WorldState.dice.roll_count`).
    rolls: u64,
    /// The worn magic items and attunements last seen (their training is refreshed on a change).
    magic: u64,
    /// The option *Keep it* of Heroic Inspiration as the last frame saw it (`inspiration.rs`).
    inspiration_kept: bool,
    /// The time (day * 24 + hour) the map's *Time reached* triggers last looked at (None after
    /// loading or starting a game: nothing fires for the time before).
    clock: Option<f64>,
}

/// A game being played. What belongs to the whole game stands here; what one system keeps between frames is one field, a
/// struct of that system's file (its docs say what each part is). What is saved is [`WorldState`], what goes with the map
/// is [`Loaded`].
pub struct Game {
    // The game: its project, its world, the map now.
    /// Its look, keys, dice and cloth, in place on the thread while it runs (`look.rs`).
    own: std::rc::Rc<std::cell::RefCell<look::Own>>,
    pub project: Project,
    pub assets: Assets,
    pub audio: Audio,
    pub world: WorldState,
    loaded: Loaded,
    scripts: ScriptHost,
    /// The player's options (Options menu), saved per game in the user's config folder.
    pub settings: crate::settings::Settings,
    /// Fullscreen state last applied (None = not yet).
    fullscreen: Option<bool>,
    pub debug: bool,
    /// Seconds since the player was defeated (negative: the hero's fall still plays before the
    /// game-over screen, `bodies.rs`).
    game_over: Option<f32>,
    /// What the last frame saw, to notice what changed.
    seen: Seen,

    // What the project brings.
    lang: look::Languages,
    /// The project's factions by index (who fights whom).
    factions: crate::factions::Table,
    hooks: hooks::Hooks,
    plugins: plugin_keys::Plugins,
    races: races::RaceCache,
    other_maps: waiting::OtherMaps,

    // Events, saving, going from map to map.
    events: firing::Events,
    cutscene: cutscene::CutsceneState,
    quest_watch: quests::QuestWatch,
    saving: saves::Saving,
    map_change: entermap::MapChange,
    /// Encounters and events on the way: what is pending (`roadside.rs`), not saved.
    roadside: roadside::Roadside,

    // Fights, spells, the rules at work.
    combat: PlayerCombat,
    /// The turn-based fight going on (`turns/`; not saved: saving waits for its end).
    fight: Option<Box<turns::Combat>>,
    turns: turns::Turns,
    resolving: spells::Resolving,
    skills: skills::Skills,
    /// Lasting spell areas on the map (Fog Cloud, Spirit Guardians…).
    areas: Vec<areas::LiveArea>,
    /// The player's combat state and the music (`battle.rs`).
    battle: battle::Battle,
    item_use: item_use::ItemUse,

    // The party and everybody else about the map.
    party: companions::Party,
    /// The hero's run-up, climbing hold and last fall (`movement.rs`).
    moves: movement::Moves,
    /// Chasms in play: the jump and climb menu, a leap under way (`chasms.rs`).
    chasms: chasms::ChasmState,
    furniture: furniture::InUse,
    gathering: gather::Gathering,
    locks: locks::Locks,
    pockets: pickpocket::Pockets,
    /// Who turned hostile, runs, and the question before a friend is attacked (`nerve.rs`, `attackask.rs`).
    nerves: nerve::Nerves,
    /// Seconds to the next passive look for traps (`traps.rs`).
    trap_look: f32,
    /// Doors characters opened on their way (closed again behind them).
    npc_doors: Vec<doors::NpcDoor>,
    spawning: spawner::Spawning,
    speaking: portraits::Speaking,

    // What the player opens, and the pointer.
    ui: Ui,
    windows: screens::Windows,
    menu: menu::Menu,
    inv: inventory_ui::InvUi,
    shop: shop_ui::ShopUi,
    crafting: crafting_ui::CraftingUi,
    journal: journal::Journal,
    worldmap: worldmap::WorldMap,
    creator: Option<creator::Creator>,
    your_party: party_builder::YourParty,
    /// The player's achievements, their checks and toasts.
    ach: achievements::Achievements,
    /// Photo mode (`photo.rs`).
    photo: photo::Photo,
    /// The action bar outside fights: its focus and open list (`actionbar.rs`).
    bar: actionbar::ActionBar,
    hud: hud_buttons::Hud,
    mouse: mouse::MouseState,

    // What is seen and heard.
    view: drawing::FrameView,
    painters: drawing::Painters,
    /// A camera move of an event (`None`: it follows the player).
    cam: Option<camera::CamMove>,
    effects: fx::Effects,
    /// What is seen and heard of a fight's attack, waiting for the blow to land (`shown.rs`).
    shown: shown::Shown,
    /// Screen shake and the hurt flash.
    juice: juice::Juice,
    /// Sound captions (`captions.rs`).
    captions: captions::Captions,

    // Making and testing games.
    /// Script hot reload and the console (`--dev`).
    dev: dev::Dev,
    /// Frame timing for `status` (a cell: `status` takes `&self`).
    perf: std::cell::RefCell<Perf>,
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
        // (Its look, keys and dice are set up in place.)
        let own = look::Own::new();
        let _in = look::Own::place(&own);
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
        let map_name = save.as_ref().map(|w| w.place.map.clone()).or(start.map.clone()).or(title_map.clone()).unwrap_or_else(|| project.config.start_map.clone());
        let map = project.load_map(&map_name)?;
        watch.step("load", "map_read", &format!("map={map_name} size={}x{} entities={} decor={}", map.width, map.height, map.entities.len(), map.decor.len()));
        let mut first = needs::Needs::default();
        first.map(&project.db, &map);
        if let Some(d) = project.db.character(&project.config.player) {
            let eq = save.as_ref().map_or(&d.equipment, |w| &w.hero.equipment);
            first.look(&project.db, save.as_ref().and_then(|w| w.person.appearance.as_ref()).unwrap_or(&d.appearance), eq);
        }
        let first = first.into_list();
        // The sounds are decoded beside the pictures and models.
        let (assets, audio, atlas) = std::thread::scope(|s| {
            let sounds = (!start.silent).then(|| s.spawn(crate::say::carried(|| {
                let t0 = crate::sys::now_secs();
                let audio = Audio::load(&project);
                (audio, (crate::sys::now_secs() - t0) * 1000.0)
            })));
            // The first map's ground atlas is made on a thread of its own as soon as the ground's
            // pictures are loaded.
            let mut atlas = None;
            let assets = Assets::load_for_game_with(&project, &first, &mut |a| {
                if !map.ground.is_empty() {
                    let (materials, inputs) = (map.materials.clone(), render::ground::AtlasInputs::of(a, &project.db));
                    atlas = std::thread::Builder::new().name("rustpg-ground-atlas".into()).spawn(crate::say::carried(move || render::ground::build_atlas(&materials, &inputs))).ok();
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
                    crate::say!(Audio, "the sounds could not be loaded: the game is silent");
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
            crate::say!(Skin, "the project's skin {:?} is not defined: using the built-in look", project.config.skin);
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
        let hero = RtEntity { name: "player".into(), def: project.config.player.clone(), ..RtEntity::bare(who::HERO_UID, EntityKind::Character, Body::at(Vec2::ZERO, Facing::Down, hitbox, speed)) };
        let languages = crate::lang::offered(&project.root, &project.config);
        let lang = look::Languages { original: project.db.clone(), offered: languages, code: project.config.language.clone() };
        let mut game = Game {
            own: own.clone(),
            factions: crate::factions::Table::new(&project.config.factions),
            hooks: hooks::Hooks { table: crate::hooks::HookTable::new(&project.config.hooks), calls: Default::default() },
            skills: Default::default(),
            settings: crate::settings::Settings::default(),
            juice: Default::default(),
            photo: Default::default(),
            battle: Default::default(),
            captions: Default::default(),
            dev: dev::Dev::new(start.dev, &project.scripts_dir()),
            fullscreen: None,
            loaded: Loaded { map: Map::new("", 1, 1), solid: vec![], ladder: vec![], climb_dc: Default::default(), shot: vec![], entities: Entities::new(hero, vec![]), tile_lights: vec![], window_glows: vec![], dark_windows: vec![], occupancy: Default::default(), materials: Default::default(), chasms: Default::default(), walls: vec![], decor_index: Default::default(), decor_looks: vec![], hours: Default::default(), placed: Default::default(), scenery_decks: Default::default(), decks: Default::default(), bridged: Default::default(), deck_defs: false, rooms: Default::default(), window_spots: Vec::new(), ring_windows: Vec::new() },
            project,
            assets,
            audio,
            combat,
            game_over: None,
            shown: Default::default(),
            fight: None,
            mouse: Default::default(),
            inv: Default::default(),
            shop: Default::default(),
            crafting: Default::default(),
            ach: Default::default(),
            moves: Default::default(),
            perf: std::cell::RefCell::new(Perf { log: crate::perf::on(), ..Perf::default() }),
            chasms: Default::default(),
            bar: Default::default(),
            areas: Vec::new(),
            trap_look: 0.0,
            npc_doors: Vec::new(),
            journal: Default::default(),
            worldmap: Default::default(),
            roadside: Default::default(),
            cam: None,
            creator: None,
            menu: Default::default(),
            world: WorldState::default(),
            scripts,
            ui: Ui::default(),
            debug: false,
            cutscene: Default::default(),
            lang,
            plugins: plugin_keys::Plugins { ids: plugins.ids.clone(), hud: plugins.hud.clone(), ..Default::default() },
            locks: Default::default(),
            pockets: Default::default(),
            nerves: Default::default(),
            races: Default::default(),
            seen: Default::default(),
            saving: Default::default(),
            map_change: entermap::MapChange::new(),
            turns: Default::default(),
            resolving: Default::default(),
            item_use: Default::default(),
            effects: Default::default(),
            party: Default::default(),
            your_party: Default::default(),
            spawning: spawner::Spawning::new(),
            windows: Default::default(),
            speaking: Default::default(),
            furniture: Default::default(),
            gathering: Default::default(),
            other_maps: Default::default(),
            view: drawing::FrameView::new(),
            hud: hud_buttons::Hud::new(),
            quest_watch: Default::default(),
            events: Default::default(),
            painters: drawing::Painters::new(),
        };
        let arrival = match (start.pos, start.spawn) {
            _ if save.is_some() => Arrival::Pos(save.as_ref().map_or(Vec2::ZERO, |w| vec2(w.place.pos.0, w.place.pos.1))),
            _ if title_map.is_some() => Arrival::Spawn(String::new()),
            (Some(p), _) => Arrival::Pos(p),
            (None, Some(s)) => Arrival::Spawn(s),
            (None, None) if start.map.is_some() => Arrival::Spawn(String::new()),
            _ => Arrival::Spawn(game.project.config.start_spawn.clone()),
        };
        game.scripts.set_recipes(game.project.db.recipes.clone(), game.project.db.tool_kinds());
        game.scripts.set_quests(&game.lang.original.quests);
        game.scripts.set_world_maps(game.project.db.world_maps.clone());
        game.scripts.set_vehicles(game.project.db.vehicles.clone());
        game.scripts.set_gods(&game.project.db.gods);
        game.scripts.set_item_facts(game.project.db.items.iter().map(|d| (d.id.clone(), (d.name.clone(), d.weight))).collect());
        game.scripts.set_consumables(game.project.db.items.iter().filter(|d| d.consumable).map(|d| d.id.clone()).collect());
        game.scripts.set_item_charges(game.project.db.items.iter().filter(|d| d.max_charges() > 0).map(|d| (d.id.clone(), d.max_charges())).collect());
        game.scripts.set_attune_by(game.project.db.items.iter().filter(|d| d.needs_attunement()).filter_map(|d| Some((d.id.clone(), d.magic.as_ref()?.attune_by.clone()))).collect());
        game.scripts.set_cursed_items(game.project.db.items.iter().filter(|d| d.magic.as_ref().is_some_and(|m| m.cursed)).map(|d| d.id.clone()).collect());
        game.scripts.set_factions(game.project.config.factions.clone());
        game.load_achievements();
        game.settings = crate::settings::Settings::load(&game.project.config.name);
        // The language: --lang, else the player's choice, else the system's if the game has it.
        // (--lang also takes a language the engine has built in that the game doesn't offer: the
        // runtime's own texts in it, the game's content as written.)
        let offered = |c: &str| game.lang.offered.iter().any(|(o, _)| o == c);
        let lang = start.lang.clone().filter(|c| offered(c) || crate::lang::is_builtin(c)).or_else(|| game.settings.language.clone().filter(|c| offered(c))).or_else(|| crate::lang::system_language().filter(|c| offered(c)));
        // (Else the game's own language: its units, metric unless it is English, and the runtime's
        // texts in it when the engine has them.)
        let code = lang.unwrap_or_else(|| game.project.config.language.clone());
        game.set_language(&code);
        game.apply_settings();
        game.world.hero.hp = Some(if game.combat.enabled() { game.player_max_hp() } else { 0 });
        game.world.clock.hour = game.project.config.start_hour;
        game.prepare_world();
        if let Some(world) = save {
            // (As a loaded game: no Map enter triggers.)
            game.adopt_world(world);
            game.saving.resuming = true;
        }
        if start.title {
            game.open_title();
        }
        if let Some(f) = &start.cutscene {
            // A preview: the cut-scene instead of the map's Map enter triggers (an asset from a
            // moment on, for the editor's *Play from here*).
            game.saving.resuming = true;
            if start.cutscene_at > 0.0 {
                game.events.cutscene_from = Some((f.clone(), start.cutscene_at));
            }
            game.events.runner.push(&[Action::Cutscene { function: f.clone() }], &ActionCtx::default());
        }
        watch.step("load", "setup", "");
        // (The atlas made beside the loading, waited for if it isn't done.)
        if let Some(made) = atlas.and_then(|t| t.join().ok()) {
            game.painters.ground.adopt(made);
            watch.step("load", "ground_atlas", "");
        }
        game.enter_map(map, arrival);
        // (Its water field, made on a thread since the map was entered, waited for behind the
        // loading.)
        let name = game.loaded.map.name.clone();
        game.painters.ground.water_finish(&name);
        // (Its minimap's picture begun beside the loading: the map out of the game for a moment.)
        let map = std::mem::replace(&mut game.loaded.map, Map::new("", 1, 1));
        game.start_minimap_pre(&map);
        game.loaded.map = map;
        // (At the start the let-go is done at once: nothing is loaded yet that it could let go of,
        // while in the first update it would let go of the models that arrived beside the frame.)
        if std::mem::take(&mut game.map_change.let_go_due) {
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

    /// Switches the game's language: content (the database's names and descriptions, dialog
    /// texts through `expand_text`) and the runtime's own texts. The game's own language undoes
    /// any translation of its content; the runtime's texts are still said in it when the engine
    /// has them (a game written in German has German menus) or the project's file for it has a
    /// `ui` part.
    pub fn set_language(&mut self, code: &str) {
        let _in = self.put_in_place();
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
        self.lang.code = code.to_string();
        self.project.db = crate::lang::translate_db(&self.lang.original);
    }

    /// `status()`: the current language's code.
    pub fn lang_status(&self) -> &str {
        &self.lang.code
    }

    /// `status()`: the units runtime texts show and the hero's speed as the sheet writes it
    /// (`metric:"9 m"`, `imperial:"30 ft"`).
    pub fn units_status(&self) -> String {
        let _in = self.put_in_place();
        format!("{}:{:?}", if crate::lang::metric() { "metric" } else { "imperial" }, crate::lang::feet(self.hero_speed_ft() as f32))
    }

    // ---------------------------------------------------------------- update

    /// Runs one frame: update and draw.
    pub fn frame(&mut self) {
        let _in = self.put_in_place();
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
        let _in = self.put_in_place();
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

    pub fn update(&mut self, dt: f32) {
        let _in = self.put_in_place();
        // (Until the timers run: a menu holding the world stops the hero's blink, `combat.rs`.)
        self.combat.ran = false;
        self.record_frame(dt);
        // The map entered in the update before lets go of what the maps left behind need no more
        // (not in the frame that entered it).
        if std::mem::take(&mut self.map_change.let_go_due) {
            self.let_go_of_left_maps();
        }
        // The windows, the HUD and the pointer count in points of the interface's size (the
        // world's view is the same in any: `render::iso::View::rescaled`).
        self.interface_on();
        // The windows' scrolling texts drawn last frame: the wheel over them, their bars, Page Up / Page Down.
        self.windows.scrolls.input();
        // (Until the world takes the clicks below: `handle_mouse`.)
        self.mouse.had_world = std::mem::take(&mut self.mouse.world);
        // What the writer finished: a failed save is said, a photo says where it went.
        self.writer_news();
        // Summoned creatures that vanished last frame leave the list here, where nothing holds
        // an entity's index.
        self.loaded.entities.retain(|e| !e.gone);
        self.view.light_here.set(None);
        self.follow_the_hour();
        self.note_lit_inside();
        // The screen held black after the fade-out while the map ahead is made ready
        // (`arrival::ARRIVAL_WAIT`): only that goes on, as behind a loading screen (no key opens a
        // window that would hold the change up).
        if matches!(self.map_change.fade, Fade::Out { t, .. } if t >= FADE_TIME) {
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
        for e in self.loaded.entities.everyone_mut() {
            e.body.track_heading();
        }
        let t = crate::perf::span("sound");
        self.footsteps();
        self.update_soundscape(dt);
        drop(t);
        self.update_juice(dt);
        self.update_pictures(dt);
        // Under every screen the world's time stands: move routes, timers, the clock (`screens.rs`).
        let stands = self.time_stands();
        // (While a scene's line is read, the routes that scene started go on.)
        let scene_talks = self.scene_talks();
        // The world outside a fight runs on the fight's clock while one runs: what the rounds'
        // ends gave it (six seconds each, `srd::combat::RoundClock`), a frame at a time; else the
        // frame's time. (Animations, the fight's own walks and the windows run on the frame's.)
        // A fight just over: what its last rounds gave and wasn't played yet, timers take at once
        // (they have no picture to jump); the characters walk on from where they stand. (Spawners
        // count by the clock itself: `update_spawners`.)
        // (Under a screen nothing of it is taken: the rounds' time waits until it is closed.)
        let (wdt, caught_up) = if stands {
            (0.0, 0.0)
        } else if self.fight.is_some() {
            (self.turns.clock.take(dt), 0.0)
        } else {
            (dt, std::mem::take(&mut self.turns.clock.owed))
        };
        if !stands || scene_talks {
            self.update_routes(dt, wdt, stands);
        }
        self.update_camera(dt);
        self.update_eyes(dt);
        if !stands {
            self.update_timers(wdt + caught_up);
        }
        self.show_new_rolls();
        self.update_battle(dt);
        self.update_captions(dt);
        self.after_thumbnail();
        // Esc opens the pause menu (unless a window or dialog uses Esc); it pauses everything.
        // (While a bolt spell is being aimed, Esc cancels the spell instead.)
        let can_open = !self.screen_says(Rule::KeepsKeys) && self.game_over.is_none() && matches!(self.map_change.fade, Fade::None) && !self.aiming() && self.world.travel.journey.as_ref().is_none_or(|j| j.fight.is_some()) && !self.fight_menu_open() && !self.fight_aiming();
        if self.on_title() {
            // The start fade-in still plays behind the title screen.
            if let Fade::In { t } = &mut self.map_change.fade {
                *t -= dt;
                if *t <= 0.0 {
                    self.map_change.fade = Fade::None;
                }
            }
        }
        // The screens that pause the world: the first one open takes the keys, and nothing below goes on.
        if self.update_screens(&screens::Frame { dt, can_pause: can_open }) {
            return;
        }
        self.world.clock.play_time += dt as f64;
        // Who is in the air when a window of play opens lands (as a walker ends the step it is on).
        if stands {
            self.land_jumps(dt, scene_talks);
        }
        // (The play-time minute of Revivify: real seconds of play outside fights, none of them in a window; a fight's rounds
        // count six each, `round_passed`.)
        if self.fight.is_none() && !stands {
            self.world.clock.play_clock += dt as f64;
        }
        // (What is seen of a fight's attacks comes at their blows, a killing one under the game-over screen too.)
        self.update_shown(dt);
        self.update_bodies(dt);
        self.update_achievements(dt);
        // (In a fight the clock stands still: each round's end moves it on, `round_passed`.)
        if !self.on_title() && self.project.config.day_minutes > 0.0 && self.fight.is_none() && !stands && !self.travel_open() {
            let hours = dt * 24.0 / (self.project.config.day_minutes * 60.0);
            self.world.advance_hours(hours);
            self.water_crops(hours);
        }
        let t = crate::perf::span("clock");
        self.check_clock();
        // Corpses and left-behind loot go by the clock.
        self.update_corpses();
        // Chasms: a leap under way, a climb out, the rounds at the bottom, falls (`chasms.rs`).
        let world_dt = if stands { 0.0 } else { dt };
        self.update_chasms(world_dt);
        // Burning objects, every six seconds of play (in a fight at each round's end: `round_passed`).
        if self.fight.is_none() && !stands {
            self.burn_objects();
        }
        drop(t);
        self.update_survival();
        self.update_upkeep();
        // Once a second the hero's passive Perception looks for traps nearby.
        self.trap_look -= world_dt;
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
        match &mut self.map_change.fade {
            Fade::None => {}
            Fade::Out { .. } => self.fade_out(dt),
            Fade::In { t } => {
                *t -= dt;
                if *t <= 0.0 {
                    self.map_change.fade = Fade::None;
                }
                self.update_loading_sign(dt);
            }
        }

        for (ev, src) in std::mem::take(&mut self.events.pending) {
            self.fire(ev, src);
        }

        self.update_autosave();
        if self.update_game_over(dt) {
            return;
        }
        // An encounter on the way: its fight starts (after the arrival's autosave), is won or fled.
        self.update_roadside();

        // UI gets input first; a key that closes a dialog must not also interact.
        let allow_inventory = !self.events.runner.busy() && matches!(self.map_change.fade, Fade::None);
        self.ui.text_speed = self.settings.text_speed;
        let input = self.ui.update(dt, &mut self.world);
        let allow_windows = allow_inventory && !self.ui.dialog_open() && self.game_over.is_none();
        // The formation window takes all input while open.
        let comp = allow_windows && self.update_formation_window();
        // So does the companion window (it waits while a window that lies over it is open).
        let over = self.shop_open() || self.journal_open() || self.skills_open();
        let comp = comp || (allow_windows && !over && self.update_companion_window());
        let (shop_key, shop_mouse) = self.update_shop_ui(allow_windows && !comp);
        let (shop_key, shop_mouse) = (shop_key || comp, shop_mouse || comp);
        // The crafting window works like the trade window; it lies under those before it, and is told when one took the input.
        let (craft_key, craft_mouse) = self.update_crafting_ui(allow_windows && !shop_key && !self.shop.is_open());
        let (shop_key, shop_mouse) = (shop_key || craft_key, shop_mouse || craft_mouse);
        // The character window's tabs (C / I, K, L, Tab, tab clicks) before the tabs' contents.
        let (win_key, win_mouse) = self.update_window_tabs(allow_windows && !input.consumed, input.consumed || shop_key);
        let (shop_key, shop_mouse) = (shop_key || win_key, shop_mouse || win_mouse);
        let allow_windows = allow_windows && !win_mouse;
        // H hides / shows the HUD.
        let hide_key = allow_windows && !input.consumed && !shop_key && input::act_pressed(Act::HideUi);
        if hide_key {
            self.hud.hidden = !self.hud.hidden;
            self.hud.hidden_by_key = self.hud.hidden;
            if self.hud.hidden {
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
        // T: attack someone friendly, which asks first (`attackask.rs`).
        let walk_key = walk_key || self.update_attack_friend_key(walk_allowed && !walk_key);
        // A click on a party row: left walks that one alone (or the whole party again), right opens its window.
        let row_click = !shop_mouse && allow_windows && !self.modal() && !self.aiming() && self.click_companion_row();
        let (shop_key, shop_mouse) = (shop_key, shop_mouse || row_click);
        let (shop_key, shop_mouse) = (shop_key || hide_key || cmd_key || walk_key, shop_mouse);
        let (j_key, j_mouse) = self.update_journal(allow_windows && !self.shop_open() && !self.inv.is_open() && !self.skills_open(), input.consumed || shop_key);
        let (k_key, k_mouse) = self.update_skills_ui(allow_windows && !self.shop_open() && !self.inv.is_open() && !self.journal_open(), input.consumed || shop_key || j_key);
        let (j_key, j_mouse) = (j_key || k_key, j_mouse || k_mouse);
        let others = self.shop_open() || self.journal_open() || self.skills_open();
        let (inv_key, inv_mouse) = self.update_inventory_ui(allow_windows && !others && !comp, input.consumed || shop_key || j_key);
        let (inv_key, inv_mouse) = (inv_key || shop_key || j_key, inv_mouse || shop_mouse || j_mouse);
        let (aim_key, aim_mouse) = self.update_aim(input.consumed || inv_key, input.mouse_consumed || inv_mouse);
        let consumed = input.consumed || inv_key || aim_key;
        // (In a fight the turns take the clicks: `turns/ui.rs`.)
        if !input.mouse_consumed && !inv_mouse && !aim_mouse && allow_inventory && !self.modal() && self.fight.is_none() && !self.travel_open() {
            self.handle_mouse();
            self.mouse_hold_repeat(dt);
        }

        let t = crate::perf::span("events");
        let mut runner = std::mem::take(&mut self.events.runner);
        self.events.scene_acts = true;
        runner.update(self, dt);
        self.events.scene_acts = false;
        // Actions queued while it ran (triggers fired by an action, e.g. the 'Defeated' triggers
        // of characters a 'Damage area' defeats) went to the stand-in runner: keep them.
        let queued = std::mem::replace(&mut self.events.runner, runner);
        self.events.runner.append(queued);
        self.say_unpacked();
        // (The event is over: `{speaker}` is the hero's again.)
        if !self.events.runner.busy() {
            self.world.speaking.name.clear();
            self.world.speaking.sex = None;
            self.scene_routes_over();
            self.bed_left();
        }
        // (What runs alongside a scene goes on with it, its dialogs too; once the scene is over its waits stand under a
        // window. A parallel event is the world's: its waits stand under both.)
        self.events.scene_acts = self.events.runner.busy();
        self.update_side_runs(if self.ui.dialog_open() || self.events.runner.busy() { dt } else { world_dt });
        self.events.scene_acts = false;
        self.update_common_events(world_dt);
        drop(t);
        self.take_window_request();
        self.furniture_answered();
        self.pocket_answered();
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
        if !self.speaking.moods.is_empty() && !self.events.runner.busy() && !self.ui.dialog_open() {
            self.speaking.moods.clear();
        }
        self.end_image_with_event();
        self.update_cutscene(dt);

        let frozen = self.events.runner.busy() || !matches!(self.map_change.fade, Fade::None) || self.modal() || self.travel_open();
        if !frozen && !self.on_title() {
            // (The glow of a light spell lasts world time: in a fight the rounds give it.)
            self.update_skills(wdt);
            // (In a fight conditions run by rounds, on each fighter's turn: `turns/`.)
            self.update_diseases();
            if self.fight.is_none() {
                self.tick_effects(dt);
                self.tick_coatings(dt);
            }
        }
        if self.fight.is_some() && !frozen {
            let _t = crate::perf::span("fight");
            self.update_turns(dt, consumed);
        }
        self.update_dying(if frozen { 0.0 } else { dt });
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
        if !frozen {
            self.update_nerves(wdt);
        }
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
        if let Some(m) = &mut self.mouse.click_marker {
            m.1 += dt;
            if m.1 > 0.6 {
                self.mouse.click_marker = None;
            }
        }
    }

    /// The player chose Quit in the pause menu (*Save and exit* first waits for a save asked
    /// for while a loaded game's map wasn't entered yet).
    pub fn wants_quit(&self) -> bool {
        self.menu.quit && self.saving.waiting.is_none()
    }
}

/// The map the title screen shows, when it is another map than the start map.
pub(super) fn title_map(c: &crate::project::ProjectConfig) -> Option<String> {
    match &c.title.background {
        crate::menus::TitleBackground::Map { map, .. } if !map.is_empty() && *map != c.start_map => Some(map.clone()),
        _ => None,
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
