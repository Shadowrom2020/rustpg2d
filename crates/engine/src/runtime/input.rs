//! Input: keyboard, mouse and gamepads, with optional injected keys, buttons and mouse state
//! (used for automated play-throughs). Gameplay and menus ask for named actions ([`Act`]:
//! `act_pressed(Act::Confirm)`), which the keyboard and a gamepad both drive; text fields read
//! raw keys and typed characters. Gamepads come through gilrs, polled once per frame
//! ([`poll_pad`]); the left stick and the d-pad both count as the [`Pad`] directions.

use std::cell::RefCell;

use gfx::prelude::{
    is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed, is_mouse_button_released, mouse_position, KeyCode,
    MouseButton, Vec2,
};

/// Injected mouse state for one frame.
#[derive(Clone, Debug, Default)]
pub struct MouseInject {
    pub pos: Vec2,
    pub pressed: Vec<MouseButton>,
    pub down: Vec<MouseButton>,
    pub released: Vec<MouseButton>,
    /// Mouse wheel (vertical) this frame.
    pub wheel: f32,
}

#[derive(Default)]
struct Injected {
    down: Vec<KeyCode>,
    pressed: Vec<KeyCode>,
    mouse: Option<MouseInject>,
    /// Typed characters waiting to be read.
    chars: std::collections::VecDeque<char>,
}

thread_local! {
    static INJECTED: RefCell<Injected> = RefCell::new(Injected::default());
}

/// Sets the keys held and pressed (this frame) in addition to the real keyboard.
pub fn inject(down: &[KeyCode], pressed: &[KeyCode]) {
    INJECTED.with(|i| {
        let mut i = i.borrow_mut();
        i.down = down.to_vec();
        i.pressed = pressed.to_vec();
    });
}

/// Injects the mouse state for this frame; `None` returns to the real mouse.
pub fn inject_mouse(m: Option<MouseInject>) {
    INJECTED.with(|i| i.borrow_mut().mouse = m);
}

/// Mouse position in screen pixels.
pub fn mouse_pos() -> Vec2 {
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| m.pos)).unwrap_or_else(|| Vec2::from(mouse_position()))
}

fn injected(b: MouseButton, f: fn(&MouseInject) -> &Vec<MouseButton>) -> Option<bool> {
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| f(m).contains(&b)))
}

pub fn mouse_pressed(b: MouseButton) -> bool {
    injected(b, |m| &m.pressed).unwrap_or_else(|| is_mouse_button_pressed(b))
}

pub fn mouse_down(b: MouseButton) -> bool {
    injected(b, |m| &m.down).unwrap_or_else(|| is_mouse_button_down(b))
}

pub fn mouse_released(b: MouseButton) -> bool {
    injected(b, |m| &m.released).unwrap_or_else(|| is_mouse_button_released(b))
}

/// Vertical mouse wheel movement this frame (positive = up).
pub fn wheel() -> f32 {
    INJECTED.with(|i| i.borrow().mouse.as_ref().map(|m| m.wheel)).unwrap_or_else(|| gfx::input::mouse_wheel().1)
}

/// Queues typed text (for automated play-throughs).
pub fn inject_text(text: &str) {
    INJECTED.with(|i| i.borrow_mut().chars.extend(text.chars()));
}

/// Next typed character (injected text first, then the keyboard).
pub fn next_char() -> Option<char> {
    INJECTED.with(|i| i.borrow_mut().chars.pop_front()).or_else(gfx::input::get_char_pressed)
}

pub fn down(k: KeyCode) -> bool {
    is_key_down(k) || INJECTED.with(|i| i.borrow().down.contains(&k))
}

