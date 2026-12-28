//! The keyboard: every key's name, the actions a player's keys drive ([`Act`]) and which keys those
//! are now, the plugins' keys with their chords and clashes, and what is held and pressed (with the
//! keys an automated play-through injects). It stands below the runtime and the renderer: the world
//! state names keys in texts ([`key_text`]), scripts ask for plugins' keys, the project check for
//! their clashes. The mouse and typed text are `runtime::input`'s.

use std::cell::RefCell;

use gfx::prelude::{is_key_down, is_key_pressed, KeyCode};

/// Keys an automated play-through holds and presses, in addition to the real keyboard's.
#[derive(Default)]
struct Injected {
    down: Vec<KeyCode>,
    pressed: Vec<KeyCode>,
}

thread_local! {
    static INJECTED: RefCell<Injected> = RefCell::new(Injected::default());
    /// Presses, clicks and the wheel are not seen (the extra steps of a fast-forwarded frame:
    /// a key pressed once acts once).
    static HUSHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Hides this frame's presses, clicks and wheel from what asks next (`true`), or shows them again.
pub fn hush_presses(on: bool) {
    HUSHED.with(|h| h.set(on));
}

/// Whether presses, clicks and the wheel are hidden now ([`hush_presses`]).
pub(crate) fn hushed() -> bool {
    HUSHED.with(|h| h.get())
}

/// Sets the keys held and pressed (this frame) in addition to the real keyboard.
pub fn inject(down: &[KeyCode], pressed: &[KeyCode]) {
    INJECTED.with(|i| {
        let mut i = i.borrow_mut();
        i.down = down.to_vec();
        i.pressed = pressed.to_vec();
    });
}

pub fn down(k: KeyCode) -> bool {
    is_key_down(k) || INJECTED.with(|i| i.borrow().down.contains(&k))
}

pub fn pressed(k: KeyCode) -> bool {
    !hushed() && (is_key_pressed(k) || INJECTED.with(|i| i.borrow().pressed.contains(&k)))
}

pub fn any_pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|k| pressed(*k))
}

/// Every key that can be bound, with its name (autoplay scripts, the settings file and the
/// Controls page show these).
const KEY_NAMES: &[(KeyCode, &str)] = &[
    (KeyCode::A, "a"),
    (KeyCode::B, "b"),
    (KeyCode::C, "c"),
    (KeyCode::D, "d"),
    (KeyCode::E, "e"),
    (KeyCode::F, "f"),
    (KeyCode::G, "g"),
    (KeyCode::H, "h"),
    (KeyCode::I, "i"),
    (KeyCode::J, "j"),
    (KeyCode::K, "k"),
    (KeyCode::L, "l"),
    (KeyCode::M, "m"),
    (KeyCode::N, "n"),
    (KeyCode::O, "o"),
    (KeyCode::P, "p"),
    (KeyCode::Q, "q"),
    (KeyCode::R, "r"),
    (KeyCode::S, "s"),
    (KeyCode::T, "t"),
    (KeyCode::U, "u"),
    (KeyCode::V, "v"),
    (KeyCode::W, "w"),
    (KeyCode::X, "x"),
    (KeyCode::Y, "y"),
    (KeyCode::Z, "z"),
    (KeyCode::Key0, "0"),
    (KeyCode::Key1, "1"),
    (KeyCode::Key2, "2"),
    (KeyCode::Key3, "3"),
    (KeyCode::Key4, "4"),
    (KeyCode::Key5, "5"),
    (KeyCode::Key6, "6"),
    (KeyCode::Key7, "7"),
    (KeyCode::Key8, "8"),
    (KeyCode::Key9, "9"),
    (KeyCode::Up, "up"),
    (KeyCode::Down, "down"),
    (KeyCode::Left, "left"),
    (KeyCode::Right, "right"),
    (KeyCode::Space, "space"),
    (KeyCode::Enter, "enter"),
    (KeyCode::Tab, "tab"),
    (KeyCode::Backspace, "backspace"),
    (KeyCode::Delete, "delete"),
    (KeyCode::Insert, "insert"),
    (KeyCode::Home, "home"),
    (KeyCode::End, "end"),
    (KeyCode::PageUp, "pageup"),
    (KeyCode::PageDown, "pagedown"),
    (KeyCode::LeftShift, "shift"),
    (KeyCode::RightShift, "rshift"),
    (KeyCode::LeftControl, "ctrl"),
    (KeyCode::RightControl, "rctrl"),
    (KeyCode::LeftAlt, "alt"),
    (KeyCode::RightAlt, "altgr"),
    (KeyCode::Minus, "minus"),
    (KeyCode::Equal, "equal"),
    (KeyCode::Comma, "comma"),
    (KeyCode::Period, "period"),
    (KeyCode::Slash, "slash"),
    (KeyCode::Backslash, "backslash"),
    (KeyCode::Semicolon, "semicolon"),
    (KeyCode::Apostrophe, "apostrophe"),
    (KeyCode::LeftBracket, "lbracket"),
    (KeyCode::RightBracket, "rbracket"),
    (KeyCode::GraveAccent, "grave"),
    (KeyCode::Kp0, "kp0"),
    (KeyCode::Kp1, "kp1"),
    (KeyCode::Kp2, "kp2"),
    (KeyCode::Kp3, "kp3"),
    (KeyCode::Kp4, "kp4"),
    (KeyCode::Kp5, "kp5"),
    (KeyCode::Kp6, "kp6"),
    (KeyCode::Kp7, "kp7"),
    (KeyCode::Kp8, "kp8"),
    (KeyCode::Kp9, "kp9"),
    (KeyCode::KpAdd, "kpplus"),
    (KeyCode::KpSubtract, "kpminus"),
    (KeyCode::KpMultiply, "kpmultiply"),
    (KeyCode::KpDivide, "kpdivide"),
    (KeyCode::KpEnter, "kpenter"),
    (KeyCode::KpDecimal, "kpdecimal"),
    (KeyCode::F1, "f1"),
    (KeyCode::F2, "f2"),
    (KeyCode::F3, "f3"),
    (KeyCode::F4, "f4"),
    (KeyCode::F5, "f5"),
    (KeyCode::F6, "f6"),
    (KeyCode::F7, "f7"),
    (KeyCode::F8, "f8"),
    (KeyCode::F9, "f9"),
    (KeyCode::F10, "f10"),
    (KeyCode::F11, "f11"),
    (KeyCode::F12, "f12"),
    (KeyCode::Escape, "escape"),
];

