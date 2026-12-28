//! Guided tours: a tour is a list of steps kept as data. Each step says what to do, names the
//! control to use (the editor points at it), and is ticked by a check of what the project is
//! like now (a map is open, something was painted, a character stands on the map and has
//! something to say) or of what was seen in the game running in the Play tab (a dialog was
//! shown, the quest is in the hero's journal). A step counts once the steps before it do, so a
//! tour is followed in order; one can be skipped. A step of something that happened (a save, a
//! play) stays ticked; one of what the project holds is unticked when that is gone again.
//!
//! A tour that is followed is kept in the editor's settings per project (which tour, what it
//! compares with, the steps ticked and skipped), so it goes on after a restart; the tours
//! followed to the end are kept there too.

use std::collections::BTreeSet;

use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger};
use rustpg_engine::quest::{QuestStatus, StepGoal};
use rustpg_engine::state::{LogLine, WorldState};
use serde::{Deserialize, Serialize};

use crate::workspace::Workspace;

/// What ticks a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// A map is open to work on, in a tab the creator has seen.
    MapOpen,
    /// The open map's ground was painted since the tour began.
    GroundPainted,
    /// Something more stands on the open map than when the tour began.
    ThingPlaced,
    /// Nothing waits to be saved.
    Saved,
    /// The game was started from the editor since the tour began.
    Played,
    /// The project has a character it didn't have.
    CharacterMade,
    /// A character more stands on the open map.
    CharacterPlaced,
    /// Someone on the open map says something when talked to (a Dialog or Choice action).
    SomeoneTalks,
    /// The project has a quest it didn't have.
    QuestMade,
    /// The tour's quest has a giver: a character placed under that name, or a character
    /// definition.
    QuestHasGiver,
    /// The tour's quest has steps, and each is done by something the game sees (a talk,
    /// conditions, a place reached): none waits for events or scripts.
    QuestHasStep,
    /// In the Play tab, a dialog was shown since the step came up.
    Talked,
    /// In the Play tab, the tour's quest was taken: active or done.
    QuestTaken,
    /// In the Play tab, the tour's quest was completed.
    QuestDone,
}

impl Check {
    /// What happens in the running game: the editor sees it in the Play tab only.
    pub fn in_play(self) -> bool {
        matches!(self, Check::Talked | Check::QuestTaken | Check::QuestDone)
    }

    /// Something that happened (a save, a play, what was seen in play): once seen, its step
    /// stays ticked. The other checks are of what the project holds: a step whose check no
    /// longer holds (the quest undone, never saved and gone) is unticked again.
    pub fn happened(self) -> bool {
        matches!(self, Check::MapOpen | Check::Saved | Check::Played | Check::Talked | Check::QuestTaken | Check::QuestDone)
    }

    /// A check of the map being worked on: with no map open it can't tell, and a step ticked
    /// stays so.
    fn of_the_map(self) -> bool {
        matches!(self, Check::GroundPainted | Check::ThingPlaced | Check::CharacterPlaced | Check::SomeoneTalks)
    }
}

/// Where a step is done: the tab its controls are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Wherever the creator is.
    Anywhere,
    /// The tab of the map being worked on.
    Map,
    /// The tab of the quest made in this tour.
    NewQuest,
}

