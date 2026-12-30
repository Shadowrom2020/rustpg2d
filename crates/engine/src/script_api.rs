//! The script API as the editor and the tools see it: every function the engine registers
//! (the files of `script/`), its parameters with what each expects, and a one-line description. One table
//! feeds the script editor's completion and signature hints, the agent server's API resource,
//! the renames and the script check (which arguments are ids: [`api_ids`]), the translation
//! templates (which arguments are texts) and the editor's flag / variable collectors. A test
//! keeps it complete against `script/` and `Documentation/manual/08-scripting.md`.

use std::sync::LazyLock;

use crate::script_refs::IdKind;

/// The script API's version: the engine's MAJOR.MINOR. Plugins name the version they need
/// (`PluginDef::api`); a plugin needing a newer one isn't loaded.
pub const API_VERSION: &str = "0.48";

/// What a function argument expects (drives completion inside string arguments).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arg {
    Item,
    Map,
    /// Spawn point on the map named by the first argument.
    Spawn,
    Sound,
    Quest,
    State,
    Skill,
    Spell,
    /// A texture's id (a sprite sheet's where frames are played).
    Texture,
    /// An options map: #{ key: value, ... }.
    Opts,
    /// "self", "player" or an entity name.
    Target,
    Flag,
    Var,
    /// A script function name.
    Func,
    /// "up" / "down" / "left" / "right".
    Dir,
    /// A condition: "poisoned", "prone", "exhaustion"… (until 0.27 a status effect).
    Effect,
    /// A character definition id.
    Character,
    /// "rain", "snow", "fog", "none", "default".
    Weather,
    /// Event name for emit().
    Event,
    /// A crafting recipe id.
    Recipe,
    Achievement,
    /// A crafting station (named by recipes).
    Station,
    /// A prop definition id.
    Prop,
    /// A faction id (the factions of the World page).
    Faction,
    /// A common event id.
    Common,
    /// Any text: a zone, order, mood or slot name.
    Text,
    /// A line players read (dialog, question, title): collected for translation and shown
    /// translated.
    Line,
    Num,
    Bool,
    List,
    /// A class id (Characters \u{203A} Classes).
    Class,
    /// A magical contagion id (Rules \u{203A} Contagions).
    Disease,
    /// A world map id (World \u{203A} World maps).
    WorldMap,
    /// A vehicle id (World \u{203A} Vehicles).
    Vehicle,
    /// A feat id (Rules \u{203A} Feats).
    Feat,
    /// A god's id (Characters \u{203A} Gods).
    God,
}

/// What a function gives back (Rhai's own signatures say it; a test keeps the table right).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ret {
    Num,
    Bool,
    Text,
    List,
    /// An options map.
    Map,
    /// Anything (a variable's value, a plugin parameter).
    Any,
}

pub struct ApiFn {
    pub name: &'static str,
    pub params: &'static [(&'static str, Arg)],
    /// What it gives back (`None` = nothing: a step, as `say` or `give_xp`).
    pub ret: Option<Ret>,
    /// It gives something back and also acts (rolls dice, gives items, spends money): the visual
    /// scripts run it as a step at its place, a query (`has_item`) is a value used where needed.
    pub acts: bool,
    pub doc: &'static str,
    /// The API version that added it ("" = before versions were kept, 0.26 or older).
    pub since: &'static str,
    /// Deprecated: what to use instead. It still works (until 2.0 once 1.0 is out); the script
    /// check warns and completion marks it.
    pub deprecated: Option<&'static str>,
}

/// The table's rows: `"name"(param: Kind, …) "description";`, optionally after
/// `[since "0.27"]` and `[deprecated "what to use instead"]`; a function that gives something back
/// says what after its parameters: `-> Bool` (a query) or `=> Num` (it also acts).
macro_rules! api {
    (@since) => { "" };
    (@since [since $v:literal] $($rest:tt)*) => { $v };
    (@since [$other:ident $v:literal] $($rest:tt)*) => { api!(@since $($rest)*) };
    (@dep) => { None };
    (@ret) => { None };
    (@ret $r:ident) => { Some(Ret::$r) };
    (@acts) => { false };
    (@acts $r:ident) => { true };
    (@dep [deprecated $v:literal] $($rest:tt)*) => { Some($v) };
    (@dep [$other:ident $v:literal] $($rest:tt)*) => { api!(@dep $($rest)*) };
    ($( $([$attr:ident $val:literal])* $name:literal ( $($p:ident : $k:ident),* ) $(-> $ret:ident)? $(=> $aret:ident)? $doc:literal;)*) => {
        &[$(ApiFn {
            name: $name,
            params: &[$((stringify!($p), Arg::$k)),*],
            ret: api!(@ret $($ret)? $($aret)?),
            acts: api!(@acts $($aret)?),
            doc: $doc,
            since: api!(@since $([$attr $val])*),
            deprecated: api!(@dep $([$attr $val])*),
        }),*]
    };
}

/// The API version as a script sees it (`api_version()`).
pub fn api_version() -> &'static str {
    API_VERSION
}

/// Functions the API had and no longer has: (name, the release that removed it, what to use
/// instead). A script calling one fails with Rhai's "Function not found"; the script check and
/// the game's error line say what replaces it.
pub const REMOVED: &[(&str, &str, &str)] = &[
    ("mana", "0.36", "slots_left(level)"),
    ("add_mana", "0.36", "restore_slots()"),
    ("apply_effect", "0.36", "apply_condition(target, condition, seconds, options)"),
    ("skill", "0.36", "is_proficient(skill)"),
    ("set_skill", "0.42", "set_proficient(skill, on)"),
    ("cure", "0.42", "remove_condition(target, condition)"),
    ("has_effect", "0.42", "has_condition(condition)"),
    ("heal_npc", "0.42", "heal_character(target, amount)"),
    ("set_frame", "0.42", "set_state(target, state)"),
];

/// Rhai's own words that may stand before a bracket without being a function's name.
pub const RHAI_WORDS: &[&str] = &[
    "let", "const", "if", "else", "switch", "while", "loop", "do", "until", "for", "in", "break", "continue", "return", "throw", "try", "catch", "fn", "private", "import", "export",
    "as", "global", "this", "true", "false",
];

/// The functions Rhai brings itself (its standard packages and what its parser knows), for the
/// script check (a test asks Rhai for them).
pub const RHAI_FUNCTIONS: &[&str] = &[
    "E", "Fn", "PI", "abs", "acos", "acosh", "all", "append", "as_string", "asin", "asinh", "atan", "atanh", "bits", "blob", "bytes", "call",
    "ceiling", "chars", "chop", "clear", "contains", "cos", "cosh", "crop", "curry", "debug", "dedup", "drain", "elapsed", "end", "ends_with", "eval",
    "exit", "exp", "extract", "fill_with", "filter", "find", "find_map", "floor", "for_each", "fraction", "get", "get_bit", "get_bits", "hypot",
    "index_of", "insert", "int", "is_anonymous", "is_def_fn", "is_def_var", "is_empty", "is_even", "is_exclusive", "is_finite", "is_inclusive",
    "is_infinite", "is_nan", "is_odd", "is_shared", "is_zero", "keys", "len", "ln", "log", "make_lower", "make_upper", "map", "max", "min", "mixin",
    "name", "order", "order_by", "order_desc", "pad", "parse_be_float", "parse_be_int", "parse_float", "parse_int", "parse_json", "parse_le_float",
    "parse_le_int", "pop", "print", "push", "range", "reduce", "reduce_rev", "remove", "replace", "retain", "reverse", "round", "set", "set_bit",
    "set_bits", "set_tag", "shift", "sign", "sin", "sinh", "sleep", "some", "sort", "sort_by", "sort_desc", "splice", "split", "split_rev", "sqrt",
    "start", "starts_with", "sub_string", "tag", "take", "tan", "tanh", "timestamp", "to_array", "to_binary", "to_blob", "to_chars", "to_debug",
    "to_degrees", "to_float", "to_hex", "to_int", "to_json", "to_lower", "to_octal", "to_radians", "to_string", "to_upper", "trim", "truncate",
    "type_of", "values", "write_ascii", "write_be", "write_le", "write_utf8", "zip",
];

/// The deprecated functions a script calls: (line, 1-based; function; what to use instead).
/// Comments and strings are skipped.
pub fn deprecated_calls(src: &str) -> Vec<(usize, &'static str, &'static str)> {
    calls_of(src, API.iter().filter_map(|f| f.deprecated.map(|d| (f.name, d))))
}

/// The removed functions ([`REMOVED`]) a script calls: (line, 1-based; function; what to use
/// instead). A function the script defines itself under such a name isn't one.
pub fn removed_calls(src: &str) -> Vec<(usize, &'static str, &'static str)> {
    let own = crate::script_refs::functions(src);
    calls_of(src, REMOVED.iter().filter(|(n, _, _)| !own.iter().any(|f| f.name == *n)).map(|(n, _, instead)| (*n, *instead)))
}

/// What to say after a script error that is a call of a removed function (Rhai's "Function not
/// found: mana ()"): " (mana() was removed in 0.36: use slots_left(level))".
pub fn removed_hint(error: &str) -> String {
    REMOVED
        .iter()
        .find(|(n, _, _)| error.contains(&format!("Function not found: {n} (")))
        .map(|(n, v, instead)| format!(" ({n}() was removed in {v}: use {instead})"))
        .unwrap_or_default()
}

/// Calls of the named functions in a script: (line, function, its note), one per function a line.
fn calls_of<'a>(src: &str, names: impl Iterator<Item = (&'a str, &'a str)> + Clone) -> Vec<(usize, &'a str, &'a str)> {
    let mut out = Vec::new();
    for (k, line) in src.lines().enumerate() {
        let code = strip_strings_and_comments(line);
        for (name, note) in names.clone() {
            let mut from = 0;
            while let Some(i) = code[from..].find(name) {
                let at = from + i;
                let before = code[..at].chars().next_back();
                let after = code[at + name.len()..].trim_start();
                let word_start = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'));
                if word_start && after.starts_with('(') && !code[..at].trim_end().ends_with("fn") {
                    out.push((k + 1, name, note));
                    break;
                }
                from = at + name.len();
            }
        }
    }
    out
}

/// A line of Rhai with string contents blanked and a `//` comment cut off.
fn strip_strings_and_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_str = false;
    let mut prev = ' ';
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            if c == '"' && prev != '\\' {
                in_str = false;
                out.push('"');
            } else {
                out.push(' ');
            }
        } else if c == '"' {
            in_str = true;
            out.push('"');
        } else if c == '/' && chars.peek() == Some(&'/') {
            break;
        } else {
            out.push(c);
        }
        prev = c;
    }
    out
}

