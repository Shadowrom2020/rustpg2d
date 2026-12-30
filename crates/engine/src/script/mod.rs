//! Rhai scripting. Script functions read/modify the world state directly and
//! queue world actions (dialogs, teleports, movement...) which the game then
//! runs through the same [`ActionRunner`](crate::events::runner::ActionRunner)
//! as editor-authored triggers.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use rhai::{Array, Dynamic, Engine, Map, Scope, AST};

use crate::entity::Facing;
use crate::events::{Action, FxSprite, VarOp};
use crate::state::WorldState;

/// Something that stands on the current map, as `near()` finds it.
#[derive(Clone, Debug, Default)]
pub struct Thing {
    pub uid: u32,
    /// "character", "prop", "item" or "corpse".
    pub kind: &'static str,
    pub def: String,
    /// Its feet, in tiles.
    pub at: [f32; 2],
    pub hostile: bool,
    /// In the player's party.
    pub party: bool,
    /// Characters: above 0 hit points.
    pub alive: bool,
    /// Its state's number (props).
    pub state: usize,
}

/// What the definition of a [`Thing`] says of it.
#[derive(Clone, Debug, Default)]
pub struct ThingKind {
    pub title: String,
    pub states: Vec<String>,
    /// A stat block's creature type ("" = none) and its Intelligence.
    pub creature_type: String,
    pub mind: i32,
    /// A magic item.
    pub magic: bool,
}

/// A script function that works on the running call's [`Ctx`]: `with!(ctx, |c, name: &str| …)`. (Before the `mod` lines: the sections use it.)
macro_rules! with {
    ($ctx:ident, |$c:ident $(, $arg:ident : $ty:ty)*| $body:expr) => {{
        let ctx = $ctx.clone();
        move |$($arg: $ty),*| {
            #[allow(unused_mut)]
            let mut $c = ctx.borrow_mut();
            $body
        }
    }};
}

mod dialog;
mod entities;
mod items;
mod levels;
mod party;
mod player;
mod quests;
mod rules;
mod scenes;
mod spells;
mod system;
mod time;
mod travel;
mod vars;
mod windows;

/// A merchant on the current map and what it has: (uid, name, [(item, count)]), unlimited = 999.
pub type MerchantStock = (u32, String, Vec<(String, u32)>);

#[derive(Default)]
struct Ctx {
    world: WorldState,
    actions: Vec<Action>,
    player: PlayerInfo,
    /// The entity whose trigger runs the script (`SELF`).
    owner: Option<u32>,
    /// Characters on the current map that can be hurt: (uid, name, HP).
    characters: Vec<(u32, String, i32)>,
    /// Merchants on the current map and what they have: (uid, name, [(item, count)]).
    merchants: Vec<MerchantStock>,
    /// Characters on the current map that learned spells: (uid, name, spell ids).
    casters: Vec<(u32, String, Vec<String>)>,
    /// Tool items' kinds (`can_craft` with tools).
    tool_kinds: crate::crafting::ToolKinds,
    /// The project's crafting recipes (`can_craft`).
    recipes: Vec<crate::crafting::RecipeDef>,
    /// Ids of the player's unlocked achievements (`achievement_unlocked`).
    achievements: std::collections::BTreeSet<String>,
    /// The project's factions (`standing()` where the save holds none).
    factions: crate::factions::Factions,
    /// Characters on the current map and their factions: (uid, name, faction id) (`faction_of`).
    character_factions: Vec<(u32, String, String)>,
    /// The SRD's attribution when the project uses SRD content (`srd_attribution()`), else "".
    srd_attribution: String,
    /// The most the party holds, the hero included (`party_max()`, `party_full()`; `ProjectConfig::party_size`).
    party_max: u32,
    /// The party members on the map who may lead, by their key, with what their checks roll with (`set_leader()`).
    leads: Vec<(String, crate::state::Leading)>,
    /// Characters on the current map with conditions: (uid, name, conditions) (`has_condition`).
    npc_conditions: Vec<(u32, String, Vec<crate::srd::ActiveCondition>)>,
    /// Characters on the current map with an SRD stat block: (uid, name, block) (`npc_stat`).
    stat_blocks: Vec<(u32, String, crate::srd::StatBlock)>,
    /// The project's quests as written: (id, title, stages) (`quest_log`).
    quests: Vec<(String, String, Vec<String>)>,
    /// The enabled plugins' parameters (`plugin_param`).
    plugin_params: std::collections::BTreeMap<String, std::collections::BTreeMap<String, crate::plugins::ParamValue>>,
    /// Props with a lock on the current map: (uid, name, locked) (`is_locked`).
    locks: Vec<(u32, String, bool)>,
    /// Props with object statistics on the current map: (uid, name, hit points) (`prop_hp`).
    objects: Vec<(u32, String, i32)>,
    /// What stands on the map, for `near()`, and what its definitions say.
    things: Vec<Thing>,
    kinds: std::collections::HashMap<(&'static str, String), Rc<ThingKind>>,
    /// The traps on the current map: (name, state) (`trap_state`).
    traps: Vec<(String, String)>,
    /// Every item's name as written and its weight in pounds (`item_title`, `item_weight`).
    item_facts: std::collections::BTreeMap<String, (String, f32)>,
    /// Consumable item ids (`is_consumable`).
    consumables: std::collections::BTreeSet<String>,
    /// The project's world maps (`know_place`, `knows_place`).
    world_maps: Vec<crate::worldmaps::WorldMapDef>,
    /// The project's vehicles (`passage_fare`, `passage_hours`).
    vehicles: Vec<crate::vehicles::VehicleDef>,
    /// Magic items' charges by item id (`item_charges`).
    item_charges: std::collections::BTreeMap<String, u32>,
    /// Whom the magic items that need attunement are for, by item id (`attune`; an empty list: anyone).
    attune_by: std::collections::BTreeMap<String, Vec<String>>,
    /// Cursed magic items' ids (`attune` curses, `end_attunement` refuses while the curse holds).
    cursed_items: std::collections::BTreeSet<String>,
    /// The project's gods and their alignments (`god_alignment`).
    gods: Vec<(String, crate::alignment::Alignment)>,
    /// The trigger's event: the used item and the owner's name (`used_item()`, `self_name()`).
    used_item: String,
    self_name: String,
    /// The owner's text on the map (`self_text()`).
    self_text: String,
    /// The party member who set the running event off (0.44, `speaker()`): `has_item`, `give_item`, `knows_spell`,
    /// `level`… mean it; None: the hero.
    speaker: Option<crate::events::speaker::Speaker>,
    /// The characters at the bottom of a chasm on the current map: (uid, name) (`in_chasm`).
    chasm_bottom: Vec<(u32, String)>,
    /// The current map's chasm tiles (`is_chasm`), and those a deck carries over (no chasm then).
    chasm_tiles: Rc<std::collections::HashMap<(i32, i32), u8>>,
    bridged: Rc<std::collections::HashSet<(i32, i32)>>,
}

/// What scripts can read about the player besides the world state (the game updates it every
/// frame with [`ScriptHost::set_player`]).
#[derive(Clone, Debug, Default)]
pub struct PlayerInfo {
    /// Position in tiles (the feet).
    pub x: f32,
    pub y: f32,
    pub max_hp: i32,
    /// The hero's spell save DC (`spell_dc()`).
    pub spell_dc: i32,
    pub facing: Facing,
    /// The current map's weather (`weather()`).
    pub weather: crate::map::Weather,
    /// The wind on the current map as it blows now (`wind_toward()`, `wind_strength()`; 0.42).
    pub wind: crate::map::Wind,
    /// Using furniture: "sit", "lie", "stand"; "" on their feet.
    pub pose: String,
    /// The night is passing (the Sleep action).
    pub sleeping: bool,
    /// The player's faction (their race's, else the player character's; "" = none).
    pub faction: String,
    /// Sneaking (`is_sneaking()`).
    pub sneaking: bool,
    /// Who walks (`walking()`, 0.44): "party", "player" (the hero alone) or the name of the member walked alone.
    pub walking: String,
    /// The hero's armor class (`armor_class()`).
    pub armor_class: i32,
    /// The hero's hit dice left (`hit_dice()`).
    pub hit_dice: u32,
    /// What a magic item's `attune_by` asks of the hero (`attune()`).
    pub attuner: crate::srd::magic_items::Attuner,
    /// The round of the fight going on (`combat_round()`; 0 = none).
    pub combat_round: u32,
    /// Pounds the hero carries (`carried_weight()`) and their carrying capacity (`carrying_capacity()`).
    pub carried: f32,
    pub capacity: f32,
    /// The party members on the map and what each carries (`item_count(item, who)`, `carried_weight(who)`,
    /// `carrying_capacity(who)`).
    pub members: Vec<MemberCarry>,
    /// The companions on the map who can act, with their stat blocks (`group_check()`).
    pub party: Vec<(String, crate::srd::StatBlock)>,
    /// The hero's class features at their level and racial traits (`has_feature()`), chosen options included.
    pub features: Vec<String>,
    /// The hero's class resources: id -> uses left (`resource()`).
    pub resources: Vec<(String, i64)>,
    /// The hero's spell slots by level (index 0 = level 1): most, left.
    pub slots: [(u32, u32); 9],
    /// Prepared spells, what may be prepared and how many (`prepare_spell`, `is_prepared`).
    pub prepared: Vec<String>,
    pub preparable: Vec<String>,
    pub prepare_max: usize,
}

/// What a party member carries, as scripts read it ([`PlayerInfo::members`]).
#[derive(Clone, Debug, Default)]
pub struct MemberCarry {
    /// Its runtime uid ("self" on its own triggers) and its name as scripts address it.
    pub uid: u32,
    pub name: String,
    /// Item id and count: its bag and what it wears and holds.
    pub items: Vec<(String, u32)>,
    /// Pounds carried and its carrying capacity.
    pub carried: f32,
    pub capacity: f32,
    /// Its class features and racial traits (`has_feature(id, who)`).
    pub features: Vec<String>,
    /// Its spell save DC (`spell_dc()`).
    pub spell_dc: i32,
}

impl Ctx {
    /// The sheet of whom the script means where it names nobody: the party member who set the event off, else the hero
    /// (None: a summoned creature did, which has none).
    fn sheet(&self) -> Option<&crate::character::CharacterState> {
        match &self.speaker {
            Some(s) => s.sheet(&self.world),
            None => Some(&self.world.hero),
        }
    }

