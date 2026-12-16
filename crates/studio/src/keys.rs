//! Shortcuts: the one lookup every shortcut of the window goes through. Each command of the
//! registry (`editor_core::commands::COMMANDS`) has its default (`Command::keys`); the creator
//! can give it another or none, kept in the editor's settings as command -> shortcut (only those
//! changed). The menus, the palette's tooltips and the Preferences page show what is bound now.
//!
//! (A map's tool keys, the pixel editor's and a text field's own keys stay where they are: they
//! belong to what has the pointer or the keyboard, not to the window.)

use std::collections::BTreeMap;

use eframe::egui;
use editor_core::commands::COMMANDS;
use egui::{Key, KeyboardShortcut, Modifiers};

/// "Ctrl+Shift+P", "Alt+Left", "F5" as a shortcut (`None`: not one).
pub fn parse(text: &str) -> Option<KeyboardShortcut> {
    let text = text.trim();
    // (The last part is the key; "Ctrl++" is Ctrl and Plus.)
    let (mods, key) = match text.strip_suffix("++") {
        Some(rest) => (rest, "+"),
        None => text.rsplit_once('+').unwrap_or(("", text)),
    };
    let mut modifiers = Modifiers::NONE;
    for m in mods.split('+').filter(|m| !m.is_empty()) {
        match m.to_lowercase().as_str() {
            "ctrl" | "cmd" | "command" | "control" => modifiers |= Modifiers::COMMAND,
            "shift" => modifiers |= Modifiers::SHIFT,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            _ => return None,
        }
    }
    // (Any case: "backspace", "end" and "pageup" as egui's Backspace, End and PageUp.)
    let key = Key::from_name(key).or_else(|| Key::from_name(&key.to_uppercase())).or_else(|| Key::ALL.iter().copied().find(|k| k.name().eq_ignore_ascii_case(key) || key_name(*k).eq_ignore_ascii_case(key)))?;
    Some(KeyboardShortcut::new(modifiers, key))
}

/// A key's name as the editor writes it: "Left", "Plus", "0", "F5", "P".
fn key_name(key: Key) -> &'static str {
    match key {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::Plus => "Plus",
        Key::Minus => "Minus",
        Key::Equals => "Equals",
        other => other.name(),
    }
}

/// A shortcut as the editor writes it: "Ctrl+Shift+P" (Ctrl, then Shift, then Alt).
pub fn format(sc: &KeyboardShortcut) -> String {
    let m = sc.modifiers;
    let mut out = String::new();
    if m.command || m.ctrl || m.mac_cmd {
        out += "Ctrl+";
    }
    if m.shift {
        out += "Shift+";
    }
    if m.alt {
        out += "Alt+";
    }
    out + key_name(sc.logical_key)
}

/// Whether two shortcuts are the same keys (Ctrl and Cmd are one).
fn same(a: &KeyboardShortcut, b: &KeyboardShortcut) -> bool {
    a.logical_key == b.logical_key && format(a) == format(b)
}

/// Shortcuts besides a command's own that do the same while it has its default: Ctrl+Shift+Z
/// redoes as Ctrl+Y does, Ctrl+= is Ctrl+Plus on most keyboards.
const ALSO: &[(&str, &str)] = &[("edit.redo", "Ctrl+Shift+Z"), ("view.zoom_in", "Ctrl+Equals")];

/// The shortcuts of the commands, as the creator has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keymap {
    /// Command id -> its shortcut ("" = none), for those that aren't their default.
    changed: BTreeMap<String, String>,
}

impl Keymap {
    /// The creator's changes as kept in the editor's settings (ids no command has any more,
    /// and shortcuts that can't be read, are left out).
    pub fn of(changed: &BTreeMap<String, String>) -> Keymap {
        let changed = changed.iter().filter(|(id, sc)| editor_core::commands::find(id).is_some() && (sc.is_empty() || parse(sc).is_some())).map(|(a, b)| (a.clone(), b.clone())).collect();
        Keymap { changed }
    }

    /// What goes into the editor's settings.
    pub fn changed(&self) -> &BTreeMap<String, String> {
        &self.changed
    }

    fn default_of(id: &str) -> Option<KeyboardShortcut> {
        editor_core::commands::find(id).and_then(|c| parse(c.keys))
    }

    /// The command's shortcut now.
    pub fn binding(&self, id: &str) -> Option<KeyboardShortcut> {
        match self.changed.get(id) {
            Some(sc) => parse(sc),
            None => Self::default_of(id),
        }
    }

    /// The command's shortcut as text ("" = none).
    pub fn text(&self, id: &str) -> String {
        self.binding(id).map(|sc| format(&sc)).unwrap_or_default()
    }

    /// Whether the command has another shortcut than its default.
    pub fn is_changed(&self, id: &str) -> bool {
        self.changed.contains_key(id)
    }