pub struct Step {
    /// What to do, in a few words (the list's line).
    pub title: &'static str,
    /// How, with the names of what to click.
    pub how: &'static str,
    /// The controls the editor points at, the nearest to the deed first: the first that is in
    /// view gets the frame (`thing:add:event` in the Inspector once a character is selected,
    /// else `tool:Select`). None = nothing to point at.
    pub anchors: &'static [&'static str],
    pub place: Place,
    pub check: Check,
    /// Where the manual says more: a chapter's file and words of the section's heading.
    pub help: (&'static str, &'static [&'static str]),
}

pub struct Tour {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub steps: &'static [Step],
}

pub const TOURS: [Tour; 3] = [
    Tour {
        id: "first-map",
        title: "Your first map",
        about: "Open a map, paint its ground, put something on it, and walk on it in the game.",
        steps: &[
            Step { title: "Open a map", how: "In the Project browser at the left, open World, then Maps, and click a map (a new game has one called start). It opens as a tab.", anchors: &["browser:map"], place: Place::Anywhere, check: Check::MapOpen, help: ("03-maps.md", &["creating"]) },
            Step { title: "Paint some ground", how: "Click Terrain in the bar above the map (or press P), pick a material at the left (Dirt, Water, Cobblestone…) and drag over the map.", anchors: &["tool:Terrain"], place: Place::Map, check: Check::GroundPainted, help: ("03-maps.md", &["ground tool", "painted ground"]) },
            Step { title: "Put something on the map", how: "Click Place (N), pick a prop at the left (a barrel, a chest, a tree), then click the map where it should stand.", anchors: &["tool:Place"], place: Place::Map, check: Check::ThingPlaced, help: ("04-objects-and-zones.md", &["placing"]) },
            Step { title: "Save", how: "Press Ctrl+S: the map and everything else is written. (The status bar at the bottom says unsaved changes until then.)", anchors: &["status:saved"], place: Place::Anywhere, check: Check::Saved, help: ("02-the-editor.md", &["saving"]) },
            Step { title: "Play it", how: "Press F6 (Play › On this map): the game starts in a tab, with the hero on the map in front, where its view looks. Arrow keys or WASD walk; the tab's bar restarts and pauses it.", anchors: &["menu:Play"], place: Place::Anywhere, check: Check::Played, help: ("02-the-editor.md", &["play-test", "play"]) },
        ],
    },
    Tour {
        id: "talking-character",
        title: "A character who talks",
        about: "Make a character, stand them on the map, give them something to say, and talk to them in the game.",
        steps: &[
            Step { title: "Open a map", how: "Open the map the character will stand on (Project browser, World, Maps).", anchors: &["browser:map"], place: Place::Anywhere, check: Check::MapOpen, help: ("03-maps.md", &["creating"]) },
            Step { title: "Make a character", how: "Press Ctrl+N, pick Character, give it a name. As one of the asset library starts it from a villager, a guard or a merchant with its figure; blank starts with the mannequin.", anchors: &["new:character", "browser:character"], place: Place::Anywhere, check: Check::CharacterMade, help: ("06-characters.md", &[]) },
            Step { title: "Stand them on the map", how: "On the map's tab click Place (N), pick Characters at the left and your character, then click the map. A villager walks about: to find them where you put them, set Behavior to Static in your character's tab.", anchors: &["place:character", "tool:Place"], place: Place::Map, check: Check::CharacterPlaced, help: ("04-objects-and-zones.md", &["placing"]) },
            Step { title: "Give them something to say", how: "A character just placed is selected (else click Select (V) and the character). In the Inspector at the right, scroll down to Events: + Add an event…, When the player uses it or talks to it. Then + Line in that event, click into what is said and type their line.", anchors: &["thing:line", "thing:add:event", "inspector:thing", "tool:Select"], place: Place::Map, check: Check::SomeoneTalks, help: ("07-events.md", &["triggers"]) },
            Step { title: "Talk to them", how: "Press F6 (Play › On this map) with their map in front, walk up to the character, face them and press E: what they say is shown.", anchors: &["menu:Play"], place: Place::Anywhere, check: Check::Talked, help: ("02-the-editor.md", &["play-test", "play"]) },
        ],
    },
    Tour {
        id: "a-quest",
        title: "A quest",
        about: "Make a quest, have a character give it, take it in the game and bring it to an end.",
        steps: &[
            Step { title: "Make a quest", how: "Press Ctrl+N, pick Quest (under Story) and give it a title. Its tab opens with the quest told in words at the top.", anchors: &["new:quest", "browser:quest"], place: Place::Anywhere, check: Check::QuestMade, help: ("05-database.md", &["quests"]) },
            Step { title: "Say who gives it", how: "In the quest's tab, under Giver, pick the Giver: the character of the tour before, or anyone standing on a map (by their name there). Talking to them offers the quest with the lines under Offer.", anchors: &["field:QuestDef.giver"], place: Place::NewQuest, check: Check::QuestHasGiver, help: ("05-database.md", &["quests"]) },
            Step { title: "Add a step", how: "At the top of the quest's tab, under Steps, type the step's line for the journal into New step (Tell Mara you are ready) and click Add a step. It is done by talking to the giver again.", anchors: &["quest:add-step"], place: Place::NewQuest, check: Check::QuestHasStep, help: ("05-database.md", &["quests"]) },
            Step { title: "Take it in the game", how: "Press F6 (Play › On this map) with their map in front, walk up to the giver and press E: they offer the quest; answer Yes. Press J: the journal lists it with its step.", anchors: &["menu:Play"], place: Place::Anywhere, check: Check::QuestTaken, help: ("15-players-guide.md", &["journal", "quest"]) },
            Step { title: "Bring it to an end", how: "Talk to the giver again (E): the step is done, and with the last step the quest; its reward is given.", anchors: &[], place: Place::Anywhere, check: Check::QuestDone, help: ("15-players-guide.md", &["journal", "quest"]) },
        ],
    },
];

pub fn tour_named(id: &str) -> Option<usize> {
    TOURS.iter().position(|t| t.id == id)
}

/// What the game in the Play tab showed, fed by the Play tab each frame ([`PlaySeen::frame`])
/// and read by the tours: what happens in the running game, not in the project.
#[derive(Clone, Debug, Default)]
pub struct PlaySeen {
    /// Dialog boxes shown (their lines in the game's dialog log), in all plays since the
    /// editor started.
    pub lines: u32,
    /// The quests taken (active or done) and completed in those plays.
    pub taken: BTreeSet<String>,
    pub done: BTreeSet<String>,
    /// The game was last started in its own window: what happens there isn't seen.
    pub outside: bool,
    /// The dialog log's length and newest line in the last frame.
    last: Option<(usize, LogLine)>,
    /// A play just started: its first frame only notes the log it starts with (a saved game's).
    fresh: bool,
}

impl PlaySeen {
    /// A play starts in the Play tab.
    pub fn started(&mut self) {
        self.fresh = true;
        self.outside = false;
    }

    /// The game was started in its own window.
    pub fn started_outside(&mut self) {
        self.outside = true;
    }

    /// A frame of the running game: a new line in its dialog log is a dialog shown; its quests.
    pub fn frame(&mut self, world: &WorldState) {
        let last = world.story.dialog_log.last().map(|l| (world.story.dialog_log.len(), l.clone()));
        if last != self.last {
            if !std::mem::take(&mut self.fresh) && last.is_some() {
                self.lines += 1;
            }
            self.last = last;
        }
        self.fresh = false;
        for (id, q) in &world.story.quests {
            if !self.taken.contains(id) {
                self.taken.insert(id.clone());
            }
            if q.status == QuestStatus::Completed && !self.done.contains(id) {
                self.done.insert(id.clone());
            }
        }
    }
}

/// What a tour compares with: the project as it was when the tour began.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Start {
    /// The open map then, with its ground's edit count, things and characters on it.
    map: Option<(String, u64, usize, usize)>,
    characters: BTreeSet<String>,
    quests: BTreeSet<String>,
}

