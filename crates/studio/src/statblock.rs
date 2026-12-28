//! A stat block's editor of its own, plugged into the form (`form::body` hands a `StatBlock`
//! here): the SRD template it starts from, picked with what it fills; the six abilities in a row
//! with their modifiers; armour class, hit points, speed, challenge and experience together;
//! the senses; attacks, actions and traits as cards. What it doesn't lay out itself (damage
//! resistances, spellcasting, legendary actions…) follows as the schema's form.

use eframe::egui;
use editor_core::schema::{Field, Shape};
use rustpg_engine::srd::statblock::{npc_template, npc_templates, StatBlock};
use serde_json::Value;

use crate::form::{self, Cx};

/// The abilities in the stat block's order, short and long.
const ABILITIES: [(&str, &str); 6] = [("STR", "Strength"), ("DEX", "Dexterity"), ("CON", "Constitution"), ("INT", "Intelligence"), ("WIS", "Wisdom"), ("CHA", "Charisma")];

/// The numbers shown together: (field, label, unit).
const NUMBERS: [(&str, &str, &str); 6] = [("ac", "Armor class", ""), ("hp", "Hit points", ""), ("speed_ft", "Speed", " ft"), ("darkvision_ft", "Darkvision", " ft"), ("multiattack", "Attacks per action", ""), ("xp", "Experience", " XP")];

/// The fields this editor lays out itself; the rest come as the form's.
const OWN: &[&str] = &["template", "name", "abilities", "ac", "hp", "hit_dice", "speed_ft", "darkvision_ft", "multiattack", "xp", "cr", "senses", "attacks", "actions", "auras", "features"];

/// The cards: (field, its title, what one is, its *+ Add*'s name).
const CARDS: [(&str, &str, &str); 4] = [("attacks", "Attacks", "attack"), ("actions", "Actions with a saving throw", "action"), ("auras", "Bursts and auras", "aura"), ("features", "Traits and other actions", "trait")];

/// "+2", "-1": an ability score's modifier.
fn modifier(score: i64) -> String {
    let m = (score - 10).div_euclid(2);
    if m >= 0 {
        format!("+{m}")
    } else {
        format!("{m}")
    }
}

/// What a template fills in, in a line: "AC 16, 11 hit points (2d8+2), speed 30 ft, CR 1/8,
/// 1 attack (Spear)".
pub fn fills(t: &StatBlock) -> String {
    let mut s = format!("AC {}, {} hit points ({}), speed {} ft, CR {}", t.ac, t.hp, t.hit_dice, t.speed_ft, t.cr);
    if !t.attacks.is_empty() {
        let names: Vec<&str> = t.attacks.iter().map(|a| a.name.as_str()).collect();
        s += &format!(", {} ({})", editor_core::words::count_of(t.attacks.len(), "attack"), names.join(", "));
    }
    let scores: Vec<String> = ABILITIES.iter().zip(t.abilities.0).map(|((a, _), v)| format!("{a} {v}")).collect();
    s += &format!("; {}", scores.join(" "));
    if !t.proficiencies.is_empty() {
        s += &format!("; proficient in {}", t.proficiencies.join(", "));
    }
    s
}

