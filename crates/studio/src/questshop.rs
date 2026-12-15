//! The quest designer, at the top of a quest's tab: the quest told in words from what the
//! project holds (who gives it and where they stand, how it is offered, each step with what it
//! wants counted on the maps, the rewards, what comes before and after), what would keep a
//! player from finishing it, and the step buttons of the 0.35 designer (a step added, moved up,
//! removed with its marker and how it is done). A line that names a place is a link there.
//!
//! The thinking is `editor_core::quests` (`Workspace::quest_story`, `quest_add_step`…).

use eframe::egui;
use editor_core::quests::{Line, Places, QuestStory};
use editor_core::search::Target;
use editor_core::Workspace;
use rustpg_engine::quest::QuestDef;

/// How long what is placed on the maps is kept before it is read again (seconds).
const PLACES_FOR: f64 = 3.0;

#[derive(Default)]
pub struct QuestShop {
    /// What the maps hold, and when it was read.
    places: Option<(f64, Places)>,
    /// The story, with what it was told from (the quest, the history, the project check).
    story: Option<((QuestDef, String, usize), QuestStory)>,
    /// The journal line of a step to add.
    new_step: String,
    /// *Step N is done when the player has COUNT ITEM*: the step (from 1), the item, how many.
    has_step: usize,
    has_item: String,
    has_count: u32,
    /// What the last button said.
    pub said: String,
}

impl QuestShop {
    /// The quest told again when it, the history or the project check changed, or the maps were read again.
    fn story(&mut self, ws: &Workspace, id: &str, now: f64) -> Option<&QuestStory> {
        let q = ws.project.db.quest(id)?.clone();
        let fresh = self.places.as_ref().is_some_and(|(t, _)| now - t < PLACES_FOR && now >= *t);
        if !fresh {
            self.places = Some((now, ws.places()));
            self.story = None;
        }
        let key = (q, ws.timeline.status(), if ws.problems.built { ws.problems.list.len() + 1 } else { 0 });
        if self.story.as_ref().is_none_or(|(k, _)| *k != key) {
            let places = &self.places.as_ref().expect("read above").1;
            let story = ws.quest_story_in(id, places)?;
            self.story = Some((key, story));
        }
        self.story.as_ref().map(|(_, s)| s)
    }

    /// The script's line (`QuestStory::status`), and what the last button said.
    pub fn status(&mut self, ws: &Workspace, id: &str) -> String {
        // (Told afresh: a script's word may have changed the maps a moment ago.)
        self.places = None;
        let Some(q) = ws.project.db.quest(id).cloned() else { return format!("{id} gone") };
        match self.story(ws, id, 0.0) {
            Some(s) => format!("{} said={}", s.status(&q), if self.said.is_empty() { "-" } else { &self.said }),
            None => format!("{id} gone"),
        }
    }