pub fn pressed(k: KeyCode) -> bool {
    is_key_pressed(k) || INJECTED.with(|i| i.borrow().pressed.contains(&k))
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

/// How a key is shown to players: "E", "Space", "Shift", "F5", "Num +".
pub fn key_label(k: KeyCode) -> String {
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

// ------------------------------------------------------------------ gamepads

/// Gamepad buttons (Xbox names; the left stick counts as the d-pad).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pad {
    /// A (Xbox) / Cross (PlayStation).
    South,
    /// B / Circle.
    East,
    /// X / Square.
    West,
    /// Y / Triangle.
    North,
    Lb,
    Rb,
    Lt,
    Rt,
    Select,
    Start,
    /// Stick clicks.
    LStick,
    RStick,
    Up,
    Down,
    Left,
    Right,
}

impl Pad {
    pub const ALL: [Pad; 16] = [
        Pad::South,
        Pad::East,
        Pad::West,
        Pad::North,
        Pad::Lb,
        Pad::Rb,
        Pad::Lt,
        Pad::Rt,
        Pad::Select,
        Pad::Start,
        Pad::LStick,
        Pad::RStick,
        Pad::Up,
        Pad::Down,
        Pad::Left,
        Pad::Right,
    ];

    /// The name used by autoplay scripts (`pad a`) and shown to players.
    pub fn name(self) -> &'static str {
        match self {
            Pad::South => "a",
            Pad::East => "b",
            Pad::West => "x",
            Pad::North => "y",
            Pad::Lb => "lb",
            Pad::Rb => "rb",
            Pad::Lt => "lt",
            Pad::Rt => "rt",
            Pad::Select => "select",
            Pad::Start => "start",
            Pad::LStick => "ls",
            Pad::RStick => "rs",
            Pad::Up => "up",
            Pad::Down => "down",
            Pad::Left => "left",
            Pad::Right => "right",
        }
    }

    pub fn from_name(name: &str) -> Option<Pad> {
        let n = name.trim().to_ascii_lowercase();
        Pad::ALL.into_iter().find(|p| p.name() == n)
    }

    fn bit(self) -> u32 {
        1 << Pad::ALL.iter().position(|p| *p == self).unwrap()
    }
}

/// Stick deflection that counts as a direction (and the lower one that keeps it held).
const STICK_ON: f32 = 0.5;
const STICK_OFF: f32 = 0.35;

/// The left stick as d-pad bits (`x` right, `y` up), with a little hysteresis: `prev` holds the
/// directions held last frame.
fn stick_bits(x: f32, y: f32, prev: u32) -> u32 {
    let mut down = 0;
    for (v, pad) in [(-y, Pad::Down), (y, Pad::Up), (-x, Pad::Left), (x, Pad::Right)] {
        let held = prev & pad.bit() != 0;
        if v > STICK_ON || (held && v > STICK_OFF) {
            down |= pad.bit();
        }
    }
    down
}

#[derive(Default)]
struct PadState {
    /// (The web game reads the browser's gamepads through the JS plugin instead.) Never dropped: on Windows,
    /// gilrs joins its event thread when dropped, which panics during process exit (thread-local
    /// destructors run after the other threads are gone).
    #[cfg(not(target_arch = "wasm32"))]
    gilrs: Option<std::mem::ManuallyDrop<gilrs::Gilrs>>,
    #[cfg(not(target_arch = "wasm32"))]
    started: bool,
    /// Buttons held now / last frame (bits of [`Pad::bit`]).
    down: u32,
    prev: u32,
    /// The connected gamepad's name ("" = none).
    name: String,
    /// Frames until the web game asks the browser for the pad's name again.
    #[cfg(target_arch = "wasm32")]
    name_wait: u32,
    inj_down: Vec<Pad>,
    inj_pressed: Vec<Pad>,
}

thread_local! {
    static PAD: RefCell<PadState> = RefCell::new(PadState::default());
}

/// Reads the gamepads; call once per frame before the game looks at input. Without gamepad
/// support (no udev, no permission) it quietly does nothing.
pub fn poll_pad() {
    PAD.with(|p| {
        let mut p = p.borrow_mut();
        let prev = p.down;
        let (down, name) = read_gamepads(&mut p, prev);
        p.prev = prev;
        p.down = down;
        p.name = name;
    });
}

