//! The window's controls found by their names, for the editor's script: `clickon LABEL… [#K]`,
//! `hoveron LABEL… [#K]`, `where LABEL…`, `labels [TEXT]`. A last word `label` means a field's
//! row label, not the field (`hoveron Stack size label`, then `press F1`); `labels` says a
//! checkbox's state (`(checked)`, `(not checked)`).
//!
//! A scripted run switches egui's accessibility tree on (the names screen readers and the UI
//! tests find controls by). [`Tap`], an egui plugin, keeps the named nodes of each frame's tree;
//! where they are on screen comes from egui's own record of the widgets: clipped to what shows
//! (a control scrolled out of view isn't there, nor one under a window or a modal window: what
//! a click there would reach is on top), and on a canvas (`egui::Scene`: the events graph, a
//! visual script) turned from the canvas's places into the window's.

use eframe::egui;
use egui::accesskit;

/// A named node of the last frame's tree.
#[derive(Clone, Debug)]
struct NamedNode {
    id: u64,
    name: String,
    role: accesskit::Role,
    value: String,
    acts: bool,
    disabled: bool,
    checked: Option<bool>,
}

/// A control named for screen readers, the UI tests and the script's `clickon` when several share
/// their text (`ui.button("Remove").widget_info_named(format!("Remove {id}"))`).
pub trait Named: Sized {
    fn widget_info_named_as(self, role: egui::Role, name: impl Into<String>) -> Self;
    fn widget_info_named(self, name: impl Into<String>) -> Self {
        self.widget_info_named_as(egui::Role::Button, name)
    }
}
impl Named for egui::Response {
    fn widget_info_named_as(self, role: egui::Role, name: impl Into<String>) -> Self {
        let name = name.into();
        self.widget_info(|| egui::WidgetInfo::labeled(role, true, name.as_str()));
        self
    }
}

/// A named control on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub name: String,
    pub role: String,
    /// Where it shows, in the window's points (what `click X Y` takes).
    pub rect: egui::Rect,
    /// Its value (a field's text, a choice's pick), if it has one.
    pub value: String,
    /// It can be clicked or typed into (not a label beside a field).
    pub acts: bool,
    pub disabled: bool,
    /// A checkbox's or a toggle's state (`None`: it has none, or it is mixed).
    pub checked: Option<bool>,
}

impl Control {
    /// `X,Y WxH Role "name"`: its middle (where `clickon` clicks), its size, what it is.
    pub fn describe(&self) -> String {
        let c = self.rect.center();
        let mut s = format!("{:.0},{:.0} {:.0}x{:.0} {} \"{}\"", c.x, c.y, self.rect.width(), self.rect.height(), self.role, self.name);
        if !self.value.is_empty() && self.value != self.name {
            s += &format!(" = \"{}\"", self.value);
        }
        match self.checked {
            Some(true) => s += " (checked)",
            Some(false) if self.role == "CheckBox" => s += " (not checked)",
            _ => {}
        }
        if self.disabled {
            s += " (disabled)";
        }
        s
    }

    /// Why a click on it does nothing: it is greyed out.
    pub fn unusable(&self) -> Option<String> {
        self.disabled.then(|| format!("\"{}\" is disabled: not clicked ({})", self.name, self.describe()))
    }
}

/// Keeps the named nodes of the accessibility tree egui makes at the end of every frame.
#[derive(Default)]
pub struct Tap {
    named: Vec<NamedNode>,
}

impl egui::Plugin for Tap {
    fn debug_name(&self) -> &'static str {
        "the script's controls by name"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(update) = &output.platform_output.accesskit_update {
            self.named = named(update);
        }
    }
}

/// From now on every frame's controls can be found by name (a scripted run).
pub fn start(ctx: &egui::Context) {
    ctx.enable_accesskit();
    ctx.add_plugin(Tap::default());
}