/// A card's few words: an attack's "+3 to hit, 1d6+1 piercing, reach 5 ft".
fn card_summary(key: &str, v: &Value) -> String {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let num = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    match key {
        "attacks" => {
            let damage = v.get("damage_type").and_then(Value::as_str).map(|d| format!(" {}", d.to_lowercase())).unwrap_or_default();
            let reach = if num("range_ft") > 0 { format!("range {}/{} ft", num("range_ft"), num("long_ft")) } else { format!("reach {} ft", num("reach_ft").max(5)) };
            // (One without dice only seizes: a roper's Tentacle.)
            let dealt = if text("dice").is_empty() { "no damage".to_string() } else { format!("{}{damage}", text("dice")) };
            format!("{:+} to hit, {dealt}, {reach}", num("bonus"))
        }
        "actions" => {
            let save = v.get("save").and_then(Value::as_str).unwrap_or("").to_uppercase();
            if v.get("no_save").and_then(Value::as_bool).unwrap_or(false) { "no saving throw".to_string() } else { format!("DC {} {save} save", num("dc")) }
        }
        "auras" => {
            let when: Vec<&str> = v.get("when").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            let when = when.iter().map(|w| when_said(w)).collect::<Vec<_>>().join(", ");
            let does = v.get("does").unwrap_or(&Value::Null);
            let feet = does.get("area").and_then(|a| a.get("feet")).and_then(Value::as_i64).unwrap_or(0);
            let dice = does.get("dice").and_then(Value::as_str).unwrap_or("");
            let mut said = vec![if when.is_empty() { "always there".to_string() } else { when }, format!("{feet} ft around it")];
            if !dice.is_empty() || does.get("condition").is_some_and(|c| !c.is_null()) {
                said.push(card_summary("actions", does));
            }
            said.join(", ")
        }
        _ => {
            let t = text("text");
            if t.chars().count() > 70 {
                format!("{}…", t.chars().take(70).collect::<String>())
            } else {
                t
            }
        }
    }
}

/// When an aura acts, in a card's few words.
fn when_said(when: &str) -> &'static str {
    match when {
        "Dies" => "when it dies",
        "OwnTurnEnd" => "as its turn ends",
        "TurnStart" => "as another's turn starts",
        "TurnEnd" => "as another's turn ends",
        _ => "on whoever comes in",
    }
}

/// Where a card's thing has its name: in itself, an aura in what it does.
fn named<'a>(key: &str, item: &'a mut Value) -> &'a mut Value {
    if key == "auras" { &mut item["does"] } else { item }
}