    /// The command (other than `except`) that has this shortcut now.
    pub fn holder(&self, sc: &KeyboardShortcut, except: &str) -> Option<&'static str> {
        COMMANDS.iter().map(|c| c.id).filter(|id| *id != except).find(|id| self.binding(id).is_some_and(|b| same(&b, sc)))
    }

    fn put(&mut self, id: &str, sc: Option<KeyboardShortcut>) {
        let default = Self::default_of(id);
        let is_default = match (&sc, &default) {
            (Some(a), Some(b)) => same(a, b),
            (None, None) => true,
            _ => false,
        };
        if is_default {
            self.changed.remove(id);
        } else {
            self.changed.insert(id.to_string(), sc.map(|s| format(&s)).unwrap_or_default());
        }
    }

    /// Gives the command this shortcut (`None`: none). Refused with the command that has it
    /// already: then [`Keymap::set_replacing`] takes it from that one.
    pub fn set(&mut self, id: &str, sc: Option<KeyboardShortcut>) -> Result<(), &'static str> {
        if let Some(other) = sc.as_ref().and_then(|s| self.holder(s, id)) {
            return Err(other);
        }
        self.put(id, sc);
        Ok(())
    }

    /// Gives the command this shortcut; the command that had it has none after.
    pub fn set_replacing(&mut self, id: &str, sc: KeyboardShortcut) {
        if let Some(other) = self.holder(&sc, id) {
            self.put(other, None);
        }
        self.put(id, Some(sc));
    }

    /// Puts one command back to its default (a command that took that default meanwhile loses
    /// it), or all (`None`). Says which command lost its shortcut, if one did.
    pub fn reset(&mut self, id: Option<&str>) -> Option<&'static str> {
        let Some(id) = id else {
            self.changed.clear();
            return None;
        };
        self.changed.remove(id);
        let other = Self::default_of(id).and_then(|sc| self.holder(&sc, id));
        if let Some(other) = other {
            self.put(other, None);
        }
        other
    }

    /// Every shortcut that is live now with its command, the most modifiers first (egui lets
    /// Ctrl+Z match Ctrl+Shift+Z: the longer one is looked at before).
    pub fn live(&self) -> Vec<(&'static str, KeyboardShortcut)> {
        let mut all: Vec<(&'static str, KeyboardShortcut)> = COMMANDS.iter().filter_map(|c| self.binding(c.id).map(|sc| (c.id, sc))).collect();
        for (id, sc) in ALSO {
            let sc = parse(sc).expect("a shortcut of ALSO reads");
            if !self.is_changed(id) && self.holder(&sc, "").is_none() {
                all.push((id, sc));
            }
        }
        let weight = |sc: &KeyboardShortcut| sc.modifiers.command as u8 + sc.modifiers.shift as u8 + sc.modifiers.alt as u8;
        all.sort_by_key(|(_, sc)| std::cmp::Reverse(weight(sc)));
        all
    }

    /// The command whose shortcut was pressed this frame (the key is taken: nothing else sees
    /// it). `may`: whether a command's shortcut counts now (not while typing, say).
    pub fn pressed(&self, ctx: &egui::Context, may: impl Fn(&str, &KeyboardShortcut) -> bool) -> Option<&'static str> {
        self.live().into_iter().find(|(id, sc)| may(id, sc) && ctx.input_mut(|i| i.consume_shortcut(sc))).map(|(id, _)| id)
    }
}

/// A key a shortcut can't be made of alone: the modifiers' own keys aren't keys to egui, but
/// Escape cancels and Tab / Enter move between controls.
pub fn bindable(key: Key, modifiers: Modifiers) -> bool {
    !matches!(key, Key::Escape) && !(modifiers.is_none() && matches!(key, Key::Tab | Key::Enter | Key::Backspace | Key::Space))
}