/// A text with its runs of spaces as one (the script splits its words on them).
fn plain(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The nodes with a name: their own label, a label's text, else the name of the label they
/// are labelled by (a form's field by its row's label; a colour well always so).
fn named(update: &accesskit::TreeUpdate) -> Vec<NamedNode> {
    use accesskit::{Action, Role};
    let index: std::collections::HashMap<accesskit::NodeId, &accesskit::Node> = update.nodes.iter().map(|(id, n)| (*id, n)).collect();
    let own = |n: &accesskit::Node| -> Option<String> {
        let text = if n.role() == Role::Label { n.label().or(n.value()) } else { n.label() };
        text.map(plain).filter(|t| !t.is_empty())
    };
    let mut out = Vec::new();
    for (id, n) in &update.nodes {
        if id.0 == 0 || n.is_hidden() {
            continue;
        }
        // (A colour well is called by its row's label: egui calls every one "Color".)
        let by = || n.labelled_by().iter().find_map(|l| index.get(l).and_then(|m| own(m)));
        let Some(name) = (if n.role() == Role::ColorWell { by().or_else(|| own(n)) } else { own(n).or_else(by) }) else { continue };
        let value = if n.role() == Role::Label { String::new() } else { n.value().map(plain).unwrap_or_default() };
        let checked = match n.toggled() {
            Some(accesskit::Toggled::True) => Some(true),
            Some(accesskit::Toggled::False) => Some(false),
            _ => None,
        };
        out.push(NamedNode { id: id.0, name, role: n.role(), value, acts: n.supports_action(Action::Click) || n.supports_action(Action::Focus), disabled: n.is_disabled(), checked });
    }
    out
}

/// The named controls showing now, in reading order (top to bottom, then left to right).
pub fn on_screen(ctx: &egui::Context) -> Vec<Control> {
    let Some(tap) = ctx.plugin_opt::<Tap>() else { return Vec::new() };
    let named = tap.lock().named.clone();
    let screen = ctx.content_rect();
    let mut out = Vec::new();
    for n in named {
        // SAFETY: (not about memory) the value is an egui `Id`'s own (AccessKit's node ids are
        // `Id::value()`), so it has an id's entropy and isn't zero, as egui asks.
        #[allow(unsafe_code)]
        let id = unsafe { egui::Id::from_high_entropy_bits(n.id) };
        let Some(r) = ctx.read_response(id) else { continue };
        let mut rect = r.interact_rect;
        if let Some(to_window) = ctx.layer_transform_to_global(r.layer_id) {
            rect = to_window * rect;
        }
        let rect = rect.intersect(screen);
        if !rect.is_positive() {
            continue;
        }
        // (A control under a window or a modal one, where a click lands on what covers it,
        // isn't there for the script: egui says which layer is on top at its middle.)
        if ctx.layer_id_at(rect.center()).is_some_and(|top| top != r.layer_id) {
            continue;
        }
        out.push(Control { name: n.name, role: format!("{:?}", n.role), rect, value: n.value, acts: n.acts, disabled: n.disabled, checked: n.checked });
    }
    out.sort_by_key(|c| (c.rect.top().round() as i64, c.rect.left().round() as i64));
    out
}

/// The word after a name that means the label of that name, not the field beside it
/// (`hoveron Stack size label`, then F1: the field's help).
const THE_LABEL: &str = "label";

/// `LABEL… label` (and no control is called with the last word): the name without it.
fn label_asked<'a>(controls: &[Control], label: &'a str) -> Option<&'a str> {
    let name = label.strip_suffix(THE_LABEL)?.strip_suffix(' ')?;
    (!name.is_empty() && !controls.iter().any(|c| c.name == label)).then_some(name)
}

/// The controls called `label`: those whose name is it exactly, else those whose name starts
/// with it (letters' case aside). `LABEL… label`: only the labels of that name (a field's row
/// label, which the field beside it would win over).
pub fn matching<'a>(controls: &'a [Control], label: &str) -> Vec<&'a Control> {
    let label = plain(label);
    if let Some(name) = label_asked(controls, &label) {
        return matching(controls, name).into_iter().filter(|c| c.role == "Label").collect();
    }
    let exact: Vec<&Control> = controls.iter().filter(|c| c.name == label).collect();
    if !exact.is_empty() || label.is_empty() {
        return exact;
    }
    let lower = label.to_lowercase();
    controls.iter().filter(|c| c.name.to_lowercase().starts_with(&lower)).collect()
}