    /// [`Ctx::sheet`], to change it.
    fn sheet_mut(&mut self) -> Option<&mut crate::character::CharacterState> {
        match &self.speaker {
            Some(s) => self.world.party.members.get_mut(s.member?).map(|c| &mut c.sheet),
            None => Some(&mut self.world.hero),
        }
    }

    /// Whom [`Ctx::sheet`] is of, as an action's target names it.
    fn subject(&self) -> String {
        self.speaker.as_ref().map_or_else(|| "player".to_string(), |s| s.name.clone())
    }

    /// The party member a script means: "self" (or "") the trigger's owner, else by name (case doesn't matter).
    fn member(&self, who: &str) -> Option<&MemberCarry> {
        match who {
            "" | "self" => self.owner.and_then(|u| self.player.members.iter().find(|m| m.uid == u)),
            name => self.player.members.iter().find(|m| m.name.eq_ignore_ascii_case(name)),
        }
    }
}

impl ScriptHost {
    /// Rhai's signatures of every registered function (`name(_: string) -> bool`): tests only,
    /// with Rhai's `metadata` feature.
    #[cfg(test)]
    pub fn signatures(&self) -> Vec<String> {
        self.engine.gen_fn_signatures(false)
    }

    /// Whether `code` compiles (an editor checks a script before it is saved; tests of
    /// generated scripts).
    pub fn compile_check(&self, code: &str) -> Result<(), String> {
        self.engine.compile(code).map(|_| ()).map_err(|e| e.to_string())
    }
}

pub struct ScriptHost {
    engine: Engine,
    ast: AST,
    ctx: Rc<RefCell<Ctx>>,
    pub errors: Vec<String>,
    /// Script folders compiled after the project's: the enabled plugins' ([`Self::set_extra_dirs`]).
    extra_dirs: Vec<std::path::PathBuf>,
    /// Text printed by scripts since the last `take_printed` (the dev console shows it).
    printed: Rc<RefCell<Vec<String>>>,
    /// Script calls timed per function: on with `RUSTPG_PERF=1` and in a dev game
    /// ([`ScriptHost::time_calls`]); off (`None`), a call isn't timed at all.
    timing: Option<ScriptTimes>,
}

/// A call of a script function taking longer than this (milliseconds) is a slow one: a frame at
/// 60 fps has 16.6 ms for everything, and a hook or a parallel event runs every frame. A function
/// is reported in the script errors, once, with its [`SLOW_CALLS`]th slow call, or at once with
/// one of [`FRAME_MS`].
pub const SLOW_CALL_MS: f64 = 4.0;

/// How many calls of a function must be slow before it is reported: one such call may be the
/// machine's doing (another program busy, the first call after loading), not the script's.
pub const SLOW_CALLS: u32 = 3;

/// A call that takes a whole frame at 60 fps is reported the first time: the game visibly stood still.
pub const FRAME_MS: f64 = 16.6;

/// How long a script function's calls took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FnTime {
    pub calls: u32,
    pub total_ms: f64,
    pub worst_ms: f64,
}

/// Script calls timed per function ([`ScriptHost::time_calls`]).
pub struct ScriptTimes {
    /// Seconds on some clock (the real one; a test hands in its own).
    clock: fn() -> f64,
    /// Prints a `[perf] scripts …` line about once a second (`RUSTPG_PERF=1`).
    log: bool,
    /// Since the last `[perf] scripts` line.
    window: std::collections::BTreeMap<String, FnTime>,
    window_start: f64,
    /// Functions already reported as slow (once per function and run).
    warned: std::collections::BTreeSet<String>,
    /// The slow calls of each function so far, and the worst of them (ms).
    slow: std::collections::BTreeMap<String, (u32, f64)>,
}

impl ScriptTimes {
    fn new(clock: fn() -> f64, log: bool) -> ScriptTimes {
        ScriptTimes { clock, log, window: Default::default(), window_start: clock(), warned: Default::default(), slow: Default::default() }
    }

    /// The slowest functions since the last line, the most time first: `fn:calls/total/worst ms`.
    pub fn top(&self, n: usize) -> String {
        let mut v: Vec<(&String, &FnTime)> = self.window.iter().collect();
        v.sort_by(|a, b| b.1.total_ms.total_cmp(&a.1.total_ms).then_with(|| a.0.cmp(b.0)));
        v.iter().take(n).map(|(f, t)| format!("{f}:{}/{:.1}/{:.1}ms", t.calls, t.total_ms, t.worst_ms)).collect::<Vec<_>>().join(" ")
    }

    /// The developer console's `times`: the calls timed since the count began (or, with
    /// `RUSTPG_PERF=1`, since the last `[perf] scripts` line) in a line, then the `n` functions
    /// that took the most time, a line each.
    pub fn lines(&self, n: usize) -> Vec<String> {
        let (calls, total) = self.window.values().fold((0, 0.0), |(c, s), f| (c + f.calls, s + f.total_ms));
        let mut out = vec![format!("script calls in the last {:.0} s: {calls}, {total:.1} ms", (self.clock)() - self.window_start)];
        let mut v: Vec<(&String, &FnTime)> = self.window.iter().collect();
        v.sort_by(|a, b| b.1.total_ms.total_cmp(&a.1.total_ms).then_with(|| a.0.cmp(b.0)));
        out.extend(v.iter().take(n).map(|(f, t)| format!("{f}: {} call{}, {:.1} ms, the longest {:.1} ms", t.calls, if t.calls == 1 { "" } else { "s" }, t.total_ms, t.worst_ms)));
        out
    }

    /// Counts again from now.
    pub fn clear(&mut self) {
        self.window.clear();
        self.window_start = (self.clock)();
    }
}

/// Seconds on the real clock.
fn real_clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// Rhai operations a script call may take (a runaway loop stops with an error).
const MAX_OPERATIONS: u64 = 2_000_000;
/// Rhai operations one script hook call may take: hooks run inside the engine's own work
/// (every hit, every price), so they must stay short.
pub const HOOK_OPERATIONS: u64 = 200_000;

impl ScriptHost {
    pub fn new() -> Self {
        let ctx = Rc::new(RefCell::new(Ctx { party_max: crate::project::DEFAULT_PARTY_SIZE, ..Ctx::default() }));
        let mut engine = Engine::new();
        engine.set_max_operations(MAX_OPERATIONS);
        engine.set_max_call_levels(64);
        let printed: Rc<RefCell<Vec<String>>> = Rc::default();
        let sink = printed.clone();
        engine.on_print(move |s| {
            println!("[script] {s}");
            let mut p = sink.borrow_mut();
            // Only the dev console drains it: keep the newest lines.
            if p.len() >= 200 {
                p.remove(0);
            }
            p.push(s.to_string());
        });
        register_api(&mut engine, &ctx);
        let perf = std::env::var("RUSTPG_PERF").is_ok_and(|v| v != "0");
        ScriptHost { engine, ast: AST::empty(), ctx, errors: Vec::new(), printed, extra_dirs: Vec::new(), timing: perf.then(|| ScriptTimes::new(real_clock, true)) }
    }

    /// The player's unlocked achievements, for `achievement_unlocked(id)`.
    pub fn set_achievements(&mut self, ids: std::collections::BTreeSet<String>) {
        self.ctx.borrow_mut().achievements = ids;
    }

    /// The project's crafting recipes, for `can_craft(id)`.
    pub fn set_recipes(&mut self, recipes: Vec<crate::crafting::RecipeDef>, tool_kinds: crate::crafting::ToolKinds) {
        let mut c = self.ctx.borrow_mut();
        c.recipes = recipes;
        c.tool_kinds = tool_kinds;
    }

    /// The project's quests as written (titles and stages untranslated), for `quest_log()`.
    pub fn set_quests(&mut self, quests: &[crate::quest::QuestDef]) {
        self.ctx.borrow_mut().quests = quests.iter().map(|q| (q.id.clone(), q.title.clone(), q.stages.clone())).collect();
    }