/// The buttons held on connected gamepads (with the left stick as a d-pad) and the first one's name.
#[cfg(target_arch = "wasm32")]
fn read_gamepads(p: &mut PadState, prev: u32) -> (u32, String) {
    let (buttons, x, y) = crate::sys::web::pad_state();
    // The standard layout's buttons 0-15 are `Pad::ALL` in order (= their bits); the browser's
    // stick y grows downwards.
    let down = (buttons & 0xffff) | stick_bits(x, -y, prev);
    // The name rarely changes: ask about twice a second.
    if p.name_wait == 0 {
        p.name_wait = 30;
        return (down, crate::sys::web::pad_id());
    }
    p.name_wait -= 1;
    (down, p.name.clone())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_gamepads(p: &mut PadState, prev: u32) -> (u32, String) {
    use gilrs::{Axis, Button};
    {
        if !p.started {
            p.started = true;
            p.gilrs = match gilrs::Gilrs::new() {
                Ok(g) => Some(std::mem::ManuallyDrop::new(g)),
                Err(e) => {
                    eprintln!("[input] gamepads unavailable: {e}");
                    None
                }
            };
        }
        let mut down = 0;
        let mut name = String::new();
        if let Some(g) = &mut p.gilrs {
            while g.next_event().is_some() {}
            for (_, gp) in g.gamepads().filter(|(_, gp)| gp.is_connected()) {
                if name.is_empty() {
                    name = gp.name().to_string();
                }
                let buttons = [
                    (Button::South, Pad::South),
                    (Button::East, Pad::East),
                    (Button::West, Pad::West),
                    (Button::North, Pad::North),
                    (Button::LeftTrigger, Pad::Lb),
                    (Button::RightTrigger, Pad::Rb),
                    (Button::LeftTrigger2, Pad::Lt),
                    (Button::RightTrigger2, Pad::Rt),
                    (Button::Select, Pad::Select),
                    (Button::Start, Pad::Start),
                    (Button::LeftThumb, Pad::LStick),
                    (Button::RightThumb, Pad::RStick),
                    (Button::DPadUp, Pad::Up),
                    (Button::DPadDown, Pad::Down),
                    (Button::DPadLeft, Pad::Left),
                    (Button::DPadRight, Pad::Right),
                ];
                for (b, pad) in buttons {
                    if gp.is_pressed(b) {
                        down |= pad.bit();
                    }
                }
                // The left stick as a d-pad, with a little hysteresis.
                down |= stick_bits(gp.value(Axis::LeftStickX), gp.value(Axis::LeftStickY), prev);
            }
        }
        (down, name)
    }
}

/// Sets gamepad buttons held and pressed (this frame) in addition to a real gamepad.
pub fn inject_pad(down: &[Pad], pressed: &[Pad]) {
    PAD.with(|p| {
        let mut p = p.borrow_mut();
        p.inj_down = down.to_vec();
        p.inj_pressed = pressed.to_vec();
    });
}

pub fn pad_down(b: Pad) -> bool {
    PAD.with(|p| {
        let p = p.borrow();
        p.down & b.bit() != 0 || p.inj_down.contains(&b)
    })
}

pub fn pad_pressed(b: Pad) -> bool {
    PAD.with(|p| {
        let p = p.borrow();
        (p.down & !p.prev) & b.bit() != 0 || p.inj_pressed.contains(&b)
    })
}

/// The connected gamepad's name, or "none".
pub fn pad_name() -> String {
    PAD.with(|p| {
        let n = p.borrow().name.clone();
        if n.is_empty() {
            "none".into()
        } else {
            n
        }
    })
}

// ------------------------------------------------------------------ actions

/// What the player wants to do; each action has keyboard keys and gamepad buttons.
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
}

impl Act {
    pub const QUICK: [Act; 8] = [Act::Quick1, Act::Quick2, Act::Quick3, Act::Quick4, Act::Quick5, Act::Quick6, Act::Quick7, Act::Quick8];