/// The script's words without a last `ctrl` or `right` (a click with Ctrl held, with the other
/// button), and that word: unless a control is called by the words with it.
pub fn how<'a>(controls: &[Control], words: &'a [String]) -> (&'a [String], &'a str) {
    match words.split_last() {
        Some((last, rest)) if matches!(last.as_str(), "ctrl" | "shift" | "right") && !controls.iter().any(|c| c.name == plain(&words.join(" "))) => (rest, last.as_str()),
        _ => (words, ""),
    }
}

/// The one control the script's words name: `LABEL…`, with `#K` last for the K-th of several
/// (in reading order). Of a control and the label beside it (a field and its row's label), the
/// one that can be clicked counts, and of controls of the same name those that can be used now
/// (not greyed out). Err: a sentence on why none.
pub fn pick<'a>(controls: &'a [Control], words: &[String]) -> Result<&'a Control, String> {
    let (words, nth) = match words.last().and_then(|w| w.strip_prefix('#')).and_then(|k| k.parse::<usize>().ok()) {
        Some(k) => (&words[..words.len() - 1], Some(k)),
        None => (words, None),
    };
    let label = words.join(" ");
    if label.trim().is_empty() {
        return Err("which control? Its name after the word ('labels' lists them)".into());
    }
    let mut found = matching(controls, &label);
    // (Asked for a label: the field beside it doesn't count.)
    let only_labels = label_asked(controls, &plain(&label)).is_some();
    if !only_labels && found.iter().any(|c| c.acts) {
        found.retain(|c| c.acts);
    }
    // (A form's row label can be clicked too, for its menu: the field beside it is meant.)
    if !only_labels && found.iter().any(|c| c.role != "Label") {
        found.retain(|c| c.role != "Label");
    }
    // (A control that can't be used now doesn't count beside one that can.)
    if found.iter().any(|c| !c.disabled) {
        found.retain(|c| !c.disabled);
    }
    match (found.len(), nth) {
        (0, _) => Err(format!("no control on screen is called \"{label}\" ('labels {label}' lists what there is)")),
        (n, Some(k)) if k == 0 || k > n => Err(format!("{} called \"{label}\": there is no #{k}", if n == 1 { "only one control is".to_string() } else { format!("only {n} controls are") })),
        (_, Some(k)) => Ok(found[k - 1]),
        (1, None) => Ok(found[0]),
        (n, None) => {
            let mut which: Vec<String> = found.iter().enumerate().take(6).map(|(k, c)| format!("#{} {}", k + 1, c.describe())).collect();
            if n > 6 {
                which.push(format!("{} more ('where {label}' lists them)", n - 6));
            }
            Err(format!("{n} controls are called \"{label}\": {}; say which with #K", which.join(", ")))
        }
    }
}

