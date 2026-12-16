//! A change of many, over a kind's table while rows are chosen: one field of all of them set to
//! a value, a number or a percentage added, or worked out by a formula of `x`. One step of the
//! history, named for what it did. The thinking is `editor_core::bulk`.

use std::collections::BTreeSet;

use eframe::egui;
use editor_core::bulk::{bulk_fields, BulkOp};
use editor_core::Workspace;
use rustpg_engine::refactor::RefKind;

/// The row chosen or left last in a kind's lists (where a Shift+click's range starts).
fn anchor_id(kind: RefKind) -> egui::Id {
    egui::Id::unique(("choose anchor", kind.name()))
}

/// A row's box (or card) was clicked to choose it (`on`) or leave it: with Shift held, every row
/// from the one clicked before to this one, in the order shown, is chosen or left alike.
pub fn choose(ui: &egui::Ui, kind: RefKind, order: &[String], id: &str, on: bool, chosen: &mut BTreeSet<String>) {
    let shift = ui.input(|i| i.modifiers.shift);
    let anchor: Option<String> = ui.data(|d| d.get_temp(anchor_id(kind)));
    if !(shift && choose_range(order, anchor.as_deref(), id, on, chosen)) {
        if on {
            chosen.insert(id.to_string());
        } else {
            chosen.remove(id);
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(anchor_id(kind), id.to_string()));
}

/// The rows from `anchor` to `id` (both included, in `order`) chosen or left. False when the
/// anchor isn't among them (nothing done).
pub fn choose_range(order: &[String], anchor: Option<&str>, id: &str, on: bool, chosen: &mut BTreeSet<String>) -> bool {
    let (Some(a), Some(b)) = (anchor.and_then(|a| order.iter().position(|x| x == a)), order.iter().position(|x| x == id)) else { return false };
    for row in &order[a.min(b)..=a.max(b)] {
        if on {
            chosen.insert(row.clone());
        } else {
            chosen.remove(row);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_range_is_chosen_from_the_row_before() {
        let order: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
        let mut chosen = std::collections::BTreeSet::from(["a".to_string()]);
        assert!(super::choose_range(&order, Some("d"), "b", true, &mut chosen));
        assert_eq!(chosen.iter().map(String::as_str).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
        assert!(super::choose_range(&order, Some("a"), "c", false, &mut chosen));
        assert_eq!(chosen.iter().map(String::as_str).collect::<Vec<_>>(), ["d"]);
        assert!(!super::choose_range(&order, Some("gone"), "c", true, &mut chosen), "no row before: nothing");
    }
}

/// What the bar was set to, kept by kind: (field, how, value, what the last change said).
type Bar = (String, BulkOp, String, String);

/// The bar. `columns`: the table's columns (their fields are offered first); `sorted`: the
/// column the table is sorted by (offered at first, else the first number shown).
pub fn show(ui: &mut egui::Ui, ws: &mut Workspace, kind: RefKind, chosen: &BTreeSet<String>, columns: &[String], sorted: &str) {
    let all = bulk_fields(kind);
    if all.is_empty() || chosen.is_empty() {
        return;
    }
    let id = egui::Id::unique(("bulk change", kind.name()));
    let mut bar: Bar = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    // The table's columns first, then the rest.
    let mut offered: Vec<(String, String)> = all.iter().filter(|(k, _)| columns.contains(k)).cloned().collect();
    offered.extend(all.iter().filter(|(k, _)| !columns.contains(k)).cloned());
    if !offered.iter().any(|(k, _)| *k == bar.0) {
        let number = |k: &str| editor_core::bulk::is_number(kind, k);
        bar.0 = offered.iter().find(|(k, _)| k == sorted).or_else(|| offered.iter().find(|(k, _)| columns.contains(k) && number(k))).unwrap_or(&offered[0]).0.clone();
    }
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        let by = ui.label(format!("Change for all {} chosen:", chosen.len())).id;
        let label = offered.iter().find(|(k, _)| *k == bar.0).map_or(bar.0.clone(), |(_, l)| l.clone());
        egui::ComboBox::from_id_salt(("bulk field", kind.name())).selected_text(label).show_ui(ui, |ui| {
            for (k, l) in &offered {
                ui.selectable_value(&mut bar.0, k.clone(), l.as_str());
            }
        })
        .response
        .labelled_by(by)
        .on_hover_text("The field to change");
        egui::ComboBox::from_id_salt(("bulk how", kind.name())).selected_text(bar.1.label()).show_ui(ui, |ui| {
            for op in BulkOp::ALL {
                ui.selectable_value(&mut bar.1, op, op.label());
            }
        })
        .response
        .on_hover_text("Set to: the new value. Add: a number added (negative takes away). Add percent: 10 adds a tenth, -25 takes a quarter away. A formula of x: a Rhai expression of the field's value, e.g. (x * 1.1).round(). Whole numbers are rounded.");
        let r = ui.add(egui::TextEdit::singleline(&mut bar.2).hint_text(bar.1.hint()).desired_width(140.0));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The value"));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let r = ui.add_enabled(!bar.2.trim().is_empty() || bar.1 == BulkOp::Set, egui::Button::new(format!("Change {}", chosen.len()))).on_hover_text("Changes this field of every chosen row: one step, taken back with one undo");
        go = r.clicked() || enter;
        if !bar.3.is_empty() {
            ui.weak(bar.3.as_str());
        }
    });
    if go {
        let ids: Vec<String> = chosen.iter().cloned().collect();
        bar.3 = match ws.bulk_change(kind, &ids, &bar.0, bar.1, &bar.2) {
            Ok(said) => {
                ws.set_status(said.clone());
                said
            }
            Err(e) => format!("Not changed: {e}"),
        };
    }
    ui.data_mut(|d| d.insert_temp(id, bar));
}

#[cfg(test)]
mod ui_tests {
    use crate::shell::{Shell, Tab};
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;
    use eframe::egui;
    use editor_core::{Gpu, Workspace};
    use rustpg_engine::refactor::RefKind;

    #[test]
    fn the_item_table_sorts_and_sets_three_prices_in_one_undo_step() {
        let dir = std::env::temp_dir().join(format!("rustpg-bulkbar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::config_dir_here(Some(dir.join("config")));
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        editor_core::files::create_project(&game).unwrap();
        let mut ws = Workspace::new(game.clone(), Gpu::No).unwrap();
        for (id, cost) in [("dagger", 200), ("rope", 100), ("lantern", 500), ("torch", 50)] {
            let mut d = rustpg_engine::defs::ItemDef::fresh(id);
            d.cost_cp = cost;
            ws.project.db.items.push(d);
        }
        ws.project.db.reindex();
        ws.history_frame(None);
        let mut shell = Shell::around(ws, Default::default());
        shell.show_tab(Tab::Kind(RefKind::Item));
        let mut h = Harness::builder().with_size(egui::vec2(2200.0, 900.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        // As a table, the cost a column, sorted by it.
        h.get_by_label("Table").click();
        h.run();
        h.get_by_label("Columns").click();
        h.run();
        // (The menu scrolls, and the table is wide: the icon's file is a column too.)
        h.get_by_label("Cost (copper)").scroll_to_me();
        h.run();
        h.get_by_label("Cost (copper)").click();
        h.run();
        // (The column's head, not its cells, which it names.)
        h.get_by(|n| n.label().as_deref() == Some("Cost (copper)") && n.role() == egui::accesskit::Role::Button).click();
        h.run_steps(2);
        let rows: Vec<String> = h.query_all_by_label_contains("Choose ").filter_map(|n| n.accesskit_node().label()).collect();
        let order: Vec<&str> = rows.iter().filter_map(|l| l.strip_prefix("Choose ")).filter(|id| ["dagger", "rope", "lantern", "torch"].contains(id)).collect();
        assert_eq!(order, ["torch", "rope", "dagger", "lantern"], "sorted by cost");
        // The three cheapest chosen (the first, then Shift+click the third: the one between
        // too, as the table is sorted); the bar offers the column sorted by.
        h.get_by_label("Choose torch").click();
        h.run();
        h.get_by_label("Choose dagger").click_modifiers(egui::Modifiers::SHIFT);
        h.run();
        let chosen: Vec<String> = h.query_all_by_label_contains("Choose ").filter(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True) || n.accesskit_node().is_selected() == Some(true)).filter_map(|n| n.accesskit_node().label()).collect();
        assert_eq!(chosen, ["Choose torch", "Choose rope", "Choose dagger"], "a range by Shift+click");
        let before = h.state().ws.timeline.done.len();
        h.get_by_label("The value").click();
        h.run();
        h.get_by_label("The value").type_text("50");
        h.run();
        h.get_by_label("Change 3").click();
        h.run_steps(2);
        let cost = |h: &Harness<Shell>, id: &str| h.state().ws.project.db.item(id).unwrap().cost_cp;
        assert_eq!([cost(&h, "torch"), cost(&h, "rope"), cost(&h, "dagger"), cost(&h, "lantern")], [50, 50, 50, 500]);
        assert_eq!(h.state().ws.timeline.done.len(), before + 1, "one step");
        assert_eq!(h.state().ws.timeline.done.last().unwrap().label, "Cost (copper) of 3 items set to 50");
        // One undo takes all three back.
        h.state_mut().run("edit.undo").unwrap();
        h.run();
        assert_eq!([cost(&h, "torch"), cost(&h, "rope"), cost(&h, "dagger"), cost(&h, "lantern")], [50, 100, 200, 500]);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