    /// The project's magic items' charges, for `item_charges(id)`.
    pub fn set_item_charges(&mut self, charges: std::collections::BTreeMap<String, u32>) {
        self.ctx.borrow_mut().item_charges = charges;
    }

    /// Whom the project's magic items that need attunement are for, for `attune(id)`.
    pub fn set_attune_by(&mut self, by: std::collections::BTreeMap<String, Vec<String>>) {
        self.ctx.borrow_mut().attune_by = by;
    }

    /// The project's cursed magic items, for `attune(id)` and `end_attunement(id)`.
    pub fn set_cursed_items(&mut self, ids: std::collections::BTreeSet<String>) {
        self.ctx.borrow_mut().cursed_items = ids;
    }

    /// The project's items, for `item_title(id)` and `item_weight(id)`: their names as written, their weight in pounds.
    pub fn set_item_facts(&mut self, facts: std::collections::BTreeMap<String, (String, f32)>) {
        self.ctx.borrow_mut().item_facts = facts;
    }

    /// The project's consumable items, for `is_consumable(id)`.
    pub fn set_consumables(&mut self, ids: std::collections::BTreeSet<String>) {
        self.ctx.borrow_mut().consumables = ids;
    }

    /// The project's world maps, for `know_place` and `knows_place`.
    pub fn set_world_maps(&mut self, maps: Vec<crate::worldmaps::WorldMapDef>) {
        self.ctx.borrow_mut().world_maps = maps;
    }

    /// The project's vehicles, for `passage_fare` and `passage_hours`.
    pub fn set_vehicles(&mut self, vehicles: Vec<crate::vehicles::VehicleDef>) {
        self.ctx.borrow_mut().vehicles = vehicles;
    }

    /// The project's gods, for `god_alignment`.
    pub fn set_gods(&mut self, gods: &[crate::gods::GodDef]) {
        self.ctx.borrow_mut().gods = gods.iter().map(|g| (g.id.clone(), g.alignment)).collect();
    }

    /// The event of the next call: the used item ("" = none) and the owner's name.
    pub fn set_event(&mut self, item: &str, owner_name: &str) {
        let mut c = self.ctx.borrow_mut();
        c.used_item = item.to_string();
        c.self_name = owner_name.to_string();
        c.self_text.clear();
    }

    /// The party member who set the event of the next calls off (None: the hero; 0.44): `speaker()`, `has_item()`,
    /// `give_item()`, `knows_spell()`, `level()`… mean it.
    pub fn set_speaker(&mut self, speaker: Option<crate::events::speaker::Speaker>) {
        self.ctx.borrow_mut().speaker = speaker;
    }

    /// The owner's own text where it is placed (`self_text()`), after [`Self::set_event`].
    pub fn set_self_text(&mut self, text: &str) {
        self.ctx.borrow_mut().self_text = text.to_string();
    }

    pub fn set_factions(&mut self, factions: crate::factions::Factions) {
        self.ctx.borrow_mut().factions = factions;
    }

    pub fn set_player(&mut self, info: PlayerInfo) {
        self.ctx.borrow_mut().player = info;
    }

    /// The current map's characters that can be hurt, as (uid, name, HP), for `hp_of()`.
    /// The props with a lock on the current map: (uid, name, locked).
    pub fn set_locks(&mut self, locks: Vec<(u32, String, bool)>) {
        self.ctx.borrow_mut().locks = locks;
    }

    /// The traps on the current map: (zone or prop name, "armed" | "found" | "disarmed" | "sprung").
    pub fn set_traps(&mut self, traps: Vec<(String, String)>) {
        self.ctx.borrow_mut().traps = traps;
    }

    /// What stands on the map now (`near()`); `kind_of` says what a definition is, asked once each.
    pub fn set_things(&mut self, things: Vec<Thing>, kind_of: impl Fn(&Thing) -> ThingKind) {
        let mut c = self.ctx.borrow_mut();
        for t in &things {
            let key = (t.kind, t.def.clone());
            c.kinds.entry(key).or_insert_with(|| Rc::new(kind_of(t)));
        }
        c.things = things;
    }

    /// The props with object statistics on the current map: (uid, name, hit points).
    pub fn set_objects(&mut self, objects: Vec<(u32, String, i32)>) {
        self.ctx.borrow_mut().objects = objects;
    }

    pub fn set_characters(&mut self, characters: Vec<(u32, String, i32)>) {
        self.ctx.borrow_mut().characters = characters;
    }

    /// The enabled plugins' parameter values, for `plugin_param()`.
    pub fn set_plugin_params(&mut self, params: std::collections::BTreeMap<String, std::collections::BTreeMap<String, crate::plugins::ParamValue>>) {
        self.ctx.borrow_mut().plugin_params = params;
    }

    /// Script folders compiled after the project's (the enabled plugins'), also on hot reload.
    pub fn set_extra_dirs(&mut self, dirs: Vec<std::path::PathBuf>) {
        self.extra_dirs = dirs;
    }

    /// The current map's characters and their factions, as (uid, name, faction id), for `faction_of()`.
    pub fn set_character_factions(&mut self, list: Vec<(u32, String, String)>) {
        self.ctx.borrow_mut().character_factions = list;
    }

    /// The SRD's attribution for `srd_attribution()` ("" = the project uses no SRD content).
    pub fn set_srd_attribution(&mut self, text: &str) {
        self.ctx.borrow_mut().srd_attribution = text.to_string();
    }

    /// The most the party holds, the hero included, for `party_max()` / `party_full()`.
    pub fn set_party_max(&mut self, most: u32) {
        self.ctx.borrow_mut().party_max = most.max(1);
    }

    /// The party members who may lead now, for `set_leader()` (`Game::lead_options`).
    pub fn set_leads(&mut self, list: Vec<(String, crate::state::Leading)>) {
        self.ctx.borrow_mut().leads = list;
    }

    /// The current map's characters with conditions, for `has_condition(target, …)`.
    pub fn set_npc_conditions(&mut self, list: Vec<(u32, String, Vec<crate::srd::ActiveCondition>)>) {
        self.ctx.borrow_mut().npc_conditions = list;
    }

    /// The current map's characters with an SRD stat block, for `npc_stat()`.
    pub fn set_stat_blocks(&mut self, list: Vec<(u32, String, crate::srd::StatBlock)>) {
        self.ctx.borrow_mut().stat_blocks = list;
    }

    /// The current map's characters that learned spells, for `npc_knows_spell()`.
    pub fn set_casters(&mut self, casters: Vec<(u32, String, Vec<String>)>) {
        self.ctx.borrow_mut().casters = casters;
    }

    /// The current map's chasms: the characters at the bottom of one (uid, name) and the chasm
    /// tiles with those a deck carries over, for `in_chasm()` and `is_chasm()`.
    pub fn set_chasms(&mut self, bottom: Vec<(u32, String)>, tiles: Rc<std::collections::HashMap<(i32, i32), u8>>, bridged: Rc<std::collections::HashSet<(i32, i32)>>) {
        let mut c = self.ctx.borrow_mut();
        (c.chasm_bottom, c.chasm_tiles, c.bridged) = (bottom, tiles, bridged);
    }

    /// The current map's merchants and their stock, for `stock_of()`.
    pub fn set_merchants(&mut self, merchants: Vec<MerchantStock>) {
        self.ctx.borrow_mut().merchants = merchants;
    }

    /// Compiles every `*.rhai` file in `dir` into one module (functions are global). Files
    /// that don't compile are reported in `errors` and left out.
    pub fn load_dir(&mut self, dir: &Path) {
        self.errors.clear();
        let (ast, errors) = self.compile_dir(dir);
        self.ast = ast;
        for e in errors {
            self.report(e);
        }
    }

    /// Hot reload (dev play-tests): compiles the scripts again and uses them if every file
    /// compiles; otherwise the previous scripts stay loaded and the errors are returned.
    /// `Ok` carries the number of script functions.
    pub fn reload_dir(&mut self, dir: &Path) -> Result<usize, Vec<String>> {
        let (ast, errors) = self.compile_dir(dir);
        if !errors.is_empty() {
            for e in &errors {
                crate::say!(Script, "error: {e}");
            }
            return Err(errors);
        }
        self.ast = ast;
        self.errors.clear();
        Ok(self.function_names().len())
    }

    fn compile_dir(&self, dir: &Path) -> (AST, Vec<String>) {
        let mut ast = AST::empty();
        let mut errors = Vec::new();
        let files = std::iter::once(dir.to_path_buf()).chain(self.extra_dirs.iter().cloned()).flat_map(|d| crate::project::script_files_in(&d));
        for f in files {
            match crate::sys::read_to_string(&f).map_err(|e| e.to_string()).and_then(|src| self.engine.compile(&src).map_err(|e| e.to_string())) {
                Ok(a) => ast = ast.merge(&a),
                Err(e) => errors.push(format!("{}: {e}", f.file_name().map_or_else(|| f.display().to_string(), |n| n.to_string_lossy().into_owned()))),
            }
        }
        (ast, errors)
    }