/// Whether the control that `clickon` with these words would click is greyed out in what was drawn last.
pub fn greyed_out(ctx: &egui::Context, words: &[String]) -> bool {
    let controls = on_screen(ctx);
    let (words, _) = how(&controls, words);
    pick(&controls, words).is_ok_and(|c| c.disabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(name: &str, role: &str, x: f32, y: f32, acts: bool) -> Control {
        Control { name: name.into(), role: role.into(), rect: egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(40.0, 20.0)), value: String::new(), acts, disabled: false, checked: None }
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    /// A greyed-out control is there, and says that a click would do nothing.
    #[test]
    fn a_disabled_control_says_so_instead_of_being_clicked() {
        let mut started = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 100.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut started, true) {
                start(ui.ctx());
            }
            let _ = ui.add_enabled(false, egui::Button::new("Save clip"));
            let _ = ui.add_enabled(false, egui::Button::new("X")).widget_info_named("Remove it");
            let _ = ui.button("Discard");
        });
        h.run_steps(4);
        let list = on_screen(&h.ctx);
        let said = |line: &str| pick(&list, &words(line)).unwrap().unusable();
        assert!(said("Save clip").is_some_and(|s| s.starts_with("\"Save clip\" is disabled: not clicked (")), "{list:?}");
        assert!(said("Remove it").is_some(), "also one named by hand: {list:?}");
        assert_eq!(said("Discard"), None);
        assert!(greyed_out(&h.ctx, &words("Save clip right")) && !greyed_out(&h.ctx, &words("Discard")) && !greyed_out(&h.ctx, &words("Nothing")));
    }

    #[test]
    fn a_control_is_found_by_its_name_exactly_then_by_its_start_then_by_number() {
        let list = vec![
            control("Terrain", "Button", 380.0, 60.0, true),
            control("Terrain tools", "Label", 380.0, 100.0, false),
            control("Check the project", "Button", 300.0, 200.0, true),
            control("Check the project", "Button", 300.0, 600.0, true),
            control("Name", "Label", 10.0, 300.0, false),
            control("Name", "TextInput", 200.0, 300.0, true),
            control("Place", "Button", 450.0, 60.0, true),
        ];
        // Exact: the button, not the label that only starts with it.
        assert_eq!(pick(&list, &words("Terrain")).unwrap().role, "Button");
        // No exact one: the one whose name starts with it, letters' case aside.
        assert_eq!(pick(&list, &words("terrain t")).unwrap().name, "Terrain tools");
        assert_eq!(pick(&list, &words("pla")).unwrap().name, "Place");
        // Several: refused with each one's place, then picked by number in reading order.
        let e = pick(&list, &words("Check the project")).unwrap_err();
        assert!(e.starts_with("2 controls are called \"Check the project\": #1 320,210 40x20 Button") && e.ends_with("say which with #K"), "{e}");
        assert_eq!(pick(&list, &words("Check the project #2")).unwrap().rect.top(), 600.0);
        assert_eq!(pick(&list, &words("Check the project #3")).unwrap_err(), "only 2 controls are called \"Check the project\": there is no #3");
        // A field and its row's label share the name: the field is the one to click.
        assert_eq!(pick(&list, &words("Name")).unwrap().role, "TextInput");
        assert_eq!(matching(&list, "Name").len(), 2, "where lists both");
        // `… label`: the label is meant, not the field (F1 on a field's label).
        assert_eq!(pick(&list, &words("Name label")).unwrap().role, "Label");
        assert_eq!(matching(&list, "Name label").len(), 1);
        assert!(pick(&list, &words("Terrain label")).is_err(), "no label is called Terrain");
        // (Unless a control is called so.)
        let called = vec![control("Pick a label", "Button", 0.0, 0.0, true)];
        assert_eq!(pick(&called, &words("Pick a label")).unwrap().role, "Button");
        // A checkbox says its state.
        let mut tick = control("Only once", "CheckBox", 0.0, 0.0, true);
        tick.checked = Some(false);
        assert!(tick.describe().ends_with("CheckBox \"Only once\" (not checked)"), "{}", tick.describe());
        // Also when the label can be clicked (a form's row label has a menu).
        let row = vec![control("Facing", "Label", 10.0, 300.0, true), control("Facing", "ComboBox", 200.0, 300.0, true)];
        assert_eq!(pick(&row, &words("Facing")).unwrap().role, "ComboBox");
        // One greyed out: the other is meant.
        let mut two = vec![control("Close all tabs", "Button", 300.0, 30.0, true), control("Close all tabs", "Button", 1500.0, 30.0, true)];
        two[0].disabled = true;
        assert_eq!(pick(&two, &words("Close all tabs")).unwrap().rect.left(), 1500.0);
        // None: a sentence.
        assert_eq!(pick(&list, &words("Collision")).unwrap_err(), "no control on screen is called \"Collision\" ('labels Collision' lists what there is)");
        assert!(pick(&list, &[]).is_err());
        // A last `ctrl` / `right` is how to click, unless it is part of a name.
        assert_eq!(how(&list, &words("Name #2 ctrl")), (&words("Name #2")[..], "ctrl"));
        assert_eq!(how(&list, &words("Place right")), (&words("Place")[..], "right"));
        let with = vec![control("Turn right", "Button", 0.0, 0.0, true)];
        assert_eq!(how(&with, &words("Turn right")), (&words("Turn right")[..], ""));
    }
}