/// Whether a key is a function key (F1…F35): those work while typing.
pub fn is_function_key(key: Key) -> bool {
    key.name().strip_prefix('F').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// A shortcut being given: waiting for its keys, or asking what to do about a clash.
#[derive(Clone, Debug, PartialEq)]
enum Capture {
    Waiting(&'static str),
    Clash(&'static str, KeyboardShortcut, &'static str),
}

/// The shortcut sheet (on the Preferences page): every command with its shortcut, searched; a
/// click on one, then keys, gives it another.
#[derive(Default)]
pub struct KeySheet {
    pub keys: Keymap,
    /// What the sheet is searched for.
    pub search: String,
    capture: Option<Capture>,
    /// What it said last (a key taken, one cancelled).
    pub said: String,
    /// Changed since the window wrote the settings.
    pub changed: bool,
}

/// A command's title by its id.
fn title(id: &str) -> &'static str {
    editor_core::commands::find(id).map_or("?", |c| c.title)
}

fn or_none(text: &str) -> String {
    if text.is_empty() {
        "no shortcut".into()
    } else {
        text.to_string()
    }
}

impl KeySheet {
    pub fn of(keys: Keymap) -> KeySheet {
        KeySheet { keys, ..Default::default() }
    }

    /// A shortcut is being given: the window's shortcuts wait meanwhile.
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// `keys set COMMAND SHORTCUT|-` (a shortcut another command has is taken from it), `keys
    /// reset [COMMAND]`; prints the shortcuts that aren't their default, `[COMMAND=SHORTCUT|- …]`.
    pub fn word(&mut self, args: &[String]) -> String {
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        let mut said = String::new();
        match arg(0) {
            "" => {}
            "set" => {
                if editor_core::commands::find(arg(1)).is_none() {
                    return format!("keys set {}: no such command", arg(1));
                }
                if arg(2) == "-" {
                    let _ = self.keys.set(arg(1), None);
                } else {
                    let Some(sc) = parse(arg(2)) else { return format!("keys set: {} isn't a shortcut (Ctrl+Shift+K, Alt+Left, F7)", arg(2)) };
                    if let Some(other) = self.keys.holder(&sc, arg(1)) {
                        said = format!(" ({other} lost it)");
                    }
                    self.keys.set_replacing(arg(1), sc);
                }
                self.changed = true;
            }
            "reset" => {
                let id = Some(arg(1)).filter(|a| !a.is_empty());
                if let Some(other) = self.keys.reset(id) {
                    said = format!(" ({other} lost it)");
                }
                self.changed = true;
            }
            other => return format!("keys {other}: set COMMAND SHORTCUT|-, reset [COMMAND]"),
        }
        let list: Vec<String> = self.keys.changed().iter().map(|(id, sc)| format!("{id}={}", if sc.is_empty() { "-" } else { sc })).collect();
        format!("[{}]{said}", list.join(" "))
    }

    /// Takes the keys pressed while a shortcut is being given: Escape cancels, a free shortcut
    /// is the command's at once, one that another command has asks first.
    fn take_keys(&mut self, ctx: &egui::Context) {
        let Some(Capture::Waiting(id)) = self.capture.clone() else { return };
        let pressed = ctx.input_mut(|i| {
            let mut got = None;
            // (Nothing else sees the keys meanwhile: no typing, no other shortcut.)
            i.events.retain(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    got = got.or(Some((*key, *modifiers)));
                    false
                }
                egui::Event::Key { .. } | egui::Event::Text(_) => false,
                _ => true,
            });
            got
        });
        let Some((key, m)) = pressed else { return };
        if key == Key::Escape {
            self.capture = None;
            self.said = "Nothing changed".into();
            return;
        }
        let modifiers = Modifiers { alt: m.alt, shift: m.shift, command: m.command || m.ctrl || m.mac_cmd, ..Default::default() };
        if !bindable(key, modifiers) {
            self.said = format!("{} alone can't be a shortcut: it moves between controls", key.name());
            return;
        }
        let sc = KeyboardShortcut::new(modifiers, key);
        match self.keys.set(id, Some(sc)) {
            Ok(()) => {
                self.capture = None;
                self.said = format!("{} is now {}", title(id), format(&sc));
                self.changed = true;
            }
            Err(other) => self.capture = Some(Capture::Clash(id, sc, other)),
        }
    }

    /// The sheet.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.take_keys(ui.ctx());
        ui.horizontal(|ui| {
            ui.strong("Shortcuts");
            ui.add_space(12.0);
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search commands and keys").desired_width(220.0));
            if !self.keys.changed().is_empty() && ui.button("Reset all").on_hover_text("Every command gets its first shortcut back").clicked() {
                self.keys.reset(None);
                self.capture = None;
                self.said = "Every shortcut is as it was at first".into();
                self.changed = true;
            }
        });
        ui.weak("Click a shortcut, then press the keys it should be (Escape: leave it as it is). A map's tool keys and a text field's own keys stay theirs.");
        // A clash: the other command has these keys.
        if let Some(Capture::Clash(id, sc, other)) = self.capture.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().warn_fg_color, format!("{} is the shortcut of {}.", format(&sc), title(other)));
                if ui.button("Replace").on_hover_text(format!("{} gets it, {} has none after", title(id), title(other))).clicked() {
                    self.keys.set_replacing(id, sc);
                    self.said = format!("{} is now {}; {} has none", title(id), format(&sc), title(other));
                    self.capture = None;
                    self.changed = true;
                }
                if ui.button("Keep").on_hover_text(format!("{} keeps it", title(other))).clicked() {
                    self.said = "Nothing changed".into();
                    self.capture = None;
                }
            });
        }
        if !self.said.is_empty() {
            ui.weak(&self.said);
        }
        let find = self.search.trim().to_lowercase();
        egui::Grid::new("shortcut sheet").num_columns(3).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
            for c in COMMANDS {
                let text = self.keys.text(c.id);
                if !find.is_empty() && !c.title.to_lowercase().contains(&find) && !c.id.contains(&find) && !text.to_lowercase().contains(&find) {
                    continue;
                }
                ui.label(c.title).on_hover_text(format!("{}  {}", c.id, c.help));
                let waiting = self.capture == Some(Capture::Waiting(c.id));
                let shown = if waiting { "Press the keys…".to_string() } else if text.is_empty() { "none".to_string() } else { text.clone() };
                let r = ui.add(egui::Button::new(shown).selected(waiting).min_size(egui::vec2(130.0, 0.0))).on_hover_text("Click, then press the keys");
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Shortcut of {}", c.title)));
                if r.clicked() {
                    self.capture = Some(Capture::Waiting(c.id));
                    self.said.clear();
                    // (The keys go nowhere else: no field keeps the keyboard.)
                    ui.memory_mut(|m| {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f);
                        }
                    });
                }
                if self.keys.is_changed(c.id) {
                    let r = ui.button("Reset").on_hover_text(if c.keys.is_empty() { "Back to no shortcut".to_string() } else { format!("Back to {}", c.keys) });
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Reset the shortcut of {}", c.title)));
                    if r.clicked() {
                        let lost = self.keys.reset(Some(c.id));
                        self.said = match lost {
                            Some(other) => format!("{} is {} again; {} has none", c.title, or_none(&self.keys.text(c.id)), title(other)),
                            None => format!("{} is {} again", c.title, or_none(&self.keys.text(c.id))),
                        };
                        self.changed = true;
                    }
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_read_and_write_as_the_menus_show_them() {
        for text in ["Ctrl+Shift+P", "Alt+Left", "F5", "Ctrl+Plus", "Ctrl+0", "Ctrl+S"] {
            assert_eq!(format(&parse(text).unwrap()), text);
        }
        assert_eq!(format(&parse("ctrl+shift+z").unwrap()), "Ctrl+Shift+Z");
        // (Key names in any case, as the editor's script writes them: `press backspace`, `press end`.)
        for (text, key) in [("backspace", Key::Backspace), ("end", Key::End), ("pageup", Key::PageUp), ("left", Key::ArrowLeft), ("shift+home", Key::Home), ("escape", Key::Escape)] {
            assert_eq!(parse(text).map(|s| s.logical_key), Some(key), "{text}");
        }
        assert!(parse("Hyper+X").is_none() && parse("Ctrl+Nothing").is_none());
        assert!(is_function_key(Key::F12) && !is_function_key(Key::F));
    }

    #[test]
    fn a_rebinding_clashes_names_the_other_and_resets() {
        let mut keys = Keymap::default();
        assert_eq!(keys.text("file.save_all"), "Ctrl+S");
        // Ctrl+S is Save all's: refused, naming it.
        let ctrl_s = parse("Ctrl+S").unwrap();
        assert_eq!(keys.set("check.problems", Some(ctrl_s)), Err("file.save_all"));
        assert!(keys.changed().is_empty());
        // Replacing: Save all has none after.
        keys.set_replacing("check.problems", ctrl_s);
        assert_eq!((keys.text("check.problems"), keys.text("file.save_all")), ("Ctrl+S".to_string(), String::new()));
        assert_eq!(keys.changed().len(), 2);
        // A free shortcut is taken at once; its own default again is no change.
        keys.set("map.graph", parse("Ctrl+G")).unwrap();
        keys.set("edit.undo", parse("Ctrl+Z")).unwrap();
        assert!(!keys.is_changed("edit.undo"));
        // Save all back to its default: Check the project, which took it, loses it.
        assert_eq!(keys.reset(Some("file.save_all")), Some("check.problems"));
        assert_eq!((keys.text("file.save_all"), keys.text("check.problems")), ("Ctrl+S".to_string(), String::new()));
        // As kept in the settings and read again.
        assert_eq!(Keymap::of(keys.changed()), keys);
        keys.reset(None);
        assert!(keys.changed().is_empty() && keys.text("check.problems").is_empty());
        // The longer shortcut is looked at first; Ctrl+Shift+Z redoes while redo has its default.
        let live = keys.live();
        let pos = |t: &str| live.iter().position(|(_, sc)| format(sc) == t).unwrap();
        assert!(pos("Ctrl+Shift+Z") < pos("Ctrl+Z"));
        keys.set("edit.redo", parse("Ctrl+R")).unwrap();
        assert!(!keys.live().iter().any(|(_, sc)| format(sc) == "Ctrl+Shift+Z"));
    }
}