    /// Runs a piece of Rhai (the dev console's input) with the project's script functions
    /// available. Returns the value as text ("" for none) or the error, and the world actions
    /// it queued.
    pub fn eval(&mut self, world: &mut WorldState, src: &str) -> (Result<String, String>, Vec<Action>) {
        let snippet = match self.engine.compile(src) {
            Ok(a) => a,
            Err(e) => return (Err(e.to_string()), Vec::new()),
        };
        let ast = self.ast.clone_functions_only().merge(&snippet);
        {
            let mut c = self.ctx.borrow_mut();
            c.world = std::mem::take(world);
            c.actions.clear();
            c.owner = None;
        }
        let mut scope = Scope::new();
        scope.push_constant("SELF", -1_i64);
        let res = self.engine.eval_ast_with_scope::<Dynamic>(&mut scope, &ast);
        *world = std::mem::take(&mut self.ctx.borrow_mut().world);
        let actions = std::mem::take(&mut self.ctx.borrow_mut().actions);
        (res.map(|v| if v.is_unit() { String::new() } else { v.to_string() }).map_err(|e| e.to_string()), actions)
    }

    /// Lines printed by scripts (`print`) since the last call.
    pub fn take_printed(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.printed.borrow_mut())
    }

    pub fn load_source(&mut self, src: &str) -> Result<(), String> {
        let ast = self.engine.compile(src).map_err(|e| e.to_string())?;
        self.ast = self.ast.merge(&ast);
        Ok(())
    }

    /// Names of all script functions (sorted, deduplicated).
    pub fn function_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.ast.iter_functions().map(|f| f.name.to_string()).collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn has_function(&self, name: &str) -> bool {
        self.ast.iter_functions().any(|f| f.name == name)
    }

    /// An error of the scripts, kept in `errors` (also one a console line met: `runtime/dev.rs`).
    pub(crate) fn report(&mut self, msg: String) {
        // (A call of a function the API no longer has says what replaces it.)
        let msg = format!("{msg}{}", crate::script_api::removed_hint(&msg));
        crate::say!(Script, "error: {msg}");
        self.errors.push(msg);
    }

    /// Times script calls from now on (a dev game: the slow ones are reported in the script errors;
    /// `RUSTPG_PERF=1` turns it on by itself and also prints `[perf] scripts …` lines).
    pub fn time_calls(&mut self) {
        if self.timing.is_none() {
            self.timing = Some(ScriptTimes::new(real_clock, false));
        }
    }

    /// The calls timed since the last `[perf] scripts` line (None: calls aren't timed).
    pub fn script_times(&self) -> Option<&ScriptTimes> {
        self.timing.as_ref()
    }

    /// The timed calls counted again from now (the console's `times clear`).
    pub fn clear_script_times(&mut self) {
        if let Some(t) = &mut self.timing {
            t.clear();
        }
    }

    /// Notes a call of `function` that began at `t0` (seconds on the timing's clock): its time, a
    /// warning in the script errors with its [`SLOW_CALLS`]th call longer than [`SLOW_CALL_MS`] (or the first of [`FRAME_MS`]),
    /// and about once a second the `[perf] scripts` line.
    fn timed(&mut self, function: &str, t0: f64) {
        let Some(t) = self.timing.as_mut() else { return };
        let now = (t.clock)();
        let ms = (now - t0) * 1000.0;
        let e = t.window.entry(function.to_string()).or_default();
        e.calls += 1;
        e.total_ms += ms;
        e.worst_ms = e.worst_ms.max(ms);
        let mut slow = None;
        if ms > SLOW_CALL_MS && !t.warned.contains(function) {
            let (n, worst) = t.slow.entry(function.to_string()).or_default();
            *n += 1;
            *worst = worst.max(ms);
            if *n >= SLOW_CALLS || ms >= FRAME_MS {
                slow = Some((*n, *worst));
                t.warned.insert(function.to_string());
            }
        }
        if t.log && now - t.window_start >= 1.0 {
            let (calls, total) = t.window.values().fold((0, 0.0), |(c, s), f| (c + f.calls, s + f.total_ms));
            eprintln!("[perf] scripts calls={calls} ms={total:.1} top: {}", t.top(5)); // (Printed: an answer of RUSTPG_PERF, no message.)
            t.window.clear();
            t.window_start = now;
        }
        if let Some((n, worst)) = slow {
            let took = if n == 1 { format!("one call took {worst:.1} ms") } else { format!("{n} calls took more than {SLOW_CALL_MS:.0} ms, the longest {worst:.1} ms") };
            let msg = format!(
                "calling {function}(): slow, {took} (a frame has 16.6 ms for everything; said once per function). The game stands still while a script runs: do less in one call (fewer loops over characters, tiles or items; stop a loop once found), or spread the work over several calls (a timer, a little each time)"
            );
            crate::say!(Script, "{msg}");
            self.errors.push(msg);
        }
    }

    fn call_inner(&mut self, world: &mut WorldState, function: &str, args: Vec<Dynamic>, owner: Option<u32>) -> Option<Dynamic> {
        let _in = crate::say::in_function(function);
        {
            let mut c = self.ctx.borrow_mut();
            c.world = std::mem::take(world);
            c.actions.clear();
            c.owner = owner;
        }
        let mut scope = Scope::new();
        scope.push_constant("SELF", owner.map_or(-1, |u| u as i64));
        let started = self.timing.as_ref().map(|t| (t.clock)());
        let res = self.engine.call_fn::<Dynamic>(&mut scope, &self.ast, function, args);
        if let Some(t0) = started {
            self.timed(function, t0);
        }
        *world = std::mem::take(&mut self.ctx.borrow_mut().world);
        match res {
            Ok(v) => Some(v),
            Err(e) => {
                self.report(format!("calling {function}(): {e}"));
                None
            }
        }
    }

    /// Runs a script function; returns the world actions it queued.
    pub fn call(&mut self, world: &mut WorldState, function: &str, owner: Option<u32>) -> Vec<Action> {
        self.call_inner(world, function, Vec::new(), owner);
        std::mem::take(&mut self.ctx.borrow_mut().actions)
    }

    /// Runs a script function with arguments (skill effects: `function(level)`).
    pub fn call_args(&mut self, world: &mut WorldState, function: &str, args: Vec<Dynamic>, owner: Option<u32>) -> Vec<Action> {
        self.call_inner(world, function, args, owner);
        std::mem::take(&mut self.ctx.borrow_mut().actions)
    }

    /// Runs a script hook (`hooks.rs`): `function(map)` under [`HOOK_OPERATIONS`]. Returns the
    /// changed map (None: it returned `()`, failed or returned something else, so the map stays
    /// as it was) and the world actions it queued.
    pub fn call_hook(&mut self, world: &mut WorldState, function: &str, map: rhai::Map) -> (Option<rhai::Map>, Vec<Action>) {
        self.engine.set_max_operations(HOOK_OPERATIONS);
        let r = self.call_inner(world, function, vec![Dynamic::from_map(map)], None);
        self.engine.set_max_operations(MAX_OPERATIONS);
        let actions = std::mem::take(&mut self.ctx.borrow_mut().actions);
        let map = match r {
            Some(v) if v.is_map() => v.try_cast::<rhai::Map>(),
            Some(v) if v.is_unit() => None,
            Some(v) => {
                self.report(format!("hook {function}() returned {} instead of a map or ()", v.type_name()));
                None
            }
            None => None,
        };
        (map, actions)
    }

    /// Runs a script function used as a condition (must return `bool`).
    pub fn condition(&mut self, world: &mut WorldState, function: &str, owner: Option<u32>) -> bool {
        let r = self.call_inner(world, function, Vec::new(), owner);
        self.ctx.borrow_mut().actions.clear();
        r.and_then(|v| v.as_bool().ok()).unwrap_or(false)
    }
}

impl Default for ScriptHost {
    fn default() -> Self {
        Self::new()
    }
}

/// Registers the script API, a section a file of this folder (the functions' descriptions: the `API` table of `script_api.rs`).
fn register_api(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    vars::register(engine, ctx);
    items::register(engine, ctx);
    player::register(engine, ctx);
    dialog::register(engine, ctx);
    entities::register(engine, ctx);
    party::register(engine, ctx);
    travel::register(engine, ctx);
    scenes::register(engine, ctx);
    windows::register(engine, ctx);
    system::register(engine, ctx);
    quests::register(engine, ctx);
    time::register(engine, ctx);
    rules::register(engine, ctx);
    spells::register(engine, ctx);
    levels::register(engine, ctx);
}

/// A script number (integer or float) as `f32` (anything else: 0).
/// A condition by its id ("poisoned", "prone"…, or a status effect name of 0.27; "all" = any);
/// unknown names are logged.
fn condition(name: &str) -> Option<crate::srd::Condition> {
    let k = crate::srd::Condition::parse(name);
    if k.is_none() {
        let names: Vec<&str> = crate::srd::Condition::ALL.iter().map(|k| k.id()).collect();
        crate::say!(Script, "unknown condition '{name}' (one of: {})", names.join(", "));
    }
    k
}