    /// The script's words: `add JOURNAL…`, `up N`, `remove N`, `has N ITEM [COUNT]`; anything
    /// else is refused.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) -> Result<(), String> {
        let n = || args.get(1).and_then(|a| a.parse::<usize>().ok()).ok_or("a step's number (from 1)");
        self.said = match args.first().map(String::as_str) {
            None => return Ok(()),
            Some("add") => ws.quest_add_step(id, &args[1..].join(" "))?,
            Some("up") => ws.quest_move_step(id, n()?)?,
            Some("remove") => ws.quest_remove_step(id, n()?)?,
            Some("has") => {
                let item = args.get(2).ok_or("has N ITEM [COUNT]: the item's id")?;
                let count = match args.get(3) {
                    Some(c) => c.parse::<u32>().map_err(|_| format!("{c}: how many, a number"))?,
                    None => 1,
                };
                ws.quest_step_has_item(id, n()?, item, count)?
            }
            Some(other) => return Err(format!("quest {other}: add JOURNAL…, up N, remove N, has N ITEM [COUNT]")),
        };
        Ok(())
    }

    /// The designer. Returns where a clicked line leads.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Option<Target> {
        let now = ui.input(|i| i.time);
        let story = self.story(ws, id, now)?.clone();
        let mut go = None;
        let mut todo: Option<(&str, usize)> = None;
        let mut link = |ui: &mut egui::Ui, l: &Line| match &l.to {
            Some(t) => {
                if ui.link(l.text.as_str()).on_hover_text(format!("Go there: {}", t.describe())).clicked() {
                    go = Some(t.clone());
                }
            }
            None => {
                ui.label(l.text.as_str());
            }
        };
        ui.label(egui::RichText::new(story.summary.as_str()).strong());
        ui.add_space(2.0);
        // What would keep a player from finishing it, first.
        if story.worries.is_empty() {
            ui.weak("Nothing found that would keep a player from finishing it.");
        } else {
            for (error, text) in &story.worries {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, if *error { "Error" } else { "Warning" });
                    ui.label(text.as_str());
                });
            }
        }
        let section = |ui: &mut egui::Ui, title: &str| {
            ui.add_space(4.0);
            ui.strong(title);
        };
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            section(ui, "Who gives it");
            if story.giver.is_empty() {
                ui.weak("Nobody: events or scripts start it.");
            }
            for l in &story.giver {
                link(ui, l);
            }
            section(ui, "How it starts");
            for l in &story.offer {
                link(ui, l);
            }
            if !story.before.is_empty() || !story.after.is_empty() {
                section(ui, "Before and after");
                for l in story.before.iter().chain(&story.after) {
                    link(ui, l);
                }
            }
            section(ui, "Rewards");
            if story.rewards.is_empty() {
                ui.weak("None.");
            }
            for l in &story.rewards {
                link(ui, l);
            }
            let ui = &mut cols[1];
            section(ui, "Steps");
            let n = story.steps.len();
            for (k, s) in story.steps.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(s.title.as_str()).strong());
                    if k > 0 && ui.small_button("Up").on_hover_text("One place earlier, with its marker and how it is done").widget_info_named(format!("Move step {} up", k + 1)).clicked() {
                        todo = Some(("up", k + 1));
                    }
                    if ui.small_button("Remove").on_hover_text("Taken away with its marker and how it is done; the later steps move up (events and scripts that set stages by number may need a look)").widget_info_named(format!("Remove step {}", k + 1)).clicked() {
                        todo = Some(("remove", k + 1));
                    }
                });
                ui.indent(("quest step", k), |ui| {
                    for l in &s.lines {
                        link(ui, l);
                    }
                });
            }
            if n == 0 {
                ui.weak("None yet.");
            }
            ui.horizontal(|ui| {
                let by = ui.label("New step").id;
                ui.add(egui::TextEdit::singleline(&mut self.new_step).hint_text("its line in the journal").desired_width(220.0)).labelled_by(by);
                let add = ui.button("Add a step").on_hover_text("A new last step, with its marker and how it is done kept beside it; with a giver, it is done by talking to them again");
                crate::tourpanel::mark(ui, "quest:add-step", add.rect);
                if add.clicked() {
                    todo = Some(("add", 0));
                }
            });
            // A step done when the player carries an item (as the form's *Has item* condition).
            if n > 0 {
                self.has_step = self.has_step.clamp(1, n);
                self.has_count = self.has_count.max(1);
                ui.horizontal_wrapped(|ui| {
                    let by = ui.label("Step").id;
                    egui::ComboBox::from_id_salt(("quest has step", id))
                        .selected_text(self.has_step.to_string())
                        .width(40.0)
                        .show_ui(ui, |ui| {
                            for k in 1..=n {
                                ui.selectable_value(&mut self.has_step, k, k.to_string());
                            }
                        })
                        .response
                        .labelled_by(by);
                    let by = ui.label("is done when the player has").id;
                    ui.add(egui::DragValue::new(&mut self.has_count).range(1..=999)).labelled_by(by);
                    let items = &ws.project.db.items;
                    let shown = items.iter().find(|d| d.id == self.has_item).map_or("an item…".to_string(), |d| if d.name.is_empty() { d.id.clone() } else { d.name.clone() });
                    egui::ComboBox::from_id_salt(("quest has item", id))
                        .selected_text(shown)
                        .width(160.0)
                        .show_ui(ui, |ui| {
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                for d in items {
                                    let name = if d.name.is_empty() { d.id.clone() } else { format!("{} ({})", d.name, d.id) };
                                    ui.selectable_value(&mut self.has_item, d.id.clone(), name);
                                }
                            });
                        })
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "The item the step wants"));
                    let set = ui.add_enabled(!self.has_item.is_empty(), egui::Button::new("Set")).on_hover_text("The step is done as soon as the player carries them (it replaces how it was done)").widget_info_named("Set the step's item");
                    if set.clicked() {
                        todo = Some(("has", self.has_step));
                    }
                });
            }
        });
        if !self.said.is_empty() {
            ui.weak(self.said.as_str());
        }
        if let Some((what, n)) = todo {
            let r = match what {
                "add" => ws.quest_add_step(id, self.new_step.trim()).inspect(|_| self.new_step.clear()),
                "up" => ws.quest_move_step(id, n),
                "has" => ws.quest_step_has_item(id, n, &self.has_item, self.has_count),
                _ => ws.quest_remove_step(id, n),
            };
            self.said = r.unwrap_or_else(|e| e);
        }
        go
    }
}

