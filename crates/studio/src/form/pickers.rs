//! The choices from a list: the picker of an id (what it names, the last used, the library's, the placed ones, a search), a name of
//! the project's own typed or picked, one of a few texts.

use eframe::egui;
use editor_core::schema;
use rustpg_engine::refactor::RefKind;

use super::labels::{choice_width, name, text_width};
use super::problems::{ask_extra, Extra};
use super::{Ask, Cx, Pictures};

/// A picker shows this many matches (type to narrow them down).
const MAX_PICKS: usize = 150;

thread_local! {
    /// What the asset library has, by kind (the pickers' *From the library*); `None` = not offered.
    static LIBRARY: std::cell::RefCell<Option<Lists>> = const { std::cell::RefCell::new(None) };
    /// The ids picked last in the pickers, by kind (`RefKind::name`), newest first: offered at
    /// the top of a picker under *Last used*. The window keeps them per project in the editor's
    /// settings (`layout::Keeper`).
    static RECENT: std::cell::RefCell<std::collections::BTreeMap<String, Vec<String>>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// A picker remembers this many ids per kind as used last.
pub const RECENT_PICKS: usize = 5;

/// The ids picked last, by kind (to keep them).
pub fn recent_picks() -> std::collections::BTreeMap<String, Vec<String>> {
    RECENT.with(|r| r.borrow().clone())
}

/// The ids picked last, by kind, as kept for the project opened.
pub fn set_recent_picks(picks: std::collections::BTreeMap<String, Vec<String>>) {
    RECENT.with(|r| *r.borrow_mut() = picks);
}

/// `id` of `kind` was picked: the first of the last used.
pub fn note_pick(kind: RefKind, id: &str) {
    if id.is_empty() {
        return;
    }
    RECENT.with(|r| {
        let mut r = r.borrow_mut();
        let list = r.entry(kind.name().to_string()).or_default();
        if list.first().map(String::as_str) == Some(id) {
            return;
        }
        list.retain(|x| x != id);
        list.insert(0, id.to_string());
        list.truncate(RECENT_PICKS);
    });
}

/// The last used of `kind`, newest first.
fn recent_of(kind: RefKind) -> Vec<String> {
    RECENT.with(|r| r.borrow().get(kind.name()).cloned().unwrap_or_default())
}

/// Id and name of definitions, by kind (what the asset library has).
pub type Lists = std::rc::Rc<Vec<(RefKind, Vec<(String, String)>)>>;

/// What the asset library has, by kind, for the pickers (`None`: they don't offer it).
pub fn set_library(lib: Option<Lists>) {
    LIBRARY.with(|l| *l.borrow_mut() = lib);
}

thread_local! {
    /// What [`library_of`] made the lists from: the library's place and how many it has.
    static LIBRARY_KEY: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The pickers offer what this library has (`None`: nothing); its lists are made again only when
/// it changed.
pub fn library_of(lib: Option<&rustpg_engine::project::Project>) {
    let Some(lib) = lib else {
        LIBRARY_KEY.with(|k| k.set((0, 0)));
        set_library(None);
        return;
    };
    let db = &lib.db;
    let count = db.items.len() + db.props.len() + db.characters.len() + db.models.len() + db.textures.len() + db.sounds.len() + db.spells.len() + db.materials.len();
    let key = (lib as *const _ as usize, count);
    if LIBRARY_KEY.with(|k| k.get()) == key {
        return;
    }
    LIBRARY_KEY.with(|k| k.set(key));
    set_library(Some(std::rc::Rc::new(rustpg_content::library::KINDS.iter().map(|k| (*k, editor_core::defs::list(&lib.db, *k))).collect())));
}

/// A text that takes one of `options` (a prop's states, the project's kinds of tool): a choice,
/// *none* when `none` is allowed; a value that is none of them is shown in red. True when it
/// changed.
pub(super) fn choose(ui: &mut egui::Ui, options: &[String], none: bool, s: &mut String, by: egui::Id) -> bool {
    let known = s.is_empty() || options.iter().any(|o| o == s);
    let text: egui::WidgetText = if s.is_empty() {
        egui::RichText::new("none").weak().into()
    } else if known {
        s.clone().into()
    } else {
        egui::RichText::new(format!("{s}  (not one of them)")).color(ui.visuals().error_fg_color).into()
    };
    let mut pick = None;
    egui::ComboBox::from_id_salt("choose").selected_text(text).width(choice_width(ui, 220.0)).height(340.0).show_ui(ui, |ui| {
        if none && ui.selectable_label(s.is_empty(), egui::RichText::new("none").weak()).clicked() {
            pick = Some(String::new());
        }
        for o in options {
            if ui.selectable_label(o == s, o.as_str()).clicked() {
                pick = Some(o.clone());
            }
        }
    })
    .response
    .labelled_by(by);
    match pick {
        Some(p) if p != *s => {
            *s = p;
            true
        }
        _ => false,
    }
}

/// [`choose`] with a label a value: (label, value).
pub(super) fn choose_named(ui: &mut egui::Ui, options: &[(String, String)], s: &mut String, by: egui::Id) -> bool {
    let text = options.iter().find(|(_, v)| v == s).map_or_else(|| s.clone(), |(l, _)| l.clone());
    let mut pick = None;
    egui::ComboBox::from_id_salt("choose").selected_text(text).width(choice_width(ui, 220.0)).height(340.0).show_ui(ui, |ui| {
        for (label, value) in options {
            if ui.selectable_label(value == s, label.as_str()).clicked() {
                pick = Some(value.clone());
            }
        }
    })
    .response
    .labelled_by(by);
    match pick {
        Some(p) if p != *s => {
            *s = p;
            true
        }
        _ => false,
    }
}

/// The picker of an id of `kinds`: what it names now (missing ones in red), a searchable list,
/// *none*, a new one, and a link to what it names.
pub(crate) fn picker(ui: &mut egui::Ui, cx: &mut Cx, kinds: &[RefKind], s: &mut String, by: egui::Id) -> bool {
    pick(ui, cx, kinds, false, false, s, by)
}

/// [`picker`]; `placed`: the field also takes a character placed on a map by its name there
/// (`schema::PLACED_NAMES`): those are offered first, and such a name isn't missing. `styles`:
/// it also takes a piece's style (`schema::STYLES_TOO`), offered first too.
pub(super) fn pick(ui: &mut egui::Ui, cx: &mut Cx, kinds: &[RefKind], placed: bool, styles: bool, s: &mut String, by: egui::Id) -> bool {
    let known = cx.find(kinds, s);
    let placed = if placed { cx.placed() } else { Vec::new() };
    let styles: Vec<String> = if styles { cx.names(schema::Names::Style) } else { Vec::new() };
    // (A definition's id goes first: the engine finds a placed name or a definition, either.)
    let on_map = known.is_none().then(|| placed.iter().find(|(name, _)| name == s).map(|(_, def)| def.clone())).flatten();
    let a_style = known.is_none() && styles.iter().any(|x| x == s);
    // What the library has of these kinds that the project hasn't: picked, it comes along.
    let library: Vec<(RefKind, Vec<(String, String)>)> = LIBRARY.with(|l| {
        l.borrow().as_ref().map_or(Vec::new(), |lib| {
            kinds
                .iter()
                .filter(|k| k.is_def() && rustpg_content::library::KINDS.contains(k))
                .filter_map(|k| {
                    let have = cx.ids(*k);
                    let offered: Vec<(String, String)> = lib.iter().find(|(lk, _)| lk == k)?.1.iter().filter(|(id, _)| !have.iter().any(|(h, _)| h == id)).cloned().collect();
                    (!offered.is_empty()).then_some((*k, offered))
                })
                .collect()
        })
    });
    let text: egui::WidgetText = match (&known, s.is_empty()) {
        (_, true) => egui::RichText::new("none").weak().into(),
        (Some((_, name)), _) if name != s => format!("{name}  ({s})").into(),
        (Some(_), _) => s.clone().into(),
        (None, _) if on_map.is_some() => format!("{s}  (placed, {})", on_map.as_deref().unwrap_or_default()).into(),
        (None, _) if a_style => format!("{s}  (style)").into(),
        (None, _) => egui::RichText::new(format!("{s}  (missing)")).color(ui.visuals().error_fg_color).into(),
    };
    let mut changed = false;
    let combo = egui::ComboBox::from_id_salt("pick").selected_text(text).width(choice_width(ui, 280.0)).height(340.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
        let fid = ui.scope_id().with("filter");
        let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
        let r = ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search").desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search"));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let f = filter.trim().to_lowercase();
        let mut pick = None;
        if ui.selectable_label(s.is_empty(), egui::RichText::new("none").weak()).clicked() {
            pick = Some(String::new());
        }
        // *Last used*: what was picked last of these kinds (and is still there), first, so the
        // usual few needn't be searched for. (Not while searching: the search finds them.)
        let recent: Vec<(RefKind, String, String)> = if f.is_empty() {
            kinds
                .iter()
                .flat_map(|k| {
                    let all = cx.ids(*k);
                    recent_of(*k).into_iter().filter_map(move |id| all.iter().find(|(i, _)| *i == id).map(|(i, n)| (*k, i.clone(), n.clone())))
                })
                .take(RECENT_PICKS)
                .collect()
        } else {
            Vec::new()
        };
        if !recent.is_empty() {
            ui.weak("Last used");
            for (kind, id, n) in &recent {
                let label = if n == id { id.clone() } else { format!("{n}  ({id})") };
                let row = |ui: &mut egui::Ui| {
                    let r = ui.selectable_label(id == s, &label);
                    // (Its own name: the same row comes again in the list below.)
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, id == s, format!("Last used: {label}")));
                    r.clicked()
                };
                let clicked = if crate::thumbs::has_pictures(*kind) && cx.pictures.is_some() {
                    ui.horizontal(|ui| {
                        crate::thumbs::boxed(ui, 20.0, || cx.pictures.as_mut().and_then(|p| p.of(*kind, id)));
                        row(ui)
                    })
                    .inner
                } else {
                    row(ui)
                };
                if clicked {
                    pick = Some(id.clone());
                }
            }
            ui.separator();
        }
        // *From library…*: what the asset library has of the kind that the project hasn't, at the
        // top (picked, it comes in with what it needs).
        for (kind, offered) in &library {
            let what = crate::shell::lower(&crate::shell::plural(kind.label()));
            let opened = ui.data(|d| d.get_temp::<bool>(fid.with(("lib", kind.name())))).unwrap_or(false);
            let b = ui.add(egui::Button::selectable(opened, format!("From library… ({})", offered.len()))).on_hover_text(format!("The asset library's {what} this project hasn't: the one picked comes in with what it needs"));
            name(&b, format!("From library: {what}"));
            if b.clicked() {
                ui.data_mut(|d| d.insert_temp(fid.with(("lib", kind.name())), !opened));
            }
            if opened {
                library_hits(ui, &mut cx.pictures, *kind, offered, &f, &mut pick);
                ui.separator();
            }
        }
        // Characters placed on the maps, by their name there.
        let hits: Vec<&(String, String)> = placed.iter().filter(|(name, def)| f.is_empty() || name.to_lowercase().contains(&f) || def.to_lowercase().contains(&f)).collect();
        if !hits.is_empty() {
            ui.weak("Placed on a map");
            for (name, def) in hits.iter().take(MAX_PICKS) {
                if ui.selectable_label(name == s, format!("{name}  (placed, {def})")).clicked() {
                    pick = Some(name.clone());
                }
            }
            if hits.len() > MAX_PICKS {
                ui.weak(format!("… {} more: type to find them", hits.len() - MAX_PICKS));
            }
        }
        // Piece styles: each body wears its own piece of the style.
        let style_hits: Vec<&String> = styles.iter().filter(|x| f.is_empty() || x.to_lowercase().contains(&f)).collect();
        if !style_hits.is_empty() {
            ui.weak("Piece styles");
            for x in style_hits.into_iter().take(MAX_PICKS) {
                if ui.selectable_label(x == s, format!("{x}  (style)")).clicked() {
                    pick = Some(x.clone());
                }
            }
        }
        for kind in kinds {
            let all = cx.ids(*kind);
            let hits: Vec<&(String, String)> = all.iter().filter(|(id, name)| f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f)).collect();
            if kinds.len() > 1 || !placed.is_empty() {
                ui.weak(crate::shell::plural(kind.label()));
            }
            let pictures = crate::thumbs::has_pictures(*kind) && cx.pictures.is_some();
            for (id, name) in hits.iter().take(MAX_PICKS) {
                let label = if name == id { id.clone() } else { format!("{name}  ({id})") };
                let clicked = if pictures {
                    ui.horizontal(|ui| {
                        crate::thumbs::boxed(ui, 20.0, || cx.pictures.as_mut().and_then(|p| p.of(*kind, id)));
                        ui.selectable_label(id == s, label).clicked()
                    })
                    .inner
                } else {
                    ui.selectable_label(id == s, label).clicked()
                };
                if clicked {
                    pick = Some(id.clone());
                }
            }
            if hits.len() > MAX_PICKS {
                ui.weak(format!("… {} more: type to find them", hits.len() - MAX_PICKS));
            }
        }
        ui.separator();
        for kind in kinds.iter().filter(|k| k.is_def()) {
            if ui.button(format!("+ New {}…", crate::shell::lower(kind.label()))).clicked() {
                cx.asks.push(Ask::New(*kind));
                ui.close();
            }
        }
        // (Typed: what the library has that fits, after the project's own.)
        for (kind, offered) in &library {
            if !f.is_empty() && !ui.data(|d| d.get_temp::<bool>(fid.with(("lib", kind.name())))).unwrap_or(false) {
                library_hits(ui, &mut cx.pictures, *kind, offered, &f, &mut pick);
            }
        }
        if let Some(id) = pick {
            *s = id;
            changed = true;
            filter.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(fid, filter));
    });
    let combo = combo.response.labelled_by(by);
    // (An asset dragged from the Project browser onto the field names it, if it is of its kind.)
    if let Some(id) = crate::dragref::onto(ui, &combo, kinds) {
        *s = id;
        changed = true;
    }
    // (What was picked is the first of the last used: a definition, or one the library brings.)
    if changed && !s.is_empty() {
        let kind = cx.find(kinds, s).map(|(k, _)| k).or_else(|| library.iter().find(|(_, offered)| offered.iter().any(|(id, _)| id == s)).map(|(k, _)| *k));
        if let Some(kind) = kind.filter(|k| k.is_def()) {
            note_pick(kind, s);
        }
    }
    if let Some((kind, _)) = known.filter(|(k, _)| *k != RefKind::Skill) {
        if ui.small_button("Open").on_hover_text(format!("Open this {} in a tab", crate::shell::lower(kind.label()))).clicked() {
            cx.asks.push(Ask::Open(kind, s.clone()));
        }
    } else if let Some(def) = on_map.filter(|d| cx.find(&[RefKind::Character], d).is_some()) {
        if ui.small_button("Open").on_hover_text("Open its character in a tab").clicked() {
            cx.asks.push(Ask::Open(RefKind::Character, def));
        }
    }
    changed
}