/// A tour being followed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TourRun {
    /// The tour, by its place in [`TOURS`] (kept by its id: [`Kept`]).
    #[serde(skip)]
    pub tour: usize,
    #[serde(default)]
    start: Start,
    /// The game was started from the editor since.
    #[serde(default)]
    pub played: bool,
    /// A map's tab was in view since (a project opens its start map without showing it: the
    /// window says when one is looked at).
    #[serde(default)]
    pub map_seen: bool,
    #[serde(default)]
    pub skipped: BTreeSet<usize>,
    /// The steps ticked: those that happened stay ticked (a save, a play ended); those of the
    /// project's state while it holds.
    #[serde(default)]
    pub ticked: BTreeSet<usize>,
    /// The step at hand when last looked, and the dialogs seen in play by then: a step that
    /// waits for a dialog counts those after it came up.
    #[serde(skip)]
    at: Option<usize>,
    #[serde(skip)]
    lines_from: u32,
}

/// A line with words in it (a new line's text is empty: the game shows an empty box and its
/// dialog log keeps nothing).
fn talks(triggers: &[Trigger]) -> bool {
    triggers.iter().any(|t| t.actions.iter().any(|a| matches!(a, Action::Dialog { text, .. } | Action::Choice { text, .. } if !text.trim().is_empty())))
}