/// The engine's script API (see [`crate::script`]). Overloads are listed separately.
pub const API: &[ApiFn] = api! {
    "flag"(name: Flag) -> Bool "Whether a flag is set";
    "set_flag"(name: Flag, value: Bool) "Sets or clears a flag (immediately)";
    "get_var"(name: Var) -> Num "Value of a variable (0 if unset)";
    "set_var"(name: Var, value: Num) "Sets a variable (immediately)";
    "queue_set_var"(name: Var, value: Num) "Sets a variable after the actions queued before it (e.g. after a dialog) (queued)";
    "add_var"(name: Var, amount: Num) "Adds to a variable (immediately)";
    "item_count"(item: Item) -> Num "How many of an item the player has; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.44"] "item_count"(item: Item, target: Target) -> Num "How many of an item one of the party has, in their bag and worn or held: \"player\" = the hero, a party member's name, \"self\" on the member's own triggers, e.g. item_count(\"rope\", \"dagny\"); -1 when that is no party member on this map";
    "has_item"(item: Item) -> Bool "Whether the player has the item; in an event a party member set off: that member's (speaker(), 0.44)";
    "give_item"(item: Item, count: Num) => Num "Gives items to the player (coins: the party's purse); returns how many didn't fit; in an event a party member set off: that member's (speaker(), 0.44)";
    "take_item"(item: Item, count: Num) => Num "Takes items from the player; returns how many were taken; in an event a party member set off: that member's (speaker(), 0.44)";
    "current_map"() -> Text "Name of the current map";
    "set_home"(map: Map, owned: Bool) "Makes a map the player's home (true) or no longer (false): furniture items can be placed there. Saved (immediately)";
    "is_home"(map: Map) -> Bool "Whether a map is one of the player's homes";
    "player_hp"() -> Num "The player's hit points; in an event a party member set off: that member's (speaker(), 0.44)";
    "player_name"() -> Text "The player's name";
    "player_sex"() -> Text "\"male\" or \"female\"; in an event a party member set off: that member's (its definition's sex, else by its look; 0.44)";
    "player_race"() -> Text "The player's race id (Characters \u{203A} Races in the Project browser, e.g. \"elf\"), \"\" without one; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "knows_language"(language: Text) -> Bool "Whether the hero speaks a language (\"dwarvish\", \"elvish\"…): their race's, the creator's picks and their background's";
    [since "0.28"] "has_resistance"(damage: Text) -> Bool "Whether the hero resists a damage type (\"fire\", \"poison\"…): their race's, a dragonborn's ancestry";
    [since "0.28"] "background"() -> Text "The hero's background id (Characters \u{203A} Backgrounds in the Project browser), \"\" without one";
    [since "0.28"] "race_choice"(choice: Text) -> List "What the hero picked for a racial choice in the creator, as an array (e.g. race_choice(\"elven-lineage\") = [\"drow\"]); empty when nothing was picked";
    "carry"(target: Target, prop: Prop) "A character (or \"player\") carries a prop in both hands, e.g. carry(\"player\", \"crate\"); while carrying it holds nothing else and the player can't attack (queued)";
    "stop_carrying"(target: Target) "Puts down what a character carries (queued)";
    "player_carrying"() -> Text "The prop the player carries (\"\" = none)";
    "player_faction"() -> Text "The player's faction id (their race's, else the player character's; \"\" without one)";
    "standing"(faction: Faction) -> Num "The player's standing with a faction (-100..100; at -20 or below its characters attack the player)";
    "change_standing"(faction: Faction, amount: Num) "Raises (or with a negative amount lowers) the player's standing with a faction; its characters turn hostile or calm down at once (queued)";
    [since "0.27"] "plugin_param"(plugin: Text, name: Text) -> Any "A plugin's parameter as the project set it in the Plugins window (else its default): a number, on / off or a text; () when the plugin or parameter isn't there";
    [since "0.38"] "plugin_key_down"(name: Text) -> Bool "Whether a plugin's key is held now where it counts (its when: exploring, fights, always); name = the key's name in plugin.ron, or \"plugin/name\" when two plugins use one";
    [since "0.38"] "plugin_key_label"(name: Text) -> Text "What a plugin's key is called now, as the player bound it (\"N\", \"Alt+Q\"), for a hint such as \"Press N\"; \"\" when it has no key";
    "set_faction"(target: Target, faction: Faction) "A character on this map (\"self\", a name) or \"player\" joins a faction; \"\" = back to its own (the placed character's, its definition's, its race's). Saved; who attacks whom changes at once (queued)";
    "faction_of"(target: Target) -> Text "The faction id a character belongs to now: \"player\", \"self\" (also SELF) or a name on this map; \"\" = none";
    "is_female"() -> Bool "Whether the player character is female; in an event a party member set off: whether that member is (0.44)";
    "is_male"() -> Bool "Whether the player character is male; in an event a party member set off: whether that member is (0.44)";
    "hour"() -> Num "Time of day in hours (0..24, e.g. 13.5 = half past one in the afternoon)";
    "day"() -> Num "The in-game day (0 on the first day; sleeping and midnight move it on), e.g. for things that happen once a day";
    "is_night"() -> Bool "Whether it is night (dark outdoors)";
    "is_sneaking"() -> Bool "Whether the player is sneaking (the sneak key: Left Ctrl or V)";
    "set_hour"(hour: Num) "Sets the time of day, e.g. set_hour(22); no time goes by: nothing runs down (pass_time() lets it pass) (queued)";
    [since "0.45"] "pass_time"(hours: Num) "Lets hours of the world's time go by at once (0.5 = half an hour), past midnight too: the clock moves on, crops grow, and conditions, spells, shapes and everything else that lasts run down, as on a journey; nobody rests (queued)";
    [since "0.28"] "roll"(dice: Text) => Num "Rolls dice such as \"2d6+3\", \"1d20+DEX\" or \"8d6\" (STR to CHA = the hero's ability modifier, PROF = the proficiency bonus) and returns the total; the roll goes into the roll log (immediately)";
    [since "0.32"] "trap_state"(target: Text) -> Text "The state of the trap of the zone or prop of that name on this map: \"armed\", \"found\", \"disarmed\", \"sprung\" (\"\" = no such trap)";
    [since "0.32"] "disarm_trap"(target: Text) "Disarms the trap of the zone or prop of that name on this map (a lever, a hidden switch) (queued)";
    [since "0.32"] "infect"(disease: Disease) "Exposes the hero to a magical contagion (Rules \u{203A} Contagions in the Project browser): its saving throw, then its onset; nothing while the hero is immune to it; in an event a party member set off: that member, with its own save (0.44) (queued)";
    [since "0.32"] "cure_disease"(disease: Disease) "Ends the hero's magical contagion (\"\" = every one); its exhaustion stays; in an event a party member set off: that member's (0.44) (queued)";
    [since "0.32"] "has_disease"(disease: Disease) -> Bool "Whether the hero has the magical contagion, incubating or sick (\"\" = any); in an event a party member set off: whether that member has it (0.44) (immediately)";
    [since "0.42"] "curse"(target: Target, name: Text) "Curses \"player\", \"self\" or a character with a curse of that name (SRD 5.2.1, Curses) until magic ends it: Remove Curse, Greater Restoration, remove_curse(); what it does is up to the game's events (queued)";
    [since "0.42"] "curse"(target: Target, name: Text, seconds: Num) "Like curse(), for seconds (0 = until magic ends it) (queued)";
    [since "0.42"] "remove_curse"(target: Target) "Ends every curse on \"player\", \"self\" or a character, as Remove Curse does; the hero's attunement to cursed magic items ends with it (queued)";
    [since "0.42"] "has_curse"(name: Text) -> Bool "Whether the hero has the curse of that name (a cursed item's curse is named by the item's id; \"\" = any curse) (immediately); in an event a party member set off: that member (speaker(), 0.45)";
    [since "0.35"] "change_shape"(who: Target, form: Character) "A character (its name or \"self\") takes the shape of a character definition (a lycanthrope's animal) and keeps its hit points; change_shape(who, \"\") or own_shape(who) changes it back (queued)";
    [since "0.35"] "change_shape"(who: Target, form: Character, keep_hp: Bool) "Like change_shape(); keep_hp false gives the shape hit points of its own (its definition's, full) and brings the old ones back with its own shape; at 0 in the shape it is itself again, the rest of the damage taken from the old ones (queued)";
    [since "0.35"] "own_shape"(who: Target) "A character (its name or \"self\") in another shape is itself again (queued)";
    [since "0.32"] "poison"(target: Target, item: Item) "Exposes the hero (\"player\") or a character to the poison of an item (the SRD's poisons): its Constitution save, damage and conditions (a drugged ale, a gas trap) (queued)";
    [since "0.32"] "prop_hp"(target: Target) -> Num "A prop's hit points as an object (its name or \"self\"; -1 without object statistics)";
    [since "0.32"] "damage_prop"(target: Target, amount: Num) "Damages a prop with object statistics past its threshold; at 0 hit points it breaks (queued)";
    [since "0.32"] "damage_prop"(target: Target, amount: Num, damage_type: Text) "Like damage_prop(), of a damage type (\"fire\"; poison and psychic do nothing to objects) (queued)";
    [since "0.32"] "search_roll"() -> Num "The total of the hero's last search (the action bar's Search: Perception), -1 before the first; *Search found* compares it";
    [since "0.32"] "passive"(what: Skill) -> Num "The passive check of the hero (of the party member who leads, outside fights): 10 + the bonus, +5 with advantage, -5 with disadvantage (dim light for Perception), 0 when looking in darkness; -1 for an unknown name (immediately); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.32"] "group_check"(what: Skill, dc: Num) => Bool "A group check: the hero and every companion on the map roll against the DC; true when at least half succeed (immediately)";
    [since "0.32"] "contest"(what: Skill, name: Text) => Bool "A contest: the hero's check against the same check of a character on the map (by name; \"self\" = the script's owner) with a stat block; true when the hero's total (outside fights the leader's) is higher (immediately)";
    [since "0.32"] "contest"(what: Skill, name: Text, against: Skill) => Bool "Like contest(), the character rolling another check: contest(\"stealth\", \"Guard\", \"perception\") (immediately)";
    [since "0.28"] "check"(what: Skill, dc: Num) => Bool "An ability check of the hero (outside fights of the party member who leads: leader()) against a DC: a skill (\"persuasion\"), an ability (\"str\") or ability:tool (\"dex:thieves-tools\"); true on a success. Rolled at once, shown on screen and in the roll log; Check passed conditions see it (immediately); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "check"(what: Skill, dc: Num, mode: Text) => Bool "Like check(); mode \"advantage\" or \"disadvantage\" rolls two d20s and keeps the higher or lower (immediately)";
    [since "0.28"] "save"(ability: Text, dc: Num) => Bool "A saving throw of the hero (\"dex\", \"wis\", ...) against a DC; true on a success (immediately); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.28"] "save"(ability: Text, dc: Num, mode: Text) => Bool "Like save(); mode \"advantage\" or \"disadvantage\" (immediately); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.28"] "modifier"(what: Skill) -> Num "The hero's bonus: an ability's modifier (\"str\"), a skill's or ability:tool's check bonus with proficiency (outside fights the leader's), or a saving throw's (\"save:dex\"); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "ability"(ability: Text) -> Num "The hero's ability score: \"str\", \"dex\", \"con\", \"int\", \"wis\" or \"cha\" (1 to 30); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "set_ability"(ability: Text, score: Num) "Sets one of the hero's ability scores (1 to 30) (immediately)";
    [since "0.28"] "proficiency"() -> Num "The hero's proficiency bonus by level (+2 at levels 1-4 up to +6 at 17-20)";
    [since "0.28"] "is_proficient"(what: Skill) -> Bool "Whether the hero is proficient in a skill (\"stealth\"), a tool (\"thieves-tools\") or a saving throw (\"save:dex\"); skills and tools outside fights: the leader; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "set_proficient"(what: Skill, on: Bool) "Makes the hero proficient in a skill, tool or saving throw, or takes it away (immediately)";
    [since "0.28"] "armor_class"() -> Num "The hero's armor class by the SRD: the body armor's (10 + the DEX modifier without), a shield's bonus, unarmored defense, magic";
    [since "0.28"] "hit_dice"() -> Num "The hit dice the hero has left (one per level; spent and regained by resting); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.28"] "npc_stat"(target: Target, field: Text) -> Num "A value of a character's SRD stat block: \"str\" to \"cha\", \"ac\", \"hp\", \"speed\" (feet), \"darkvision\" (feet) or \"xp\"; target \"self\" (also SELF) or a name on this map; -1 without a stat block";
    "knows_spell"(spell: Spell) -> Bool "Whether the hero knows the spell (a cantrip or a known spell, the spellbook's) or has it prepared; in an event a party member set off: that member's (speaker(), 0.44)";
    "learn_spell"(spell: Spell) "Teaches the hero a spell: only when their class's spell list has it (the SRD's rule; a wizard adds it to the spellbook) (queued)";
    [since "0.31"] "money"() -> Num "The hero's money in copper pieces: every coin carried by its worth (gp 100, sp 10, cp 1, ep 50, pp 1000)";
    [since "0.31"] "give_money"(cp: Num) "Gives the hero money in the fewest gold, silver and copper pieces, e.g. give_money(250) = 2 gp 5 sp";
    [since "0.31"] "take_money"(cp: Num) => Bool "Takes money from the hero's coins, the change given back; false (nothing taken) when they have less";
    [since "0.32"] "eat"(days: Num) "The hero eats this many days' worth of food (a ration = 1, a meal = 0.5): what Food and water counts when the project's rules turn it on (queued)";
    [since "0.32"] "drink"(days: Num) "The hero drinks this many days' worth of water (a waterskin = 0.5, a well = 1): what Food and water counts when the project's rules turn it on (queued)";
    [since "0.32"] "carried_weight"() -> Num "Pounds the hero carries: the bag and what they wear and hold (the purse weighs nothing)";
    [since "0.44"] "carried_weight"(target: Target) -> Num "Pounds one of the party carries, their own bag and gear: \"player\" = the hero, a party member's name, \"self\" on the member's own triggers; -1 when that is no party member on this map";
    [since "0.44"] "carrying_capacity"() -> Num "The hero's carrying capacity in pounds (15 lb a point of STR): over it they move at 5 ft, over twice it not at all";
    [since "0.44"] "carrying_capacity"(target: Target) -> Num "One of the party's carrying capacity in pounds, by their own STR and size (Tiny half, Large twice…): \"player\" = the hero, a party member's name, \"self\"; -1 when that is no party member on this map";
    [since "0.32"] "fall"(feet: Num) "The hero falls this many feet (a trapdoor, a collapsing floor): 1d6 bludgeoning per 10 ft (at most 20d6) into the roll log, prone for a moment; they stay where they are (queued)";
    [since "0.42"] "in_chasm"(target: Target) -> Bool "Whether \"player\", \"self\" (also SELF) or a character on this map lies at the bottom of a chasm (a ground material with a depth) it fell into";
    [since "0.42"] "is_chasm"(x: Num, y: Num) -> Bool "Whether tile (x, y) of this map is a chasm: a ground material with a depth (not where a deck such as a bridge carries walkers over it, nor where the collision layer paints the tile walkable)";
    [since "0.42"] "climb_out"(target: Target) "\"player\", \"self\" or a character at the bottom of a chasm tries to climb out: Strength (Athletics), DC 10 up to 20 ft deep, 15 deeper (a climber or a flier needs none); in a fight only on its turn, and it takes its movement (queued)";
    [since "0.31"] "format_money"(cp: Num) -> Text "A sum in copper pieces as it reads in the player's language: format_money(150) = \"1 gp 5 sp\"";
    [since "0.30"] "spell_slots"(level: Num) -> Num "How many spell slots of a level (1-9) the hero has at their class level";
    [since "0.30"] "slots_left"(level: Num) -> Num "Spell slots of a level (1-9) the hero has left until a rest";
    [since "0.46"] "spell_dc"() -> Num "The hero's spell save DC, what a creature's saving throw against their spells must reach; in an event a party member set off (a spell it cast): that member's";
    [since "0.30"] "restore_slots"() "Gives the hero all their spell slots back (a potion, a shrine)";
    [since "0.30"] "prepare_spell"(spell: Spell) => Bool "Prepares a spell for the hero (a preparing caster: cleric, druid, paladin, wizard), as far as their count allows; false when it can't";
    [since "0.30"] "is_prepared"(spell: Spell) -> Bool "Whether the hero has a spell prepared";
    [since "0.30"] "concentrating"() -> Text "The id of the spell the hero concentrates on, \"\" when none; in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.30"] "cast_spell"(spell: Spell) "The hero casts a spell outside a fight on themselves, with a slot; in an event a party member set off, that member casts it on itself (queued)";
    [since "0.30"] "cast_spell"(spell: Spell, target: Target, free: Bool) "The hero (in an event a party member set off: that member) casts a spell on a target (\"\" = the caster, \"player\" = the hero, or a character on this map), free = without a slot (queued)";
    "xp"() -> Num "All the experience points the player has gained (experience and levels)";
    "level"() -> Num "The player's level (1 = the first); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "xp"(target: Target) -> Num "A party member's experience points, by its name: xp(\"dagny\") (\"player\" = the hero's); -1 when no party member has that name";
    [since "0.42"] "xp_for_level"(level: Num) -> Num "The least experience a character of that level (1-20) has, by the SRD's table: xp_for_level(3) = 900";
    [since "0.28"] "apply_condition"(target: Target, condition: Effect, seconds: Num) "A condition on \"player\" or a character (by its name, else the first of that character definition): \"poisoned\", \"prone\", \"stunned\", \"exhaustion\" (one level)… for seconds (0 = until removed or a rest) (queued)";
    [since "0.28"] "apply_condition"(target: Target, condition: Effect, seconds: Num, options: Opts) "Like apply_condition(); options #{ save: \"con\", dc: 12 (a saving throw keeps it off), damage: \"1d4\", type: \"poison\" (damage every round = 6 s; type \"heal\" = healing), level: 2 (exhaustion levels) }; condition \"\" = only the damage or healing (queued)";
    [since "0.28"] "remove_condition"(target: Target, condition: Effect) "Ends a condition on \"player\" or a character (found as by apply_condition) (all levels of exhaustion); \"\" or \"all\" = every condition and ongoing damage (queued)";
    [since "0.28"] "has_condition"(condition: Effect) -> Bool "Whether the hero has a condition (\"any\" = any); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.28"] "has_condition"(target: Target, condition: Effect) -> Bool "Whether \"player\", \"self\" (also SELF) or a character on this map has a condition";
    [since "0.28"] "srd_attribution"() -> Text "The SRD 5.2.1's attribution (CC BY 4.0) when the project uses SRD content (its checkbox on the Rules page), else \"\": for credits a script shows";
    [since "0.28"] "exhaustion"() -> Num "The hero's level of exhaustion (0-6); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.28"] "set_exhaustion"(level: Num) "Sets the hero's exhaustion (0 = none, 6 = death); each level takes 2 off every d20 test and 5 ft off the speed (SRD 5.2.1) (immediately); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.42"] "give_heroic_inspiration"() -> Bool "Gives the hero Heroic Inspiration (SRD 5.2.1: one at a time); false when it is held already (immediately); in an event a party member set off: that member (speaker(), 0.45)";
    [since "0.42"] "has_heroic_inspiration"() -> Bool "Whether the hero holds Heroic Inspiration; in an event a party member set off: that member (speaker(), 0.45)";
    [since "0.42"] "take_heroic_inspiration"() -> Bool "Takes the hero's Heroic Inspiration away unspent; whether there was one (immediately); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.28"] "short_rest"() "Opens the rest window: the hero and the party members spend hit dice (each its die + CON), an hour passes (queued)";
    [since "0.28"] "long_rest"() "A long rest of 8 hours for the whole party: full HP, all the hit dice back, one level of exhaustion less (SRD 5.2.1), conditions with a shorter duration over (queued)";
    [since "0.28"] "long_rest"(hours: Num) "Like long_rest(), for some hours (queued)";
    [since "0.46"] "hours_until_long_rest"() -> Num "Hours until a long rest may begin again that gives its benefits, e.g. 9.5 (one a day, SRD 5.2.1: it begins at least 16 hours after the last one ended); 0.0 when one is possible now";
    [since "0.29"] "start_combat"() "Starts a turn-based fight with the hostile characters within 12 tiles of the player; their allies and the party join (queued)";
    [since "0.29"] "in_combat"() -> Bool "Whether a turn-based fight is going on";
    [since "0.29"] "combat_round"() -> Num "The round of the fight going on (1 = the first; 0 = no fight)";
    [since "0.30"] "class"() -> Text "The hero's (first) class id (Characters \u{203A} Classes in the Project browser), \"\" without one; classes() lists all; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.30"] "subclass"() -> Text "The hero's subclass id (\"champion\", \"thief\"), \"\" before they chose one; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.30"] "class_level"() -> Num "The hero's level in their (first) class (0 without a class); with several classes level() is the character level; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "class_level"(class: Class) -> Num "The hero's level in one of their classes, e.g. class_level(\"wizard\") (0: not one of theirs; multiclassing); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "classes"() -> List "The hero's classes as their ids, the first one first (several after multiclassing; empty without a class); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.30"] "resource"(resource: Text) -> Num "Uses left of one of the hero's class resources, e.g. resource(\"rage\"), resource(\"ki\"), resource(\"lay-on-hands\") (its hit points); 0 without it. A short or long rest gives them back";
    [since "0.30"] "has_feature"(feature: Text) -> Bool "Whether the hero has a class feature or racial trait at their level, e.g. has_feature(\"second-wind\"); chosen options count (a subclass's); a feat taken there is has_feat(); in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.45"] "has_feature"(feature: Text, target: Target) -> Bool "Whether one of the party has a class feature or racial trait: \"player\" = the hero, a party member's name, \"self\" on a member's own events (false: no such member), e.g. has_feature(\"thieves-cant\", \"Wren\")";
    [since "0.42"] "give_feat"(feat: Feat) "The hero takes a feat (SRD 5.2.1), whatever its prerequisite asks; one it has already only when the feat is repeatable. What it asks to choose takes the first options (queued)";
    [since "0.42"] "has_feat"(feat: Feat) -> Bool "Whether the hero has taken a feat, at a level-up, in the creator or given, e.g. has_feat(\"alert\"); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "feats"() -> List "The feats the hero has taken, as their ids (a repeatable one as often as taken); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "alignment"() -> Text "The hero's alignment as words: \"lawful good\", \"neutral\", \"chaotic evil\"; \"\" when the hero has none (the creator's step switched off); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "alignment_law"() -> Text "The hero's alignment on the law axis: \"lawful\", \"neutral\" or \"chaotic\" (\"\" = none); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "alignment_morality"() -> Text "The hero's alignment on the morality axis: \"good\", \"neutral\" or \"evil\" (\"\" = none); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "alignment_is"(test: Text) -> Bool "Whether the hero's alignment passes a test as the condition Alignment is... does, in words: alignment_is(\"lawful good\"), alignment_is(\"any good\"), alignment_is(\"chaotic\"), alignment_is(\"lawful or neutral good\"); !alignment_is(\"evil\") = not evil. A hero without an alignment passes none; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "set_alignment"(alignment: Text) "Sets the hero's alignment: set_alignment(\"chaotic good\"), set_alignment(\"neutral\"); \"\" = none (queued)";
    [since "0.42"] "set_alignment_law"(law: Text) "Moves the hero's alignment on the law axis only: \"lawful\", \"neutral\" or \"chaotic\" (queued)";
    [since "0.42"] "set_alignment_morality"(morality: Text) "Moves the hero's alignment on the morality axis only: \"good\", \"neutral\" or \"evil\" (queued)";
    [since "0.42"] "god"() -> Text "The id of the god the hero worships (\"\" = none); in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "worships"(god: God) -> Bool "Whether the hero worships this god; worships(\"\") = any god; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.42"] "set_god"(god: God) "The hero worships this god from now on; \"\" = none (queued)";
    [since "0.42"] "god_alignment"(god: God) -> Text "A god's alignment as words (\"lawful good\"; \"\" for an unknown god or one without): a temple compares it with alignment()";
    [since "0.30"] "level_up_pending"() -> Bool "Whether level-up choices (the hero's or a party member's) wait for the level-up window";
    [since "0.30"] "set_class"(target: Target, class: Class) "Gives the hero (\"player\") or a party member a class: its saving throws and proficiencies; the level's choices open the level-up window (queued)";
    [since "0.30"] "set_class"(target: Target, class: Class, level: Num) "Like set_class(target, class), at this level, with its experience and hit points (the hero too since 0.45) (queued)";
    "defeated_count"(character: Character) -> Num "How many characters of this definition the player has defeated (the bestiary's count), e.g. defeated_count(\"slime\")";
    "shake"(seconds: Num) "Shakes the screen like a hit for a while: earthquakes, explosions (queued)";
    "shake"(seconds: Num, strength: Num) "Shakes the screen; strength 1 = like a hit, 2 = twice as hard (queued)";
    "set_weather"(kind: Weather) "Weather of the current map: \"rain\", \"snow\", \"fog\", \"none\" or \"default\" (the map's own); kept in the save game (queued)";
    "set_weather"(kind: Weather, intensity: Num) "Weather of the current map with a strength from 0 to 1, e.g. set_weather(\"rain\", 0.8) (queued)";
    "set_map_weather"(map: Map, kind: Weather, intensity: Num) "Weather of another map, e.g. set_map_weather(\"forest\", \"fog\", 0.5) (queued)";
    "weather"() -> Text "The current map's weather: \"none\", \"rain\", \"snow\" or \"fog\"";
    "weather_intensity"() -> Num "The current weather's strength (0 to 1)";
    [since "0.42"] "set_wind"(toward: Num, strength: Num) "The wind of the current map: the way it blows in degrees (0 north, 90 east, 180 south, 270 west) and its strength from 0 (calm) to 1 (a storm), e.g. set_wind(90, 0.8); it moves still water, sways the trees and slants the rain; kept in the save game (queued)";
    [since "0.42"] "set_map_wind"(map: Map, toward: Num, strength: Num) "The wind of another map, e.g. set_map_wind(\"harbour\", 270, 0.6) (queued)";
    [since "0.42"] "reset_wind"() "The current map's wind back to the map's own (queued)";
    [since "0.42"] "wind_toward"() -> Num "The way the wind blows on the current map now, in degrees (0 north, 90 east)";
    [since "0.42"] "wind_strength"() -> Num "How strong the wind on the current map is now (0 calm to 1 a storm; heavy rain makes it stronger, none blows indoors)";
    "hp_of"(target: Target) -> Num "A character's HP right now: \"player\", \"self\" (also SELF), or a name on this map; -1 if there is no such character";
    [since "0.38"] "corpses"() -> List "The corpses lying on this map (defeated characters holding their loot), as uids, the oldest first: for c in corpses() { if loot_left(c) > 0 { ... } }";
    [since "0.38"] "loot_left"(corpse: Num) -> Num "How many items a corpse on this map still holds (0 = emptied), by its uid from corpses() or SELF in its *Looted* trigger; -1 when there is no such corpse (gone, or not on this map)";
    "give_xp"(amount: Num) "Gives experience; enough of it raises the level (negative takes it away, the level never drops) (queued)";
    [since "0.42"] "give_xp"(amount: Num, target: Target) "Gives experience to a party member: the amount first, then who, give_xp(50, \"dagny\") (\"self\" on the member's own triggers, \"player\" = the hero); it levels up from it as the hero does, its choices wait in the level-up window. Not shared with the hero; someone who is no party member gets nothing (queued)";
    "damage_around"(damage: Num, radius: Num) "Damages every hostile character within radius tiles of the player; the player, the party and peaceful characters are never hurt (queued)";
    [since "0.28"] "damage_around"(damage: Num, radius: Num, damage_type: Text) "Like damage_around(), of a damage type (\"fire\", \"cold\"…; resistances halve it) (queued)";
    "player_light"(radius: Num, seconds: Num) "Lights the player's surroundings for a while (queued)";
    "player_light"(radius: Num, seconds: Num, options: Opts) "Like player_light(); options #{ color: [r, g, b], flicker: true } (queued)";
    "light_at"(x: Num, y: Num, radius: Num, seconds: Num) "A light at tile x, y for a while, fading out at the end (queued)";
    "light_at"(x: Num, y: Num, radius: Num, seconds: Num, options: Opts) "Like light_at(); options #{ color: [r, g, b], flicker: true } (queued)";
    "heal_area"(x: Num, y: Num, radius: Num, amount: Num) "Heals the player and friendly characters within radius tiles of tile x, y (queued)";
    "equip"(target: Target, item: Item) "Puts an item into its slot on a character (clothing, armor, weapon, left hand); what it wore there is carried instead. The player takes it from the inventory (queued)";
    [since "0.36"] "equip"(target: Target, item: Item, slot: Text) "Like equip(), into a slot: \"weapon\", \"offhand\" (the left hand: a shield, a light, or a light melee weapon for fighting with two), \"ring2\", \"head\"… as unequip() names them. A slot that doesn't take the item puts nothing on; the log says why, e.g. equip(\"player\", \"dagger\", \"offhand\") (queued)";
    "unequip"(target: Target, slot: Text) "Takes off what a character wears in \"clothing\", \"head\", \"body\", \"weapon\", \"offhand\" or \"tool\" (into its carried items) (queued)";
    "give_item_to"(target: Target, item: Item, count: Num) "Adds items to what a character carries (dropped when it is defeated); a party member's bag takes what fits, the rest falls at its feet (queued)";
    "take_item_from"(target: Target, item: Item, count: Num) "Takes items from what a character carries (queued)";
    "teach_spell"(target: Target, spell: Spell) "Teaches a party member a spell, when its class's list has it; it casts it in fights when the player plays its turns (queued)";
    "npc_knows_spell"(target: Target, spell: Spell) -> Bool "Whether a character on the map has learned a spell (teach_spell, or a scroll given to a companion)";
    "add_stock"(target: Target, item: Item, count: Num) "Adds items to a merchant's stock, e.g. what a villager produced (queued)";
    "set_stock"(target: Target, item: Item, count: Num) "Sets how many of an item a merchant has; 0 removes it from the stock (queued)";
    "stock_of"(target: Target, item: Item) -> Num "How many of an item a merchant on the map has (999 = unlimited; 0 if none)";
    "show_image"(texture: Texture) "Shows a picture over the game (a texture drawn whole, scaled down to fit the window); the event waits until the player closes it (queued)";
    "move_route"(target: Target, steps: List) "A character (or \"player\") walks a list of steps; the event waits until it is done: \"move up 2\", \"toward 1\", \"away 1\" (the player), \"turn left\", \"turn random\", \"face player\", \"wait 0.5\", \"jump 1,0\", \"speed 2\" (times its usual speed), \"anim wave 1.5\" (a clip for seconds), \"sound blip\", \"through on\", \"script name\". A step whose tile is taken is left out (queued)";
    "move_route"(target: Target, steps: List, options: Opts) "Like move_route(); options #{ repeat: true (again and again; the event doesn't wait), skip: false (wait until a taken tile is free), wait: false } (queued)";
    "get_text"(name: Text) -> Text "A text variable's value (\"\" when unset); {name} in texts shows it";
    "set_text"(name: Text, value: Text) "Sets a text variable (shown by {name} placeholders; saved) (immediately)";
    "input_number"(text: Line, var: Var, min: Num, max: Num) "Asks the player for a whole number between min and max (a window with the text) and puts it into a variable; the event waits (queued)";
    "input_text"(text: Line, var: Text, max_length: Num) "Asks the player for a text (a name, a password; prefilled with the text variable's value) and puts it into a text variable; the event waits (queued)";
    "call_common"(id: Common) "Runs a common event's actions (Story \u{203A} Common events in the Project browser), as an action of this event would (queued)";
    "timer_start"(name: Text, seconds: Num) "Starts (or restarts) a hidden timer; when it runs out nothing runs (check it with timer_left()). Timers pause while any window, menu or dialog is open, and are saved (immediately)";
    "timer_start"(name: Text, seconds: Num, options: Opts) "Like timer_start(); options #{ shown: true (at the top of the screen), run: \"function\" (runs when it runs out), event: \"name\" (fires that custom event) } (immediately)";
    "timer_left"(name: Text) -> Num "Seconds left on a timer (0 when it isn't running)";
    "timer_stop"(name: Text) "Stops a timer: nothing runs (immediately)";
    "tint_screen"(color: Text, seconds: Num) "Colours the whole screen over seconds: a colour name, \"#rrggbb\" (a light tint), \"#rrggbbaa\" (aa = how strongly) or [r, g, b, a]; stays until changed, saved with the game (queued)";
    "clear_tint"(seconds: Num) "Takes the screen tint away over seconds (queued)";
    "flash_screen"(color: Text, seconds: Num) "A flash of a colour fading out over seconds (lightning, magic); left out when the player turned off screen effects (queued)";
    "fade_out"(seconds: Num) "Fades the screen to black over seconds and waits; it stays black across map changes until fade_in() (dialogs show over it) (queued)";
    "fade_out"(seconds: Num, color: Text) "Fades to a colour instead of black (queued)";
    "fade_in"(seconds: Num) "Fades the screen back in over seconds and waits (queued)";
    "camera_to"(x: Num, y: Num) "Pans the camera to tile x, y over a second and waits; it stays there while the event or cut-scene runs, then glides back to the player (queued)";
    "camera_to"(x: Num, y: Num, options: Opts) "Like camera_to(); options #{ seconds: 2, easing: \"in_out\" (linear, in, out, in_out), zoom: 2 (twice as close; 1 = usual), wait: false } (queued)";
    "camera_follow"(target: Target) "Pans the camera to a character (\"self\", a name) and follows it as it moves, while the event runs (queued)";
    "camera_follow"(target: Target, options: Opts) "Like camera_follow(); options #{ seconds, easing, zoom, wait } (queued)";
    "camera_reset"() "Pans the camera back to the player (0.8 s) and waits (queued)";
    "camera_reset"(seconds: Num) "Pans the camera back to the player over seconds (0 = at once) (queued)";
    "scroll_text"(text: Line) "Rolls text up the screen over black (credits, a story intro; lines starting with \"# \" are headings, \"\\n\" starts a line) and waits until it has gone; holding confirm speeds it up, cancel skips it. Works from a title screen entry too (queued)";
    "scroll_text"(text: Line, options: Opts) "Like scroll_text(); options #{ speed: 40 (screen pixels per second), background: \"#102030\" (a colour name, \"#rrggbb\", \"#rrggbbaa\" or [r, g, b, a]; a see-through one shows the map) } (queued)";
    "picture_show"(layer: Num, texture: Texture, x: Num, y: Num) "Shows a picture on a layer (1 to 100, drawn in number order above the map and below the HUD; replaces what the layer showed): a texture (a frame of it when it is a sprite sheet), x, y screen pixels from the top left corner. Saved with the game (queued)";
    "picture_show"(layer: Num, texture: Texture, x: Num, y: Num, options: Opts) "Like picture_show(); options #{ frame: 0, anchor: \"center\" (top_left, top, top_right, left, center, right, bottom_left, bottom, bottom_right), on_map: true (x, y = a map tile, the picture's middle on it), scale: 2, opacity: 0.5, rotation: 90 (degrees), tint: \"gold\" (a colour name, \"#rrggbb\" or [r, g, b]), blend: \"add\" } (queued)";
    "picture_move"(layer: Num, options: Opts) "Moves a picture: options #{ x, y, scale, opacity, rotation, tint (the targets; left out = unchanged), seconds: 1, easing: \"in_out\" (linear, in, out, in_out), wait: true (the event waits until it is there) } (queued)";
    "picture_erase"(layer: Num) "Takes the picture of a layer away (0 = every picture) (queued)";
    "hud_text"(id: Text, x: Num, y: Num, text: Line) "Puts a line on the HUD (replaces the element with this id): x, y = pixels from the top left corner; placeholders such as {coins} (a variable), {item:coin} (how many the player has) or {player} are filled in every frame. Saved with the game (immediately)";
    "hud_text"(id: Text, x: Num, y: Num, text: Line, options: Opts) "Like hud_text(); options #{ anchor: \"top_right\" (top_left, top, top_right, left, center, right, bottom_left, bottom, bottom_right: x, y count inwards from there), size: 24, color: \"gold\" (a colour name or \"#rrggbb\") } (immediately)";
    "hud_image"(id: Text, x: Num, y: Num, texture: Texture, frame: Num) "Puts a texture (a frame of it when it is a sprite sheet) on the HUD (drawn at 2x); saved with the game (immediately)";
    "hud_image"(id: Text, x: Num, y: Num, texture: Texture, frame: Num, options: Opts) "Like hud_image(); options #{ anchor: \"top_right\", scale: 3 } (immediately)";
    "hud_bar"(id: Text, x: Num, y: Num, width: Num, value: Text, max: Text, color: Text) "Puts a bar on the HUD: value and max are each a variable name, a number, \"hp:NAME\" (a character's HP on this map; \"hp:player\" the player's) or \"max_hp:NAME\"; it follows them every frame. Saved with the game (immediately)";
    "hud_bar"(id: Text, x: Num, y: Num, width: Num, value: Text, max: Text, color: Text, options: Opts) "Like hud_bar(); options #{ anchor: \"top\", label: \"Grumbold\" (a name over the bar, translated) } (immediately)";
    [since "0.27"] "hud_minimap"(id: Text, x: Num, y: Num, size: Num) "Puts a small map on the HUD: a square of size pixels around the player, like the map screen (24 tiles across). Saved with the game (immediately)";
    [since "0.27"] "hud_minimap"(id: Text, x: Num, y: Num, size: Num, options: Opts) "Like hud_minimap(); options #{ anchor: \"top_right\", tiles: 32 } (how many tiles across) (immediately)";
    "hud_remove"(id: Text) "Takes a HUD element away (immediately)";
    "hud_clear"() "Takes every HUD element the scripts set away (immediately)";
    "window_open"(id: Text, title: Line, rows: List) "Opens a window over the game (it pauses the game; Esc closes it). rows: an array of lines (strings, placeholders filled in), #{ image: \"texture\", frame: 0 } pictures and #{ button: \"Label\", run: \"function\" } buttons that run a script function (the window stays open: open it again with the same id to refresh it, or call window_close()). Not saved (after the function)";
    "window_close"() "Closes the window a script opened (after the function)";
    "show_image"(texture: Texture, options: Opts) "Like show_image(); options #{ wait: false (stays under the following dialogs until the event ends or hide_image()), scroll: true (a tall picture pans down and back up), speed: pixels per second, scale: 2 (pixel art bigger) } (queued)";
    "hide_image"() "Takes away a picture shown with show_image() (queued)";
    "hide_ui"() "Hides the HUD (status frame, clock, action bar, buttons), e.g. for a cut-scene; dialogs still show. The player shows it again with H (queued)";
    "show_ui"() "Shows the HUD again after hide_ui() or H (queued)";
    "player_x"() -> Num "The player's x position in tiles (fractional; the feet)";
    "player_y"() -> Num "The player's y position in tiles (fractional; the feet)";
    "player_max_hp"() -> Num "The player's maximum hit points; in an event a party member set off: that member's (speaker(), 0.44)";
    "player_facing"() -> Text "Where the player looks: \"up\", \"down\", \"left\" or \"right\"";
    "aim"(function: Func) "Magic targeting: the player's next click calls function(x, y) with the target in tiles; in a spell's script the spell is paid then (queued)";
    "fly"(texture: Texture, x: Num, y: Num, function: Func) "A sprite sheet's frames, animated, fly from the player to tile x, y, then calls function(x, y) (queued)";
    "fly"(texture: Texture, x: Num, y: Num, function: Func, options: Opts) "Like fly(); options #{ speed: tiles/s, frames: [first, last] or tag: \"animation\", fps, scale, light: radius, color: [r, g, b] } (queued)";
    "effect"(texture: Texture, x: Num, y: Num) "Plays a sprite sheet's frames once, centered on tile x, y (explosions) (queued)";
    "effect"(texture: Texture, x: Num, y: Num, options: Opts) "Like effect(); options #{ frames: [first, last] or tag: \"animation\", fps, scale, light: radius, color: [r, g, b], shake: seconds } (queued)";
    "damage_area"(x: Num, y: Num, radius: Num, damage: Num) "Damages every hostile character within radius tiles of tile x, y; the player, the party and peaceful characters are never hurt (queued)";
    [since "0.28"] "damage_area"(x: Num, y: Num, radius: Num, damage: Num, damage_type: Text) "Like damage_area(), of a damage type (\"fire\"…; resistances halve it) (queued)";
    [since "0.46"] "douse"(x: Num, y: Num, radius: Num) "Water falls within radius tiles of tile x, y: the fires on creatures and things there go out (queued)";
    "text"(text: Line) -> Text "Fills in {player}, {speaker}, {sir|madam}, {speaker:sir|madam} and {variable} placeholders";
    "random"(n: Num) => Num "Random integer from 0 to n-1";
    "say"(text: Line) "Shows a dialog (queued)";
    "say"(speaker: Line, text: Line) "Shows a dialog with a speaker name (queued)";
    "say"(entity: Num, text: Line) "Shows a dialog with an entity's name as speaker, e.g. say(SELF, \"...\") (queued)";
    "say"(speaker: Line, text: Line, options: Opts) "A dialog line with options: #{ mood: \"worried\" } shows the speaker's portrait for that mood for this line, #{ emote: \"joy\" } an emotion over the speaker's head (queued)";
    "say_at"(at: Text, text: Line) "Shows a dialog at \"top\", \"middle\" or \"bottom\" of the screen (queued)";
    "say_at"(at: Text, speaker: Line, text: Line) "Shows a dialog with a speaker name at \"top\", \"middle\" or \"bottom\" of the screen (queued)";
    "choice"(text: Line, options: List, var: Var) "Asks a question; the chosen index goes into the variable (queued)";
    [since "0.42"] "choice_shown"(text: Line, options: List, shown: List, var: Var) "Like choice(), offering only the options whose entry in shown is true (a missing entry: shown); the variable gets the option's own number, the hidden ones counted, or -1 when none is shown (nothing is asked then) (queued)";
    "teleport"(map: Map, spawn: Spawn) "Moves the player to a spawn point on a map (queued)";
    [since "0.38"] "open_world_map"(world: WorldMap) "Opens the travel screen of a world map, the party at the place whose map this is (else where it was last on it) (queued)";
    [since "0.38"] "open_world_map"(world: WorldMap, place: Text) "Opens the travel screen of a world map with the party at a place (its id on that world map), which becomes known (queued)";
    [since "0.38"] "travel_to"(world: WorldMap, place: Text) "Travels to a place of a world map at once: the journey along the route from where the party is plays on the travel screen, whatever the route needs; with no route between them the party arrives there at once (queued)";
    [since "0.41"] "travel_by"(world: WorldMap, place: Text, vehicle: Vehicle) "Travels to a place of a world map with a vehicle (its id): a vehicle of the party's lying where it is, else the passage on one sold there; its fare or upkeep is paid (\"Paid ...\"), its encounters and rules apply, the map fades out as it casts off and the screen fades out as it arrives. No such way, a closed route or too little money: only a message (queued)";
    [since "0.41"] "passage_fare"(world: WorldMap, place: Text) -> Num "The fare in copper pieces of the passage sold where the party is to a place of a world map (the world map's own number, as the travel screen says it); -1 when none is sold there";
    [since "0.41"] "passage_hours"(world: WorldMap, place: Text) -> Num "The hours the passage sold where the party is to a place of a world map takes; -1 when none is sold there";
    [since "0.38"] "know_place"(world: WorldMap, place: Text) "Makes a place of a world map known: it shows on the travel screen with its routes (immediately, saved)";
    [since "0.38"] "knows_place"(world: WorldMap, place: Text) -> Bool "Whether the party knows a place of a world map (known from the start, or discovered)";
    [since "0.38"] "world_place"() -> Text "The id of the place the party is at on a world map (where it last travelled to, or the place whose map it entered); \"\" for none";
    [since "0.38"] "journey_to"() -> Text "The id of the place the journey under way ends at; \"\" when the party isn't travelling";
    [since "0.38"] "journey_delay"(hours: Num) "Delays the journey under way: the party waits so many hours (on the clock) before it walks on (an event on the way: a storm, a broken wheel) (immediately, saved)";
    [since "0.38"] "journey_turn_back"() "Turns the journey under way back: the party walks back to the place it started from, taking the hours it took to get here; nothing more happens on the way (immediately, saved)";
    [since "0.38"] "journey_detour"(place: Text) -> Bool "Ends the journey under way at another place of its world map (a detour): the party goes straight there from where it is, in the hours that were left; the place becomes known; false without a journey or such a place (immediately, saved)";
    [since "0.38"] "journey_detour"(place: Text, hours: Num) -> Bool "The same, the way there taking so many hours (immediately, saved)";
    [since "0.38"] "give_vehicle"(vehicle: Vehicle) "The party gets a vehicle (a horse, a boat, a ship), lying at the place of a world map where the party is (queued)";
    [since "0.38"] "give_vehicle"(vehicle: Vehicle, world: WorldMap, place: Text) "The party gets a vehicle lying at a place of a world map (queued)";
    [since "0.38"] "take_vehicle"(vehicle: Vehicle) "The party loses a vehicle it owns (sold, sunk): the one lying where the party is, else the first (queued)";
    [since "0.38"] "has_vehicle"(vehicle: Vehicle) -> Bool "Whether the party owns a vehicle of that definition";
    [since "0.38"] "vehicles"() -> List "The vehicles the party owns, as their definitions' ids (one each, the oldest first)";
    [since "0.38"] "vehicle_place"(vehicle: Vehicle) -> Text "The id of the place where the party's vehicle lies (the first of that definition); \"\" when it owns none";
    [since "0.38"] "journey_vehicle"() -> Text "The vehicle the journey under way is made with (its id); \"\" on foot or when the party isn't travelling";
    "set_active"(target: Target, active: Bool) "Shows / hides an entity (queued)";
    "set_state"(target: Target, state: State) "Switches a prop to one of its states (queued)";
    "move_by"(target: Target, dx: Num, dy: Num) "Moves a character by tiles (queued)";
    "face"(target: Target, direction: Dir) "Turns a character (queued)";
    "wait"(seconds: Num) "Waits before the next queued action";
    "emit"(event: Event) "Fires a custom event (queued)";
    "then_call"(function: Func) "Calls another script function after the queued actions";
    "cutscene"(function: Func) "Plays a script function as a cut-scene: HUD hidden, black bars, everyone else waits until its actions are done (queued)";
    "walk_to"(target: Target, x: Num, y: Num) "Walks a character (or the player) onto tile x, y in a straight line, through walls and whatever else stands in the way: go round with one walk_to() for each corner (queued, blocks until it arrives)";
    "approach"(target: Target, other: Target) "Walks a character up to another one, a tile before it, in a straight line, through walls and whatever else stands in the way; then both face each other (queued, blocks)";
    "place"(target: Target, x: Num, y: Num) "Puts a character (by its name, else the first of that character definition; or the player) on tile x, y at once (queued)";
    "dim"(amount: Num, seconds: Num) "Darkens the scene to amount (0 = normal, 1 = deep night) over seconds, so lights show by day; a cut-scene's end brightens it again (queued)";
    "disable_spawners"(map: Map) "Switches off every enemy spawner of a map (\"\" = this one); their characters here vanish. Saved (queued)";
    "disable_spawners"(map: Map, zone: Text) "Switches off one spawner zone of a map by name (queued)";
    "enable_spawners"(map: Map) "Switches a map's spawners on again (queued)";
    "defeat_enemies"() "Defeats every hostile character on the current map at once: loot drops, their Defeated triggers run (queued)";
    "autosave"() "Saves to the Autosave slot once the running event (dialogs, cut-scene) has finished (queued)";
    "enable_spawners"(map: Map, zone: Text) "Switches one spawner zone switched off by name on again (queued)";
    "heal"(amount: Num) "Heals the player (queued)";
    "order"(target: Target, order: Text) "Tells a companion (or \"all\") what to do: \"attack\", \"defend\" (only what attacks you), \"passive\" (no fighting), \"stay\" (wait here), \"follow\" (queued)";
    "order_of"(name: Text) -> Text "How a companion fights: \"attack\", \"defend\" or \"passive\" (\"\" = no companion of that name)";
    "emote"(target: Target, emotion: Text) "Shows an emotion over a character's head (\"player\" too) for 2.5 s: a tag of an Emotions sprite sheet (\"surprise\", \"joy\", \"sleepy\", ...) (queued)";
    "emote"(target: Target, emotion: Text, options: Opts) "Like emote(); options #{ seconds: 4 (below 0: until clear_emote), wait: true (the script's next actions wait until it is over) } (queued)";
    "clear_emote"(target: Target) "Takes a character's emotion away (queued)";
    [since "0.48"] "carried_items"() -> List "The ids of the items the hero carries, worn and held first, then the bag, each once (a dead member's body is not among them); in an event a party member set off: that member's (speaker())";
    [since "0.48"] "item_title"(item: Item) -> Text "An item's name as players read it (\"\" when there is no such item)";
    [since "0.48"] "item_weight"(item: Item) -> Num "What one of an item weighs in pounds";
    "used_item"() -> Text "The item the player used on the trigger's owner (its 'Use item' trigger; \"\" for other events), e.g. for gifts";
    "self_name"() -> Text "The name of the placed character or prop whose trigger runs the script (\"\" if it has none)";
    [since "0.36"] "self_text"() -> Text "What the placed prop or character whose trigger runs the script says where it stands: its Text in the map's Inspector (a sign's words; \"\" if it has none). A definition's event reads it, so one sign definition says something else at every place: if self_text() != \"\" { say(self_text()); }";
    "is_consumable"(item: Item) -> Bool "Whether an item is used up when used (the game already took one when a 'Use item' trigger reacted to it)";
    [since "0.31"] "attuned"(item: Item) -> Bool "Whether the hero is attuned to the magic item; in an event a party member set off: that member's (speaker(), 0.44)";
    [since "0.31"] "attune"(item: Item) => Bool "Attunes the hero to a magic item they carry at once (no hour passes; else by the rules of the window); false when they don't have it, it needs no attunement or isn't for their classes or race, they are attuned to it already, or to three; a cursed item curses them; in an event a party member set off: that member (speaker(), 0.45)";
    [since "0.31"] "end_attunement"(item: Item) => Bool "Ends the hero's attunement to a magic item; false when they weren't attuned or its curse binds them; in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.31"] "item_charges"(item: Item) -> Num "The charges left on the hero's first stack of a magic item (worn first, then the bag); -1 when they don't have it or it has no charges; in an event a party member set off: that member's (speaker(), 0.45)";
    [since "0.32"] "knocked_out"(name: Text) -> Bool "Whether a fight knocked out a character of this name (or definition id) instead of killing it: the player chose Knock out at its finishing blow";
    [since "0.31"] "set_item_charges"(item: Item, charges: Num) => Bool "Sets the charges left on the hero's first stack of a magic item (at most its charges); false when they don't have it or it has no charges; in an event a party member set off: that member's (speaker(), 0.45)";
    "rush_to"(target: Target, to: Target) "A fighting character (Chase behaviour) runs to where another character (or \"player\") is, following it for 15 s, and fights whoever it sees on the way: a chief calling his men (queued)";
    "bark"(target: Target, text: Line) "A short line in a speech bubble over a character's head (\"player\" too) that doesn't stop play; it stays by its length (queued)";
    "bark"(target: Target, text: Line, seconds: Num) "Like bark(), for `seconds` (queued)";
    "mood"(target: Target, mood: Text) "A character's portrait shows that mood (its definition's mood portrait) until changed or the event ends; \"\" = its usual one (queued)";
    "open_companion"(target: Target) "Opens a companion's window (its gear and bag next to the player's inventory) once the event is over (queued)";
    "is_staying"(name: Text) -> Bool "Whether a companion was told to wait where it is";
    [since "0.27"] "heal_character"(target: Target, amount: Num) "Heals a character by name (a companion, any character with HP; \"player\" = the player); a negative amount hurts it (queued)";
    [since "0.27"] "api_version"() -> Text "The script API version of this engine, e.g. \"0.27\" (plugins and scripts can check what they may use)";
    "play_sound"(sound: Sound) "Plays a sound (queued)";
    "play_sound"(sound: Sound, options: Opts) "Plays a sound with options #{ volume: 0.5 (times its own), pitch: 1.5 (2 = an octave higher and faster, 0.5 = lower), pan: -1 (left) .. 1 (right) } (queued)";
    "play_music"(sound: Sound) "Plays music (queued)";
    "play_music"(sound: Sound, seconds: Num) "Crossfades to the music over seconds: the old track fades out while the new one fades in (queued)";
    "play_music_effect"(sound: Sound) "Plays a music effect (a fanfare) once: the music ducks under it and comes back after (queued)";
    "play_music_effect"(sound: Sound, options: Opts) "Like play_music_effect(); options #{ wait: true } (the event waits until it is over) (queued)";
    "set_locked"(target: Target, locked: Bool) "Locks / unlocks a prop (queued); an unlocked door stays closed";
    "is_locked"(target: Target) -> Bool "Whether a prop on this map is locked (false without a lock)";
    "open_shop"(target: Target) "Opens a merchant's trade window (queued)";
    "patrol"(target: Target) "Starts a character's own patrol route (queued)";
    "patrol"(target: Target, points: List) "Patrols [[x, y], ...] tile waypoints (queued)";
    "stop_patrol"(target: Target) "Stops a character's patrol (queued)";
    "sleep"(hours: Num) "The player sleeps that many hours: the night passes, HP and spell slots are restored (a long rest) (queued, blocks)";
    "is_sitting"() -> Bool "Whether the player sits on a chair or bench";
    "is_sleeping"() -> Bool "Whether the player lies in a bed or the night is passing";
    "lockpick"(dc: Num, var: Var) "Picks a lock in a custom puzzle: a DEX (Thieves' Tools) check against the DC; 1 (picked) or 0 goes into the variable (queued)";
    [since "0.46"] "near"(x: Num, y: Num, tiles: Num) -> List "What stands within so many tiles of tile x, y (0 = on the whole map), the nearest first: each a map with target (\"#uid\", for every function that takes a target), uid, kind (\"character\", \"prop\", \"item\", \"corpse\"), id (its definition's), title, x, y, distance (tiles), toward (\"north\" to \"north-west\", \"here\"), state, states, type (a creature's), mind (its Intelligence), hostile, party, alive, locked, lockable (it has a lock) and magic";
    [since "0.46"] "use_thing"(target: Target) "Works a thing from afar as if the player used it: a door, a lever, a chest; its Interact triggers run (queued)";
    [since "0.46"] "reveal_map"(x: Num, y: Num, tiles: Num) "Uncovers the map around tile x, y on the minimap and the map window, as if the hero had been there";
    [since "0.46"] "turn_hostile"(target: Target) "A character turns hostile to the party for a day: it fights or runs off the map, as its definition's When it turns hostile says, and its Turns hostile triggers run (queued, saved)";
    [since "0.46"] "calm_down"(target: Target) "A character that turned hostile calms down: its faction's standing and its definition decide again (queued, saved)";
    [since "0.46"] "send_home"(target: Target, map: Map, spot: Text) "Sends a character home, healed and no longer hostile, out of the fight it may be in: to a spot of a map (\"\" = this one): a spawn point's name, a piece of furniture's (a bed it lies in) or a tile \"x,y\". It stays there with its daily routine off; still the same character: its name, quests and events (queued, saved)";
    [since "0.46"] "send_home"(target: Target, map: Map, spot: Text, options: Opts) "Like send_home(); options #{ hour: 7.0 (the hour it takes up its day again, the next time the clock shows it), heal: false (as hurt as it is), calm: false (still hostile) } (queued, saved)";
    [since "0.45"] "pick_pocket"(target: Target) "The one who acts tries a character's pocket: a DEX (Sleight of Hand) check against its passive Perception; unnoticed they get all its coins, else one of the first thing it carries. Its Pocket picked or Pocket: caught triggers say how it went (queued)";
    "unlock_achievement"(id: Achievement) "Unlocks an achievement for the player (queued; kept across save games)";
    "achievement_unlocked"(id: Achievement) -> Bool "Whether the player has unlocked an achievement";
    [since "0.48"] "open_store"(name: Text, title: Line, slots: Num) "Opens a store of the party's under a title: a chest's window for a bag that lies on no map, saved with the game and opened from anywhere, beside the bag of the hero, or of the party member who set the event off. slots (1 to 64): how many stacks it holds, its limit; the store is made when there is none of that name, and one made smaller keeps the slots that hold something (after the event)";
    [since "0.48"] "has_store"(name: Text) -> Bool "Whether the party has a store of that name (open_store() made it), empty or not";
    [since "0.48"] "fetch_item"(item: Item) => Text "One of an item comes into the hero's bag (in an event a party member set off: that member's) from where it lies without anybody carrying it, on any map: \"store\" = it was in a store of the party's, \"chest\" = in a container that was opened, or a corpse, \"ground\" = where it was dropped; \"full\" = it lies somewhere, but the bag has no free slot; \"\" = it lies nowhere (somebody has it, a merchant too, or there is none) (immediately)";
    "open_crafting"(station: Station) "Opens the crafting window with the station's recipes (queued)";
    "open_crafting"(station: Station, title: Line) "Opens the crafting window with a title, e.g. \"Alchemy table\" (queued)";
    "can_craft"(recipe: Recipe) -> Bool "Whether the player has the ingredients (and skill) for a recipe";
    "follow"(target: Target) "The character joins the player as a companion (queued, saved)";
    "stop_following"(target: Target) "The companion leaves: stays on its own map, else goes back home (queued)";
    "is_companion"(name: Text) -> Bool "Whether the character with that name follows the player";
    "companion_count"() -> Num "How many companions follow the player";
    [since "0.44"] "join_party"(target: Target) "The character joins the party, as follow() does: not when the party is full. One not on this map comes from wherever it is: a character waiting (wait_at), a member the player made, or one placed on another map, by name or definition id (queued, saved)";
    [since "0.44"] "leave_party"(target: Target) "The party member leaves, as stop_following() does: stays on its own map, else goes back home (queued)";
    [since "0.44"] "wait_at"(target: Target, map: Map, spawn: Text) "A character who isn't in the party waits from now on at a spawn point of a map (for a character's *Left the party*: a member who leaves picks a tavern and waits there): by name (a ready-made character, a member the player made, one waiting already) or \"self\"; its placement stays away and its schedule off until it joins again; join_party(name) asks it from any map (queued, saved)";
    [since "0.44"] "wait_at"(target: Target, map: Map) "wait_at() at the map's first spawn point";
    [since "0.44"] "is_own_member"(name: Text) -> Bool "Whether the character with that name is a party member the player made on the step *Your party* (in the party or not)";
    [since "0.44"] "waiting_members"() -> List "The characters waiting for the party away from their place: an array of #{ name, map, at, own } (at = the spawn point, \"\" = where it left; own = a member the player made)";
    [since "0.44"] "party_size"() -> Num "How many characters the party holds now, the hero included";
    [since "0.44"] "party_max"() -> Num "The most the party holds, the hero included (the setting *The party's size*)";
    [since "0.44"] "party_full"() -> Bool "Whether the party is full: nobody more can join";
    [since "0.44"] "leader"() -> Text "The name of the one who leads the party: \"player\" for the hero, else the member's; outside fights the ability checks made for the party are the leader's";
    [since "0.44"] "set_leader"(target: Target) "Makes a party member lead (by name; \"self\" = the script's owner), or the hero (\"player\"): not one who is down (immediately, saved)";
    [since "0.44"] "walk_alone"(target: Target) "Outside fights the keys and clicks walk one of the party alone, the others wait where they stand: a party member by name (\"self\" = the script's owner), or the hero (\"player\"); not one who is down. A map change ends it (not saved)";
    [since "0.44"] "walk_together"() "The whole party walks again: the hero ahead, the members following (after walk_alone)";
    [since "0.44"] "walking"() -> Text "Who walks: \"party\" while the whole party does, \"player\" while the hero walks alone, else the name of the party member walked alone";
    [since "0.44"] "speaker"() -> Text "Who set the running event off: the name of the party member who talked, used or opened something or walked into the zone, \"player\" for the hero (and for an event nobody in particular set off: a timer, a map's start). has_item(), give_item(), knows_spell(), level(), check()… then mean that one";
    [since "0.44"] "set_formation"(id: Text) -> Bool "The formation the party walks in outside fights: \"columns\" (two columns), \"wedge\", \"file\" (single file), \"diamond\", or the player's own \"own1\" / \"own2\"; the leader walks in front, the formation turns with the way it walks (saved). False for an unknown id";
    [since "0.44"] "formation"() -> Text "The id of the formation the party walks in (\"columns\" unless another was chosen)";
    [since "0.44"] "set_own_formation"(n: Num, slots: List) -> Bool "Sets the player's own formation 1 or 2: slots as [[column, row], ...], one per party member in the party's order (the leader's first, then the hero unless it leads, then the members as they joined), columns -3 to 3 across (+ = to the right of the way the leader walks), rows 0 to 7 back; no two on one tile, nobody in front of the leader's (saved). False, and why on the log, when they don't fit";
    [since "0.44"] "is_dead"(name: Text) -> Bool "Whether the party member with that name died (it is no member any more; magic or revive() brings it back)";
    [since "0.44"] "dead_members"() -> List "The names of the party members who died, the first to die first: for n in dead_members() { ... }";
    [since "0.44"] "revive"(name: Text) -> Bool "Brings a dead party member back with 1 hit point, without its body (a temple's service): where its body lies on this map, else beside the hero; it joins the party again if there is room. False when nobody of that name is dead (queued, saved)";
    [since "0.44"] "revive"(name: Text, hp: Num) -> Bool "revive() with this many hit points (0 = all)";
    [since "0.44"] "has_body"(name: Text) -> Bool "Whether a dead party member's body is at hand: carried by the hero or a party member, or lying on this map";
    [since "0.48"] "keep_body"(name: Text, days: Num) -> Bool "The body of a dead party member keeps for so many days from now (Gentle Repose: 10): they don't count for the time limits of the magic that brings back the dead (Revivify's minute stands still too), and the body doesn't decay, not even when the party leaves its map. For a body that keeps already the longer of the two counts. False when nobody of that name is dead";
    "stop_schedule"(target: Target) "The character stops following its daily schedule and stays where it is (queued, saved)";
    "follow_schedule"(target: Target) "The character follows its daily schedule again (queued)";
    "start_quest"(quest: Quest) "Starts a quest (queued)";
    "advance_quest"(quest: Quest) "Moves a quest to its next stage (queued)";
    "set_quest_stage"(quest: Quest, stage: Num) "Sets a quest's stage (queued)";
    "complete_quest"(quest: Quest) "Completes a quest (queued)";
    "fail_quest"(quest: Quest) "Fails a quest (queued)";
    [since "0.46"] "cancel_quest"(quest: Quest) "Cancels a quest, as its giver's death does: the journal keeps it as cancelled; one not started yet can't be started any more (queued)";
    "quest_stage"(quest: Quest) -> Num "Current stage of a quest (-1 = not started)";
    "quest_active"(quest: Quest) -> Bool "Whether a quest is active";
    "quest_done"(quest: Quest) -> Bool "Whether a quest is completed";
    [since "0.46"] "quest_cancelled"(quest: Quest) -> Bool "Whether a quest is cancelled (its giver died, or an event cancelled it), started or not";
    [since "0.38"] "quest_log"() -> List "The active quests, newest first as the journal lists them: an array of #{ id, title, goal, stage } (goal = the current stage's objective; title and goal as written: a HUD line or a window translates them and fills their {placeholders})";
};