/// Parses key names (autoplay scripts, the settings file); a few short forms are accepted too.
pub fn key_from_name(name: &str) -> Option<KeyCode> {
    let n = name.trim().to_ascii_lowercase();
    let n = match n.as_str() {
        "esc" => "escape",
        "del" => "delete",
        "pgup" => "pageup",
        "pgdn" => "pagedown",
        "lshift" => "shift",
        "plus" => "equal",
        other => other,
    };
    KEY_NAMES.iter().find(|(_, s)| *s == n).map(|(k, _)| *k)
}

/// The name of a key (None for keys that can't be bound).
pub fn key_name(k: KeyCode) -> Option<&'static str> {
    KEY_NAMES.iter().find(|(c, _)| *c == k).map(|(_, s)| *s)
}

/// How a key is shown to players, in their language: "E", "Space" ("Leertaste"), "Shift", "F5", "Num +".
pub fn key_label(k: KeyCode) -> String {
    crate::lang::tr_ui(&key_label_en(k)).into_owned()
}

fn key_label_en(k: KeyCode) -> String {
    let n = key_name(k).unwrap_or("?");
    match n {
        "escape" => "Esc".into(),
        "kpplus" => "Num +".into(),
        "kpminus" => "Num -".into(),
        "kpmultiply" => "Num *".into(),
        "kpdivide" => "Num /".into(),
        "kpenter" => "Num Enter".into(),
        "kpdecimal" => "Num .".into(),
        "equal" => "=".into(),
        "minus" => "-".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        "slash" => "/".into(),
        "backslash" => "\\".into(),
        "semicolon" => ";".into(),
        "apostrophe" => "'".into(),
        "lbracket" => "[".into(),
        "rbracket" => "]".into(),
        "grave" => "`".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "rshift" => "Right Shift".into(),
        "rctrl" => "Right Ctrl".into(),
        "altgr" => "AltGr".into(),
        n if n.starts_with("kp") => format!("Num {}", &n[2..]),
        n if n.len() == 1 || (n.starts_with('f') && n[1..].parse::<u8>().is_ok()) => n.to_uppercase(),
        n => {
            let mut c = n.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
        }
    }
}

/// The key pressed this frame, injected ones first (the Controls page waits for one).
pub fn last_key_pressed() -> Option<KeyCode> {
    INJECTED.with(|i| i.borrow().pressed.first().copied()).or_else(gfx::input::get_last_key_pressed)
}

// ------------------------------------------------------------------ actions

/// What the player wants to do; each action has keyboard keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Act {
    /// Movement and menu navigation.
    Up,
    Down,
    Left,
    Right,
    /// Hold to run (and to buy / sell ten, to scroll the map faster).
    Run,
    /// Talk, interact, advance dialogs, choose in menus, use the selected item.
    Confirm,
    /// Close a window, go back in a menu.
    Cancel,
    /// Open the pause menu.
    Pause,
    Attack,
    SwitchWeapon,
    /// The character window (character sheet and inventory).
    Character,
    Skills,
    Spells,
    /// The next / previous tab of a window.
    NextTab,
    PrevTab,
    Map,
    Journal,
    HideUi,
    /// Inventory: drop the selected stack; use the selected item; loot: take everything.
    Drop,
    Use,
    TakeAll,
    /// Map screen.
    ZoomIn,
    ZoomOut,
    MapCenter,
    Quick1,
    Quick2,
    Quick3,
    Quick4,
    Quick5,
    Quick6,
    Quick7,
    Quick8,
    QuickSave,
    QuickLoad,
    Debug,
    /// The companions' orders menu.
    Command,
    /// Ends the turn in a fight (`turns/`).
    EndTurn,
    /// Sneaking on / off (`stealth.rs`).
    Sneak,
    /// Photo mode on / off (`photo.rs`).
    Photo,
    /// Focuses the action bar outside fights (`actionbar.rs`).
    Actions,
    /// Outside fights: the whole party walks again (after one of it walked alone, `walking.rs`).
    WholeParty,
    /// Outside fights: the next one of the party walks alone (`walking.rs`).
    NextMember,
    /// Outside fights: the party walks in the next formation (`formation.rs`).
    NextFormation,
    /// Outside fights: opens / closes the formation window (`formwin.rs`).
    FormationWindow,
    /// Outside fights: attacks someone friendly, after a question (`attackask.rs`).
    AttackFriend,
}

impl Act {
    pub const QUICK: [Act; 8] = [Act::Quick1, Act::Quick2, Act::Quick3, Act::Quick4, Act::Quick5, Act::Quick6, Act::Quick7, Act::Quick8];

    pub const ALL: [Act; 45] = [
        Act::Up,
        Act::Down,
        Act::Left,
        Act::Right,
        Act::Run,
        Act::Confirm,
        Act::Attack,
        Act::AttackFriend,
        Act::EndTurn,
        Act::Sneak,
        Act::SwitchWeapon,
        Act::Character,
        Act::Skills,
        Act::Spells,
        Act::NextTab,
        Act::PrevTab,
        Act::Map,
        Act::Journal,
        Act::HideUi,
        Act::Photo,
        Act::Command,
        Act::WholeParty,
        Act::NextMember,
        Act::NextFormation,
        Act::FormationWindow,
        Act::Actions,
        Act::Drop,
        Act::Use,
        Act::TakeAll,
        Act::ZoomIn,
        Act::ZoomOut,
        Act::MapCenter,
        Act::Quick1,
        Act::Quick2,
        Act::Quick3,
        Act::Quick4,
        Act::Quick5,
        Act::Quick6,
        Act::Quick7,
        Act::Quick8,
        Act::QuickSave,
        Act::QuickLoad,
        Act::Cancel,
        Act::Pause,
        Act::Debug,
    ];