impl Workspace {
    /// The open map's ground's edit count, things and characters (no map of the project open: none).
    fn tour_map(&self) -> Option<(String, u64, usize, usize)> {
        let doc = self.doc.as_ref().filter(|d| !crate::structdoc::is_scratch(&d.map.name))?;
        let m = &doc.map;
        let (cw, ch) = m.ground.chunks_size();
        let rev: u64 = (0..ch).flat_map(|y| (0..cw).map(move |x| (x, y))).map(|(x, y)| m.ground.rev(x, y) as u64).sum();
        Some((m.name.clone(), rev, m.entities.len() + m.decor.len(), m.entities.iter().filter(|e| e.kind == EntityKind::Character).count()))
    }

    fn tour_check(&self, run: &TourRun, check: Check) -> bool {
        let db = &self.project.db;
        let now = self.tour_map();
        // (Compared on the map the tour began on; another map opened since starts from nothing.)
        let then = run.start.map.clone().filter(|m| now.as_ref().is_some_and(|n| n.0 == m.0)).unwrap_or_default();
        let quest = run.quest(self).and_then(|id| db.quest(&id));
        match check {
            Check::MapOpen => now.is_some() && run.map_seen,
            Check::GroundPainted => now.is_some_and(|n| n.1 != then.1 || (run.start.map.as_ref().is_none_or(|m| m.0 != n.0) && n.1 > 0 && self.doc.as_ref().is_some_and(|d| d.is_dirty()))),
            Check::ThingPlaced => now.is_some_and(|n| n.2 > then.2),
            Check::Saved => !self.is_dirty(),
            Check::Played => run.played,
            Check::CharacterMade => db.characters.iter().any(|c| !run.start.characters.contains(&c.id)),
            Check::CharacterPlaced => now.is_some_and(|n| n.3 > then.3),
            Check::SomeoneTalks => self.doc.as_ref().is_some_and(|d| d.map.entities.iter().any(|e| talks(&e.triggers) || (e.kind == EntityKind::Character && talks(db.def_triggers(e.kind, &e.def))))),
            Check::QuestMade => quest.is_some(),
            Check::QuestHasGiver => quest.is_some_and(|q| q.has_giver() && (db.character(&q.giver).is_some() || self.refs.entity_names.contains(&q.giver))),
            Check::QuestHasStep => quest.is_some_and(|q| !q.stages.is_empty() && (0..q.stages.len()).all(|k| q.steps.get(k).is_some_and(|s| s.done != StepGoal::Manual))),
            Check::Talked => self.seen.lines > run.lines_from,
            Check::QuestTaken => quest.is_some_and(|q| self.seen.taken.contains(&q.id)),
            Check::QuestDone => quest.is_some_and(|q| self.seen.done.contains(&q.id)),
        }
    }