/// The library's assets of `kind` that fit what is typed, to pick (one picked is brought in),
/// with their pictures as the Library tab shows them (asked for only while on screen).
fn library_hits(ui: &mut egui::Ui, pictures: &mut Option<&mut dyn Pictures>, kind: RefKind, offered: &[(String, String)], f: &str, pick: &mut Option<String>) {
    let hits: Vec<&(String, String)> = offered.iter().filter(|(id, name)| f.is_empty() || id.to_lowercase().contains(f) || name.to_lowercase().contains(f)).collect();
    if hits.is_empty() {
        return;
    }
    ui.weak(format!("In the asset library ({})", hits.len()));
    for (id, n) in hits.iter().take(MAX_PICKS) {
        let label = if n == id || n.is_empty() { format!("{id}  (library)") } else { format!("{n}  ({id}, library)") };
        let clicked = if crate::thumbs::has_pictures(kind) && pictures.is_some() {
            ui.horizontal(|ui| {
                crate::thumbs::boxed(ui, 20.0, || pictures.as_mut().and_then(|p| p.library(kind, id)));
                ui.selectable_label(false, label).clicked()
            })
            .inner
        } else {
            ui.selectable_label(false, label).clicked()
        };
        if clicked {
            *pick = Some(id.clone());
            ask_extra(Extra::Bring(kind, id.clone()));
        }
    }
}