    pub const ALL: [Act; 40] = [
        Act::Up,
        Act::Down,
        Act::Left,
        Act::Right,
        Act::Run,
        Act::Confirm,
        Act::Attack,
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
            // Tab / RB switch tabs of an open window (and the action bar in a fight).
            Act::NextTab => 2,
            // LB only switches tabs in an open window (it gives companion orders in play).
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
            Act::Command => &[K::G],
        }
    }

    /// Players can change its gamepad button (movement stays on the stick and d-pad).
    pub fn pad_rebindable(self) -> bool {
        self.rebindable() && !matches!(self, Act::Up | Act::Down | Act::Left | Act::Right)
    }

    /// The gamepad buttons it has unless the player changed them.
    pub fn default_pad(self) -> &'static [Pad] {
        match self {
            Act::Up => &[Pad::Up],
            Act::Down => &[Pad::Down],
            Act::Left => &[Pad::Left],
            Act::Right => &[Pad::Right],
            Act::Run => &[Pad::Lt],
            Act::Confirm => &[Pad::South],
            Act::Cancel => &[Pad::East, Pad::Start],
            Act::Pause => &[Pad::Start],
            Act::Attack => &[Pad::West],
            Act::SwitchWeapon => &[Pad::Rt],
            Act::Character => &[Pad::North],
            Act::NextTab => &[Pad::Rb],
            Act::PrevTab => &[Pad::Lb],
            Act::Map => &[Pad::Select],
            Act::Journal => &[Pad::RStick],
            // (Hide interface has no button: the left stick sneaks, as in most games.)
            Act::Sneak => &[Pad::LStick],
            Act::TakeAll => &[Pad::West],
            Act::ZoomIn => &[Pad::Rb],
            Act::ZoomOut => &[Pad::Lb],
            Act::MapCenter => &[Pad::South],
            Act::Command => &[Pad::Lb],
            Act::Actions => &[Pad::Rb],
            _ => &[],
        }
    }
}

thread_local! {
    /// Keys the player bound instead of the defaults (Options › Controls).
    static BINDINGS: RefCell<std::collections::HashMap<Act, Vec<KeyCode>>> = RefCell::new(Default::default());
}

/// The keys that trigger `a` now.
pub fn keys_of(a: Act) -> Vec<KeyCode> {
    with_keys(a, |k| k.to_vec())
}