/// A damage type by its id ("fire"; "" = untyped); unknown ones are logged and untyped.
fn damage_type(name: &str) -> Option<crate::srd::DamageType> {
    if name.trim().is_empty() {
        return None;
    }
    let t = crate::srd::DamageType::parse(name);
    if t.is_none() {
        crate::say!(Script, "unknown damage type '{name}' (acid, bludgeoning, cold, fire, force, lightning, necrotic, piercing, poison, psychic, radiant, slashing, thunder)");
    }
    t
}

/// `apply_condition(target, condition, seconds, #{ save, dc, damage, type, level })`.
fn condition_spec(k: crate::srd::Condition, seconds: f32, o: &Map) -> crate::srd::ConditionSpec {
    let text = |key: &str| o.get(key).and_then(|v| v.clone().into_string().ok()).unwrap_or_default();
    let mut spec = crate::srd::ConditionSpec::new(k, seconds);
    if k == crate::srd::Condition::Any {
        spec.condition = None;
    }
    if let Some(l) = o.get("level") {
        spec.level = num(l).clamp(0.0, 6.0) as u8;
    }
    let save = text("save");
    if !save.is_empty() {
        let dc = o.get("dc").map_or(10.0, num) as i32;
        spec.save = Some(crate::srd::conditions::SaveDc { ability: save, dc });
    }
    let dice = match o.get("damage") {
        Some(v) if v.is_int() || v.is_float() => format!("{}", num(v).round() as i64),
        _ => text("damage"),
    };
    if !dice.is_empty() {
        let kind = text("type");
        spec.ongoing = Some(crate::srd::conditions::Ongoing { dice, damage_type: if kind == "heal" || kind == "healing" { None } else { damage_type(&kind).or(Some(crate::srd::DamageType::Force)) } });
    }
    spec
}

/// `show_image(sheet, #{ wait, scroll, speed, scale })`.
fn show_image(sheet: &str, o: &Map) -> Action {
    Action::ShowImage {
        texture: sheet.into(),
        wait: o.get("wait").and_then(|v| v.as_bool().ok()).unwrap_or(true),
        scroll: o.get("scroll").and_then(|v| v.as_bool().ok()).unwrap_or(false),
        speed: o.get("speed").map_or(crate::events::image_speed(), num).max(1.0),
        scale: o.get("scale").map_or(1.0, num).max(0.05),
    }
}

/// `passage_fare` / `passage_hours`: the passage sold where the party is on world map `world` (the
/// place whose map this is, else where it was last) to `place`: (the fare in cp, the hours).
fn passage_here(c: &Ctx, world: &str, place: &str) -> Option<(u32, f32)> {
    let w = c.world_maps.iter().find(|m| m.id == world)?;
    let last = c.world.travel.place.as_ref().filter(|p| p.world == w.id).map(|p| p.place.as_str());
    let at = w.place_on_map(&c.world.place.map).map(|p| p.id.as_str()).or(last)?;
    crate::vehicles::passage_between(w, |id| c.vehicles.iter().find(|v| v.id == id), at, place, None).map(|(_, _, hours, fare)| (fare, hours))
}

/// `journey_detour`: the journey under way ends at `place` of its world map instead (known now).
fn journey_detour(c: &mut Ctx, place: &str, hours: Option<f32>) -> bool {
    let Some(j) = &mut c.world.travel.journey else { return false };
    let Some(w) = c.world_maps.iter().find(|w| w.id == j.world) else { return false };
    let ok = j.detour(w, place, hours);
    if ok {
        let world = j.world.clone();
        c.world.know_place(&world, place);
    }
    ok
}

fn num(d: &Dynamic) -> f32 {
    d.as_float().map(|f| f as f32).or_else(|_| d.as_int().map(|i| i as f32)).unwrap_or(0.0)
}

/// The animated sprite of `fly` / `effect` from the sprite sheet and the options map: `frames: [first, last]`
/// or `tag: "name"` (a named animation of the sheet), `fps`, `scale`, `light`, `color: [r, g, b]`
/// (of the light).
fn fx_sprite(sheet: &str, o: &Map) -> FxSprite {
    let opt = |k: &str| o.get(k).map(num);
    let mut s = FxSprite { texture: sheet.into(), ..Default::default() };
    if let Some(f) = o.get("frames").and_then(|f| f.clone().try_cast::<Array>()) {
        s.first = f.first().map_or(0.0, num).max(0.0) as u32;
        s.last = f.get(1).map_or(s.first as f32, num).max(s.first as f32) as u32;
    } else if let Some(f) = opt("frame") {
        (s.first, s.last) = (f.max(0.0) as u32, f.max(0.0) as u32);
    }
    if let Some(t) = o.get("tag").and_then(|t| t.clone().into_string().ok()) {
        s.tag = t;
    }
    s.fps = opt("fps").unwrap_or(s.fps).max(0.1);
    s.scale = opt("scale").unwrap_or(s.scale).max(0.05);
    s.light = opt("light").unwrap_or(0.0).max(0.0);
    s.shake = opt("shake").unwrap_or(0.0).max(0.0);
    if let Some(c) = o.get("color").and_then(|c| c.clone().try_cast::<Array>()).filter(|a| a.len() >= 3) {
        s.glow = [0, 1, 2].map(|i| num(&c[i]).clamp(0.0, 255.0) as u8);
    }
    s
}

/// *Set weather* from a script: "default" goes back to the map's own weather; an unknown kind
/// is logged and changes nothing (a `SetWeather` without weather = default would be wrong).
fn weather_action(map: &str, kind: &str, intensity: f32) -> Action {
    use crate::map::{Weather, WeatherKind};
    let weather = if kind.trim().eq_ignore_ascii_case("default") {
        None
    } else {
        match WeatherKind::from_id(kind) {
            Some(k) => Some(Weather::new(k, intensity)),
            None => {
                crate::say!(Script, "set_weather: unknown weather '{kind}' (none, rain, snow, fog or default)");
                return Action::Wait { seconds: 0.0 };
            }
        }
    };
    Action::SetWeather { map: map.into(), weather }
}

/// *Set wind* from a script: the way in degrees (0 north, 90 east), the strength 0..1.
fn wind_action(map: &str, toward: &Dynamic, strength: &Dynamic) -> Action {
    Action::SetWind { map: map.into(), wind: Some(crate::map::Wind { toward: num(toward).rem_euclid(360.0), strength: num(strength).clamp(0.0, 1.0) }) }
}

/// Light options: `color: [r, g, b]` (0..255), `flicker: true`.
fn light_opts(o: &Map, default: [u8; 3]) -> ([u8; 3], bool) {
    let color = o
        .get("color")
        .and_then(|c| c.clone().try_cast::<Array>())
        .filter(|a| a.len() >= 3)
        .map_or(default, |a| [0, 1, 2].map(|i| num(&a[i]).clamp(0.0, 255.0) as u8));
    let flicker = o.get("flicker").and_then(|f| f.as_bool().ok()).unwrap_or(false);
    (color, flicker)
}

fn player_light(r: &Dynamic, s: &Dynamic, o: &Map) -> Action {
    let (color, flicker) = light_opts(o, crate::events::spell_light_color());
    Action::PlayerLight { radius: num(r), seconds: num(s), color, flicker }
}

fn light_at(x: &Dynamic, y: &Dynamic, r: &Dynamic, s: &Dynamic, o: &Map) -> Action {
    let (color, flicker) = light_opts(o, [255, 200, 140]);
    Action::LightAt { x: num(x), y: num(y), radius: num(r), seconds: num(s), color, flicker }
}