    /// The project's key in the editor's settings (its file, else its folder).
    fn tours_key(&self) -> String {
        self.project_file.as_ref().map_or_else(|| self.project.root.display().to_string(), |pf| pf.path.display().to_string())
    }

    /// The tours of this project kept in the editor's settings: the one followed, those done.
    pub fn kept_tours(&self) -> Kept {
        crate::files::load_settings().tours.get(&self.tours_key()).cloned().unwrap_or_default()
    }

    /// Keeps the tours of this project in the editor's settings.
    pub fn keep_tours(&self, kept: &Kept) {
        if !self.project_open {
            return;
        }
        let mut s = crate::files::load_settings();
        let key = self.tours_key();
        if *kept == Kept::default() {
            s.tours.remove(&key);
        } else {
            s.tours.insert(key, kept.clone());
        }
        crate::files::save_settings(&s);
    }
}

/// The tours of a project as the editor's settings keep them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The tour being followed: its id and how far it is.
    pub running: Option<(String, TourRun)>,
    /// The tours followed to the end, by id.
    pub done: BTreeSet<String>,
}

impl Kept {
    /// The tour being followed, as it was kept (a tour that is no more is dropped).
    pub fn run(&self) -> Option<TourRun> {
        let (id, run) = self.running.as_ref()?;
        Some(TourRun { tour: tour_named(id)?, ..run.clone() })
    }
}

impl TourRun {
    /// Begins tour `tour` on the project as it is.
    pub fn start(ws: &Workspace, tour: usize) -> TourRun {
        let db = &ws.project.db;
        let start = Start { map: ws.tour_map(), characters: db.characters.iter().map(|c| c.id.clone()).collect(), quests: db.quests.iter().map(|q| q.id.clone()).collect() };
        TourRun { tour: tour.min(TOURS.len() - 1), start, played: false, map_seen: false, skipped: BTreeSet::new(), ticked: BTreeSet::new(), at: None, lines_from: ws.seen.lines }
    }