/// Runs `f` on the keys bound to `a` without copying them (every frame asks for many actions).
fn with_keys<R>(a: Act, f: impl FnOnce(&[KeyCode]) -> R) -> R {
    BINDINGS.with(|b| match b.borrow().get(&a) {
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
    BINDINGS.with(|b| *b.borrow_mut() = map);
}

/// Key names for `settings.keys` from a binding table (only actions that differ from the defaults).
pub fn binding_names(table: &std::collections::HashMap<Act, Vec<KeyCode>>) -> std::collections::BTreeMap<String, Vec<String>> {
    table
        .iter()
        .filter(|(a, keys)| a.rebindable() && keys.as_slice() != a.default_keys())
        .map(|(a, keys)| (a.id().to_string(), keys.iter().filter_map(|k| key_name(*k)).map(String::from).collect()))
        .collect()
}

thread_local! {
    /// Gamepad buttons the player bound instead of the defaults (Options › Controls).
    static PAD_BINDINGS: RefCell<std::collections::HashMap<Act, Vec<Pad>>> = RefCell::new(Default::default());
}

/// The gamepad buttons that trigger `a` now.
pub fn pads_of(a: Act) -> Vec<Pad> {
    with_pads(a, |p| p.to_vec())
}

fn with_pads<R>(a: Act, f: impl FnOnce(&[Pad]) -> R) -> R {
    PAD_BINDINGS.with(|b| match b.borrow().get(&a) {
        Some(p) => f(p),
        None => f(a.default_pad()),
    })
}

/// Applies the player's gamepad bindings (`settings.pad`: action id -> button names); unknown
/// actions and buttons and actions whose button can't change are ignored.
pub fn set_pad_bindings(pads: &std::collections::BTreeMap<String, Vec<String>>) {
    let map = pads
        .iter()
        .filter_map(|(id, names)| {
            let a = Act::from_id(id).filter(|a| a.pad_rebindable())?;
            Some((a, names.iter().filter_map(|n| Pad::from_name(n)).collect::<Vec<_>>()))
        })
        .collect();
    PAD_BINDINGS.with(|b| *b.borrow_mut() = map);
}

/// Button names for `settings.pad` (only actions that differ from the defaults).
pub fn pad_binding_names(table: &std::collections::HashMap<Act, Vec<Pad>>) -> std::collections::BTreeMap<String, Vec<String>> {
    table
        .iter()
        .filter(|(a, pads)| a.pad_rebindable() && pads.as_slice() != a.default_pad())
        .map(|(a, pads)| (a.id().to_string(), pads.iter().map(|p| p.name().to_string()).collect()))
        .collect()
}

/// Other actions that button `pad` also triggers where `a` is used.
pub fn pad_conflicts(a: Act, pad: Pad) -> Vec<Act> {
    // (B is also *Back*, which only cancels aiming while playing: fixed actions aren't named.)
    Act::ALL.into_iter().filter(|b| *b != a && b.pad_rebindable() && b.places() & a.places() != 0 && pads_of(*b).contains(&pad)).collect()
}

/// The gamepad button pressed this frame, if any (the Controls page waits for one).
pub fn last_pad_pressed() -> Option<Pad> {
    Pad::ALL.into_iter().find(|p| pad_pressed(*p))
}

// ------------------------------------------------------------------ last device

/// What the player used last: hints name its keys or show its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Device {
    #[default]
    Keys,
    Pad,
}

thread_local! {
    static DEVICE: std::cell::Cell<Device> = const { std::cell::Cell::new(Device::Keys) };
    /// Where the real mouse was last frame (a clear move counts as using it).
    static LAST_MOUSE: std::cell::Cell<Option<Vec2>> = const { std::cell::Cell::new(None) };
}

/// The device used last.
pub fn device() -> Device {
    DEVICE.with(|d| d.get())
}

/// Notes which device was used this frame; call once per frame after [`poll_pad`].
pub fn update_device() {
    let pad = last_pad_pressed().is_some();
    let keys = INJECTED.with(|i| {
        let i = i.borrow();
        !i.pressed.is_empty() || i.mouse.as_ref().is_some_and(|m| !m.pressed.is_empty() || m.wheel != 0.0)
    }) || !gfx::input::get_keys_pressed().is_empty()
        || [MouseButton::Left, MouseButton::Right, MouseButton::Middle].into_iter().any(is_mouse_button_pressed);
    // The real mouse moving more than a few pixels (not an injected one, which stays parked).
    let moved = INJECTED.with(|i| i.borrow().mouse.is_none()) && {
        let now = Vec2::from(mouse_position());
        let before = LAST_MOUSE.with(|l| l.replace(Some(now)));
        before.is_some_and(|b| b.distance(now) > 6.0)
    };
    if pad {
        DEVICE.with(|d| d.set(Device::Pad));
    } else if keys || moved {
        DEVICE.with(|d| d.set(Device::Keys));
    }
}

/// Other (rebindable) actions that `key` would also trigger where `a` is used. Escape, shared
/// by *Back* and *Pause* on purpose, can't be bound (it cancels the key prompt).
pub fn conflicts(a: Act, key: KeyCode) -> Vec<Act> {
    Act::ALL.into_iter().filter(|b| *b != a && b.rebindable() && b.places() & a.places() != 0 && keys_of(*b).contains(&key)).collect()
}

/// The action is held (keyboard or gamepad).
pub fn act_down(a: Act) -> bool {
    with_keys(a, |keys| keys.iter().any(|k| down(*k))) || with_pads(a, |pads| pads.iter().any(|b| pad_down(*b)))
}

/// The action was triggered this frame.
pub fn act_pressed(a: Act) -> bool {
    with_keys(a, |keys| keys.iter().any(|k| pressed(*k))) || with_pads(a, |pads| pads.iter().any(|b| pad_pressed(*b)))
}

pub fn any_act_pressed(acts: &[Act]) -> bool {
    acts.iter().any(|a| act_pressed(*a))
}

/// Menu navigation in text-entry screens: arrow keys or the gamepad (not WASD, which types).
pub fn nav_pressed(a: Act) -> bool {
    // The arrow keys always navigate here, whatever movement is bound to.
    let key = match a {
        Act::Up => KeyCode::Up,
        Act::Down => KeyCode::Down,
        Act::Left => KeyCode::Left,
        Act::Right => KeyCode::Right,
        _ => return act_pressed(a),
    };
    pressed(key) || with_pads(a, |pads| pads.iter().any(|b| pad_pressed(*b)))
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

    /// As players read it: `Ctrl+Shift+M`.
    pub fn label(&self) -> String {
        format!("{}{}{}{}", if self.ctrl { "Ctrl+" } else { "" }, if self.shift { "Shift+" } else { "" }, if self.alt { "Alt+" } else { "" }, key_label(self.key))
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

thread_local! {
    static PLUGIN_KEYS: RefCell<PluginKeys> = RefCell::new(PluginKeys::default());
}

/// The keys the game's plugins bind (when the game starts).
pub fn set_plugin_keys(keys: &[crate::plugins::PluginKey]) {
    PLUGIN_KEYS.with(|p| p.borrow_mut().keys = keys.iter().map(|k| (k.clone(), Chord::parse(&k.key))).collect());
}

/// Applies the player's choices for plugins' keys (`settings.plugin_keys`: id -> chord, "" =
/// none); unknown chords are ignored.
pub fn set_plugin_bindings(chosen: &std::collections::BTreeMap<String, String>) {
    let map = chosen.iter().filter(|(_, c)| c.trim().is_empty() || Chord::parse(c).is_some()).map(|(id, c)| (id.clone(), Chord::parse(c))).collect();
    PLUGIN_KEYS.with(|p| p.borrow_mut().chosen = map);
}

/// Where the player is now ([`place`]): plugins' keys count by it.
pub fn set_plugin_place(at: u8) {
    PLUGIN_KEYS.with(|p| p.borrow_mut().place = at);
}

pub fn plugin_place() -> u8 {
    PLUGIN_KEYS.with(|p| p.borrow().place)
}

/// The game's plugin keys, in order.
pub fn plugin_keys() -> Vec<crate::plugins::PluginKey> {
    PLUGIN_KEYS.with(|p| p.borrow().keys.iter().map(|(k, _)| k.clone()).collect())
}

/// The key of a plugin's binding now (the player's choice, else the game's default).
pub fn plugin_chord(id: &str) -> Option<Chord> {
    PLUGIN_KEYS.with(|p| {
        let p = p.borrow();
        match p.chosen.get(id) {
            Some(c) => *c,
            None => p.keys.iter().find(|(k, _)| k.id() == id).and_then(|(_, c)| *c),
        }
    })
}

/// The player's choices for `settings.plugin_keys` from a table of id -> chord (only those that
/// differ from the game's defaults).
pub fn plugin_binding_names(table: &std::collections::BTreeMap<String, Option<Chord>>) -> std::collections::BTreeMap<String, String> {
    PLUGIN_KEYS.with(|p| {
        let p = p.borrow();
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
    let found = PLUGIN_KEYS.with(|p| {
        let p = p.borrow();
        resolve(&p, name).map(|i| (p.keys[i].0.id(), p.keys[i].0.def.when, p.place))
    });
    found.is_some_and(|(id, when, at)| counts(when, at) && plugin_chord(&id).is_some_and(|c| c.down()))
}

/// `plugin_key_label(name)`: what the binding's key is called now (`N`, `Alt+Q`); "" when it has
/// none or there is no such binding.
pub fn plugin_key_label(name: &str) -> String {
    let id = PLUGIN_KEYS.with(|p| {
        let p = p.borrow();
        resolve(&p, name).map(|i| p.keys[i].0.id())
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
    let keys = PLUGIN_KEYS.with(|p| p.borrow().keys.clone());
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
    fn pad_names_round_trip() {
        for p in Pad::ALL {
            assert_eq!(Pad::from_name(p.name()), Some(p));
        }
        assert_eq!(Pad::from_name(" A "), Some(Pad::South));
        assert_eq!(Pad::from_name("z"), None);
        // Every button has its own bit.
        let bits: u32 = Pad::ALL.iter().map(|p| p.bit()).fold(0, |a, b| {
            assert_eq!(a & b, 0);
            a | b
        });
        assert_eq!(bits.count_ones() as usize, Pad::ALL.len());
    }

    #[test]
    fn the_stick_and_the_standard_layout() {
        // The browser's standard gamepad layout numbers its buttons in the order of Pad::ALL
        // (0 A, 1 B, 2 X, 3 Y, 4 LB, 5 RB, 6 LT, 7 RT, 8 View, 9 Menu, 10/11 sticks, 12-15 d-pad),
        // so its bit i is Pad::ALL[i]'s bit.
        let standard = [Pad::South, Pad::East, Pad::West, Pad::North, Pad::Lb, Pad::Rb, Pad::Lt, Pad::Rt, Pad::Select, Pad::Start, Pad::LStick, Pad::RStick, Pad::Up, Pad::Down, Pad::Left, Pad::Right];
        for (i, p) in standard.iter().enumerate() {
            assert_eq!(p.bit(), 1 << i, "{p:?}");
        }
        // Up is positive y; a held direction stays held a little below the threshold.
        assert_eq!(stick_bits(0.0, 0.9, 0), Pad::Up.bit());
        assert_eq!(stick_bits(-0.9, -0.9, 0), Pad::Left.bit() | Pad::Down.bit());
        assert_eq!(stick_bits(0.4, 0.0, 0), 0);
        assert_eq!(stick_bits(0.4, 0.0, Pad::Right.bit()), Pad::Right.bit());
    }

    #[test]
    fn actions_keep_the_old_keys() {
        assert_eq!(Act::Confirm.default_keys(), &[KeyCode::E, KeyCode::Enter]);
        // Space ends the turn in a fight (it was the dodge roll; old bindings of block and dodge are skipped).
        assert_eq!(Act::EndTurn.default_keys(), &[KeyCode::Space][..]);
        assert_eq!((Act::from_id("block"), Act::from_id("dodge")), (None, None));
        // Sneaking: Left Ctrl / V and the left stick (which no longer hides the interface).
        assert_eq!((Act::Sneak.default_keys(), Act::Sneak.default_pad()), (&[KeyCode::LeftControl, KeyCode::V][..], &[Pad::LStick][..]));
        assert!(Act::HideUi.default_pad().is_empty() && Act::from_id("sneak") == Some(Act::Sneak));
        // N is the minimap plugin's key now (0.38): the engine has no action for it.
        assert!(Act::from_id("minimap").is_none() && Act::ALL.iter().all(|a| !a.default_keys().contains(&KeyCode::N)));
        // The gamepad's defaults don't clash either (B as Back only cancels aiming in play).
        for a in Act::ALL.into_iter().filter(|a| a.pad_rebindable()) {
            for p in a.default_pad() {
                assert!(pad_conflicts(a, *p).is_empty(), "{a:?} {p:?}: {:?}", pad_conflicts(a, *p));
            }
        }
        assert_eq!(Act::Attack.default_keys(), &[KeyCode::X]);
        assert_eq!(Act::Character.default_keys(), &[KeyCode::C, KeyCode::I]);
        assert!(Act::QUICK.iter().enumerate().all(|(k, a)| a.default_keys().len() == 1 && key_from_name(&(k + 1).to_string()) == Some(a.default_keys()[0])));
        // The gamepad reaches everything a controller player needs.
        for a in [Act::Up, Act::Down, Act::Left, Act::Right, Act::Confirm, Act::Cancel, Act::Pause, Act::Attack, Act::Character, Act::NextTab, Act::PrevTab, Act::Map, Act::Journal] {
            assert!(!a.default_pad().is_empty(), "{a:?} has no gamepad button");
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
        // Alt+J too (the journal's J opens it whatever is held); Alt+Y with nothing; Ctrl+J with
        // sneaking's Left Ctrl as well; Shift+Y not with running.
        let choose = |k: &str| set_plugin_bindings(&[("minimap/toggle".to_string(), k.to_string())].into());
        choose("j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Journal)]);
        assert_eq!(act_plugin_conflicts(Act::Journal, KeyCode::J).iter().map(|k| k.id()).collect::<Vec<_>>(), ["minimap/toggle"]);
        choose("alt+j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Journal)]);
        choose("alt+y");
        assert!(plugin_conflicts("minimap/toggle").is_empty() && act_plugin_conflicts(Act::Journal, KeyCode::J).is_empty());
        choose("ctrl+j");
        assert_eq!(plugin_conflicts("minimap/toggle"), vec![Clash::Act(Act::Sneak), Clash::Act(Act::Journal)]);
        choose("shift+y");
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
        let keys = [plugin_key("a", "map", "m", KeyWhen::Exploring), plugin_key("b", "x", "alt+y", KeyWhen::Exploring), plugin_key("c", "y", "alt+y", KeyWhen::Exploring), plugin_key("d", "z", "nonsense", KeyWhen::Exploring), plugin_key("e", "tab", "tab", KeyWhen::Exploring), plugin_key("f", "tab", "tab", KeyWhen::Always)];
        let (clashes, bad) = default_clashes(&keys);
        assert_eq!(bad, [("d/z".to_string(), "nonsense".to_string())]);
        // M is the map's; Alt+Y twice (Y is nobody's); Tab only switches a window's tabs (not where e/tab counts).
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