    /// The name in the settings file (`keys: {"attack": ["x"]}`).
    pub fn id(self) -> &'static str {
        match self {
            Act::Up => "up",
            Act::Down => "down",
            Act::Left => "left",
            Act::Right => "right",
            Act::Run => "run",
            Act::Confirm => "confirm",
            Act::Cancel => "cancel",
            Act::Pause => "pause",
            Act::Attack => "attack",
            Act::SwitchWeapon => "switch_weapon",
            Act::Character => "character",
            Act::Skills => "skills",
            Act::Spells => "spells",
            Act::NextTab => "next_tab",
            Act::PrevTab => "prev_tab",
            Act::Map => "map",
            Act::Journal => "journal",
            Act::HideUi => "hide_ui",
            Act::Photo => "photo",
            Act::Actions => "actions",
            Act::Drop => "drop",
            Act::Use => "use",
            Act::TakeAll => "take_all",
            Act::ZoomIn => "zoom_in",
            Act::ZoomOut => "zoom_out",
            Act::MapCenter => "map_center",
            Act::Quick1 => "quick1",
            Act::Quick2 => "quick2",
            Act::Quick3 => "quick3",
            Act::Quick4 => "quick4",
            Act::Quick5 => "quick5",
            Act::Quick6 => "quick6",
            Act::Quick7 => "quick7",
            Act::Quick8 => "quick8",
            Act::QuickSave => "quick_save",
            Act::QuickLoad => "quick_load",
            Act::Debug => "debug",
            Act::Command => "command",
            Act::EndTurn => "end_turn",
            Act::Sneak => "sneak",
            Act::WholeParty => "whole_party",
            Act::NextMember => "next_member",
            Act::NextFormation => "next_formation",
            Act::FormationWindow => "formation_window",
            Act::AttackFriend => "attack_friend",
        }
    }

    pub fn from_id(id: &str) -> Option<Act> {
        Act::ALL.into_iter().find(|a| a.id() == id)
    }

    /// How the Controls page names it.
    pub fn label(self) -> &'static str {
        match self {
            Act::Up => "Move up",
            Act::Down => "Move down",
            Act::Left => "Move left",
            Act::Right => "Move right",
            Act::Run => "Run (hold)",
            Act::Confirm => "Interact / confirm",
            Act::Cancel => "Back / close",
            Act::Pause => "Pause menu",
            Act::Attack => "Attack",
            Act::SwitchWeapon => "Switch weapon",
            Act::Character => "Character & inventory",
            Act::Skills => "Skills",
            Act::Spells => "Spells",
            Act::NextTab => "Next tab",
            Act::PrevTab => "Previous tab",
            Act::Map => "Map",
            Act::Journal => "Journal",
            Act::HideUi => "Hide interface",
            Act::Photo => "Photo mode",
            Act::Actions => "Action bar",
            Act::Drop => "Drop item",
            Act::Use => "Use item",
            Act::TakeAll => "Take all (loot)",
            Act::ZoomIn => "Map: zoom in",
            Act::ZoomOut => "Map: zoom out",
            Act::MapCenter => "Map: center",
            Act::Quick1 => "Fight action 1",
            Act::Quick2 => "Fight action 2",
            Act::Quick3 => "Fight action 3",
            Act::Quick4 => "Fight action 4",
            Act::Quick5 => "Fight action 5",
            Act::Quick6 => "Fight action 6",
            Act::Quick7 => "Fight action 7",
            Act::Quick8 => "Fight action 8",
            Act::QuickSave => "Quick save",
            Act::QuickLoad => "Quick load",
            Act::Debug => "Debug overlay",
            Act::Command => "Orders (companions)",
            Act::EndTurn => "End turn (in a fight)",
            Act::Sneak => "Sneak (on / off)",
            Act::WholeParty => "Walk as a party",
            Act::NextMember => "Walk alone: next",
            Act::NextFormation => "Next formation",
            Act::FormationWindow => "Formation window",
            Act::AttackFriend => "Attack someone friendly (asks)",
        }
    }

    /// Players can change its keys (Escape stays the way back; F3 is for creators).
    pub fn rebindable(self) -> bool {
        !matches!(self, Act::Cancel | Act::Pause | Act::Debug)
    }

    /// Where it is used (bits): 1 = playing, 2 = inventory / loot / shop windows, 4 = map
    /// screen. Two actions only conflict when they share a key and a place.
    fn places(self) -> u8 {
        match self {
            Act::Up | Act::Down | Act::Left | Act::Right | Act::Run => 1 | 2 | 4,
            Act::Confirm | Act::Character => 1 | 2,
            // Tab switches tabs of an open window (and the action bar in a fight).
            Act::NextTab => 2,
            Act::PrevTab => 2,
            Act::Quick1 | Act::Quick2 | Act::Quick3 | Act::Quick4 | Act::Quick5 | Act::Quick6 | Act::Quick7 | Act::Quick8 => 1 | 2,
            Act::Drop | Act::Use | Act::TakeAll => 2,
            Act::Map => 1 | 4,
            Act::ZoomIn | Act::ZoomOut | Act::MapCenter => 4,
            Act::Cancel => 1 | 2 | 4,
            _ => 1,
        }
    }

    /// The keyboard keys it has unless the player changed them.
    pub fn default_keys(self) -> &'static [KeyCode] {
        use KeyCode as K;
        match self {
            Act::Up => &[K::Up, K::W],
            Act::Down => &[K::Down, K::S],
            Act::Left => &[K::Left, K::A],
            Act::Right => &[K::Right, K::D],
            Act::Run => &[K::LeftShift, K::RightShift],
            Act::Confirm => &[K::E, K::Enter],
            Act::EndTurn => &[K::Space],
            Act::Sneak => &[K::LeftControl, K::V],
            Act::Cancel | Act::Pause => &[K::Escape],
            Act::Attack => &[K::X],
            Act::SwitchWeapon => &[K::Q],
            Act::Character => &[K::C, K::I],
            Act::Skills => &[K::K],
            Act::Spells => &[K::L],
            Act::NextTab => &[K::Tab],
            Act::PrevTab => &[],
            Act::Map => &[K::M],
            Act::Journal => &[K::J],
            Act::HideUi => &[K::H],
            Act::Photo => &[K::P],
            Act::Actions => &[K::F],
            Act::Drop => &[K::G],
            Act::Use => &[K::U],
            Act::TakeAll => &[K::T],
            Act::ZoomIn => &[K::Equal, K::KpAdd],
            Act::ZoomOut => &[K::Minus, K::KpSubtract],
            Act::MapCenter => &[K::Space, K::Home, K::C],
            Act::Quick1 => &[K::Key1],
            Act::Quick2 => &[K::Key2],
            Act::Quick3 => &[K::Key3],
            Act::Quick4 => &[K::Key4],
            Act::Quick5 => &[K::Key5],
            Act::Quick6 => &[K::Key6],
            Act::Quick7 => &[K::Key7],
            Act::Quick8 => &[K::Key8],
            Act::QuickSave => &[K::F5],
            Act::QuickLoad => &[K::F9],
            Act::Debug => &[K::F3],
            // B (the band), not G: G is *Drop item* in the inventory, and O the *Quest glance* plugin's key (0.40).
            Act::Command => &[K::B],
            // (R: the party Regroups; Z: the next one alone. Both free while playing: N and O are the minimap's and the
            // quest glance's, plugins of the starter library.)
            Act::WholeParty => &[K::R],
            Act::NextMember => &[K::Z],
            // (Y: free while playing.)
            Act::NextFormation => &[K::Y],
            // (G, the Group: while playing nobody's; in the inventory it is *Drop item*, which is never open with it.)
            Act::FormationWindow => &[K::G],
            // (T: *Take all* in a loot window, while playing nobody's. It asks before anything happens.)
            Act::AttackFriend => &[K::T],
        }
    }
}