/// The stat block's editor (`fields`: the schema's fields of `StatBlock`). True when it changed.
pub fn body(ui: &mut egui::Ui, cx: &mut Cx, fields: &[Field], v: &mut Value, depth: usize) -> bool {
    if !v.is_object() {
        *v = serde_json::to_value(StatBlock::default()).unwrap_or_default();
    }
    let mut changed = false;
    // The SRD template it starts from, and what picking one fills in.
    let now = v.get("template").and_then(Value::as_str).unwrap_or("").to_string();
    ui.horizontal(|ui| {
        let by = ui.label("SRD template").on_hover_text("One of the SRD's NPC stat blocks (guard, bandit, mage…): picking one fills in every number of it, which can then be changed").id;
        let shown = npc_template(&now).map_or_else(|| if now.is_empty() { "none (by hand)".to_string() } else { format!("{now}  (unknown)") }, |t| format!("{}  (CR {})", t.name, t.cr));
        let mut pick: Option<Option<&'static StatBlock>> = None;
        egui::ComboBox::from_id_salt("stat template").selected_text(shown).width(240.0).height(360.0).show_ui(ui, |ui| {
            if ui.selectable_label(now.is_empty(), "none (by hand)").on_hover_text("The numbers stay as they are; the block is no template's any more").clicked() {
                pick = Some(None);
            }
            for t in npc_templates() {
                let r = ui.selectable_label(t.template == now, format!("{}  (CR {})", t.name, t.cr)).on_hover_text(format!("Fills in: {}", fills(t)));
                if r.clicked() {
                    pick = Some(Some(t));
                }
            }
        })
        .response
        .labelled_by(by);
        match pick {
            Some(Some(t)) if t.template != now => {
                *v = serde_json::to_value(t).unwrap_or_default();
                cx.said.field("SRD template");
                changed = true;
            }
            Some(None) if !now.is_empty() => {
                v["template"] = Value::String(String::new());
                cx.said.field("SRD template");
                changed = true;
            }
            _ => {}
        }
    });
    if let Some(t) = npc_template(&now) {
        ui.weak(format!("From the SRD's {}: {}. Each can be changed below.", t.name, fills(t)));
    }
    let Value::Object(map) = v else { return changed };
    // The six abilities in a row, each with its modifier.
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let mut scores: Vec<i64> = map.get("abilities").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_i64().unwrap_or(10)).collect()).unwrap_or_else(|| vec![10; 6]);
        scores.resize(6, 10);
        let mut moved = false;
        for (k, (short, long)) in ABILITIES.iter().enumerate() {
            ui.vertical(|ui| {
                ui.strong(*short).on_hover_text(*long);
                let r = ui.add(egui::DragValue::new(&mut scores[k]).range(1..=30));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, *long));
                moved |= r.changed();
                ui.weak(modifier(scores[k]));
            });
            ui.add_space(6.0);
        }
        if moved {
            map.insert("abilities".into(), Value::from(scores));
            cx.said.field("Abilities");
            changed = true;
        }
    });
    // Armour class, hit points, speed… together.
    ui.add_space(4.0);
    egui::Grid::new("stat numbers").num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
        for (k, (key, label, unit)) in NUMBERS.iter().enumerate() {
            let by = ui.label(*label).id;
            let mut n = map.get(*key).and_then(Value::as_i64).unwrap_or(0);
            let r = ui.add(egui::DragValue::new(&mut n).range(0..=9999).suffix(*unit)).labelled_by(by);
            if r.changed() {
                map.insert(key.to_string(), Value::from(n));
                cx.said.field(label);
                changed = true;
            }
            if k % 3 == 2 {
                ui.end_row();
            }
        }
        for (key, label, hint) in [("hit_dice", "Hit dice", "2d8+2"), ("cr", "Challenge", "1/8"), ("senses", "Senses", "blindsight 30 ft., passive Perception 10")] {
            let by = ui.label(label).id;
            let mut s = map.get(key).and_then(Value::as_str).unwrap_or("").to_string();
            let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(if key == "senses" { 260.0 } else { 110.0 })).labelled_by(by);
            if r.changed() {
                map.insert(key.into(), Value::String(s));
                cx.said.field(label);
                changed = true;
            }
        }
        ui.end_row();
    });
    // Attacks, actions and traits as cards.
    for (key, title, one) in CARDS {
        let Some(field) = fields.iter().find(|f| f.key == key) else { continue };
        let Shape::List(inner) = field.node.shape() else { continue };
        ui.add_space(6.0);
        ui.strong(title).on_hover_text(field.node.help());
        let list = map.entry(key.to_string()).or_insert_with(|| Value::Array(Vec::new()));
        if !list.is_array() {
            *list = Value::Array(Vec::new());
        }
        let Value::Array(items) = list else { continue };
        let mut remove = None;
        form::inside(key, || {
            ui.horizontal_wrapped(|ui| {
                for (k, item) in items.iter_mut().enumerate() {
                    if !item.is_object() {
                        *item = inner.blank();
                    }
                    let name = named(key, item).get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or("(no name)").to_string();
                    form::inside(&k.to_string(), || {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(300.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(&name);
                                    let x = ui.small_button("x").on_hover_text("Remove it");
                                    form::name(&x, format!("Remove {one} {}", k + 1));
                                    if x.clicked() {
                                        remove = Some(k);
                                    }
                                });
                                ui.weak(card_summary(key, item));
                                let id = ui.make_persistent_id(("card", key, k));
                                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
                                if crate::findsetting::group_open() {
                                    state.set_open(true);
                                }
                                let open = state.is_open();
                                let r = ui.small_button(if open { "Close" } else { "Edit" });
                                form::name(&r, format!("{} {one} {}", if open { "Close" } else { "Edit" }, k + 1));
                                if r.clicked() {
                                    state.toggle(ui);
                                }
                                state.store(ui.ctx());
                                if open {
                                    changed |= form::body(ui, cx, inner, &field.site(), item, depth + 1);
                                }
                            });
                        });
                    });
                }
            });
        });
        if let Some(k) = remove {
            items.remove(k);
            cx.said.field(title);
            changed = true;
        }
        let add = ui.small_button(format!("+ Add {one}"));
        form::name(&add, format!("Add {one}"));
        if add.clicked() {
            let mut new = inner.blank();
            if let Some(m) = named(key, &mut new).as_object_mut() {
                m.insert("name".into(), Value::String(format!("New {one}")));
                // (The five feet round it: something to act on from the start.)
                if key == "auras" {
                    m.insert("area".into(), serde_json::json!({"shape": "Sphere", "feet": 5}));
                    m.insert("around".into(), Value::Bool(true));
                }
            }
            items.push(new);
            cx.said.field(title);
            changed = true;
        }
    }
    // The rest as the schema's form.
    ui.add_space(6.0);
    let rest = egui::CollapsingHeader::new("More of the stat block").id_salt("stat more").default_open(false).show(ui, |ui| form::fields_but(ui, cx, fields, map, OWN, depth));
    form::name(&rest.header_response, "More of the stat block");
    changed |= rest.body_returned.unwrap_or(false);
    changed
}

