//! How hard an encounter zone is for the party, in the map's Inspector under the zone's name (0.44, *Fights for
//! four*): the rating (Low, Moderate, High, past High Deadly), the monsters' XP against the three budgets of the
//! game's party (its size from the project's settings, its level the one the zone is meant for: both can be changed
//! here to ask *what if*), and *Scale to the party*: new numbers of the zone's own monsters proposed for a difficulty,
//! applied as one step of the history. What it reads and changes is `editor_core::encounter`.

use eframe::egui;
use editor_core::encounter::{EncounterFacts, Scaling};
use editor_core::Workspace;
use rustpg_engine::srd::encounter::{Difficulty, Rating};

/// The difficulties a group can be scaled to.
const AIMS: [Difficulty; 3] = [Difficulty::Low, Difficulty::Moderate, Difficulty::High];

#[derive(Default)]
pub struct EncounterBlock {
    /// The zone shown: (map, zone uid), and the level it is meant for (its own, else its map's) when the party's numbers were taken from it.
    at: Option<(String, u32)>,
    zone_level: u32,
    /// The party asked about (from the project's party size and the zone's level when the zone is first shown).
    size: u32,
    level: u32,
    /// The difficulty *Propose* aims at.
    aim: Option<Difficulty>,
    /// The new numbers waiting for *Apply*.
    proposal: Option<Scaling>,
    /// What the last button or word said.
    said: String,
}

fn aim_of(word: &str) -> Option<Difficulty> {
    AIMS.into_iter().find(|d| d.id() == word.to_ascii_lowercase())
}

impl EncounterBlock {
    /// Points the block at zone `uid` of map `map`: the party's numbers start again from the project and the zone when
    /// it is another zone, or the zone's level was changed meanwhile.
    fn point_at(&mut self, ws: &Workspace, map: &str, uid: u32) -> Option<EncounterFacts> {
        let first = ws.encounter_facts(map, &uid.to_string(), None, None).ok()?;
        let same = self.at.as_ref().is_some_and(|(m, u)| m == map && *u == uid);
        if !same || first.level != self.zone_level {
            self.at = Some((map.to_string(), uid));
            self.zone_level = first.level;
            self.size = first.size;
            self.level = first.level;
            self.proposal = None;
            if !same {
                self.said.clear();
            }
        }
        ws.encounter_facts(map, &uid.to_string(), Some(self.size), Some(self.level)).ok()
    }

    fn aim(&self, f: &EncounterFacts) -> Difficulty {
        self.aim.unwrap_or(if f.difficulty == Difficulty::Fixed { Difficulty::Moderate } else { f.difficulty })
    }

    fn propose(&mut self, ws: &Workspace, f: &EncounterFacts) -> Result<(), String> {
        let s = ws.encounter_scaling(&f.map, &f.uid.to_string(), Some(self.size), Some(self.level), self.aim(f))?;
        self.said = if s.changes() { format!("Proposed: {}", s.words()) } else { format!("Nothing to change: {}", s.words()) };
        self.proposal = Some(s);
        Ok(())
    }

    fn apply(&mut self, ws: &mut Workspace) -> Result<(), String> {
        let Some(s) = self.proposal.take() else { return Err("nothing is proposed (Propose first)".into()) };
        self.said = ws.scale_encounter(&s.map, &s.zone, Some(s.size), Some(s.level), s.aim)?;
        Ok(())
    }