impl Arg {
    /// Ids of the project (or fixed words): the editor offers them as soon as the argument starts.
    pub fn is_id(self) -> bool {
        !matches!(self, Arg::Text | Arg::Line | Arg::Num | Arg::Bool | Arg::List | Arg::Opts)
    }

    /// The kind of id this argument names (`None` for texts, numbers, targets, …): what renames
    /// rewrite and the script check verifies.
    pub fn id_kind(self) -> Option<IdKind> {
        Some(match self {
            Arg::Item => IdKind::Item,
            Arg::Map => IdKind::Map,
            Arg::Spawn => IdKind::Spawn,
            Arg::Sound => IdKind::Sound,
            Arg::Quest => IdKind::Quest,
            Arg::State => IdKind::State,
            Arg::Skill => IdKind::Skill,
            Arg::Spell => IdKind::Spell,
            Arg::Texture => IdKind::Texture,
            Arg::Character => IdKind::Character,
            Arg::Recipe => IdKind::Recipe,
            Arg::Achievement => IdKind::Achievement,
            Arg::Prop => IdKind::Prop,
            Arg::Common => IdKind::CommonEvent,
            Arg::Class => IdKind::Class,
            Arg::Disease => IdKind::Disease,
            Arg::WorldMap => IdKind::WorldMap,
            Arg::Vehicle => IdKind::Vehicle,
            Arg::Feat => IdKind::Feat,
            Arg::God => IdKind::God,
            _ => return None,
        })
    }
}