/// A name the project makes up (a flag, a script function): typed, or taken from the ones in
/// use, which the button beside the field lists (those that contain what is typed first).
pub(crate) fn named(ui: &mut egui::Ui, known: &[String], s: &mut String, by: egui::Id) -> bool {
    let mut changed = ui.add(egui::TextEdit::singleline(s).desired_width(text_width(ui, 230.0))).labelled_by(by).changed();
    if known.is_empty() {
        return changed;
    }
    let typed = s.trim().to_lowercase();
    // (What the project has, to pick from: not how often the field's own name is used.)
    let pick = ui
        .menu_button(format!("Pick from {}", known.len()), |ui| {
            let mut pick = None;
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                let (first, rest): (Vec<&String>, Vec<&String>) = known.iter().partition(|n| !typed.is_empty() && n.to_lowercase().contains(&typed));
                for name in first.into_iter().chain(rest).take(300) {
                    if ui.selectable_label(name == s, name.as_str()).clicked() {
                        pick = Some(name.clone());
                    }
                }
            });
            if pick.is_some() {
                ui.close();
            }
            pick
        })
        .inner
        .flatten();
    if let Some(name) = pick {
        *s = name;
        changed = true;
    }
    changed
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use crate::form::tests::{form, form_with, State};
    use crate::form::{definition_ui, set_narrow, take_extra};
    use serde_json::Value;

    #[test]
    fn a_quests_giver_is_a_placed_character_or_a_definition() {
        struct Quest {
            value: Value,
            lists: Vec<(RefKind, Vec<(String, String)>)>,
            refs: editor_core::refs::Refs,
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let db = rustpg_engine::project::Project::load(&dir).unwrap().db;
        let lists: Vec<(RefKind, Vec<(String, String)>)> = RefKind::ALL.iter().map(|k| (*k, editor_core::defs::list(&db, *k))).collect();
        let value = serde_json::to_value(db.quests.iter().find(|q| q.id == "pest_control").unwrap()).unwrap();
        assert_eq!(value["giver"], "tilda", "the example's quest is given by Tilda, placed on the shop's map");
        // (The names on the maps, as the workspace gathers them: sorted by name.)
        let refs = editor_core::refs::Refs { placed_characters: vec![("mira".into(), "villager".into()), ("tilda".into(), "merchant_f".into())], ..Default::default() };
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 4000.0)).build_ui_state(
            |ui, s: &mut Quest| {
                let mut cx = Cx { lists: &s.lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(&s.refs), asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(RefKind::Quest).unwrap(), &mut s.value);
            },
            Quest { value, lists, refs },
        );
        h.run();
        // A placed name: not missing, said where it comes from, its character a click away.
        assert!(h.query_all_by_value("tilda  (missing)").next().is_none(), "the giver tilda is placed on a map");
        assert!(h.query_all_by_value("tilda  (placed, merchant_f)").next().is_some());
        // The list offers the placed characters first, then the definitions.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Giver").click();
        h.run();
        assert!(h.query_all_by_label("Placed on a map").next().is_some() && h.query_all_by_label("Characters").next().is_some());
        h.get_by_label("mira  (placed, villager)").click();
        h.run();
        assert_eq!(h.state().value["giver"], "mira");
        // A definition's id is taken as before; a name nothing has is missing.
        h.state_mut().value["giver"] = "nobody".into();
        h.run();
        assert!(h.query_all_by_value("nobody  (missing)").next().is_some());
    }

    #[test]
    fn a_figures_model_is_one_of_its_races_builds_and_a_class_suggests_one() {
        let refs = editor_core::refs::Refs { builds: vec!["strong".into(), "heavy".into()], race_bodies: vec![vec!["hero".into(), "hero_strong".into(), "hero_heavy".into(), "heroine".into()]], ..Default::default() };
        let models: Vec<(String, String)> = [("hero", "Slim"), ("hero_strong", "Strong"), ("hero_heavy", "Heavy"), ("heroine", "Slim"), ("troll", "Troll")].iter().map(|(i, n)| (i.to_string(), n.to_string())).collect();
        let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Model, models), (RefKind::Item, Vec::new()), (RefKind::Spell, Vec::new())];
        let harness = |kind: RefKind, value: Value| {
            let (lists, refs) = (lists.clone(), refs.clone());
            Harness::builder().with_size(egui::vec2(1000.0, 4000.0)).build_ui_state(
                move |ui, value: &mut Value| {
                    let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: Some(&refs), asks: Vec::new(), said: Default::default() };
                    definition_ui(ui, &mut cx, schema::of_kind(kind).unwrap(), value);
                },
                value,
            )
        };
        // A race's body: its race's builds only, by name.
        let mut h = harness(RefKind::Character, serde_json::json!({"id": "smith", "name": "Smith", "appearance": {"model": "hero"}}));
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Model").click();
        h.run();
        assert!(h.query_all_by_label("Heavy  (hero_heavy)").next().is_some() && h.query_all_by_label("Slim  (heroine)").next().is_some());
        assert!(h.query_all_by_label_contains("troll").next().is_none(), "another race's figure isn't offered");
        h.get_by_label("Strong  (hero_strong)").click();
        h.run();
        assert_eq!(h.state()["appearance"]["model"], "hero_strong");
        // Any other figure: every model, as before.
        h.state_mut()["appearance"]["model"] = "troll".into();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Model").click();
        h.run();
        assert!(h.query_all_by_label("Search").next().is_some(), "the searchable picker of every model");
        assert!(h.query_all_by_label("Slim  (heroine)").next().is_some() && h.query_all_by_label("Troll  (troll)").next().is_some());
        // A class's suggested build: one of the builds the races' bodies come in.
        let mut h = harness(RefKind::Class, serde_json::json!({"id": "fighter", "name": "Fighter"}));
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Suggested build").click();
        h.run();
        h.get_by_label("strong").click();
        h.run();
        assert_eq!(h.state()["build"], "strong");
    }

    #[test]
    fn a_picker_brings_an_asset_from_the_library() {
        let _ = take_extra();
        set_library(Some(std::rc::Rc::new(vec![(RefKind::Spell, vec![("fire-bolt".into(), "Fire Bolt".into())]), (RefKind::Item, vec![("sword".into(), "Sword".into())])])));
        let mut h = form_with(RefKind::Item, serde_json::json!({"id": "scroll", "name": "Scroll"}), Default::default());
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Teaches").click();
        h.run();
        // (What the project has already isn't offered again: only the spell.)
        h.get_by_label("From library: spells").click();
        h.run();
        h.get_by_label("Fire Bolt  (fire-bolt, library)").click_accesskit();
        h.run();
        assert_eq!(h.state().0["teaches"], "fire-bolt");
        assert_eq!(take_extra(), [Extra::Bring(RefKind::Spell, "fire-bolt".into())]);
        set_library(None);
    }

    /// Pictures that say which library assets were asked for.
    struct LibAsked(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

    impl Pictures for LibAsked {
        fn texture(&mut self, _: &rustpg_engine::defs::TextureRef) -> Option<crate::thumbs::Thumb> {
            None
        }
        fn of(&mut self, _: RefKind, _: &str) -> Option<crate::thumbs::Thumb> {
            None
        }
        fn frames(&self, _: &str) -> Option<crate::thumbs::SheetFrames> {
            None
        }
        fn library(&mut self, _: RefKind, id: &str) -> Option<crate::thumbs::Thumb> {
            self.0.borrow_mut().push(id.to_string());
            Some(crate::thumbs::Thumb { texture: egui::TextureId::Managed(0), uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(0.01, 0.01)), size: egui::vec2(8.0, 8.0) })
        }
    }

    #[test]
    fn a_pickers_library_list_shows_the_librarys_pictures_of_what_is_on_screen() {
        // Many spells in the library: the open list asks for the pictures of the rows it shows.
        let spells: Vec<(String, String)> = (0..120).map(|k| (format!("spell-{k:03}"), format!("Spell {k:03}"))).collect();
        set_library(Some(std::rc::Rc::new(vec![(RefKind::Spell, spells)])));
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let lists: Vec<(RefKind, Vec<(String, String)>)> = vec![(RefKind::Spell, Vec::new())];
        let seen = asked.clone();
        let mut h = Harness::builder().with_size(egui::vec2(1000.0, 900.0)).build_ui_state(
            move |ui, value: &mut Value| {
                let mut pics = LibAsked(seen.clone());
                let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: Some(&mut pics), refs: None, asks: Vec::new(), said: Default::default() };
                definition_ui(ui, &mut cx, schema::of_kind(RefKind::Item).unwrap(), value);
            },
            serde_json::json!({"id": "scroll", "name": "Scroll"}),
        );
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Teaches").click();
        h.run();
        assert!(asked.borrow().is_empty(), "nothing asked for before the library's list opens");
        h.get_by_label("From library: spells").click();
        h.run();
        h.run();
        let got = asked.borrow().clone();
        assert!(got.contains(&"spell-000".to_string()), "the first rows have their pictures: {got:?}");
        assert!(!got.contains(&"spell-099".to_string()), "rows scrolled out of the list aren't drawn: {got:?}");
        set_library(None);
    }

    #[test]
    fn an_id_is_picked_by_searching_and_opens_what_it_names() {
        let mut h = form(RefKind::Prop, "rug_small");
        h.run();
        // The picture's sheet is named by a picker with a link to it.
        h.get_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Texture").next().unwrap().click();
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text("glow");
        h.run();
        h.get_by_label("glow").click();
        h.run();
        assert_eq!(h.state().value["texture"]["texture"], "glow");
        h.get_all_by_label("Open").next().unwrap().click();
        h.run();
        assert_eq!(h.state().asks, ["open texture glow"]);
    }

    #[test]
    fn a_picker_offers_the_last_used_first() {
        use egui_kittest::kittest::NodeT;
        set_recent_picks(Default::default());
        let mut h = form(RefKind::Prop, "rug_small");
        h.run();
        let open = |h: &mut Harness<'static, State>| {
            h.get_all_by_role_and_label(egui::accesskit::Role::ComboBox, "Texture").next().unwrap().click();
            h.run();
        };
        let pick = |h: &mut Harness<'static, State>, typed: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text(typed);
            h.run();
            h.get_by_label(typed).click();
            h.run();
        };
        // Nothing picked yet: no *Last used*.
        open(&mut h);
        assert!(h.query_by_label("Last used").is_none());
        pick(&mut h, "glow");
        open(&mut h);
        pick(&mut h, "rug_wide");
        assert_eq!(h.state().value["texture"]["texture"], "rug_wide");
        assert_eq!(recent_picks().get("texture"), Some(&vec!["rug_wide".to_string(), "glow".to_string()]));
        // Opened again: the two at the top, newest first, a click picks one.
        open(&mut h);
        assert!(h.query_by_label("Last used").is_some());
        let rows: Vec<String> = h.query_all_by_label_contains("Last used: ").filter_map(|n| n.accesskit_node().label()).collect();
        assert_eq!(rows, ["Last used: rug_wide", "Last used: glow"]);
        h.get_by_label("Last used: glow").click();
        h.run();
        assert_eq!(h.state().value["texture"]["texture"], "glow");
        assert_eq!(recent_picks().get("texture"), Some(&vec!["glow".to_string(), "rug_wide".to_string()]));
        // While searching the search finds them: no second row of the same.
        open(&mut h);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search").type_text("door");
        h.run();
        assert!(h.query_by_label("Last used").is_none());
    }

    #[test]
    fn an_empty_flag_field_offers_the_projects_flags_without_saying_it_is_in_use() {
        // (A route's *Needs › Flag*, empty, in a project with 21 flags.)
        let known: Vec<String> = (1..=21).map(|k| format!("flag_{k}")).collect();
        let mut h = Harness::builder().with_size(egui::vec2(600.0, 400.0)).build_ui_state(
            move |ui, s: &mut String| {
                let by = ui.label("Flag").id;
                ui.horizontal(|ui| named(ui, &known, s, by));
            },
            String::new(),
        );
        h.run();
        assert!(h.query_all_by_label_contains("in use").next().is_none(), "an empty name is in use nowhere");
        h.get_by_label("Pick from 21").click();
        h.run();
        h.get_by_label("flag_7").click();
        h.run();
        assert_eq!(h.state(), "flag_7");
    }

    /// In a narrow form (the map's Inspector) a name's field leaves room for its *Pick from N* in
    /// the row: a placed container's *Open state* doesn't push the panel sideways.
    #[test]
    fn a_narrow_forms_name_field_leaves_room_for_its_pick_button() {
        let known: Vec<String> = (1..=18).map(|k| format!("state_{k}")).collect();
        let mut h = Harness::builder().with_size(egui::vec2(600.0, 200.0)).build_ui_state(
            move |ui, s: &mut String| {
                set_narrow(ui.ctx(), true);
                // (A row of the Inspector, 300 points wide: its label, the field, the button.)
                ui.allocate_ui(egui::vec2(300.0, 40.0), |ui| {
                    ui.horizontal(|ui| {
                        let by = ui.add_sized(egui::vec2(100.0, 18.0), egui::Label::new("Open state")).id;
                        named(ui, &known, s, by)
                    })
                });
                set_narrow(ui.ctx(), false);
            },
            "open".to_string(),
        );
        h.run();
        let button = h.get_by_label("Pick from 18").rect();
        // (The harness's panel starts 8 points in.)
        let row = 8.0 + 300.0;
        assert!(button.max.x <= row + 0.5, "the button ends in the row ({row}): {button:?}");
    }
}