thread_local! {
    /// The designers of the quests' tabs, by quest (kept here, not in the window's state: the
    /// window only asks for one at a time).
    static SHOPS: std::cell::RefCell<std::collections::HashMap<String, QuestShop>> = Default::default();
}

/// Forgets every quest's designer (the project was closed: the next project's quests of the same
/// ids get designers of their own).
pub fn forget_all() {
    let gone = SHOPS.with_borrow_mut(std::mem::take);
    drop(gone);
}

/// The designer of quest `id`'s tab: drawn; where a clicked line leads.
pub fn show(ui: &mut egui::Ui, ws: &mut Workspace, id: &str) -> Option<Target> {
    SHOPS.with_borrow_mut(|m| m.entry(id.to_string()).or_default().show(ui, ws, id))
}

/// The script's word `quest …` for quest `id`: its line after the word.
pub fn word(ws: &mut Workspace, id: &str, args: &[String]) -> String {
    SHOPS.with_borrow_mut(|m| {
        let shop = m.entry(id.to_string()).or_default();
        match shop.word(ws, id, args) {
            Ok(()) => shop.status(ws, id),
            Err(e) => format!("{id}: {e}"),
        }
    })
}

trait Named: Sized {
    fn widget_info_named(self, name: impl Into<String>) -> Self;
}