    pub fn tour(&self) -> &'static Tour {
        &TOURS[self.tour]
    }

    /// The quest made in this tour (the first the project didn't have at its start).
    pub fn quest(&self, ws: &Workspace) -> Option<String> {
        ws.project.db.quests.iter().find(|q| !self.start.quests.contains(&q.id)).map(|q| q.id.clone())
    }

    /// Each step: done (ticked before, or its check holds and every step before it is done or
    /// skipped).
    pub fn done(&self, ws: &Workspace) -> Vec<bool> {
        let mut out = Vec::new();
        let mut so_far = true;
        for (k, step) in self.tour().steps.iter().enumerate() {
            let blind = step.check.of_the_map() && ws.doc.is_none();
            let done = if step.check.happened() || blind {
                self.ticked.contains(&k) || (so_far && ws.tour_check(self, step.check))
            } else {
                (self.ticked.contains(&k) || so_far) && ws.tour_check(self, step.check)
            };
            out.push(done);
            so_far = done || self.skipped.contains(&k);
        }
        out
    }

    /// Looks again: the steps done now are ticked (for good when they [happened](Check::happened);
    /// one of the project's state no longer so is unticked), and a step that came up notes the
    /// dialogs seen so far. True when anything changed (worth keeping).
    pub fn update(&mut self, ws: &Workspace) -> bool {
        let done = self.done(ws);
        let mut changed = false;
        for (k, d) in done.iter().enumerate() {
            changed |= if *d { self.ticked.insert(k) } else { self.ticked.remove(&k) };
        }
        let now = self.current(ws);
        if now != self.at {
            self.at = now;
            self.lines_from = ws.seen.lines;
        }
        changed
    }

    /// The step at hand was done where the editor can't see it (the game's own window).
    pub fn did_it(&mut self, ws: &Workspace) {
        if let Some(k) = self.current(ws) {
            self.ticked.insert(k);
        }
    }

    /// The tab the step at hand is done in, by its name (`map:forest`, `def:quest:ring`):
    /// `None` when it is done anywhere, or there is no such tab to lead to yet.
    pub fn tab(&self, ws: &Workspace) -> Option<String> {
        match self.tour().steps[self.current(ws)?].place {
            Place::Anywhere => None,
            Place::Map => ws.tour_map().map(|m| format!("map:{}", m.0)),
            Place::NewQuest => self.quest(ws).map(|q| format!("def:quest:{q}")),
        }
    }

    /// The step to do now (`None`: the tour is through).
    pub fn current(&self, ws: &Workspace) -> Option<usize> {
        let done = self.done(ws);
        (0..done.len()).find(|k| !done[*k] && !self.skipped.contains(k))
    }

    /// `first-map 2/5 [x x - . .] now=Put something on the map` (x done, - skipped, . to do).
    pub fn status(&self, ws: &Workspace) -> String {
        let done = self.done(ws);
        let marks: Vec<&str> = (0..done.len()).map(|k| if done[k] { "x" } else if self.skipped.contains(&k) { "-" } else { "." }).collect();
        let now = self.current(ws).map_or("through".to_string(), |k| self.tour().steps[k].title.to_string());
        format!("{} {}/{} [{}] now={now}", self.tour().id, done.iter().filter(|d| **d).count(), done.len(), marks.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::quest::QuestOp;
    use rustpg_engine::refactor::RefKind;

    /// A new project with the basics of the library (a hero, grass on the first map), as the
    /// home screen makes one.
    fn fresh(tag: &str) -> (Workspace, std::path::PathBuf) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-tours-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        ws.start_with_basics("Tour game").unwrap();
        ws.close_map("start");
        ws.history_frame(None);
        (ws, dir)
    }

    /// What a tour left behind passes the project check without an error.
    fn no_errors(ws: &mut Workspace, tour: &str) {
        ws.save_all().unwrap();
        ws.refresh_refs();
        let r = ws.run("check.problems", &[]);
        assert!(r.is_ok(), "{tour}: {r:?}");
        let errors: Vec<&str> = ws.problems.list.iter().filter(|p| p.severity == crate::problems::Severity::Error).map(|p| p.text.as_str()).collect();
        assert!(errors.is_empty(), "{tour} leaves errors: {errors:?}");
    }

    #[test]
    fn the_first_map_tour_is_followed_step_by_step() {
        let (mut ws, dir) = fresh("map");
        let mut run = TourRun::start(&ws, tour_named("first-map").unwrap());
        assert_eq!(run.status(&ws), "first-map 0/5 [. . . . .] now=Open a map");
        // Each thing done ticks its step, and only in order: saving counts once the steps before it do.
        ws.open_map("start");
        assert_eq!(run.current(&ws), Some(0), "open, but not looked at yet (a project opens its start map by itself)");
        run.map_seen = true;
        assert_eq!(run.current(&ws), Some(1));
        let ts = ws.ts();
        let value = ws.ground_value("dirt").unwrap();
        let cells = ws.ground_dab(crate::mapedit::Brush { size: 24.0, square: false, snap: false }, gfx::prelude::vec2(5.0 * ts, 5.0 * ts), value);
        ws.ground_commit(cells, value);
        assert_eq!(run.status(&ws), "first-map 2/5 [x x . . .] now=Put something on the map");
        ws.place_entity(EntityKind::Prop, "barrel", gfx::prelude::vec2(6.5 * ts, 7.0 * ts)).unwrap();
        ws.history_frame(None);
        assert_eq!(run.current(&ws), Some(3), "placed: now it wants saving");
        ws.save_all().unwrap();
        assert_eq!(run.current(&ws), Some(4));
        // A ticked step stays ticked: a change after saving doesn't take the tick back.
        run.update(&ws);
        ws.place_entity(EntityKind::Prop, "barrel", gfx::prelude::vec2(8.5 * ts, 7.0 * ts)).unwrap();
        ws.history_frame(None);
        assert_eq!(run.current(&ws), Some(4), "saved once is ticked");
        run.played = true;
        assert_eq!(run.status(&ws), "first-map 5/5 [x x x x x] now=through");
        assert_eq!(run.current(&ws), None);
        // A step can be skipped: the ones after it count all the same.
        ws.save_all().unwrap();
        let mut again = TourRun::start(&ws, 0);
        again.map_seen = true;
        assert_eq!(again.current(&ws), Some(1), "the map is open already, in view");
        again.skipped.insert(1);
        again.skipped.insert(2);
        again.played = true;
        assert_eq!(again.status(&ws), "first-map 3/5 [x - - x x] now=through");
        no_errors(&mut ws, "first-map");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_character_who_talks_and_a_quest_are_followed_and_the_quest_can_be_finished() {
        let (mut ws, dir) = fresh("talk");
        let mut run = TourRun::start(&ws, tour_named("talking-character").unwrap());
        ws.open_map("start");
        run.map_seen = true;
        assert_eq!(run.current(&ws), Some(1));
        assert_eq!(run.tab(&ws), None, "a character is made anywhere");
        // A character from the library, placed, with a line to say.
        let id = ws.make_from_library(RefKind::Character, "villager", "Mara").unwrap();
        ws.history_frame(None);
        assert_eq!(run.current(&ws), Some(2));
        assert_eq!(run.tab(&ws).as_deref(), Some("map:start"), "they are stood on the map in its tab");
        let ts = ws.ts();
        let uid = ws.place_entity(EntityKind::Character, &id, gfx::prelude::vec2(8.5 * ts, 8.0 * ts)).unwrap();
        ws.history_frame(None);
        assert!(ws.status.0.starts_with("Placed Mara at 8, 7"), "placing says what and where: {}", ws.status.0);
        assert_eq!(run.current(&ws), Some(3), "placed: now she needs something to say");
        // A line without words says nothing.
        let empty: Trigger = serde_json::from_value(serde_json::json!({ "on": "Interact", "actions": [{ "Dialog": { "speaker": "", "text": "" } }] })).unwrap();
        ws.doc.as_mut().unwrap().map.entities.iter_mut().find(|e| e.uid == uid).unwrap().triggers.push(empty);
        assert_eq!(run.current(&ws), Some(3), "an empty line is nothing to say");
        let hello: Trigger = serde_json::from_value(serde_json::json!({ "on": "Interact", "actions": [{ "Dialog": { "speaker": "Mara", "text": "Lovely day." } }] })).unwrap();
        ws.doc.as_mut().unwrap().map.entities.iter_mut().find(|e| e.uid == uid).unwrap().triggers.push(hello);
        run.update(&ws);
        assert_eq!(run.current(&ws), Some(4));
        // Starting the game is no talk: the step waits for a dialog shown in the running game.
        run.played = true;
        let mut world = WorldState::default();
        ws.seen.started();
        ws.seen.frame(&world);
        run.update(&ws);
        assert_eq!(run.current(&ws), Some(4), "played, but nobody talked yet");
        world.log_dialog("Mara", "Lovely day.", false);
        ws.seen.frame(&world);
        run.update(&ws);
        assert_eq!(run.status(&ws), "talking-character 5/5 [x x x x x] now=through");
        no_errors(&mut ws, "talking-character");

        // A quest: made, given by Mara, a step added in the designer, taken and finished in play.
        let mut quest = TourRun::start(&ws, tour_named("a-quest").unwrap());
        assert_eq!(quest.status(&ws), "a-quest 0/5 [. . . . .] now=Make a quest");
        let q = ws.make_def(RefKind::Quest, "The lost ring", None).unwrap();
        ws.history_frame(None);
        quest.update(&ws);
        assert_eq!(quest.current(&ws), Some(1));
        assert_eq!(quest.tab(&ws), Some(format!("def:quest:{q}")), "the giver is picked in the quest's tab");
        assert!(ws.project.db.quest(&q).unwrap().stages.is_empty(), "a new quest starts without steps: the tour adds the first");
        let mut value = ws.def_value(RefKind::Quest, &q).unwrap();
        value["giver"] = serde_json::json!(id);
        ws.set_def_value(RefKind::Quest, &q, value).unwrap();
        ws.history_frame(None);
        quest.update(&ws);
        assert_eq!(quest.current(&ws), Some(2));
        ws.quest_add_step(&q, "Tell Mara you are ready").unwrap();
        ws.history_frame(None);
        assert!(matches!(ws.project.db.quest(&q).unwrap().steps[0].done, StepGoal::Talk { .. }), "a given quest's step is a talk back to the giver");
        quest.update(&ws);
        assert_eq!(quest.current(&ws), Some(3));
        // The quest designer finds nothing that would keep a player from finishing it.
        let story = ws.quest_story(&q).unwrap();
        assert!(story.worries.is_empty(), "{:?}", story.worries);
        // Taken in the game (accepting starts it), then completed by talking again.
        ws.seen.started();
        let mut world = WorldState::default();
        ws.seen.frame(&world);
        world.apply_quest(&q, QuestOp::Start, 0);
        ws.seen.frame(&world);
        quest.update(&ws);
        assert_eq!(quest.current(&ws), Some(4));
        world.apply_quest(&q, QuestOp::Complete, 0);
        ws.seen.frame(&world);
        quest.update(&ws);
        assert_eq!(quest.status(&ws), "a-quest 5/5 [x x x x x] now=through");
        no_errors(&mut ws, "a-quest");
        // The quest gone again (never saved, the project opened anew): its steps are unticked,
        // what was seen in play stays ticked.
        let kept = ws.project.db.clone();
        ws.project.db.quests.retain(|x| x.id != q);
        ws.project.db.reindex();
        assert!(quest.update(&ws), "a change worth keeping");
        assert_eq!(quest.status(&ws), "a-quest 2/5 [. . . x x] now=Make a quest");
        ws.project.db = kept;
        // Every step's help names a chapter of the manual, and every tour has an id of its own.
        for t in &TOURS {
            assert_eq!(tour_named(t.id).map(|k| TOURS[k].title), Some(t.title));
            for s in t.steps {
                assert!(crate::manual::chapter_named(s.help.0).is_some(), "{}: {}", t.id, s.help.0);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tour_is_kept_per_project_and_goes_on_after_a_restart() {
        let (mut ws, dir) = fresh("kept");
        crate::files::config_dir_here(Some(dir.join("cfg")));
        let k = tour_named("a-quest").unwrap();
        let mut run = TourRun::start(&ws, k);
        let q = ws.make_def(RefKind::Quest, "The lost ring", None).unwrap();
        ws.history_frame(None);
        assert!(run.update(&ws));
        ws.keep_tours(&Kept { running: Some((TOURS[k].id.into(), run.clone())), done: BTreeSet::new() });
        // The editor starts again: the tour is where it was, and compares with the project as
        // it was at its start (the quest made then is still the tour's).
        ws.save_all().unwrap();
        let ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        let kept = ws.kept_tours();
        let again = kept.run().expect("the tour is kept");
        assert_eq!(again.status(&ws), "a-quest 1/5 [x . . . .] now=Say who gives it");
        assert_eq!(again.quest(&ws).as_deref(), Some(q.as_str()));
        // A tour done is kept as done; nothing kept is nothing written.
        ws.keep_tours(&Kept { running: None, done: [TOURS[k].id.to_string()].into() });
        assert!(ws.kept_tours().done.contains("a-quest") && ws.kept_tours().running.is_none());
        ws.keep_tours(&Kept::default());
        assert_eq!(ws.kept_tours(), Kept::default());
        crate::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