    /// The block for encounter zone `uid` of map `map`. True when the zone was changed.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, map: &str, uid: u32) -> bool {
        let Some(f) = self.point_at(ws, map, uid) else { return false };
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Difficulty");
            let colour = match f.rating {
                Rating::Low | Rating::Moderate => ui.visuals().strong_text_color(),
                Rating::High => ui.visuals().warn_fg_color,
                Rating::Deadly => ui.visuals().error_fg_color,
            };
            ui.label(egui::RichText::new(f.rating.label()).strong().color(colour))
                .on_hover_text("SRD 5.2.1: the monsters' XP against the budget of each character times the party's size. Low: won with little lost; Moderate: real damage, sometimes a member down; High: can be lost; past High: Deadly");
            ui.label(format!("{} XP of monsters", f.xp));
        });
        ui.horizontal(|ui| {
            let l = ui.label("Party of");
            let mut size = self.size;
            ui.add(egui::DragValue::new(&mut size).range(1..=8)).labelled_by(l.id).on_hover_text("How many characters fight it (the project's party size to start with: Settings, Rules)");
            let l = ui.label("at level");
            let mut level = self.level;
            ui.add(egui::DragValue::new(&mut level).range(1..=20)).labelled_by(l.id).on_hover_text("Their level (to start with the level the zone is meant for, below)");
            if (size, level) != (self.size, self.level) {
                (self.size, self.level) = (size, level);
                self.proposal = None;
            }
        });
        ui.weak(format!("{}; past High it is Deadly.", f.budget_words()));
        ui.label(format!("The group: {}.", f.group_words()));
        if f.difficulty != Difficulty::Fixed {
            let budget = rustpg_engine::srd::encounter::budget(f.difficulty, f.level, f.size);
            let mut s = format!("The game picks it within the {} budget ({budget} XP) of the party it meets", f.difficulty.label());
            if f.most < budget {
                s += &format!("; its monsters can't fill it (at most {} XP)", f.most);
            }
            ui.weak(s + ".");
        }
        ui.horizontal(|ui| {
            let l = ui.label("Scale to");
            let aim = self.aim(&f);
            let mut pick = aim;
            egui::ComboBox::from_id_salt("encounter aim")
                .selected_text(pick.label())
                .show_ui(ui, |ui| {
                    for d in AIMS {
                        ui.selectable_value(&mut pick, d, d.label());
                    }
                })
                .response
                .labelled_by(l.id);
            if pick != aim {
                self.aim = Some(pick);
                self.proposal = None;
            }
            if ui.button("Propose").on_hover_text("New numbers of the monsters it has (at least one of each, no other kinds): the most XP within the budget aimed at").clicked() {
                if let Err(e) = self.propose(ws, &f) {
                    self.said = e;
                }
            }
        });
        if let Some(s) = &self.proposal {
            if s.changes() {
                ui.horizontal(|ui| {
                    if ui.button("Apply").on_hover_text("Changes the zone's numbers as one step (Ctrl+Z takes it back)").clicked() {
                        match self.apply(ws) {
                            Ok(()) => changed = true,
                            Err(e) => self.said = e,
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.proposal = None;
                        self.said.clear();
                    }
                });
            }
        }
        if !self.said.is_empty() {
            // (A proposal waiting for *Apply* reads as plainly as the rest; what was done before is dimmer.)
            let text = if self.proposal.as_ref().is_some_and(|s| s.changes()) { egui::RichText::new(&self.said) } else { egui::RichText::new(&self.said).weak() };
            ui.add(egui::Label::new(text).wrap());
        }
        changed
    }

    /// One line for scripts: the zone's facts for the party asked about, the proposal and what was said last.
    pub fn status(&self, ws: &Workspace) -> String {
        let Some((map, uid)) = &self.at else { return "encounter none (select an encounter zone, or encounter at MAP ZONE)".into() };
        let Ok(f) = ws.encounter_facts(map, &uid.to_string(), Some(self.size), Some(self.level)) else { return format!("encounter gone: zone {uid} of {map}") };
        let proposal = self.proposal.as_ref().map_or("-".to_string(), |s| s.status());
        format!("encounter {} aim={} proposal={proposal} said={:?}", f.status(), self.aim(&f).id(), self.said)
    }

    /// The script's words: `at MAP ZONE`, `size N`, `level N`, `aim low|moderate|high`, `propose`, `apply`, `cancel`.
    pub fn word(&mut self, ws: &mut Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        if arg(0) == "at" {
            let f = ws.encounter_facts(arg(1), arg(2), None, None)?;
            self.at = None;
            self.point_at(ws, arg(1), f.uid);
            return Ok(());
        }
        let Some((map, uid)) = self.at.clone() else { return Err("no encounter zone is shown (encounter at MAP ZONE)".into()) };
        let f = self.point_at(ws, &map, uid).ok_or("the zone is gone")?;
        let number = |lo: u32, hi: u32| arg(1).parse::<u32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("{} wants a number from {lo} to {hi}", arg(0)));
        match arg(0) {
            "" => {}
            "size" => {
                self.size = number(1, 8)?;
                self.proposal = None;
            }
            "level" => {
                self.level = number(1, 20)?;
                self.proposal = None;
            }
            "aim" => {
                self.aim = Some(aim_of(arg(1)).ok_or("aim low, moderate or high")?);
                self.proposal = None;
            }
            "propose" => self.propose(ws, &f)?,
            "apply" => self.apply(ws)?,
            "cancel" => {
                self.proposal = None;
                self.said.clear();
            }
            other => return Err(format!("unknown word \"{other}\": at, size, level, aim, propose, apply, cancel")),
        }
        Ok(())
    }
}

pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    let pages = &mut shell.pages;
    match pages.encounter.word(&mut shell.ws, args) {
        Ok(()) => pages.encounter.status(&shell.ws),
        Err(e) => format!("failed: {e}"),
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::srd::encounter::EncounterEntry;

    struct State {
        ws: Workspace,
        block: EncounterBlock,
        uid: u32,
    }

    /// A scratch project whose map `den` has a listed encounter of two giant rats (25 XP each) and a wolf (50 XP).
    fn harness(tag: &str) -> (Harness<'static, State>, std::path::PathBuf) {
        let dir = rustpg_engine::paths::test_scratch(&format!("encounterblock-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        for (id, xp) in [("giant-rat", 25), ("wolf", 50)] {
            let mut d = rustpg_engine::defs::CharacterDef::fresh(id);
            d.name = id.replace('-', " ");
            d.stats = Some(rustpg_engine::srd::StatBlock { xp, ..Default::default() });
            ws.project.db.characters.retain(|c| c.id != id);
            ws.project.db.characters.push(d);
        }
        ws.create_map("den", 20, 16, None).unwrap();
        let monsters = vec![EncounterEntry { character: "giant-rat".into(), count: 2 }, EncounterEntry { character: "wolf".into(), count: 1 }];
        let kind = rustpg_engine::map::ZoneKind::Encounter { monsters, difficulty: Difficulty::Fixed, respawn: rustpg_engine::map::Respawn::Never, level: 2 };
        let uid = ws.add_zone(kind, (2, 2, 4, 4)).unwrap();
        let mut v = ws.zone_value(uid).unwrap();
        v["name"] = "rats".into();
        ws.set_zone_value(uid, v).unwrap();
        ws.history_frame(None);
        let state = State { ws, block: EncounterBlock::default(), uid };
        let h = Harness::builder().with_size(egui::vec2(500.0, 400.0)).build_ui_state(
            |ui, s: &mut State| {
                s.block.show(ui, &mut s.ws, "den", s.uid);
            },
            state,
        );
        (h, dir)
    }

    #[test]
    fn the_party_and_its_budgets_are_shown_and_a_proposal_is_applied_as_one_step() {
        let (mut h, dir) = harness("scale");
        h.run();
        // Four characters of level 2 (the zone's): budgets 400 / 600 / 800; 100 XP of monsters is Low.
        let line = h.state().block.status(&h.state().ws);
        assert!(line.contains("size=4 level=2 xp=100 rating=low budgets=400/600/800"), "{line}");
        h.get_by_label("Low up to 400, Moderate up to 600, High up to 800 XP; past High it is Deadly.");
        h.get_by_label("Propose").click();
        h.run_steps(2);
        let line = h.state().block.status(&h.state().ws);
        assert!(line.contains("proposal=giant-rat:2>"), "{line}");
        h.get_by_label("Apply").click();
        h.run_steps(2);
        // (The mix kept, at most eight monsters of 25 and 50 XP stay under 600: five rats and three wolves, still Low,
        // and it says so.)
        let f = h.state().ws.encounter_facts("den", "rats", None, None).unwrap();
        assert_eq!((f.xp, f.rating), (275, Rating::Low), "{}", f.status());
        assert!(h.state().block.said.contains("At most 8 of these monsters can't make it Moderate"), "{}", h.state().block.said);
        assert!(h.state().block.said.starts_with("Scaled rats:"), "{}", h.state().block.said);
        let undid = h.state_mut().ws.undo().unwrap_or_default();
        assert!(undid.starts_with("Undid: Scale encounter rats"), "{undid}");
        assert_eq!(h.state().ws.encounter_facts("den", "rats", None, None).unwrap().xp, 100);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_words_ask_what_if() {
        let (mut h, dir) = harness("words");
        h.run();
        {
            let s = h.state_mut();
            s.block.word(&mut s.ws, &["size".into(), "1".into()]).unwrap();
            s.block.word(&mut s.ws, &["level".into(), "1".into()]).unwrap();
        }
        // One character of level 1: budgets 50 / 75 / 100, 100 XP is High.
        let line = h.state().block.status(&h.state().ws);
        assert!(line.contains("size=1 level=1 xp=100 rating=high budgets=50/75/100"), "{line}");
        let s = h.state_mut();
        assert!(s.block.word(&mut s.ws, &["aim".into(), "deadly".into()]).is_err());
        assert!(s.block.word(&mut s.ws, &["size".into(), "9".into()]).is_err());
        s.block.word(&mut s.ws, &["aim".into(), "low".into()]).unwrap();
        s.block.word(&mut s.ws, &["propose".into()]).unwrap();
        let line = s.block.status(&s.ws);
        assert!(line.contains("proposal=giant-rat:2>1"), "{line}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