/// The keys of a game: the player's bindings and the plugins'.
#[derive(Default)]
pub struct Keys {
    /// Keys the player bound instead of the defaults (Options › Controls).
    bound: std::collections::HashMap<Act, Vec<KeyCode>>,
    plugins: PluginKeys,
}

thread_local! {
    /// The keys in place: the game's while it runs (`runtime::look`), else the defaults.
    static KEYS: RefCell<Keys> = RefCell::new(Keys::default());
}

/// Puts `k` in place on this thread and the keys that were there into `k`.
pub fn exchange(k: &mut Keys) {
    KEYS.with_borrow_mut(|now| std::mem::swap(now, k));
}

/// The keys that trigger `a` now.
pub fn keys_of(a: Act) -> Vec<KeyCode> {
    with_keys(a, |k| k.to_vec())
}

/// Runs `f` on the keys bound to `a` without copying them (every frame asks for many actions).
fn with_keys<R>(a: Act, f: impl FnOnce(&[KeyCode]) -> R) -> R {
    KEYS.with_borrow(|now| match now.bound.get(&a) {
        Some(k) => f(k),
        None => f(a.default_keys()),
    })
}

/// Applies the player's bindings (`settings.keys`: action id -> key names). Unknown actions,
/// unknown keys and actions that can't be rebound are ignored.
pub fn set_bindings(keys: &std::collections::BTreeMap<String, Vec<String>>) {
    let map = keys
        .iter()
        .filter_map(|(id, names)| {
            let a = Act::from_id(id).filter(|a| a.rebindable())?;
            Some((a, names.iter().filter_map(|n| key_from_name(n)).collect::<Vec<_>>()))
        })
        .collect();
    KEYS.with_borrow_mut(|now| now.bound = map);
}

/// Key names for `settings.keys` from a binding table (only actions that differ from the defaults).
pub fn binding_names(table: &std::collections::HashMap<Act, Vec<KeyCode>>) -> std::collections::BTreeMap<String, Vec<String>> {
    table
        .iter()
        .filter(|(a, keys)| a.rebindable() && keys.as_slice() != a.default_keys())
        .map(|(a, keys)| (a.id().to_string(), keys.iter().filter_map(|k| key_name(*k)).map(String::from).collect()))
        .collect()
}

/// Other (rebindable) actions that `key` would also trigger where `a` is used. Escape, shared
/// by *Back* and *Pause* on purpose, can't be bound (it cancels the key prompt).
pub fn conflicts(a: Act, key: KeyCode) -> Vec<Act> {
    Act::ALL.into_iter().filter(|b| *b != a && b.rebindable() && b.places() & a.places() != 0 && keys_of(*b).contains(&key)).collect()
}

/// The action is held.
pub fn act_down(a: Act) -> bool {
    with_keys(a, |keys| keys.iter().any(|k| down(*k)))
}

/// Shift is held (either one).
fn shift_held() -> bool {
    down(KeyCode::LeftShift) || down(KeyCode::RightShift)
}

/// Whether Shift+Tab is the *previous tab*: while *Next tab* has Tab, which then goes round (the
/// two are one key, as in every window with tabs).
pub fn shift_tab_is_previous() -> bool {
    with_keys(Act::NextTab, |keys| keys.contains(&KeyCode::Tab))
}

/// The action was triggered this frame. Tab with Shift held is *Previous tab* and not *Next tab*
/// (it is *Previous tab*'s key besides the ones the player gave it).
pub fn act_pressed(a: Act) -> bool {
    match a {
        Act::NextTab => with_keys(a, |keys| keys.iter().any(|k| pressed(*k) && !(*k == KeyCode::Tab && shift_held()))),
        Act::PrevTab => with_keys(a, |keys| keys.iter().any(|k| pressed(*k))) || (shift_tab_is_previous() && pressed(KeyCode::Tab) && shift_held()),
        _ => with_keys(a, |keys| keys.iter().any(|k| pressed(*k))),
    }
}

pub fn any_act_pressed(acts: &[Act]) -> bool {
    acts.iter().any(|a| act_pressed(*a))
}

/// Menu navigation in text-entry screens: the arrow keys (not WASD, which types).
pub fn nav_pressed(a: Act) -> bool {
    // The arrow keys always navigate here, whatever movement is bound to.
    let key = match a {
        Act::Up => KeyCode::Up,
        Act::Down => KeyCode::Down,
        Act::Left => KeyCode::Left,
        Act::Right => KeyCode::Right,
        _ => return act_pressed(a),
    };
    pressed(key)
}