impl Named for egui::Response {
    fn widget_info_named(self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
        self
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn a_closed_project_leaves_no_quest_designers_behind() {
        let dir = std::env::temp_dir().join(format!("rustpg-questshop-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let _ = word(&mut ws, "first_quest", &[]);
        assert_eq!(SHOPS.with_borrow(|m| m.len()), 1);
        forget_all();
        assert_eq!(SHOPS.with_borrow(|m| m.len()), 0, "the next project's quest of the same id gets a designer of its own");
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct State {
        ws: Workspace,
        shop: QuestShop,
        id: String,
        went: Vec<Target>,
    }

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (p, name) = (e.path(), e.file_name());
            if name == "saves" {
                continue;
            }
            if p.is_dir() {
                copy(&p, &to.join(&name));
            } else {
                std::fs::copy(&p, to.join(&name)).unwrap();
            }
        }
    }

    #[test]
    fn the_quest_designer_tells_the_quest_leads_to_the_giver_and_adds_a_step() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-questshop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root.join("example_project"), &dir.join("game"));
        let mut ws = Workspace::new(dir.join("game"), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                let id = s.id.clone();
                if let Some(t) = s.shop.show(ui, &mut s.ws, &id) {
                    s.went.push(t);
                }
                s.ws.history_frame(None);
            },
            State { ws, shop: QuestShop::default(), id: "strange_lights".into(), went: Vec::new() },
        );
        h.run_steps(2);
        // The quest in words: giver, offer, the key and where it lies, the reward.
        h.get_by_label("Given by Elder Rowan  ·  3 steps  ·  25 x Gold Piece, 300 XP, 2 more actions");
        assert!(h.query_all_by_label_contains("Asks \"Would you investigate the old shrine for us?\"").next().is_some());
        assert!(h.query_all_by_label_contains(" is in gate_key_chest on house at ").next().is_some());
        h.get_by_label("Nothing found that would keep a player from finishing it.");
        // Where the giver stands is a link there.
        // (The giver's line; the last step, a talk with him, says it again.)
        h.query_all_by_label_contains("Elder Rowan stands on village at ").next().expect("where the giver stands").click();
        h.run_steps(2);
        assert!(matches!(h.state().went.last(), Some(Target::Entity(m, _)) if m == "village"), "{:?}", h.state().went);
        // A step added: back to the giver, one step of the history.
        let before = h.state().ws.timeline.done.len();
        h.get_by_label("New step").click();
        h.run();
        h.get_by_label("New step").type_text("Tell the elder about the ashes");
        h.run();
        h.get_by_label("Add a step").click();
        h.run_steps(3);
        let q = h.state().ws.project.db.quest("strange_lights").unwrap().clone();
        assert_eq!(q.stages.len(), 4);
        assert_eq!(q.stages[3], "Tell the elder about the ashes");
        assert!(matches!(q.steps[3].done, rustpg_engine::quest::StepGoal::Talk { .. }));
        assert_eq!(h.state().ws.timeline.done.len(), before + 1);
        assert!(h.query_all_by_label_contains("Step 4: Tell the elder about the ashes").next().is_some());
        // Moved up and removed by the step's buttons.
        h.get_by_label("Move step 4 up").click();
        h.run_steps(2);
        assert_eq!(h.state().ws.project.db.quest("strange_lights").unwrap().stages[2], "Tell the elder about the ashes");
        assert_eq!(h.state().ws.project.db.quest("strange_lights").unwrap().targets[3].name, "elder", "the marker went with its step");
        h.get_by_label("Remove step 3").click();
        h.run_steps(2);
        assert_eq!(h.state().ws.project.db.quest("strange_lights").unwrap().stages.len(), 3);
        // The script's line.
        let line = {
            let s = h.state_mut();
            s.shop.status(&s.ws, "strange_lights")
        };
        assert!(line.starts_with("strange_lights giver=elder@village:") && line.contains("steps=3[1:has:key 2:flag:shrine_lit 3:talk:elder]"), "{line}");
        // Step 3 done when the player has an item, picked from the project's items: one step.
        let before = h.state().ws.timeline.done.len();
        h.state_mut().shop.has_step = 3;
        h.get_by_label("The item the step wants").click();
        h.run();
        h.get_by_label("Gold Piece (coin)").click();
        h.run();
        h.get_by_label("Set the step's item").click();
        h.run_steps(2);
        let q = h.state().ws.project.db.quest("strange_lights").unwrap().clone();
        assert!(matches!(&q.steps[2].done, rustpg_engine::quest::StepGoal::Conditions(c) if c.len() == 1 && c[0].cond == rustpg_engine::events::Cond::HasItem { item: "coin".into(), count: 1 }), "{:?}", q.steps[2].done);
        assert_eq!(h.state().ws.timeline.done.len(), before + 1);
        // The script's word: two of them.
        let said = {
            let s = h.state_mut();
            s.shop.word(&mut s.ws, "strange_lights", &["has".into(), "3".into(), "coin".into(), "2".into()]).map(|_| s.shop.status(&s.ws, "strange_lights"))
        };
        assert!(said.as_ref().is_ok_and(|l| l.contains(" 3:has:coin]") && l.ends_with("said=Step 3 is done when the player has 2 x Gold Piece")), "{said:?}");
        // Another quest: Tilda's giant rats, counted.
        h.state_mut().id = "pest_control".into();
        h.run_steps(2);
        assert!(h.query_all_by_label_contains("rat_defeated() runs when a Giant Rat is defeated").next().is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}