/// The API functions' id arguments: (function, argument index, kind), from the table.
pub fn api_ids() -> &'static [(&'static str, usize, IdKind)] {
    static IDS: LazyLock<Vec<(&'static str, usize, IdKind)>> = LazyLock::new(|| {
        let mut out: Vec<(&str, usize, IdKind)> = API.iter().flat_map(|f| f.params.iter().enumerate().filter_map(move |(i, (_, a))| a.id_kind().map(|k| (f.name, i, k)))).collect();
        out.dedup();
        out
    });
    &IDS
}

/// What argument `index` of `function` expects in any of its overloads (`None`: not an API
/// function, or no such argument).
pub fn arg_kinds(function: &str, index: usize) -> impl Iterator<Item = Arg> + '_ {
    API.iter().filter(move |f| f.name == function).filter_map(move |f| f.params.get(index).map(|(_, a)| *a))
}

/// Does argument `index` of `function` carry a line players read (dialogs, questions, titles)?
pub fn is_text_arg(function: &str, index: usize) -> bool {
    arg_kinds(function, index).any(|a| a == Arg::Line)
}

#[cfg(test)]
mod tests {
    /// What each function gives back is what Rhai says it does (the visual scripts' nodes rely on
    /// it): `None` for nothing, numbers for i64 / f64, Any for a dynamic value.
    #[test]
    fn return_types_match_rhai() {
        let sigs = crate::script::ScriptHost::new().signatures();
        let mut wrong = Vec::new();
        for f in API {
            let mine: Vec<&String> = sigs.iter().filter(|s| s.split('(').next() == Some(f.name) && {
                let args = s.split('(').nth(1).and_then(|a| a.split(')').next()).unwrap_or("");
                (if args.trim().is_empty() { 0 } else { args.matches(',').count() + 1 }) == f.params.len()
            }).collect();
            let rets: std::collections::BTreeSet<Option<Ret>> = mine.iter().map(|s| match s.split(" -> ").nth(1) {
                None => None,
                Some("i64" | "f64") => Some(Ret::Num),
                Some("bool") => Some(Ret::Bool),
                Some("string") => Some(Ret::Text),
                Some("array") => Some(Ret::List),
                Some("map") => Some(Ret::Map),
                Some(_) => Some(Ret::Any),
            }).collect();
            let want = if rets.len() == 1 { rets.into_iter().next().unwrap() } else { Some(Ret::Any) };
            if mine.is_empty() || want != f.ret {
                wrong.push(format!("{}/{}: table {:?}, Rhai {:?}", f.name, f.params.len(), f.ret, mine));
            }
            assert!(!f.acts || f.ret.is_some(), "{} acts but gives nothing back: use -> for a query", f.name);
        }
        assert!(wrong.is_empty(), "return types (-> Kind in the table): {wrong:#?}");
    }