// ------------------------------------------------------------------ keys in texts

/// The action an `{key:ID}` token names (`interact` is *confirm*).
pub(crate) fn token_act(id: &str) -> Option<Act> {
    match id.trim() {
        "interact" | "talk" => Some(Act::Confirm),
        id => Act::from_id(id),
    }
}

/// What an action is pressed with now, as text: its first key ("E"; "-" without one). None for an
/// unknown action.
pub fn key_text(act_id: &str) -> Option<String> {
    let a = token_act(act_id)?;
    // The name in the current language ("Leertaste").
    Some(keys_of(a).first().map_or_else(|| "-".to_string(), |k| key_label(*k)))
}

/// A text with its `{key:ACTION}` tokens as plain key names (item descriptions, which
/// don't go through `WorldState::expand_text`).
pub fn expand_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("{key:") {
        let Some(j) = rest[i..].find('}') else { break };
        out.push_str(&rest[..i]);
        match key_text(&rest[i + 5..i + j]) {
            Some(k) => out.push_str(&k),
            None => out.push_str(&rest[i..i + j + 1]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

// ------------------------------------------------------------------ plugins' keys

/// The modifier keys (a plugin's key may need them held: `alt+q`).
const MODIFIERS: [KeyCode; 6] = [KeyCode::LeftControl, KeyCode::RightControl, KeyCode::LeftShift, KeyCode::RightShift, KeyCode::LeftAlt, KeyCode::RightAlt];

pub fn is_modifier(k: KeyCode) -> bool {
    MODIFIERS.contains(&k)
}

/// A key with the modifiers held with it: a plugin's binding (`n`, `alt+q`, `ctrl+shift+m`).
/// Without modifiers it counts while Ctrl and Alt are up (Shift, which runs, may be held); with
/// them it needs them held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: KeyCode,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Chord {
    pub fn plain(key: KeyCode) -> Chord {
        Chord { key, ctrl: false, shift: false, alt: false }
    }

    /// `n`, `alt+q`, `ctrl+shift+m` (modifiers `ctrl`, `shift`, `alt` before the key). None for
    /// "", an unknown key, a modifier or Escape as the key (Escape is the way back).
    pub fn parse(s: &str) -> Option<Chord> {
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let (last, mods) = parts.split_last()?;
        let key = key_from_name(last).filter(|k| !is_modifier(*k) && *k != KeyCode::Escape)?;
        let mut c = Chord::plain(key);
        for m in mods {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => c.ctrl = true,
                "shift" => c.shift = true,
                "alt" => c.alt = true,
                _ => return None,
            }
        }
        Some(c)
    }

    /// As the settings and `plugin.ron` write it: `ctrl+shift+m`.
    pub fn name(&self) -> String {
        format!("{}{}{}{}", if self.ctrl { "ctrl+" } else { "" }, if self.shift { "shift+" } else { "" }, if self.alt { "alt+" } else { "" }, key_name(self.key).unwrap_or("?"))
    }

    /// As players read it, in their language: `Ctrl+Shift+M`.
    pub fn label(&self) -> String {
        let held = |on: bool, name: &str| if on { format!("{}+", crate::lang::tr_ui(name)) } else { String::new() };
        format!("{}{}{}{}", held(self.ctrl, "Ctrl"), held(self.shift, "Shift"), held(self.alt, "Alt"), key_label(self.key))
    }

    fn mods_held(&self) -> bool {
        let held = |a: KeyCode, b: KeyCode| down(a) || down(b);
        held(KeyCode::LeftControl, KeyCode::RightControl) == self.ctrl && held(KeyCode::LeftAlt, KeyCode::RightAlt) == self.alt && (!self.shift || held(KeyCode::LeftShift, KeyCode::RightShift))
    }

    pub fn pressed(&self) -> bool {
        pressed(self.key) && self.mods_held()
    }

    pub fn down(&self) -> bool {
        down(self.key) && self.mods_held()
    }

    /// The modifier keys it needs held.
    fn modifier_keys(&self) -> Vec<KeyCode> {
        let mut v = Vec::new();
        if self.ctrl {
            v.extend([KeyCode::LeftControl, KeyCode::RightControl]);
        }
        if self.shift {
            v.extend([KeyCode::LeftShift, KeyCode::RightShift]);
        }
        if self.alt {
            v.extend([KeyCode::LeftAlt, KeyCode::RightAlt]);
        }
        v
    }

    /// Whether an engine action on `keys` is also triggered by this chord: it has the chord's
    /// key, or one of its modifiers (except *Run*, which only matters while walking).
    fn hits(&self, a: Act, keys: &[KeyCode]) -> bool {
        keys.contains(&self.key) || (a != Act::Run && self.modifier_keys().iter().any(|m| keys.contains(m)))
    }
}

/// The places (bits of [`Act::places`]) where a plugin's key counts.
pub fn when_places(w: crate::plugins::KeyWhen) -> u8 {
    match w {
        crate::plugins::KeyWhen::Exploring | crate::plugins::KeyWhen::Fights => 1,
        crate::plugins::KeyWhen::Always => 1 | 2 | 4,
    }
}

/// The game's state for plugins' keys: where the player is ([`set_plugin_place`]).
pub mod place {
    /// Keys don't count: a dialog, an event, the pause menu, typing.
    pub const NONE: u8 = 0;
    pub const EXPLORING: u8 = 1;
    pub const FIGHT: u8 = 8;
    /// A window is open (the character window, the journal, the map screen, a script's window).
    pub const WINDOW: u8 = 2;
}

/// Whether a key of `w` counts at `place` ([`place`]).
pub fn counts(w: crate::plugins::KeyWhen, place: u8) -> bool {
    use crate::plugins::KeyWhen as W;
    match place {
        place::EXPLORING => true,
        place::FIGHT => matches!(w, W::Fights | W::Always),
        place::WINDOW => w == W::Always,
        _ => false,
    }
}

#[derive(Default)]
struct PluginKeys {
    /// The game's plugin keys with their default chords (`None`: no key, or one that isn't one).
    keys: Vec<(crate::plugins::PluginKey, Option<Chord>)>,
    /// The player's choices by id (`None`: no key).
    chosen: std::collections::HashMap<String, Option<Chord>>,
    /// Where the player is now ([`place`]).
    place: u8,
}

/// The keys the game's plugins bind (when the game starts).
pub fn set_plugin_keys(keys: &[crate::plugins::PluginKey]) {
    KEYS.with_borrow_mut(|now| now.plugins.keys = keys.iter().map(|k| (k.clone(), Chord::parse(&k.key))).collect());
}

/// Applies the player's choices for plugins' keys (`settings.plugin_keys`: id -> chord, "" =
/// none); unknown chords are ignored.
pub fn set_plugin_bindings(chosen: &std::collections::BTreeMap<String, String>) {
    let map = chosen.iter().filter(|(_, c)| c.trim().is_empty() || Chord::parse(c).is_some()).map(|(id, c)| (id.clone(), Chord::parse(c))).collect();
    KEYS.with_borrow_mut(|now| now.plugins.chosen = map);
}

/// Where the player is now ([`place`]): plugins' keys count by it.
pub fn set_plugin_place(at: u8) {
    KEYS.with_borrow_mut(|now| now.plugins.place = at);
}

pub fn plugin_place() -> u8 {
    KEYS.with_borrow(|now| now.plugins.place)
}

/// The game's plugin keys, in order.
pub fn plugin_keys() -> Vec<crate::plugins::PluginKey> {
    KEYS.with_borrow(|now| now.plugins.keys.iter().map(|(k, _)| k.clone()).collect())
}

/// The key of a plugin's binding now (the player's choice, else the game's default).
pub fn plugin_chord(id: &str) -> Option<Chord> {
    KEYS.with_borrow(|now| {
        let p = &now.plugins;
        match p.chosen.get(id) {
            Some(c) => *c,
            None => p.keys.iter().find(|(k, _)| k.id() == id).and_then(|(_, c)| *c),
        }
    })
}

/// The player's choices for `settings.plugin_keys` from a table of id -> chord (only those that
/// differ from the game's defaults).
pub fn plugin_binding_names(table: &std::collections::BTreeMap<String, Option<Chord>>) -> std::collections::BTreeMap<String, String> {
    KEYS.with_borrow(|now| {
        let p = &now.plugins;
        table
            .iter()
            .filter(|(id, c)| p.keys.iter().find(|(k, _)| &k.id() == *id).is_some_and(|(_, d)| d != *c))
            .map(|(id, c)| (id.clone(), c.map_or(String::new(), |c| c.name())))
            .collect()
    })
}

/// A binding by the name scripts give: `plugin/name`, or a key's name (the first plugin's
/// with it).
fn resolve(p: &PluginKeys, name: &str) -> Option<usize> {
    p.keys.iter().position(|(k, _)| k.id() == name).or_else(|| p.keys.iter().position(|(k, _)| k.def.name == name))
}

/// `plugin_key_down(name)`: the binding's key is held and counts where the player is.
pub fn plugin_key_down(name: &str) -> bool {
    let found = KEYS.with_borrow(|now| {
        let p = &now.plugins;
        resolve(p, name).map(|i| (p.keys[i].0.id(), p.keys[i].0.def.when, p.place))
    });
    found.is_some_and(|(id, when, at)| counts(when, at) && plugin_chord(&id).is_some_and(|c| c.down()))
}

/// `plugin_key_label(name)`: what the binding's key is called now (`N`, `Alt+Q`); "" when it has
/// none or there is no such binding.
pub fn plugin_key_label(name: &str) -> String {
    let id = KEYS.with_borrow(|now| {
        let p = &now.plugins;
        resolve(p, name).map(|i| p.keys[i].0.id())
    });
    id.and_then(|id| plugin_chord(&id)).map_or(String::new(), |c| c.label())
}

/// What a plugin key clashes with.
#[derive(Clone, Debug, PartialEq)]
pub enum Clash {
    Act(Act),
    /// Another plugin's key (its id).
    Plugin(String),
}

/// What `chord` on plugin key `id` (counting where `places` says) clashes with: engine actions
/// with its key (or one of its modifiers) where both count, and other plugins' keys with the same
/// chord. `act_keys` and `chord_of` give the keys now (the player's, or the defaults).
fn clashes_with(
    id: &str,
    chord: Chord,
    places: u8,
    keys: &[(crate::plugins::PluginKey, Option<Chord>)],
    act_keys: &dyn Fn(Act) -> Vec<KeyCode>,
    chord_of: &dyn Fn(&str, Option<Chord>) -> Option<Chord>,
) -> Vec<Clash> {
    let acts = Act::ALL.into_iter().filter(|a| a.rebindable() && a.places() & places != 0 && chord.hits(*a, &act_keys(*a))).map(Clash::Act);
    let others = keys.iter().filter(|(k, d)| k.id() != id && when_places(k.def.when) & places != 0 && chord_of(&k.id(), *d) == Some(chord)).map(|(k, _)| Clash::Plugin(k.id()));
    acts.chain(others).collect()
}

/// What plugin key `id` clashes with now (the Controls page).
pub fn plugin_conflicts(id: &str) -> Vec<Clash> {
    let Some(chord) = plugin_chord(id) else { return Vec::new() };
    let keys = KEYS.with_borrow(|now| now.plugins.keys.clone());
    let Some(places) = keys.iter().find(|(k, _)| k.id() == id).map(|(k, _)| when_places(k.def.when)) else { return Vec::new() };
    clashes_with(id, chord, places, &keys, &keys_of, &|id, _| plugin_chord(id))
}

/// Plugins' keys that `key` would also trigger where action `a` is used (the Controls page's
/// rows of the engine's actions).
pub fn act_plugin_conflicts(a: Act, key: KeyCode) -> Vec<crate::plugins::PluginKey> {
    plugin_keys().into_iter().filter(|k| when_places(k.def.when) & a.places() != 0 && plugin_chord(&k.id()).is_some_and(|c| c.hits(a, &[key]))).collect()
}

/// Plugin keys (by id) with what each clashes with.
pub type KeyClashes = Vec<(String, Vec<Clash>)>;

/// The clashes of the plugins' default keys in a game (the project check): `(id, clashes)` for
/// each key that has some, and the keys that aren't keys (`id`, what was written).
pub fn default_clashes(keys: &[crate::plugins::PluginKey]) -> (KeyClashes, Vec<(String, String)>) {
    let table: Vec<(crate::plugins::PluginKey, Option<Chord>)> = keys.iter().map(|k| (k.clone(), Chord::parse(&k.key))).collect();
    let bad = table.iter().filter(|(k, c)| c.is_none() && !k.key.trim().is_empty()).map(|(k, _)| (k.id(), k.key.clone())).collect();
    let clashes = table
        .iter()
        .filter_map(|(k, c)| {
            let c = (*c)?;
            let found = clashes_with(&k.id(), c, when_places(k.def.when), &table, &|a| a.default_keys().to_vec(), &|_, d| d);
            (!found.is_empty()).then(|| (k.id(), found))
        })
        .collect();
    (clashes, bad)
}

/// The first key pressed this frame that isn't a modifier, injected ones first, with the
/// modifiers held (the Controls page waits for one for a plugin's key).
pub fn chord_pressed() -> Option<Chord> {
    let key = INJECTED.with(|i| i.borrow().pressed.iter().copied().find(|k| !is_modifier(*k))).or_else(|| gfx::input::get_keys_pressed().into_iter().find(|k| !is_modifier(*k)))?;
    let held = |a: KeyCode, b: KeyCode| down(a) || down(b);
    Some(Chord { key, ctrl: held(KeyCode::LeftControl, KeyCode::RightControl), shift: held(KeyCode::LeftShift, KeyCode::RightShift), alt: held(KeyCode::LeftAlt, KeyCode::RightAlt) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_keep_the_old_keys() {
        assert_eq!(Act::Confirm.default_keys(), &[KeyCode::E, KeyCode::Enter]);
        // Space ends the turn in a fight (it was the dodge roll; old bindings of block and dodge are skipped).
        assert_eq!(Act::EndTurn.default_keys(), &[KeyCode::Space][..]);
        assert_eq!((Act::from_id("block"), Act::from_id("dodge")), (None, None));
        // Sneaking: Left Ctrl / V.
        assert_eq!(Act::Sneak.default_keys(), &[KeyCode::LeftControl, KeyCode::V][..]);
        assert_eq!(Act::from_id("sneak"), Some(Act::Sneak));
        // N is the minimap plugin's key now (0.38): the engine has no action for it.
        assert!(Act::from_id("minimap").is_none() && Act::ALL.iter().all(|a| !a.default_keys().contains(&KeyCode::N)));
        assert_eq!(Act::Attack.default_keys(), &[KeyCode::X]);
        assert_eq!(Act::Character.default_keys(), &[KeyCode::C, KeyCode::I]);
        // The companions' orders are B (0.40): G is *Drop item*, O the *Quest glance* plugin's key, and the Controls
        // page showed G twice. No other action has B.
        assert_eq!((Act::Command.default_keys(), Act::Drop.default_keys()), (&[KeyCode::B][..], &[KeyCode::G][..]));
        assert!(Act::ALL.iter().filter(|a| **a != Act::Command).all(|a| !a.default_keys().contains(&KeyCode::B) && !a.default_keys().contains(&KeyCode::O)));
        assert!(Act::QUICK.iter().enumerate().all(|(k, a)| a.default_keys().len() == 1 && key_from_name(&(k + 1).to_string()) == Some(a.default_keys()[0])));
        // Every action but *Previous tab* (Tab goes round; players may give it a key) has a key.
        for a in Act::ALL.into_iter().filter(|a| *a != Act::PrevTab) {
            assert!(!a.default_keys().is_empty(), "{a:?} has no key");
        }
    }

    #[test]
    fn names_and_bindings() {
        for (k, n) in KEY_NAMES {
            assert_eq!(key_from_name(n), Some(*k));
            assert_eq!(key_name(*k), Some(*n));
        }
        for a in Act::ALL {
            assert_eq!(Act::from_id(a.id()), Some(a));
            for k in a.default_keys() {
                assert!(key_name(*k).is_some(), "{a:?}: {k:?} has no name");
            }
        }
        assert_eq!(Act::ALL.len(), Act::ALL.iter().collect::<std::collections::HashSet<_>>().len());
        assert_eq!((key_label(KeyCode::Space), key_label(KeyCode::F5), key_label(KeyCode::KpAdd), key_label(KeyCode::X)), ("Space".into(), "F5".into(), "Num +".into(), "X".into()));
        // The defaults have no conflicts where it matters.
        for a in Act::ALL.into_iter().filter(|a| a.rebindable()) {
            for k in a.default_keys() {
                assert!(conflicts(a, *k).is_empty(), "{a:?} {k:?}: {:?}", conflicts(a, *k));
            }
        }
        // Bindings: only changed actions are stored; unknown names are ignored.
        let mut keys = std::collections::BTreeMap::new();
        keys.insert("attack".to_string(), vec!["z".to_string(), "nonsense".to_string()]);
        keys.insert("pause".to_string(), vec!["p".to_string()]);
        set_bindings(&keys);
        assert_eq!(keys_of(Act::Attack), vec![KeyCode::Z]);
        assert_eq!(keys_of(Act::Pause), vec![KeyCode::Escape], "pause can't be rebound");
        let mut table = std::collections::HashMap::new();
        table.insert(Act::Attack, vec![KeyCode::Z]);
        table.insert(Act::Map, vec![KeyCode::M]);
        assert_eq!(binding_names(&table).into_iter().collect::<Vec<_>>(), vec![("attack".to_string(), vec!["z".to_string()])]);
        // A bound key conflicts with the action that still has it.
        keys.insert("attack".to_string(), vec!["j".to_string()]);
        set_bindings(&keys);
        assert_eq!(conflicts(Act::Attack, KeyCode::J), vec![Act::Journal]);
        set_bindings(&Default::default());
        assert_eq!(keys_of(Act::Attack), vec![KeyCode::X]);
    }

    fn plugin_key(plugin: &str, name: &str, key: &str, when: crate::plugins::KeyWhen) -> crate::plugins::PluginKey {
        let def = crate::plugins::KeyDef { name: name.into(), label: format!("{name} label"), key: key.into(), function: format!("{plugin}_{name}"), when, held: false };
        crate::plugins::PluginKey { plugin: plugin.into(), plugin_name: plugin.to_uppercase(), def, key: key.into() }
    }

    #[test]
    fn chords_read_write_and_name_keys_with_modifiers() {
        let c = Chord::parse("Ctrl + Shift + m").unwrap();
        assert_eq!((c.key, c.ctrl, c.shift, c.alt), (KeyCode::M, true, true, false));
        assert_eq!((c.name(), c.label()), ("ctrl+shift+m".to_string(), "Ctrl+Shift+M".to_string()));
        assert_eq!(Chord::parse("n"), Some(Chord::plain(KeyCode::N)));
        assert_eq!(Chord::parse("alt+kpplus").map(|c| c.label()), Some("Alt+Num +".to_string()));
        // Not keys: nothing, a word, a modifier or Escape alone, an unknown modifier.
        for bad in ["", "nonsense", "shift", "ctrl+ctrl", "escape", "meta+n", "ctrl+"] {
            assert_eq!(Chord::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn plugin_keys_count_where_they_are_meant_to_and_clash_where_both_count() {
        use crate::plugins::KeyWhen;
        set_bindings(&Default::default());
        let keys = [plugin_key("minimap", "toggle", "n", KeyWhen::Exploring), plugin_key("glance", "glance", "o", KeyWhen::Fights), plugin_key("other", "look", "o", KeyWhen::Always)];
        set_plugin_keys(&keys);
        set_plugin_bindings(&Default::default());
        assert_eq!(plugin_chord("minimap/toggle"), Some(Chord::plain(KeyCode::N)));
        assert_eq!((plugin_key_label("toggle"), plugin_key_label("minimap/toggle"), plugin_key_label("nothing")), ("N".to_string(), "N".to_string(), String::new()));
        // O twice where both count (walking around): each names the other.
        assert_eq!(plugin_conflicts("glance/glance"), vec![Clash::Plugin("other/look".into())]);
        assert_eq!(plugin_conflicts("other/look"), vec![Clash::Plugin("glance/glance".into())]);
        assert!(plugin_conflicts("minimap/toggle").is_empty());
        // The player's choices: J clashes with the journal (and the journal's row names it back);
        // Alt+J too (the journal's J opens it whatever is held); Alt+9 with nothing; Ctrl+J with
        // sneaking's Left Ctrl as well; Shift+9 not with running.
        let choose = |k: &str| set_plugin_bindings(&[("minimap/toggle".to_string(), k.to_string())].into());
        choose("j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Journal)]);
        assert_eq!(act_plugin_conflicts(Act::Journal, KeyCode::J).iter().map(|k| k.id()).collect::<Vec<_>>(), ["minimap/toggle"]);
        choose("alt+j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Journal)]);
        choose("alt+9");
        assert!(plugin_conflicts("minimap/toggle").is_empty() && act_plugin_conflicts(Act::Journal, KeyCode::J).is_empty());
        choose("ctrl+j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Sneak), Clash::Act(Act::Journal)]);
        choose("shift+9");
        assert!(plugin_conflicts("minimap/toggle").is_empty());
        // Only what differs from the defaults is kept; "" = no key.
        let table = [("minimap/toggle".to_string(), Some(Chord::plain(KeyCode::N))), ("glance/glance".to_string(), None), ("other/look".to_string(), Chord::parse("alt+o"))].into();
        assert_eq!(plugin_binding_names(&table).into_iter().collect::<Vec<_>>(), [("glance/glance".to_string(), String::new()), ("other/look".to_string(), "alt+o".to_string())]);
        set_plugin_bindings(&plugin_binding_names(&table));
        assert_eq!((plugin_chord("glance/glance"), plugin_key_label("glance")), (None, String::new()));
        // Where they count: the glance in fights, the other one with a window open too.
        assert!(counts(KeyWhen::Exploring, place::EXPLORING) && !counts(KeyWhen::Exploring, place::FIGHT) && !counts(KeyWhen::Exploring, place::WINDOW));
        assert!(counts(KeyWhen::Fights, place::FIGHT) && !counts(KeyWhen::Fights, place::WINDOW));
        assert!(counts(KeyWhen::Always, place::WINDOW) && !counts(KeyWhen::Always, place::NONE));
        // (Whether a key is down needs the window's input: the game's autoplay checks that.)
        set_plugin_place(place::NONE);
        assert!(!plugin_key_down("glance/glance"), "nowhere to count");
        set_plugin_keys(&[]);
        set_plugin_bindings(&Default::default());
    }

    #[test]
    fn the_defaults_clashes_are_found_for_the_project_check() {
        use crate::plugins::KeyWhen;
        let keys = [plugin_key("a", "map", "m", KeyWhen::Exploring), plugin_key("b", "x", "alt+9", KeyWhen::Exploring), plugin_key("c", "y", "alt+9", KeyWhen::Exploring), plugin_key("d", "z", "nonsense", KeyWhen::Exploring), plugin_key("e", "tab", "tab", KeyWhen::Exploring), plugin_key("f", "tab", "tab", KeyWhen::Always)];
        let (clashes, bad) = default_clashes(&keys);
        assert_eq!(bad, [("d/z".to_string(), "nonsense".to_string())]);
        // M is the map's; Alt+9 twice (9 is nobody's); Tab only switches a window's tabs (not where e/tab counts).
        let found: Vec<(String, Vec<Clash>)> = clashes;
        assert_eq!(
            found,
            [
                ("a/map".to_string(), vec![Clash::Act(Act::Map)]),
                ("b/x".to_string(), vec![Clash::Plugin("c/y".into())]),
                ("c/y".to_string(), vec![Clash::Plugin("b/x".into())]),
                ("e/tab".to_string(), vec![Clash::Plugin("f/tab".into())]),
                ("f/tab".to_string(), vec![Clash::Act(Act::NextTab), Clash::Plugin("e/tab".into())]),
            ]
        );
    }
}