#[cfg(test)]
mod tests {
    #[test]
    fn modifiers_and_what_a_template_fills() {
        assert_eq!((super::modifier(10), super::modifier(15), super::modifier(8), super::modifier(1)), ("+0".to_string(), "+2".to_string(), "-1".to_string(), "-5".to_string()));
        let guard = super::npc_template("guard").unwrap();
        let s = super::fills(guard);
        assert!(s.starts_with("AC 16, 11 hit points (2d8+2), speed 30 ft, CR 1/8, 1 attack (Spear)"), "{s}");
        assert_eq!(super::card_summary("attacks", &serde_json::json!({"name": "Tentacle", "bonus": 7, "reach_ft": 60})), "+7 to hit, no damage, reach 60 ft");
        assert_eq!(super::card_summary("actions", &serde_json::json!({"name": "Reel", "dc": 14, "save": "Dex", "no_save": true})), "no saving throw");
        let burst = serde_json::to_value(rustpg_engine::srd::StatAura { when: vec![rustpg_engine::srd::AuraWhen::Dies], does: rustpg_engine::srd::StatAction { name: "Death Burst".into(), dc: 11, dice: "2d6".into(), area: Some(rustpg_engine::skills::Area { shape: rustpg_engine::skills::Shape::Sphere, feet: 10, width: 0 }), ..Default::default() }, ..Default::default() }).unwrap();
        assert_eq!(super::card_summary("auras", &burst), "when it dies, 10 ft around it, DC 11 DEX save");
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::refactor::RefKind;

    struct S {
        value: Value,
        changes: usize,
    }

    #[test]
    fn a_stat_block_is_filled_from_a_template_and_changed_in_its_rows_and_cards() {
        let lists: Vec<(RefKind, Vec<(String, String)>)> = Vec::new();
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 1600.0)).build_ui_state(
            move |ui, s: &mut S| {
                let mut cx = Cx { lists: &lists, maps: &[], show_all: false, compact: false, pictures: None, refs: None, asks: Vec::new(), said: Default::default() };
                if form::definition_ui(ui, &mut cx, editor_core::schema::of_kind(RefKind::Character).unwrap(), &mut s.value) {
                    s.changes += 1;
                }
            },
            S { value: serde_json::json!({"id": "watch", "name": "Watch", "stats": {"template": "", "abilities": [10, 10, 10, 10, 10, 10]}}), changes: 0 },
        );
        h.run();
        // The template picked: every number of the guard's.
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "SRD template").click();
        h.run();
        h.get_by_label("Guard  (CR 1/8)").click_accesskit();
        h.run();
        let stats = h.state().value["stats"].clone();
        assert_eq!((stats["template"].as_str(), stats["ac"].as_i64(), stats["hp"].as_i64()), (Some("guard"), Some(16), Some(11)));
        assert!(h.query_all_by_label_contains("From the SRD's Guard").next().is_some());
        // The abilities are a row of six named by their ability; the attacks are cards.
        for long in ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"] {
            assert!(h.query_all_by_role_and_label(egui::accesskit::Role::SpinButton, long).next().is_some(), "{long}");
        }
        h.get_by_label("Edit attack 1").click();
        h.run();
        assert!(h.query_all_by_label("Close attack 1").next().is_some());
        h.get_by_label("Add attack").click();
        h.run();
        assert_eq!(h.state().value["stats"]["attacks"].as_array().map(Vec::len), Some(2));
        h.get_by_label("Remove attack 2").click();
        h.run();
        assert_eq!(h.state().value["stats"]["attacks"].as_array().map(Vec::len), Some(1));
        assert!(h.state().changes >= 3);
    }
}