    use super::*;

    /// [`RHAI_FUNCTIONS`] is what a Rhai engine without the script API has (and the functions its
    /// parser handles itself, which it doesn't list).
    #[test]
    fn rhais_own_functions_are_known() {
        let mut names: std::collections::BTreeSet<String> = rhai::Engine::new()
            .gen_fn_signatures(true)
            .iter()
            .filter_map(|s| s.split('(').next())
            .map(|n| n.trim().rsplit("::").next().unwrap().to_string())
            .filter(|n| n.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .collect();
        names.extend(["Fn", "call", "curry", "is_shared", "eval", "is_def_fn", "is_def_var", "type_of", "print", "debug"].map(String::from));
        // (Only with Rhai's feature `metadata`, which the tests alone have.)
        names.remove("get_fn_metadata_list");
        let mine: std::collections::BTreeSet<String> = RHAI_FUNCTIONS.iter().map(|n| n.to_string()).collect();
        assert_eq!(mine, names, "{}", names.iter().map(|n| format!("\"{n}\", ")).collect::<String>());
    }

    /// Every function the engine registers for scripts is in the completion table.
    #[test]
    fn api_table_is_complete() {
        // (Every file of `script/`: the sections register their own.)
        let src: String = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/script")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        let registered: std::collections::BTreeSet<&str> = src.split("register_fn(\"").skip(1).filter_map(|s| s.split('"').next()).collect();
        assert!(registered.len() > 60, "{registered:?}");
        let missing: Vec<&&str> = registered.iter().filter(|n| !API.iter().any(|f| f.name == **n)).collect();
        assert!(missing.is_empty(), "not in the completion table: {missing:?}");
        // ... and the table has nothing the engine doesn't know.
        let unknown: Vec<&str> = API.iter().map(|f| f.name).filter(|n| !registered.contains(n)).collect();
        assert!(unknown.is_empty(), "not registered in the engine: {unknown:?}");
        // ... and Documentation/manual/08-scripting.md describes every one.
        let doc = include_str!("../../../Documentation/manual/08-scripting.md");
        let undocumented: Vec<&&str> = registered.iter().filter(|n| !doc.contains(&format!("`{n}("))).collect();
        assert!(undocumented.is_empty(), "missing in Documentation/manual/08-scripting.md: {undocumented:?}");
    }

    /// Functions added since versions were kept say so in the manual, deprecated ones say what
    /// replaces them.
    #[test]
    fn versions_and_deprecations_are_documented() {
        let doc = include_str!("../../../Documentation/manual/08-scripting.md");
        let row = |name: &str| doc.lines().find(|l| l.starts_with(&format!("| `{name}("))).unwrap_or_else(|| panic!("no manual row for {name}")).to_string();
        for f in API.iter().filter(|f| !f.since.is_empty()) {
            assert!(row(f.name).contains(&format!("since {}", f.since)), "08-scripting.md: {} should say *(since {})*", f.name, f.since);
        }
        for f in API.iter().filter(|f| f.deprecated.is_some()) {
            assert!(row(f.name).contains("Deprecated"), "08-scripting.md: {} should say it is deprecated", f.name);
            let new = f.deprecated.unwrap().split('(').next().unwrap();
            assert!(API.iter().any(|g| g.name == new && g.deprecated.is_none()), "{} is replaced by {new}, which the table lacks", f.name);
        }
        assert!(API.iter().filter(|f| !f.since.is_empty()).all(|f| crate::plugins::compare_versions(f.since, API_VERSION) != std::cmp::Ordering::Greater));
    }

    /// Calls of named functions (how deprecated ones are found: none is deprecated now) skip
    /// comments, strings and longer names.
    #[test]
    fn deprecated_calls_are_found() {
        let src = "fn a() {\n    heal_npc(\"tilda\", 2); // heal_npc(\n    say(\"heal_npc(x)\");\n    my_heal_npc(1);\n}\nfn heal_npc_twice() { heal_character(\"x\", 1) }";
        assert_eq!(calls_of(src, [("heal_npc", "heal_character(target, amount)")].into_iter()), vec![(2, "heal_npc", "heal_character(target, amount)")]);
        assert!(deprecated_calls(src).is_empty());
    }

    #[test]
    fn removed_functions_are_named_with_what_replaces_them() {
        assert!(REMOVED.iter().all(|(n, _, _)| API.iter().all(|f| f.name != *n)), "a removed function is not in the table");
        for (n, _, instead) in REMOVED {
            let new = instead.split('(').next().unwrap();
            assert!(API.iter().any(|g| g.name == new && g.deprecated.is_none()), "{n} is replaced by {new}, which the table lacks");
        }
        let src = "fn a() {\n    if skill(\"stealth\") > 0 { set_skill(\"x\", 1); }\n    let m = mana(); // apply_effect(\n    my_mana();\n}";
        assert_eq!(removed_calls(src), vec![(2, "skill", "is_proficient(skill)"), (2, "set_skill", "set_proficient(skill, on)"), (3, "mana", "slots_left(level)")]);
        // A script's own function of that name is its own.
        assert!(removed_calls("fn mana() { 3 }\nfn b() { mana() }").is_empty());
        assert_eq!(removed_hint("Function not found: mana () (line 3, position 13)"), " (mana() was removed in 0.36: use slots_left(level))");
        assert_eq!(removed_hint("Function not found: my_mana () (line 4)"), "");
    }

    /// The id arguments derived from the table are the ones renames and the script check knew
    /// (the list this replaced).
    #[test]
    fn id_arguments_from_the_table() {
        let expected: &[(&str, usize, IdKind)] = &[
            ("give_item", 0, IdKind::Item),
            ("take_item", 0, IdKind::Item),
            ("has_item", 0, IdKind::Item),
            ("item_count", 0, IdKind::Item),
            ("is_consumable", 0, IdKind::Item),
            ("item_title", 0, IdKind::Item),
            ("item_weight", 0, IdKind::Item),
            ("fetch_item", 0, IdKind::Item),
            ("attuned", 0, IdKind::Item),
            ("attune", 0, IdKind::Item),
            ("end_attunement", 0, IdKind::Item),
            ("item_charges", 0, IdKind::Item),
            ("set_item_charges", 0, IdKind::Item),
            ("poison", 1, IdKind::Item),
            ("change_shape", 1, IdKind::Character),
            ("infect", 0, IdKind::Disease),
            ("cure_disease", 0, IdKind::Disease),
            ("has_disease", 0, IdKind::Disease),
            ("teleport", 0, IdKind::Map),
            ("set_map_weather", 0, IdKind::Map),
            ("set_map_wind", 0, IdKind::Map),
            ("teleport", 1, IdKind::Spawn),
            ("wait_at", 1, IdKind::Map),
            ("send_home", 1, IdKind::Map),
            ("disable_spawners", 0, IdKind::Map),
            ("enable_spawners", 0, IdKind::Map),
            ("play_sound", 0, IdKind::Sound),
            ("play_music", 0, IdKind::Sound),
            ("play_music_effect", 0, IdKind::Sound),
            ("start_quest", 0, IdKind::Quest),
            ("advance_quest", 0, IdKind::Quest),
            ("set_quest_stage", 0, IdKind::Quest),
            ("complete_quest", 0, IdKind::Quest),
            ("fail_quest", 0, IdKind::Quest),
            ("cancel_quest", 0, IdKind::Quest),
            ("quest_stage", 0, IdKind::Quest),
            ("quest_active", 0, IdKind::Quest),
            ("quest_done", 0, IdKind::Quest),
            ("quest_cancelled", 0, IdKind::Quest),
            ("set_state", 1, IdKind::State),
            ("check", 0, IdKind::Skill),
            ("passive", 0, IdKind::Skill),
            ("group_check", 0, IdKind::Skill),
            ("contest", 0, IdKind::Skill),
            ("contest", 2, IdKind::Skill),
            ("modifier", 0, IdKind::Skill),
            ("is_proficient", 0, IdKind::Skill),
            ("set_proficient", 0, IdKind::Skill),
            ("knows_spell", 0, IdKind::Spell),
            ("learn_spell", 0, IdKind::Spell),
            ("fly", 0, IdKind::Texture),
            ("equip", 1, IdKind::Item),
            ("give_item_to", 1, IdKind::Item),
            ("take_item_from", 1, IdKind::Item),
            ("effect", 0, IdKind::Texture),
            ("show_image", 0, IdKind::Texture),
            ("hud_image", 3, IdKind::Texture),
            ("picture_show", 1, IdKind::Texture),
            ("add_stock", 1, IdKind::Item),
            ("teach_spell", 1, IdKind::Spell),
            ("npc_knows_spell", 1, IdKind::Spell),
            ("prepare_spell", 0, IdKind::Spell),
            ("is_prepared", 0, IdKind::Spell),
            ("cast_spell", 0, IdKind::Spell),
            ("set_stock", 1, IdKind::Item),
            ("stock_of", 1, IdKind::Item),
            ("defeated_count", 0, IdKind::Character),
            ("can_craft", 0, IdKind::Recipe),
            ("unlock_achievement", 0, IdKind::Achievement),
            ("achievement_unlocked", 0, IdKind::Achievement),
            ("carry", 1, IdKind::Prop),
            ("set_home", 0, IdKind::Map),
            ("is_home", 0, IdKind::Map),
            ("call_common", 0, IdKind::CommonEvent),
            ("set_class", 1, IdKind::Class),
            ("class_level", 0, IdKind::Class),
            ("open_world_map", 0, IdKind::WorldMap),
            ("travel_to", 0, IdKind::WorldMap),
            ("travel_by", 0, IdKind::WorldMap),
            ("travel_by", 2, IdKind::Vehicle),
            ("passage_fare", 0, IdKind::WorldMap),
            ("passage_hours", 0, IdKind::WorldMap),
            ("know_place", 0, IdKind::WorldMap),
            ("knows_place", 0, IdKind::WorldMap),
            ("give_vehicle", 0, IdKind::Vehicle),
            ("give_vehicle", 1, IdKind::WorldMap),
            ("take_vehicle", 0, IdKind::Vehicle),
            ("has_vehicle", 0, IdKind::Vehicle),
            ("vehicle_place", 0, IdKind::Vehicle),
            ("give_feat", 0, IdKind::Feat),
            ("has_feat", 0, IdKind::Feat),
            ("worships", 0, IdKind::God),
            ("set_god", 0, IdKind::God),
            ("god_alignment", 0, IdKind::God),
        ];
        let derived: std::collections::BTreeSet<(&str, usize, u8)> = api_ids().iter().map(|(f, i, k)| (*f, *i, *k as u8)).collect();
        let wanted: std::collections::BTreeSet<(&str, usize, u8)> = expected.iter().map(|(f, i, k)| (*f, *i, *k as u8)).collect();
        assert_eq!(derived, wanted);
        assert!(is_text_arg("say", 0) && is_text_arg("say", 1) && is_text_arg("choice", 0) && is_text_arg("open_crafting", 1));
        assert!(!is_text_arg("choice", 2) && !is_text_arg("give_item", 0) && !is_text_arg("order", 1) && !is_text_arg("disable_spawners", 1));
        assert!(arg_kinds("lockpick", 1).any(|a| a == Arg::Var));
    }
}