fn fly(sheet: &str, x: &Dynamic, y: &Dynamic, function: &str, o: &Map) -> Action {
    let speed = o.get("speed").map_or(8.0, num).max(0.5);
    Action::Fly { sprite: fx_sprite(sheet, o), x: num(x), y: num(y), speed, function: function.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_functions() {
        use crate::map::{Weather, WeatherKind};
        let mut host = ScriptHost::new();
        host.load_source(r#"fn w() { set_weather("rain", 0.8); set_weather("default"); set_map_weather("forest", "fog", 2); set_weather("hail"); weather() }"#).unwrap();
        host.set_player(PlayerInfo { weather: Weather::new(WeatherKind::Snow, 0.4), ..Default::default() });
        let mut world = WorldState::default();
        let v = host.call_inner(&mut world, "w", vec![], None).unwrap();
        assert_eq!(v.into_string().unwrap(), "snow");
        let a = std::mem::take(&mut host.ctx.borrow_mut().actions);
        assert_eq!(
            a,
            vec![
                Action::SetWeather { map: String::new(), weather: Some(Weather::new(WeatherKind::Rain, 0.8)) },
                Action::SetWeather { map: String::new(), weather: None },
                Action::SetWeather { map: "forest".into(), weather: Some(Weather::new(WeatherKind::Fog, 1.0)) },
                Action::Wait { seconds: 0.0 },
            ]
        );
    }

    #[test]
    fn wind_functions() {
        use crate::map::Wind;
        let mut host = ScriptHost::new();
        host.load_source(r#"fn w() { set_wind(180, 0.9); set_map_wind("forest", -90, 2); reset_wind(); wind_toward() + wind_strength() }"#).unwrap();
        host.set_player(PlayerInfo { wind: Wind { toward: 90.0, strength: 0.5 }, ..Default::default() });
        let mut world = WorldState::default();
        let v = host.call_inner(&mut world, "w", vec![], None).unwrap();
        assert_eq!(v.as_float().unwrap(), 90.5);
        let a = std::mem::take(&mut host.ctx.borrow_mut().actions);
        assert_eq!(
            a,
            vec![
                Action::SetWind { map: String::new(), wind: Some(Wind { toward: 180.0, strength: 0.9 }) },
                Action::SetWind { map: "forest".into(), wind: Some(Wind { toward: 270.0, strength: 1.0 }) },
                Action::SetWind { map: String::new(), wind: None },
            ]
        );
    }

    #[test]
    fn effect_tag_option() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn boom() { effect("boom", 2, 3, #{ tag: "explode", scale: 2 }); }"#).unwrap();
        let mut w = WorldState::default();
        let a = host.call(&mut w, "boom", None);
        let Some(Action::Effect { sprite, .. }) = a.first() else { panic!("{a:?}") };
        assert_eq!((sprite.texture.as_str(), sprite.tag.as_str(), sprite.scale), ("boom", "explode", 2.0));
    }

    #[test]
    fn hot_reload_keeps_working_scripts_on_errors() {
        let dir = crate::paths::test_scratch("reload_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rhai"), "fn greet() { set_var(\"n\", 1); }").unwrap();
        let mut host = ScriptHost::new();
        host.load_dir(&dir);
        let mut w = WorldState::default();
        host.call(&mut w, "greet", None);
        assert_eq!(w.var("n"), 1);
        // A broken edit: the old function stays.
        std::fs::write(dir.join("a.rhai"), "fn greet() { set_var(\"n\", 2) ").unwrap();
        let errs = host.reload_dir(&dir).unwrap_err();
        assert!(errs[0].starts_with("a.rhai:"), "{errs:?}");
        host.call(&mut w, "greet", None);
        assert_eq!(w.var("n"), 1);
        // Fixed, plus a new file.
        std::fs::write(dir.join("a.rhai"), "fn greet() { set_var(\"n\", 2); }").unwrap();
        std::fs::write(dir.join("b.rhai"), "fn extra() { 5 }").unwrap();
        assert_eq!(host.reload_dir(&dir), Ok(2));
        host.call(&mut w, "greet", None);
        assert_eq!(w.var("n"), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn console_eval_uses_script_functions() {
        let mut host = ScriptHost::new();
        host.load_source("fn double(x) { x * 2 } fn hi() { print(\"hi\"); give_item(\"coin\", 1); }").unwrap();
        let mut w = WorldState::default();
        assert_eq!(host.eval(&mut w, "double(21)").0, Ok("42".into()));
        let (r, actions) = host.eval(&mut w, "set_flag(\"x\", true); hi()");
        assert!(r.is_ok());
        assert_eq!(host.eval(&mut w, "let a = 1;").0, Ok(String::new()));
        assert!(w.flag("x") && w.item_count("coin") == 1 && actions.is_empty());
        assert_eq!(host.take_printed(), vec!["hi".to_string()]);
        assert!(host.eval(&mut w, "nope(").0.is_err());
        assert!(host.eval(&mut w, "missing()").0.is_err());
    }

    thread_local! {
        static FAKE_NOW: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
        static FAKE_STEP: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    }

    /// A clock that moves on by `FAKE_STEP` seconds each time it is read: a call (read before
    /// and after) takes exactly one step.
    fn fake_clock() -> f64 {
        let now = FAKE_NOW.with(|n| n.get());
        FAKE_NOW.with(|n| n.set(now + FAKE_STEP.with(|s| s.get())));
        now
    }

    /// Script calls are timed per function only when asked (a dev game, `RUSTPG_PERF`); a call
    /// over [`SLOW_CALL_MS`] is reported in the script errors once per function, in words that say
    /// what to do and where (`calling f():`, as errors are, so the editor goes to its script).
    #[test]
    fn slow_script_calls_are_timed_and_reported_once() {
        let mut host = ScriptHost::new();
        host.load_source("fn quick() { 1 } fn slow(m) { m } fn hooked(m) { m }").unwrap();
        let mut w = WorldState::default();
        if std::env::var_os("RUSTPG_PERF").is_none() {
            assert!(host.script_times().is_none(), "nothing timed unless asked");
        }
        host.timing = Some(ScriptTimes::new(fake_clock, false));
        FAKE_STEP.with(|s| s.set(0.001));
        host.call(&mut w, "quick", None);
        host.call(&mut w, "quick", None);
        assert!(host.errors.is_empty(), "{:?}", host.errors);
        FAKE_STEP.with(|s| s.set(0.0125));
        host.call_args(&mut w, "slow", vec![Dynamic::from(1_i64)], None);
        host.call_args(&mut w, "slow", vec![Dynamic::from(2_i64)], None);
        // (One or two slow calls may be the machine's doing: nothing is said yet.)
        assert!(host.errors.is_empty(), "{:?}", host.errors);
        host.call_args(&mut w, "slow", vec![Dynamic::from(3_i64)], None);
        host.call_args(&mut w, "slow", vec![Dynamic::from(4_i64)], None);
        // A hook's call is timed the same way; one that takes a whole frame is said at once.
        FAKE_STEP.with(|s| s.set(0.02));
        let _ = host.call_hook(&mut w, "hooked", crate::hooks::map([("amount", Dynamic::from(3_i64))]));
        assert_eq!(host.errors.len(), 2, "{:?}", host.errors);
        assert!(host.errors[0].starts_with("calling slow(): slow, 3 calls took more than 4 ms, the longest 12.5 ms") && host.errors[0].contains("spread the work"), "{}", host.errors[0]);
        assert!(host.errors[1].starts_with("calling hooked(): slow, one call took 20.0 ms"), "{}", host.errors[1]);
        let t = host.script_times().unwrap();
        let slow = t.window["slow"];
        assert_eq!((slow.calls, (slow.total_ms * 10.0).round(), (slow.worst_ms * 10.0).round()), (4, 500.0, 125.0));
        assert_eq!(t.window["quick"].calls, 2);
        assert_eq!(t.top(2), "slow:4/50.0/12.5ms hooked:1/20.0/20.0ms");
        // The console's `times`: a line of all, then the functions that took the most, a line each.
        let lines = t.lines(2);
        assert!(lines[0].starts_with("script calls in the last ") && lines[0].ends_with(" s: 7, 72.0 ms"), "{lines:?}");
        assert_eq!(lines[1..], ["slow: 4 calls, 50.0 ms, the longest 12.5 ms", "hooked: 1 call, 20.0 ms, the longest 20.0 ms"]);
        host.clear_script_times();
        assert_eq!(host.script_times().unwrap().lines(5).len(), 1, "counted again from now");
    }

    #[test]
    fn hooks_change_the_map_or_keep_it() {
        let mut host = ScriptHost::new();
        host.load_source(
            r#"
            fn double(m) { m.amount *= 2; give_item("coin", 1); m }
            fn keep(m) { }
            fn wrong(m) { 5 }
            fn forever(m) { loop { } }
        "#,
        )
        .unwrap();
        let mut w = WorldState::default();
        let m = crate::hooks::map([("amount", Dynamic::from(3_i64))]);
        let (r, actions) = host.call_hook(&mut w, "double", m.clone());
        assert_eq!(crate::hooks::int(&r.unwrap(), "amount", 0), 6);
        assert!(actions.is_empty() && w.item_count("coin") == 1);
        assert!(host.call_hook(&mut w, "keep", m.clone()).0.is_none());
        assert!(host.call_hook(&mut w, "wrong", m.clone()).0.is_none());
        // A runaway hook stops at its operation limit (an error, the map unchanged).
        assert!(host.call_hook(&mut w, "forever", m.clone()).0.is_none());
        assert!(host.errors.iter().any(|e| e.contains("forever")));
        // ... and ordinary calls get their own, bigger limit back.
        host.load_source("fn count() { let n = 0; for i in 0..100000 { n += 1; } n }").unwrap();
        assert_eq!(host.call_inner(&mut w, "count", vec![], None).and_then(|v| v.as_int().ok()), Some(100000));
    }

    #[test]
    fn faction_membership_from_scripts() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn who() { [faction_of("player"), faction_of("self"), faction_of(SELF), faction_of("Rook"), faction_of("nobody")] } fn turn() { set_faction("Rook", "humans"); set_faction("player", "") }"#).unwrap();
        host.set_player(PlayerInfo { faction: "elves".into(), ..Default::default() });
        host.set_character_factions(vec![(7, "Rook".into(), "bandits".into()), (9, String::new(), "wild".into())]);
        let mut w = WorldState::default();
        let list: Vec<String> = host.call_inner(&mut w, "who", vec![], Some(9)).unwrap().into_array().unwrap().into_iter().map(|v| v.into_string().unwrap()).collect();
        assert_eq!(list, ["elves", "wild", "wild", "bandits", ""]);
        let actions = host.call(&mut w, "turn", None);
        assert_eq!(actions, vec![Action::SetFaction { target: "Rook".into(), faction: "humans".into() }, Action::SetFaction { target: "player".into(), faction: String::new() }]);
    }

    #[test]
    fn stat_blocks_from_scripts() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn s() { [armor_class(), hit_dice(), npc_stat("Brom", "ac"), npc_stat(SELF, "str"), npc_stat("self", "xp"), npc_stat("Brom", "luck"), npc_stat("nobody", "hp")] }"#).unwrap();
        host.set_player(PlayerInfo { armor_class: 13, hit_dice: 2, ..Default::default() });
        let guard = crate::srd::npc_template("guard").unwrap().clone();
        let bandit = crate::srd::npc_template("bandit").unwrap().clone();
        host.set_stat_blocks(vec![(7, "Brom".into(), guard), (9, String::new(), bandit)]);
        let mut w = WorldState::default();
        let v = host.call_inner(&mut w, "s", vec![], Some(9)).unwrap_or_else(|| panic!("{:?}", host.errors)).into_typed_array::<i64>().unwrap();
        assert_eq!(v, [13, 2, 16, 11, 25, -1, -1]);
    }

    #[test]
    fn hp_of_characters() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn hp() { [hp_of("self"), hp_of(SELF), hp_of("chief"), hp_of("nobody"), hp_of("player")] }"#).unwrap();
        host.set_characters(vec![(7, "chief".into(), 5), (9, String::new(), 2)]);
        let mut w = WorldState { hero: crate::character::CharacterState { hp: Some(11), ..Default::default() }, ..Default::default() };
        let v = host.call_inner(&mut w, "hp", vec![], Some(9)).unwrap().into_typed_array::<i64>().unwrap();
        assert_eq!(v, vec![2, 2, 5, -1, 11]);
    }

    #[test]
    fn api_mutates_world_and_queues_actions() {
        let mut host = ScriptHost::new();
        host.load_source(
            r#"
            fn talk() {
                if !flag("met") {
                    set_flag("met", true);
                    give_item("coin", 2);
                    say("Bob", "Hello!");
                    choice("Buy?", ["Yes", "No"], "buy");
                    then_call("after");
                } else {
                    say("Again?");
                }
            }
            fn rich() { add_var("n", 2); get_var("n") == 2 && item_count("coin") >= 2 && random(5) < 5 }
            fn fight() { if player_hp() < 3 { heal(2); play_sound("ding"); set_locked("door", false); } }
            "#,
        )
        .unwrap();
        let mut world = WorldState::default();
        let actions = host.call(&mut world, "talk", Some(3));
        assert!(world.flag("met"));
        assert_eq!(world.item_count("coin"), 2);
        assert_eq!(actions.len(), 3);
        assert!(matches!(&actions[1], Action::Choice { options, .. } if options.len() == 2));
        assert!(host.condition(&mut world, "rich", None));
        let actions = host.call(&mut world, "talk", None);
        assert_eq!(actions, vec![Action::Dialog { speaker: String::new(), text: "Again?".into() }]);
        world.hero.hp = Some(1);
        let actions = host.call(&mut world, "fight", None);
        assert_eq!(
            actions,
            vec![
                Action::Heal { amount: 2 },
                Action::PlaySound { sound: "ding".into(), volume: 1.0, pitch: 1.0, pan: 0.0 },
                Action::SetLocked { target: "door".into(), locked: false }
            ]
        );
    }

    #[test]
    fn equip_takes_a_slot() {
        use crate::defs::EquipSlot;
        let mut host = ScriptHost::new();
        host.load_source(r#"fn arm() { equip("player", "sword"); equip("guard", "dagger", "offhand"); equip("player", "ring", "Ring2"); equip("player", "dagger", "pocket"); }"#).unwrap();
        let mut w = WorldState::default();
        // Its own slot, the left hand, the second ring (as files write it); an unknown slot puts nothing on.
        assert_eq!(
            host.call(&mut w, "arm", None),
            vec![
                Action::Equip { target: "player".into(), item: "sword".into(), slot: None },
                Action::Equip { target: "guard".into(), item: "dagger".into(), slot: Some(EquipSlot::Offhand) },
                Action::Equip { target: "player".into(), item: "ring".into(), slot: Some(EquipSlot::Ring2) },
            ]
        );
        // The action's file: without a slot as before (an old file reads as its own slot).
        let old: Action = ron::from_str(r#"Equip(target: "player", item: "sword")"#).unwrap();
        assert_eq!(old, Action::Equip { target: "player".into(), item: "sword".into(), slot: None });
        assert_eq!(ron::to_string(&old).unwrap(), r#"Equip(target:"player",item:"sword")"#);
        let left = Action::Equip { target: "player".into(), item: "dagger".into(), slot: Some(EquipSlot::Offhand) };
        assert_eq!(ron::from_str::<Action>(&ron::to_string(&left).unwrap()).unwrap(), left);
    }

    #[test]
    fn spell_effect_api() {
        let mut host = ScriptHost::new();
        host.load_source(
            r#"
            fn cast() { aim("hit"); }
            fn hit(x, y) {
                fly("fireball", x, y, "boom", #{ speed: 10, frames: [0, 3], light: 2.5 });
                effect("explosion", 4, 5.5);
                damage_area(x, y, 2, 4);
            }
            "#,
        )
        .unwrap();
        let mut w = WorldState::default();
        assert_eq!(host.call(&mut w, "cast", None), vec![Action::Aim { function: "hit".into() }]);
        // Lights, healing and the player's position; ints and floats mix freely.
        host.load_source(
            r#"fn glow() { player_light(5, 30.5); player_light(4, 10, #{ color: [255, 0, 0], flicker: true });
                light_at(player_x(), player_y() - 1, 3, 2.5); heal_area(1.5, 2, 2, 3); player_max_hp() + 0 }"#,
        )
        .unwrap();
        host.load_source("fn pause() { wait(1); wait(0.5); }").unwrap();
        // Cut-scenes: the function to play, scripted walks (tiles; decimals rounded down).
        host.load_source(r#"fn scene() { cutscene("intro"); place("player", 1, 18); walk_to("player", 5.7, 18); approach("guard", "player"); hide_ui(); show_ui(); }"#).unwrap();
        assert_eq!(
            host.call(&mut w, "scene", None),
            vec![
                Action::Cutscene { function: "intro".into() },
                Action::Place { target: "player".into(), x: 1, y: 18 },
                Action::WalkTo { target: "player".into(), x: 5, y: 18 },
                Action::Approach { target: "guard".into(), to: "player".into() },
                Action::SetUiVisible { visible: false },
                Action::SetUiVisible { visible: true },
            ]
        );
        host.load_source(r#"fn calm() { dim(0.8, 1.5); dim(2, -1); disable_spawners("forest"); enable_spawners("", "den"); defeat_enemies(); autosave(); }"#).unwrap();
        assert_eq!(
            host.call(&mut w, "calm", None),
            vec![
                Action::Dim { amount: 0.8, seconds: 1.5 },
                Action::Dim { amount: 1.0, seconds: 0.0 },
                Action::SetSpawners { map: "forest".into(), zone: String::new(), active: false },
                Action::SetSpawners { map: String::new(), zone: "den".into(), active: true },
                Action::DefeatEnemies,
                Action::Autosave,
            ]
        );
        assert_eq!(host.call(&mut w, "pause", None), vec![Action::Wait { seconds: 1.0 }, Action::Wait { seconds: 0.5 }]);
        host.set_player(PlayerInfo { x: 4.5, y: 6.0, max_hp: 12, facing: Facing::Up, ..Default::default() });
        assert_eq!(
            host.call(&mut w, "glow", None),
            vec![
                Action::PlayerLight { radius: 5.0, seconds: 30.5, color: crate::events::spell_light_color(), flicker: false },
                Action::PlayerLight { radius: 4.0, seconds: 10.0, color: [255, 0, 0], flicker: true },
                Action::LightAt { x: 4.5, y: 5.0, radius: 3.0, seconds: 2.5, color: [255, 200, 140], flicker: false },
                Action::HealArea { x: 1.5, y: 2.0, radius: 2.0, amount: 3 },
            ]
        );
        let a = host.call_args(&mut w, "hit", vec![Dynamic::from(3.5_f64), Dynamic::from(7_i64)], None);
        let fs = |sheet: &str, first, last, light| FxSprite { texture: sheet.into(), first, last, light, ..Default::default() };
        assert_eq!(
            a,
            vec![
                Action::Fly { sprite: fs("fireball", 0, 3, 2.5), x: 3.5, y: 7.0, speed: 10.0, function: "boom".into() },
                Action::Effect { sprite: fs("explosion", 0, 0, 0.0), x: 4.0, y: 5.5 },
                Action::DamageArea { x: 3.5, y: 7.0, radius: 2.0, damage: 4, damage_type: None },
            ]
        );
    }

    /// The examples in Documentation/manual/08-scripting.md compile, and the Rhai primer does what it says.
    #[test]
    fn documentation_examples() {
        let doc = include_str!("../../../../Documentation/manual/08-scripting.md");
        let blocks: Vec<&str> = doc.split("```rust").skip(1).filter_map(|b| b.split("```").next()).collect();
        assert!(blocks.len() >= 10, "{}", blocks.len());
        for b in &blocks {
            // Snippets of calls only (no function around them) are compiled inside one.
            let src = if b.contains("fn ") { b.to_string() } else { format!("fn snippet(x, y) {{ {b} }}") };
            let mut host = ScriptHost::new();
            host.load_source(&src).unwrap_or_else(|e| panic!("{e}\n{src}"));
        }
        let mut host = ScriptHost::new();
        host.load_source(blocks.iter().find(|b| b.contains("fn count_to_five")).unwrap()).unwrap();
        let mut w = WorldState::default();
        let mut run = |f: &str, args: Vec<Dynamic>| host.call_inner(&mut w, f, args, None).map(|v| v.to_string());
        assert_eq!(run("count_to_five", vec![]).as_deref(), Some("9"));
        assert_eq!(run("greet", vec![Dynamic::from("Mira")]).as_deref(), Some("Hello, Mira!"));
        assert!(run("lists_and_maps", vec![]).is_some());
        assert!(host.errors.is_empty(), "{:?}", host.errors);
    }

    #[test]
    fn patrol_api() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn walk() { patrol("guard", [[1, 2], [3, 4]]); stop_patrol("guard"); patrol("self"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "walk", None);
        assert_eq!(
            actions,
            vec![
                Action::Patrol { target: "guard".into(), active: true, points: vec![(1, 2), (3, 4)] },
                Action::Patrol { target: "guard".into(), active: false, points: vec![] },
                Action::Patrol { target: "self".into(), active: true, points: vec![] },
            ]
        );
        host.load_source(r#"fn day() { stop_schedule("mira"); follow_schedule("mira"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "day", None);
        assert_eq!(actions, vec![Action::Schedule { target: "mira".into(), active: false }, Action::Schedule { target: "mira".into(), active: true }]);
    }

    #[test]
    fn companion_api() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn party() { if !is_companion("guard") && companion_count() == 0 { follow("guard"); } stop_following("self"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "party", None);
        assert_eq!(actions, vec![Action::Companion { target: "guard".into(), join: true }, Action::Companion { target: "self".into(), join: false }]);
        let mut w = WorldState::default();
        w.party.members.push(crate::state::Companion { map: "village".into(), uid: 22, name: "guard".into(), ..Default::default() });
        assert!(host.call(&mut w, "party", None).len() == 1, "already following: only stop_following");
    }

    /// give_xp(amount, target) names the party member last; xp(name) reads its experience, xp_for_level the SRD's table.
    #[test]
    fn party_experience_api() {
        let mut host = ScriptHost::new();
        host.load_source(
            r#"fn grow() { give_xp(xp_for_level(3) - xp("guard"), "guard"); give_xp(10, "nobody"); give_xp(5); give_xp(7, "player"); }
               fn read() { [xp("guard"), xp("nobody"), xp_for_level(1), xp_for_level(3), xp_for_level(20), xp_for_level(99), xp()] }"#,
        )
        .unwrap();
        let mut w = WorldState { hero: crate::character::CharacterState { xp: 950, ..Default::default() }, ..Default::default() };
        w.party.members.push(crate::state::Companion { map: "village".into(), uid: 22, name: "guard".into(), sheet: crate::character::CharacterState { xp: 300, level: 2, ..Default::default() }, ..Default::default() });
        // (Nobody is no party member: nothing queued for them.)
        assert_eq!(
            host.call(&mut w, "grow", None),
            vec![Action::GiveXp { amount: 600, target: "guard".into() }, Action::GiveXp { amount: 5, target: String::new() }, Action::GiveXp { amount: 7, target: String::new() }]
        );
        let read = host.call_inner(&mut w, "read", vec![], None).unwrap_or_else(|| panic!("{:?}", host.errors)).into_typed_array::<i64>().unwrap();
        assert_eq!(read, vec![300, -1, 0, 900, 355_000, 355_000, 950]);
    }

    #[test]
    fn sleep_api() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn rest() { if !is_sitting() && !is_sleeping() { sleep(8); } sleep(2.5); }"#).unwrap();
        assert_eq!(host.call(&mut WorldState::default(), "rest", None), vec![Action::Sleep { hours: 8.0 }, Action::Sleep { hours: 2.5 }]);
        host.set_player(PlayerInfo { pose: "sit".into(), ..Default::default() });
        assert_eq!(host.call(&mut WorldState::default(), "rest", None), vec![Action::Sleep { hours: 2.5 }]);
    }

    #[test]
    fn event_api_tells_the_item_and_the_owner() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn gift() { if is_consumable(used_item()) { set_var(self_name() + "_" + used_item(), 1); } else { set_var("kept", 1); } }"#).unwrap();
        host.set_consumables(["bread".to_string()].into_iter().collect());
        let mut w = WorldState::default();
        host.set_event("bread", "tomas");
        host.call(&mut w, "gift", Some(7));
        assert_eq!(w.var("tomas_bread"), 1);
        host.set_event("old_boot", "tomas");
        host.call(&mut w, "gift", Some(7));
        assert_eq!(w.var("kept"), 1);
    }

    #[test]
    fn a_definitions_event_reads_what_its_placement_says() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn read_sign() { let t = self_text(); if t != "" { say(t); } }"#).unwrap();
        let mut w = WorldState::default();
        host.set_event("", "gate_sign");
        host.set_self_text("North: the mill");
        assert_eq!(host.call(&mut w, "read_sign", Some(3)).len(), 1);
        // The next event's owner without a text of its own says nothing.
        host.set_event("", "");
        assert!(host.call(&mut w, "read_sign", Some(4)).is_empty());
    }

    #[test]
    fn lockpick_api() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn puzzle() { lockpick(2, "vault"); then_call("after"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "puzzle", None);
        assert_eq!(actions[0], Action::Lockpick { difficulty: 2, var: "vault".into() });
    }

    #[test]
    fn achievement_api() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn hoard() { if !achievement_unlocked("hoard") { unlock_achievement("hoard"); } }"#).unwrap();
        assert_eq!(host.call(&mut WorldState::default(), "hoard", None), vec![Action::UnlockAchievement { id: "hoard".into() }]);
        host.set_achievements(["hoard".to_string()].into());
        assert!(host.call(&mut WorldState::default(), "hoard", None).is_empty());
    }

    #[test]
    fn crafting_api() {
        let mut host = ScriptHost::new();
        host.set_recipes(vec![crate::crafting::RecipeDef::new("brew", "potion", 1, vec![crate::inventory::ItemStack::new("herb", 2)], "alchemy")], Default::default());
        host.load_source(r#"fn table() { if can_craft("brew") { open_crafting("alchemy", "Alchemy table"); } else { open_crafting("alchemy"); } }"#).unwrap();
        let mut w = WorldState::default();
        assert_eq!(host.call(&mut w, "table", None), vec![Action::OpenCrafting { station: "alchemy".into(), title: String::new() }]);
        w.give_item("herb", 2);
        assert_eq!(host.call(&mut w, "table", None), vec![Action::OpenCrafting { station: "alchemy".into(), title: "Alchemy table".into() }]);
    }

    #[test]
    fn say_with_an_entity_as_speaker() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn talk() { say(SELF, "Hello"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "talk", Some(7));
        assert_eq!(actions, vec![Action::Dialog { speaker: "{uid:7}".into(), text: "Hello".into() }]);
        // Without an owner SELF is -1: no speaker.
        let actions = host.call(&mut WorldState::default(), "talk", None);
        assert_eq!(actions, vec![Action::Dialog { speaker: String::new(), text: "Hello".into() }]);
    }

    #[test]
    fn emotions_from_scripts() {
        let mut host = ScriptHost::new();
        host.load_source(r#"fn f() { emote("guard", "surprise", #{ wait: true, seconds: 1.5 }); say("Tilda", "Hello!", #{ emote: "joy" }); clear_emote("player"); }"#).unwrap();
        let actions = host.call(&mut WorldState::default(), "f", None);
        assert_eq!(
            actions,
            vec![
                Action::Emote { target: "guard".into(), emotion: "surprise".into(), seconds: 1.5, wait: true },
                // While the line is up, then taken away.
                Action::Emote { target: "Tilda".into(), emotion: "joy".into(), seconds: -1.0, wait: false },
                Action::Dialog { speaker: "Tilda".into(), text: "Hello!".into() },
                Action::ClearEmote { target: "Tilda".into() },
                Action::ClearEmote { target: "player".into() },
            ]
        );
    }

    #[test]
    fn errors_are_reported_not_fatal() {
        let mut host = ScriptHost::new();
        let mut world = WorldState::default();
        world.set_flag("keep", true);
        assert!(host.call(&mut world, "missing", None).is_empty());
        assert_eq!(host.errors.len(), 1);
        assert!(world.flag("keep"), "world must be restored after a failed call");
        host.load_source("fn spin() { loop {} }").unwrap();
        host.call(&mut world, "spin", None);
        assert_eq!(host.errors.len(), 2);
    }
}
