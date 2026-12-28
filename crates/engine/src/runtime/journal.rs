//! The journal (J), drawn in ink on parchment like the maps (`parchment.rs`: the skin's map look,
//! the map lettering font), with five pages named at its top. *Quests*: active quests first, then
//! finished ones; the selected quest shows its description and the objectives reached so far.
//! *Bestiary*: every kind of character the player has defeated, with an ink sketch of it in a
//! frame (made once from its 3D pose: `render/sketch.rs`), its description and its numbers as a
//! ruled table. *Dialogs*: the last dialog lines of the game (newest at the bottom),
//! scrollable. *People*: the characters the player made friends with (variables
//! `friend_<name>`, 0 to 100 points: ten hearts), friendliest first, each with their portrait
//! framed. *Rolls*: the SRD roll log (checks, saving throws, dice), newest at the bottom,
//! scrollable (`rolls.rs`).
//! Up/Down or click select, Tab / Left / Right or a click on a page's name switch, J / Esc close.

use std::cell::RefCell;
use std::collections::HashMap;

use gfx::prelude::*;

use super::input::{self, Act};
use super::parchment::{self, Inks};
use super::text::{draw_plain, draw_text, fit_plain, fit_size, line_step, measure_plain, role, wrap, Role};
use super::Game;
use crate::defs::Appearance;
use crate::quest::{QuestChange, QuestOp, QuestStatus};
use crate::render::sketch;

const W: f32 = 840.0;
const H: f32 = 540.0;
/// The list at the left: its left edge and width; the page beside it starts at `PAGE_X`.
const LIST_X: f32 = 30.0;
const LIST_W: f32 = 214.0;
const PAGE_X: f32 = 272.0;
/// The page's right margin.
const RIGHT: f32 = 34.0;
/// Where the list's first row starts, and a row's height.
const TOP: f32 = 76.0;
const ROW: f32 = 30.0;
/// The pages end this far above the sheet's bottom (the hint line is below).
const BOTTOM: f32 = 48.0;
/// The sizes of the lettering: names, the page's text, small notes.
const NAME: f32 = 17.0;
const TEXT: f32 = 16.0;
const SMALL: f32 = 14.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum JournalTab {
    #[default]
    Quests,
    Bestiary,
    Dialogs,
    People,
    Rolls,
}

impl JournalTab {
    const ALL: [JournalTab; 5] = [JournalTab::Quests, JournalTab::Bestiary, JournalTab::Dialogs, JournalTab::People, JournalTab::Rolls];
    fn label(self) -> &'static str {
        match self {
            JournalTab::Quests => "Quests",
            JournalTab::Bestiary => "Bestiary",
            JournalTab::Dialogs => "Dialogs",
            JournalTab::People => "People",
            JournalTab::Rolls => "Rolls",
        }
    }
    /// The next (`step` 1) or previous (`step` -1) tab, wrapping around.
    fn step(self, step: i32) -> JournalTab {
        let n = Self::ALL.len() as i32;
        let k = Self::ALL.iter().position(|t| *t == self).unwrap() as i32;
        Self::ALL[(k + step).rem_euclid(n) as usize]
    }
}

/// A creature's sketch, ready to draw: its ink as a texture and its size.
struct SketchTex {
    tex: Texture2D,
    size: Vec2,
}

#[derive(Default)]
pub(super) struct Journal {
    open: bool,
    tab: JournalTab,
    sel: usize,
    /// Selected bestiary entry.
    best_sel: usize,
    /// Dialog log: how many lines the view is scrolled up from the newest.
    log_scroll: usize,
    /// Dialog log: the farthest useful scroll (the oldest lines fill the page there), measured
    /// while drawing.
    log_max: std::cell::Cell<usize>,
    /// Quest to select when the journal opens next (the last one that changed).
    focus: Option<String>,
    /// The bestiary's sketches by creature and look (made when first shown; None: it has none).
    sketches: RefCell<HashMap<String, Option<SketchTex>>>,
    /// How the people the player made friends with look, by their name on the map (found when the
    /// People page first shows them: on this map, then in the project's maps; None: looked for,
    /// not found).
    faces: RefCell<HashMap<String, Option<Appearance>>>,
}

impl Journal {
    pub fn is_open(&self) -> bool {
        self.open
    }
}

fn rect() -> Rect {
    let (sw, sh) = (screen_width(), screen_height());
    Rect::new(((sw - W) / 2.0).max(4.0).round(), ((sh - H) / 2.0).max(4.0).round(), W, H)
}

/// The journal's close mark (an ink cross at the top right).
fn close_rect(r: Rect) -> Rect {
    Rect::new(r.right() - 52.0, r.y + 30.0, 22.0, 22.0)
}

/// Variables that hold a character's friendship: `friend_<name>`.
pub(super) const FRIEND_PREFIX: &str = "friend_";

/// "tomas" -> "Tomas", "old_finn" -> "Old Finn".
pub(super) fn display_name(name: &str) -> String {
    name.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Header rows are `None`, quests `Some(id)`.
type Entry = (Option<String>, String);

/// The journal's title and where the pages' names start, at the size they are lettered in.
struct Heading {
    title: String,
    title_size: f32,
    tab_size: f32,
    /// Each page's name, its rectangle (what a click hits) and where its lettering starts.
    tabs: [(JournalTab, Rect, f32, String); 5],
}

/// The heading's layout in the lettering font of the moment.
fn heading(r: Rect) -> Heading {
    let _font = role(Role::Map);
    let title = crate::lang::tr_ui("Journal").into_owned();
    let labels = JournalTab::ALL.map(|t| crate::lang::tr_ui(t.label()).into_owned());
    heading_with(r, title, labels, &|t, s| measure_plain(t, s).width)
}

/// The heading's layout (`measure`: a text's width at a size): the title at the left, the pages'
/// names in a row after it (from the page's column when they fit there), closer to the title,
/// then smaller where a language's names are long.
fn heading_with(r: Rect, title: String, labels: [String; 5], measure: &dyn Fn(&str, f32) -> f32) -> Heading {
    let mut title_size = 30.0f32;
    while title_size > 18.0 && measure(&title, title_size) > PAGE_X - LIST_X - 30.0 {
        title_size -= 1.0;
    }
    let least = r.x + LIST_X + 8.0 + measure(&title, title_size) + 24.0;
    let end = close_rect(r).x - 18.0;
    let widths = |s: f32| labels.iter().map(|l| measure(l, s)).collect::<Vec<f32>>();
    let (mut size, mut gap) = (20.0f32, 26.0f32);
    let mut at = least.max(r.x + PAGE_X);
    loop {
        let total = widths(size).iter().sum::<f32>() + gap * 4.0;
        if total <= end - at {
            break;
        }
        if at > least {
            at = (end - total).max(least);
        } else if size > 14.0 {
            size -= 1.0;
        } else if gap > 10.0 {
            gap -= 2.0;
        } else {
            break;
        }
    }
    let ws = widths(size);
    let mut x = at;
    let tabs = std::array::from_fn(|k| {
        let t = JournalTab::ALL[k];
        let hit = Rect::new(x - gap / 2.0, r.y + 28.0, ws[k] + gap, 32.0);
        let out = (t, hit, x, labels[k].clone());
        x += ws[k] + gap;
        out
    });
    Heading { title, title_size, tab_size: size, tabs }
}

/// The tabs at the top of the journal (what a click on a page's name hits).
fn tab_rects(r: Rect) -> [(JournalTab, Rect); 5] {
    heading(r).tabs.map(|(t, hit, ..)| (t, hit))
}

/// The width of the bestiary's table beside the picture frame.
fn table_w() -> f32 {
    W - RIGHT - (PAGE_X + sketch::ROOM.x + 14.0 + 16.0)
}

fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

/// The colours of the page: the skin's map look's paper and inks.
fn inks() -> Inks {
    parchment::inks(&parchment::look())
}

/// Lettering of the page: `text` (already in the player's language) at whole pixels.
fn letter(text: &str, x: f32, y: f32, size: f32, color: Color) -> f32 {
    draw_plain(text, x, y, size, color).width
}

/// A horizontal ruled line.
fn rule(x0: f32, x1: f32, y: f32, width: f32, color: Color) {
    let y = y.round() + if width < 1.5 { 0.5 } else { 0.0 };
    draw_line(x0.round(), y, x1.round(), y, width, color);
}

/// A vertical ruled line.
fn rule_v(x: f32, y0: f32, y1: f32, width: f32, color: Color) {
    let x = x.round() + if width < 1.5 { 0.5 } else { 0.0 };
    draw_line(x, y0.round(), x, y1.round(), width, color);
}

/// A frame of two ruled lines round `r` (pictures, portraits).
fn frame(r: Rect, inks: Inks) {
    draw_rectangle_lines(r.x.round(), r.y.round(), r.w.round(), r.h.round(), 1.4, inks.ink);
    draw_rectangle_lines(r.x.round() + 3.0, r.y.round() + 3.0, r.w.round() - 6.0, r.h.round() - 6.0, 0.8, alpha(inks.ink, 0.8));
}

/// A list's row: a faint wash when hovered, a stronger one and a mark when chosen.
fn list_row(er: Rect, on: bool, hover: bool, inks: Inks) {
    if on {
        draw_rectangle(er.x, er.y, er.w, er.h, alpha(inks.ink, 0.09));
        letter("»", er.x + 2.0, er.y + 21.0, NAME, inks.red);
    } else if hover {
        draw_rectangle(er.x, er.y, er.w, er.h, alpha(inks.ink, 0.05));
    }
}

/// `text` wrapped to `w` at `size` (in the page's lettering).
fn lines(text: &str, size: f32, w: f32) -> Vec<String> {
    wrap(text, size, w)
}

/// What a creature has around it, in a line: "Death Burst (10 ft, DEX 11): 2d6 fire, half", "Stench (5 ft, CON 10): poisoned".
fn aura_line(a: &crate::srd::StatAura) -> String {
    let tr = |s: &str| crate::lang::tr_ui(s).into_owned();
    let d = &a.does;
    let mut at: Vec<String> = d.area.iter().map(|x| crate::lang::feet(x.feet as f32)).collect();
    let mut does: Vec<String> = Vec::new();
    for (dice, kind) in std::iter::once((&d.dice, d.damage_type)).chain(d.extra.iter().map(|x| (&x.dice, x.damage_type))).filter(|x| !x.0.is_empty()) {
        does.push(format!("{}{}", crate::lang::dice(dice), kind.map_or(String::new(), |t| format!(" {}", tr(t.id())))));
    }
    if !d.no_save && (!does.is_empty() || d.condition.is_some() || !d.after.is_none()) {
        at.push(format!("{} {}", d.save.shown(), d.dc));
    }
    if d.half {
        does.push(tr("half"));
    }
    does.extend(d.condition.iter().map(|c| tr(c.name())));
    if a.difficult {
        does.push(tr("Difficult terrain"));
    }
    if a.rallies {
        does.push(tr("its side has advantage"));
    }
    let does = if does.is_empty() { String::new() } else { format!(": {}", does.join(", ")) };
    format!("{} ({}){does}", crate::lang::tr(&d.name), at.join(", "))
}

/// `items` joined by `sep` into lines no wider than `w` at `size`: a line breaks between items
/// (an attack isn't split from its damage), and only an item wider than a line is wrapped.
fn item_lines(items: &[String], sep: &str, size: f32, w: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for item in items {
        let joined = if cur.is_empty() { item.clone() } else { format!("{cur}{sep}{item}") };
        if measure_plain(&joined, size).width <= w {
            cur = joined;
            continue;
        }
        if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        let mut wrapped = lines(item, size, w);
        cur = wrapped.pop().unwrap_or_default();
        out.extend(wrapped);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Game {
    pub(super) fn journal_open(&self) -> bool {
        self.journal.is_open()
    }

    /// Screen position of a journal tab ("quests" / "bestiary") for automated play.
    pub(super) fn journal_tab_pos(&self, name: &str) -> Option<Vec2> {
        let t = JournalTab::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(name))?;
        tab_rects(rect()).into_iter().find(|(x, _)| *x == t).map(|(_, r)| r.center())
    }

    /// For `status()`: `closed`, or the open page with what it shows: `quests:SEL:ID`,
    /// `bestiary:SEL:ID[:sketch=WxH]`, `dialogs:scroll=N/MAX`, `people:N:faces=F`,
    /// `rolls:scroll=N/MAX`.
    pub(super) fn journal_status(&self) -> String {
        let j = &self.journal;
        if !j.open {
            return "closed".into();
        }
        match j.tab {
            JournalTab::Quests => {
                let entries = self.journal_entries();
                let rows = Self::quest_rows(&entries);
                let id = rows.get(j.sel).and_then(|&i| entries[i].0.clone()).unwrap_or_else(|| "-".into());
                format!("quests:{}:{id}", j.sel)
            }
            JournalTab::Bestiary => {
                let entries = self.bestiary_entries();
                let sel = j.best_sel.min(entries.len().saturating_sub(1));
                let Some((id, ..)) = entries.get(sel) else { return "bestiary:-".into() };
                let sketch = self.project.db.character(id).and_then(|d| {
                    let s = j.sketches.borrow();
                    s.get(&Self::sketch_key(id, &d.appearance)).and_then(|s| s.as_ref().map(|s| format!(":sketch={}x{}", s.size.x, s.size.y)))
                });
                format!("bestiary:{sel}:{id}{}", sketch.unwrap_or_default())
            }
            JournalTab::Dialogs => format!("dialogs:scroll={}/{}", j.log_scroll, j.log_max.get()),
            JournalTab::People => {
                let faces = self.friend_keys().iter().filter(|(k, ..)| j.faces.borrow().get(k).is_some_and(Option::is_some)).count();
                format!("people:{}:faces={faces}", self.friend_keys().len())
            }
            JournalTab::Rolls => format!("rolls:scroll={}/{}", j.log_scroll, j.log_max.get()),
        }
    }

    /// Bestiary entries: (definition id, name, defeated), by name.
    fn bestiary_entries(&self) -> Vec<(String, String, u32)> {
        let mut v: Vec<(String, String, u32)> = self
            .world
            .story.bestiary
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(id, n)| (id.clone(), self.project.db.character(id).map_or(id.clone(), |d| d.name.clone()), *n))
            .collect();
        v.sort_by_key(|a| a.1.to_lowercase());
        v
    }

    /// For `status()`: definition id x defeated.
    pub(super) fn bestiary_status(&self) -> Vec<String> {
        self.world.story.bestiary.iter().map(|(id, n)| format!("{id}x{n}")).collect()
    }

    /// Runs a "Quest" action and tells the player what changed. Returns what the quest editor
    /// describes to follow (the steps' actions, the rewards), to run right after it, as `subject`'s (who set it off).
    pub(super) fn quest_changed(&mut self, quest: &str, op: QuestOp, stage: u32, subject: Option<crate::character::Who>) -> Vec<(crate::events::Action, super::ActionCtx)> {
        let before = self.world.quest(quest).map(|p| (p.stage, p.status));
        let Some(change) = self.world.apply_quest(quest, op, stage) else { return Vec::new() };
        // Its objects on this map appear (started) or stay hidden.
        self.apply_quest_objects();
        let title = self.project.db.quest(quest).map_or(quest.to_string(), |d| d.title.clone());
        let msg = match change {
            QuestChange::Started => format!("New quest: {title}  (J: journal)"),
            QuestChange::Updated => format!("Quest updated: {title}"),
            QuestChange::Completed => format!("Quest completed: {title}"),
            QuestChange::Failed => format!("Quest failed: {title}"),
            QuestChange::Cancelled => format!("Quest cancelled: {title}"),
        };
        self.ui.toast(msg);
        self.audio.play(&self.project.config.sfx.pickup);
        self.journal.focus = Some(quest.to_string());
        if change == QuestChange::Completed {
            let xp = self.project.db.quest(quest).map_or(0, |d| d.xp);
            self.give_xp(xp as i64);
        }
        self.quest_follow_up(quest, before, subject)
    }

    /// "Reward: 25 Coin, 80 XP" for the journal ("" = none).
    fn reward_text(&self, d: &crate::quest::QuestDef) -> String {
        let mut parts: Vec<String> = d
            .rewards
            .items
            .iter()
            .filter(|i| i.count > 0)
            .map(|i| {
                let name = self.project.db.item(&i.item).map_or(i.item.clone(), |it| it.name.clone());
                if i.count == 1 { name } else { format!("{} {name}", i.count) }
            })
            .collect();
        if d.xp > 0 && self.project.config.progression.enabled {
            parts.push(format!("{} XP", d.xp));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("Reward: {}", parts.join(", "))
        }
    }

    /// Journal rows: headers and quests (active newest first, then finished ones).
    fn journal_entries(&self) -> Vec<Entry> {
        let mut quests: Vec<(&String, &crate::quest::QuestProgress)> = self.world.story.quests.iter().collect();
        quests.sort_by_key(|a| std::cmp::Reverse(a.1.order));
        let title = |id: &str| self.project.db.quest(id).map_or(id.to_string(), |d| d.title.clone());
        let mut out = Vec::new();
        for (head, active) in [("Active", true), ("Finished", false)] {
            let list: Vec<_> = quests.iter().filter(|(_, p)| (p.status == QuestStatus::Active) == active).collect();
            if list.is_empty() {
                continue;
            }
            out.push((None, head.to_string()));
            for (id, _) in list {
                out.push((Some(id.to_string()), title(id)));
            }
        }
        out
    }

    fn quest_rows(entries: &[Entry]) -> Vec<usize> {
        entries.iter().enumerate().filter(|(_, e)| e.0.is_some()).map(|(i, _)| i).collect()
    }

    /// Handles J and the open journal. Returns (key consumed, mouse consumed).
    pub(super) fn update_journal(&mut self, allow: bool, key_consumed: bool) -> (bool, bool) {
        if !allow {
            return (false, false);
        }
        if !self.journal.open {
            if !key_consumed && input::act_pressed(Act::Journal) {
                if !self.menu_allowed("journal") {
                    return (true, false);
                }
                self.journal.open = true;
                self.journal.tab = JournalTab::Quests;
                self.journal.log_scroll = 0;
                let entries = self.journal_entries();
                let rows = Self::quest_rows(&entries);
                let focus = self.journal.focus.take();
                self.journal.sel = focus.and_then(|f| rows.iter().position(|&i| entries[i].0.as_deref() == Some(f.as_str()))).unwrap_or(0);
                return (true, false);
            }
            return (false, false);
        }
        let r = rect();
        let m = input::mouse_pos();
        let close = close_rect(r);
        if input::any_act_pressed(&[Act::Journal, Act::Cancel]) || (input::mouse_pressed(MouseButton::Left) && close.contains(m)) {
            self.journal.open = false;
            return (true, true);
        }
        // Switching tabs (the dialog log opens at the newest line).
        let before = self.journal.tab;
        if input::any_act_pressed(&[Act::NextTab, Act::Right]) {
            self.journal.tab = self.journal.tab.step(1);
        } else if input::any_act_pressed(&[Act::PrevTab, Act::Left]) {
            self.journal.tab = self.journal.tab.step(-1);
        }
        if input::mouse_pressed(MouseButton::Left) {
            if let Some((t, _)) = tab_rects(r).into_iter().find(|(_, tr)| tr.contains(m)) {
                self.journal.tab = t;
            }
        }
        if self.journal.tab != before {
            self.journal.log_scroll = 0;
            return (true, true);
        }
        if matches!(self.journal.tab, JournalTab::Dialogs | JournalTab::Rolls) {
            let len = if self.journal.tab == JournalTab::Rolls { self.world.dice.rolls.len() } else { self.world.story.dialog_log.len() };
            let max = self.journal.log_max.get().min(len.saturating_sub(1));
            let s = &mut self.journal.log_scroll;
            let wheel = input::wheel();
            if input::act_pressed(Act::Up) || wheel > 0.0 {
                *s += 1;
            }
            if input::act_pressed(Act::Down) || wheel < 0.0 {
                *s = s.saturating_sub(1);
            }
            if input::pressed(KeyCode::PageUp) {
                *s += 10;
            }
            if input::pressed(KeyCode::PageDown) {
                *s = s.saturating_sub(10);
            }
            if input::pressed(KeyCode::Home) {
                *s = max;
            }
            if input::pressed(KeyCode::End) {
                *s = 0;
            }
            *s = (*s).min(max);
            return (true, true);
        }
        if self.journal.tab == JournalTab::Bestiary {
            let n = self.bestiary_entries().len();
            if input::act_pressed(Act::Down) {
                self.journal.best_sel = (self.journal.best_sel + 1).min(n.saturating_sub(1));
            }
            if input::act_pressed(Act::Up) {
                self.journal.best_sel = self.journal.best_sel.saturating_sub(1);
            }
            if input::mouse_pressed(MouseButton::Left) {
                if let Some(k) = (0..n).find(|&k| Self::entry_rect(r, k).contains(m)) {
                    self.journal.best_sel = k;
                }
            }
            return (true, true);
        }
        let entries = self.journal_entries();
        let rows = Self::quest_rows(&entries);
        if input::act_pressed(Act::Down) {
            self.journal.sel = (self.journal.sel + 1).min(rows.len().saturating_sub(1));
        }
        if input::act_pressed(Act::Up) {
            self.journal.sel = self.journal.sel.saturating_sub(1);
        }
        if input::mouse_pressed(MouseButton::Left) {
            for (k, &i) in rows.iter().enumerate() {
                if Self::entry_rect(r, i).contains(m) {
                    self.journal.sel = k;
                }
            }
        }
        (true, true)
    }

    /// A row of the list at the left.
    fn entry_rect(r: Rect, i: usize) -> Rect {
        Rect::new(r.x + LIST_X, r.y + TOP + i as f32 * ROW, LIST_W, ROW - 2.0)
    }

    /// Whether a list row still lies on the page.
    fn row_fits(r: Rect, er: Rect) -> bool {
        er.bottom() <= r.bottom() - BOTTOM
    }

    /// The sheet: its shadow, the parchment with a worn edge and a double rule, the title, the
    /// pages' names (the open one in red ink, underlined), the close mark and the hint line.
    fn draw_journal_sheet(&self, r: Rect, inks: Inks) {
        let look = parchment::look();
        for k in 1..=4 {
            let k = k as f32 * 2.0;
            draw_rectangle(r.x - k + 4.0, r.y - k + 6.0, r.w + 2.0 * k, r.h + 2.0 * k, Color::new(0.0, 0.0, 0.0, 0.07));
        }
        parchment::draw_paper(&look, r, r.point(), parchment::paper_repeat(&look));
        parchment::worn_edge(r, inks, 18.0);
        draw_rectangle_lines(r.x + 12.0, r.y + 12.0, r.w - 24.0, r.h - 24.0, 1.6, inks.ink);
        draw_rectangle_lines(r.x + 16.0, r.y + 16.0, r.w - 32.0, r.h - 32.0, 0.8, inks.ink);
        let m = input::mouse_pos();
        let h = heading(r);
        letter(&h.title, r.x + LIST_X + 8.0, r.y + 54.0, h.title_size, inks.ink);
        for (t, hit, x, label) in &h.tabs {
            let on = self.journal.tab == *t;
            let col = if on { inks.red } else { inks.ink };
            let w = letter(label, *x, r.y + 52.0, h.tab_size, col);
            if on {
                rule(*x, *x + w, r.y + 57.0, 1.4, inks.red);
            } else if hit.contains(m) {
                rule(*x, *x + w, r.y + 57.0, 0.8, alpha(inks.ink, 0.5));
            }
        }
        rule(r.x + 28.0, r.right() - 28.0, r.y + 66.0, 0.9, inks.ink);
        // The close mark: a cross in ink (red under the pointer).
        let c = close_rect(r);
        let col = if c.contains(m) { inks.red } else { inks.ink };
        draw_line(c.x + 5.0, c.y + 5.0, c.right() - 5.0, c.bottom() - 5.0, 2.0, col);
        draw_line(c.right() - 5.0, c.y + 5.0, c.x + 5.0, c.bottom() - 5.0, 2.0, col);
        let hint = if matches!(self.journal.tab, JournalTab::Dialogs | JournalTab::Rolls) {
            "{key:up}/{key:down}, wheel, PgUp/PgDn, Home/End: scroll   {key:next_tab}: next tab   {key:journal} / {key:cancel}: close"
        } else {
            "{key:up}/{key:down} or click: select   {key:next_tab}: next tab   {key:journal} / {key:cancel}: close"
        };
        super::hints::draw_hint_in(hint, r.x + LIST_X + 4.0, r.bottom() - 26.0, 15.0, r.w - 2.0 * LIST_X - 8.0, alpha(inks.ink, 0.7));
    }

    pub(super) fn draw_journal(&self) {
        if !self.journal.open {
            return;
        }
        let _font = role(Role::Map);
        let r = rect();
        let inks = inks();
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        self.draw_journal_sheet(r, inks);
        match self.journal.tab {
            JournalTab::Bestiary => self.draw_bestiary(r, inks),
            JournalTab::Dialogs => self.draw_dialog_log(r, inks),
            JournalTab::People => self.draw_people(r, inks),
            JournalTab::Rolls => {
                let max = self.draw_roll_log(r, self.journal.log_scroll, inks);
                self.journal.log_max.set(max);
            }
            JournalTab::Quests => self.draw_quests(r, inks),
        }
    }

    /// The Quests page: the quests at the left under *Active* and *Finished*, the chosen one's
    /// title, giver, description, reward and objectives at the right.
    fn draw_quests(&self, r: Rect, inks: Inks) {
        let m = input::mouse_pos();
        let entries = self.journal_entries();
        if entries.is_empty() {
            Self::draw_empty_page("No quests yet. Talk to people - someone may need your help.", r, inks);
            return;
        }
        rule_v(r.x + PAGE_X - 18.0, r.y + TOP, r.bottom() - BOTTOM, 0.8, alpha(inks.ink, 0.8));
        let rows = Self::quest_rows(&entries);
        let sel = rows.get(self.journal.sel).copied();
        let faded = alpha(inks.ink, 0.55);
        for (i, (id, label)) in entries.iter().enumerate() {
            let er = Self::entry_rect(r, i);
            if !Self::row_fits(r, er) {
                break;
            }
            match id {
                None => {
                    let t = crate::lang::tr_ui(label);
                    let w = letter(&t, er.x + 2.0, er.y + 20.0, SMALL, alpha(inks.ink, 0.75));
                    rule(er.x + w + 10.0, er.right(), er.y + 15.0, 0.6, alpha(inks.ink, 0.4));
                }
                Some(qid) => {
                    let on = sel == Some(i);
                    list_row(er, on, er.contains(m), inks);
                    let col = match self.world.quest(qid).map(|q| q.status) {
                        Some(QuestStatus::Completed) => faded,
                        Some(QuestStatus::Failed | QuestStatus::Cancelled) => inks.red,
                        _ => inks.ink,
                    };
                    letter(&fit_plain(label, NAME, er.w - 20.0), er.x + 16.0, er.y + 21.0, NAME, col);
                }
            }
        }

        // Details of the selected quest.
        let Some(qid) = sel.and_then(|i| entries[i].0.clone()) else { return };
        let Some(p) = self.world.quest(&qid) else { return };
        let def = self.project.db.quest(&qid);
        let x = r.x + PAGE_X;
        let w = r.right() - RIGHT - x;
        let bottom = r.bottom() - BOTTOM;
        let title = def.map_or(qid.clone(), |d| d.title.clone());
        let tag = match p.status {
            QuestStatus::Active => None,
            QuestStatus::Completed => Some(("COMPLETED", faded)),
            QuestStatus::Failed => Some(("FAILED", inks.red)),
            QuestStatus::Cancelled => Some(("CANCELLED", inks.red)),
        };
        let tag_w = tag.map_or(0.0, |(t, _)| measure_plain(&crate::lang::tr_ui(t), SMALL).width + 12.0);
        let size = fit_size(&title, 30.0, w - tag_w, 18.0);
        let mut y = r.y + TOP + 26.0;
        letter(&title, x, y, size, inks.ink);
        if let Some((t, c)) = tag {
            let t = crate::lang::tr_ui(t);
            letter(&t, x + w - measure_plain(&t, SMALL).width, y, SMALL, c);
        }
        y += 6.0;
        if let Some(d) = def {
            // Who gave it (quests described in the quest editor).
            let giver = if d.giver_name.trim().is_empty() { self.project.db.character(&d.giver).map(|c| c.name.clone()) } else { Some(d.giver_name.clone()) };
            if let Some(giver) = giver.filter(|_| d.has_giver()) {
                y += 20.0;
                draw_text(format!("From {}", crate::lang::tr(&giver)), x, y, SMALL, alpha(inks.ink, 0.75));
            }
            // Why it can't be finished any more.
            if p.status == QuestStatus::Cancelled && !p.died.is_empty() {
                y += 4.0;
                for line in lines(&crate::lang::tr_ui("{} is dead. The quest is cancelled.").replacen("{}", &crate::lang::tr(&p.died), 1), TEXT, w) {
                    y += line_step(&line, TEXT, 20.0);
                    letter(&line, x, y, TEXT, inks.red);
                }
            }
            y += 6.0;
            for line in lines(&self.world.expand_text(&d.description), TEXT, w) {
                y += line_step(&line, TEXT, 20.0);
                if y > bottom {
                    return;
                }
                letter(&line, x, y, TEXT, inks.ink);
            }
            let reward = self.reward_text(d);
            if !reward.is_empty() {
                y += 4.0;
                for line in lines(&crate::lang::tr_ui(&reward), TEXT, w) {
                    y += line_step(&line, TEXT, 20.0);
                    if y > bottom {
                        return;
                    }
                    letter(&line, x, y, TEXT, inks.red);
                }
            }
        }
        y += 28.0;
        if y > bottom {
            return;
        }
        let head = crate::lang::tr_ui("Objectives");
        let hw = letter(&head, x, y, SMALL, alpha(inks.ink, 0.75));
        rule(x + hw + 10.0, x + w, y - 5.0, 0.6, alpha(inks.ink, 0.4));
        y += 4.0;
        let stages = def.map_or(&[][..], |d| d.stages.as_slice());
        let finished = p.status != QuestStatus::Active;
        // Reached stages: earlier ones are done, the current one is open (all done once completed).
        let shown = (p.stage as usize + 1).min(stages.len());
        for (k, s) in stages.iter().take(shown).enumerate() {
            let done = k < p.stage as usize || p.status == QuestStatus::Completed;
            let (col, mark) = if done {
                (faded, 1)
            } else if finished {
                (inks.red, 2)
            } else {
                (inks.ink, 0)
            };
            for (n, line) in lines(&self.world.expand_text(s), TEXT, w - 26.0).iter().enumerate() {
                y += line_step(line, TEXT, 20.0);
                if y > bottom {
                    return;
                }
                if n == 0 {
                    // A small ruled box: ticked when done, crossed when failed.
                    let b = Rect::new((x + 2.0).round(), (y - 11.0).round(), 11.0, 11.0);
                    draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.6, col);
                    match mark {
                        1 => {
                            draw_line(b.x + 2.0, b.y + 6.0, b.x + 4.5, b.bottom() - 1.5, 1.6, col);
                            draw_line(b.x + 4.5, b.bottom() - 1.5, b.right() + 2.0, b.y - 2.0, 1.6, col);
                        }
                        2 => {
                            draw_line(b.x + 2.0, b.y + 2.0, b.right() - 2.0, b.bottom() - 2.0, 1.4, col);
                            draw_line(b.right() - 2.0, b.y + 2.0, b.x + 2.0, b.bottom() - 2.0, 1.4, col);
                        }
                        _ => {}
                    }
                }
                letter(line, x + 24.0, y, TEXT, col);
            }
            y += 4.0;
        }
    }

    /// The key a creature's sketch is kept under: its id and its look.
    fn sketch_key(id: &str, a: &Appearance) -> String {
        format!("{id}|{a:?}")
    }

    /// A creature's sketch: made the first time it is shown, then kept.
    fn bestiary_sketch(&self, id: &str, d: &crate::defs::CharacterDef) -> std::cell::Ref<'_, Option<SketchTex>> {
        let key = Self::sketch_key(id, &d.appearance);
        if !self.journal.sketches.borrow().contains_key(&key) {
            let gear = self.character_gear(&d.equipment, "", None);
            let made = sketch::make(&self.assets.models, &self.project.db, &d.appearance, &gear, self.look_size(&d.appearance), sketch::ROOM).map(|s| {
                let tex = Texture2D::from_image(&s.ink.image());
                tex.set_filter(FilterMode::Linear);
                SketchTex { tex, size: vec2(s.ink.w as f32, s.ink.h as f32) }
            });
            if made.is_none() {
                crate::say!(Game, "the bestiary has no sketch of {id}: its model isn't loaded");
            }
            self.journal.sketches.borrow_mut().insert(key.clone(), made);
        }
        std::cell::Ref::map(self.journal.sketches.borrow(), |s| s.get(&key).unwrap_or(&None))
    }

    /// The bestiary tab: the defeated kinds of characters at the left, the chosen one's page at
    /// the right: its name and description, its sketch in a frame beside a ruled table of its
    /// numbers, its six abilities in a ruled row, its attacks, traits and drops.
    fn draw_bestiary(&self, r: Rect, inks: Inks) {
        let m = input::mouse_pos();
        let entries = self.bestiary_entries();
        if entries.is_empty() {
            Self::draw_empty_page("No creatures yet. Every kind you defeat is described here.", r, inks);
            return;
        }
        rule_v(r.x + PAGE_X - 18.0, r.y + TOP, r.bottom() - BOTTOM, 0.8, alpha(inks.ink, 0.8));
        let sel = self.journal.best_sel.min(entries.len() - 1);
        for (k, (_, name, n)) in entries.iter().enumerate() {
            let er = Self::entry_rect(r, k);
            if !Self::row_fits(r, er) {
                break;
            }
            list_row(er, k == sel, er.contains(m), inks);
            let count = format!("×{n}");
            let cw = measure_plain(&count, SMALL).width;
            letter(&count, er.right() - cw - 4.0, er.y + 20.0, SMALL, alpha(inks.ink, 0.8));
            letter(&fit_plain(name, NAME, er.w - cw - 28.0), er.x + 16.0, er.y + 21.0, NAME, inks.ink);
        }

        let (id, name, n) = &entries[sel];
        let Some(d) = self.project.db.character(id) else { return };
        let db = &self.project.db;
        let x = r.x + PAGE_X;
        let right = r.right() - RIGHT;
        let w = right - x;
        let bottom = r.bottom() - BOTTOM;
        // The name, large, and its description (at most three lines).
        let mut y = r.y + TOP + 24.0;
        letter(name, x, y, fit_size(name, 32.0, w, 18.0), inks.ink);
        y += 4.0;
        if !d.description.is_empty() {
            let desc = lines(&self.world.expand_text(&d.description), SMALL + 1.0, w);
            for (k, line) in desc.iter().take(3).enumerate() {
                y += 18.0;
                let line = if k == 2 && desc.len() > 3 { fit_plain(&format!("{line} {}", desc[3]), SMALL + 1.0, w) } else { line.clone() };
                letter(&line, x, y, SMALL + 1.0, alpha(inks.ink, 0.85));
            }
        }
        // The sketch in its frame, its feet on a ground line.
        let fr = Rect::new(x, y + 10.0, sketch::ROOM.x + 14.0, sketch::ROOM.y + 14.0);
        frame(fr, inks);
        let room = Rect::new(fr.x + 7.0, fr.y + 7.0, sketch::ROOM.x, sketch::ROOM.y);
        if let Some(s) = self.bestiary_sketch(id, d).as_ref() {
            let (at, k) = sketch::fit(s.size, room, 0.0);
            // (The ground under its nearest foot: the drawing's bottom, its clear room above it.)
            let ground = at.y + (s.size.y - sketch::PAD as f32 + 1.0) * k;
            if ground > room.y && ground < room.bottom() + 2.0 {
                let (gx0, gx1) = ((at.x - 10.0).max(room.x + 4.0), (at.right() + 10.0).min(room.right() - 4.0));
                let mut gx = gx0;
                while gx < gx1 {
                    rule(gx, (gx + 7.0).min(gx1), ground.min(room.bottom() - 1.0), 0.8, alpha(inks.ink, 0.45));
                    gx += 12.0;
                }
            }
            draw_texture_ex(&s.tex, at.x.round(), at.y.round(), inks.ink, DrawTextureParams { dest_size: Some(at.size()), ..Default::default() });
        }

        // The numbers as a ruled table beside the frame.
        let tr = |s: &str| crate::lang::tr_ui(s).into_owned();
        let mut rows: Vec<(String, String)> = Vec::new();
        // An SRD stat block: what fights use (a combatant without one fights as a commoner).
        let commoner = (d.stats.is_none() && d.combatant).then(crate::srd::commoner);
        if let Some(b) = d.stats.as_ref().or(commoner.as_ref()) {
            let xp = (self.progression_on() && b.xp > 0).then_some(b.xp);
            rows.push((tr("Armor class"), b.ac.to_string()));
            let hp = if d.combatant { b.hp } else { 0 };
            rows.push((tr("Hit points"), if b.hit_dice.is_empty() { hp.to_string() } else { format!("{hp} ({})", b.hit_dice) }));
            let mut speed = vec![crate::lang::feet(b.speed_ft as f32)];
            for (word, ft) in [("fly", b.speeds.fly), ("swim", b.speeds.swim), ("climb", b.speeds.climb), ("burrow", b.speeds.burrow)] {
                if ft > 0 {
                    speed.push(format!("{} {}", tr(word), crate::lang::feet(ft as f32)));
                }
            }
            rows.push((tr("Speed"), speed.join(", ")));
            rows.push((tr("Challenge"), match xp {
                Some(xp) => format!("{} ({xp} XP)", b.cr),
                None => b.cr.clone(),
            }));
            rows.push((tr("Size"), tr(b.size.name())));
            rows.push((tr("Alignment"), b.alignment.shown()));
        }
        rows.push((tr("Defeated"), n.to_string()));
        Self::ruled_table(Rect::new(fr.right() + 16.0, fr.y, table_w(), fr.h), &rows, inks);
        y = fr.bottom();

        // The abilities in a ruled row.
        if let Some(b) = &d.stats {
            let (y0, y1) = (y + 10.0, y + 50.0);
            if y1 > bottom {
                return;
            }
            rule(x, right, y0, 1.4, inks.ink);
            rule(x, right, y1, 1.4, inks.ink);
            let cw = w / 6.0;
            for (k, a) in crate::srd::abilities::Ability::ALL.iter().enumerate() {
                let score = b.abilities.0[k];
                let cx = x + cw * (k as f32 + 0.5);
                let head = a.shown();
                let head = head.as_str();
                letter(head, cx - measure_plain(head, SMALL - 1.0).width / 2.0, y0 + 16.0, SMALL - 1.0, alpha(inks.ink, 0.8));
                let v = format!("{score} ({})", crate::srd::abilities::signed(crate::srd::abilities::modifier(score) as i64));
                letter(&v, cx - measure_plain(&v, TEXT - 1.0).width / 2.0, y0 + 34.0, TEXT - 1.0, inks.ink);
                if k > 0 {
                    rule_v(x + cw * k as f32, y0 + 5.0, y1 - 5.0, 0.6, alpha(inks.ink, 0.5));
                }
            }
            y = y1;
        }

        // Attacks, traits and drops, each a label and its text.
        let mut attacks: Vec<String> = Vec::new();
        for a in d.stats.iter().flat_map(|b| &b.attacks) {
            let mut t = format!("{} {:+}", a.name, a.bonus);
            if !a.dice.is_empty() {
                t.push_str(&format!(", {}", a.dice));
            }
            if let Some(dt) = a.damage_type {
                t.push(' ');
                t.push_str(&tr(dt.id()));
            }
            for e in &a.extra {
                t.push_str(&format!(" + {}", e.dice));
                if let Some(dt) = e.damage_type {
                    t.push_str(&format!(" {}", tr(dt.id())));
                }
            }
            attacks.push(t);
        }
        if let Some((wn, Some(wd))) = d.equipment.item(crate::defs::EquipSlot::Weapon).and_then(|i| db.item(i)).map(|i| (i.name.clone(), i.weapon.clone())) {
            attacks.push(format!("{} {wn} ({})", tr("Weapon"), wd.damage_dice()));
        }
        // Its traits by name (the SRD's: Pack Tactics, Regeneration…).
        let traits: Vec<&str> = d.stats.iter().flat_map(|b| &b.features).filter(|f| f.kind == crate::srd::FeatureKind::Trait && !d.stats.iter().flat_map(|b| &b.auras).any(|a| a.does.name == f.name)).map(|f| f.name.as_str()).collect();
        // What is around it by itself: a burst when it dies, an aura, a stench.
        let auras: Vec<String> = d.stats.iter().flat_map(|b| &b.auras).map(aura_line).collect();
        let drops: Vec<String> = d
            .loot
            .iter()
            .map(|l| {
                let item = db.item(&l.item).map_or(l.item.clone(), |i| i.name.clone());
                let n = if l.max > 1 { format!(" {}-{}", l.min.max(1), l.max) } else { String::new() };
                format!("{item}{n} ({}%)", l.chance.round())
            })
            .collect();
        let traits: Vec<String> = traits.iter().map(|t| t.to_string()).collect();
        let sections: Vec<(String, Vec<String>, &str)> = [("Attacks", attacks, "  ·  "), ("Traits", traits, ", "), ("Around it", auras, "  ·  "), ("Drops", drops, ", ")].into_iter().filter(|(_, t, _)| !t.is_empty()).map(|(l, t, sep)| (tr(l), t, sep)).collect();
        let lw = sections.iter().map(|(l, ..)| measure_plain(l, SMALL + 1.0).width).fold(0.0, f32::max) + 12.0;
        y += 6.0;
        for (label, items, sep) in &sections {
            let ls = item_lines(items, sep, SMALL + 1.0, w - lw);
            for (k, line) in ls.iter().enumerate() {
                y += line_step(line, SMALL + 1.0, 18.0);
                if y > bottom {
                    return;
                }
                if k == 0 {
                    letter(label, x, y, SMALL + 1.0, inks.red);
                }
                letter(line, x + lw, y, SMALL + 1.0, inks.ink);
            }
            y += 3.0;
        }
    }

    /// A ruled table in `r`: a label at the left and its value at the right per row, a strong
    /// rule above and below, fine ones between. A value too wide is lettered smaller.
    fn ruled_table(r: Rect, rows: &[(String, String)], inks: Inks) {
        if rows.is_empty() {
            return;
        }
        let rh = r.h / rows.len() as f32;
        let size = SMALL + 1.0;
        for (k, (label, value)) in rows.iter().enumerate() {
            let y = r.y + rh * k as f32;
            let base = y + rh / 2.0 + size * 0.32;
            let lw = letter(&fit_plain(label, size, r.w * 0.62), r.x + 6.0, base, size, alpha(inks.ink, 0.85));
            let room = r.w - lw - 20.0;
            let vs = fit_size(value, size, room, 11.0);
            let v = fit_plain(value, vs, room);
            letter(&v, r.right() - 6.0 - measure_plain(&v, vs).width, base, vs, inks.ink);
            if k > 0 {
                rule(r.x, r.right(), y, 0.6, alpha(inks.ink, 0.55));
            }
        }
        rule(r.x, r.right(), r.y, 1.4, inks.ink);
        rule(r.x, r.right(), r.bottom(), 1.4, inks.ink);
    }

    /// The characters the player is friends with: (name as shown, points 0..100), friendliest
    /// first.
    pub(super) fn friends(&self) -> Vec<(String, i64)> {
        self.friend_keys().into_iter().map(|(_, n, p)| (n, p)).collect()
    }

    /// [`Self::friends`] with each one's name on the map (the variable's: `tomas`).
    fn friend_keys(&self) -> Vec<(String, String, i64)> {
        let mut v: Vec<(String, String, i64)> = self.world.story.vars.iter().filter_map(|(k, &p)| k.strip_prefix(FRIEND_PREFIX).filter(|n| !n.is_empty()).map(|n| (n.to_string(), display_name(n), p.clamp(0, 100)))).collect();
        v.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        v
    }

    /// `friends=` for `status`: name:points.
    pub(super) fn friends_status(&self) -> Vec<String> {
        self.friends().into_iter().map(|(n, p)| format!("{n}:{p}")).collect()
    }

    /// How the people named `names` look: placed characters of that name on this map, then on
    /// the project's other maps (read once, while the People page is first shown).
    fn find_faces(&self, names: &[String]) -> HashMap<String, Appearance> {
        let mut out: HashMap<String, Appearance> = HashMap::new();
        for e in &self.loaded.entities {
            if e.kind == crate::entity::EntityKind::Character && names.contains(&e.name) && !out.contains_key(&e.name) {
                out.insert(e.name.clone(), e.person.appearance.clone());
            }
        }
        for map in self.project.list_maps() {
            if names.iter().all(|n| out.contains_key(n)) {
                break;
            }
            if map == self.loaded.map.name {
                continue;
            }
            let Ok(m) = crate::map::io::load(&self.project.map_path(&map)) else { continue };
            for e in m.entities {
                if e.kind == crate::entity::EntityKind::Character && names.contains(&e.name) && !out.contains_key(&e.name) {
                    let look = e.appearance.clone().or_else(|| self.project.db.character(&e.def).map(|d| d.appearance.clone()));
                    if let Some(a) = look.filter(|a| a.has_look()) {
                        out.insert(e.name.clone(), a);
                    }
                }
            }
        }
        out
    }

    /// The People page: two columns of names, each with a framed portrait and ten hearts (10
    /// points a heart) in red ink.
    fn draw_people(&self, r: Rect, inks: Inks) {
        // (Names in the current language: "elder" is the elder's character name "Elder".)
        let friends: Vec<(String, String, i64)> = self.friend_keys().into_iter().map(|(k, n, p)| (k, crate::lang::tr(&n), p)).collect();
        if friends.is_empty() {
            Self::draw_empty_page("No friends yet. Talk to people, help them, bring them gifts they like.", r, inks);
            return;
        }
        // (Looked for once per friend: a new friend is looked for when first shown.)
        let unknown: Vec<String> = friends.iter().map(|(k, ..)| k.clone()).filter(|k| !self.journal.faces.borrow().contains_key(k)).collect();
        if !unknown.is_empty() {
            let mut found = self.find_faces(&unknown);
            let mut faces = self.journal.faces.borrow_mut();
            for k in unknown {
                let a = found.remove(&k);
                faces.insert(k, a);
            }
        }
        let faces = self.journal.faces.borrow();
        let row_h = 36.0;
        let (x0, x1) = (r.x + LIST_X + 4.0, r.right() - RIGHT);
        let col_w = (x1 - x0 - 30.0) / 2.0;
        let top = r.y + TOP + 2.0;
        let rows = ((r.bottom() - BOTTOM - top) / row_h).floor().max(1.0) as usize;
        let (heart, gap) = (14.0, 3.0);
        rule_v(x0 + col_w + 15.0, top, top + rows.min(friends.len()) as f32 * row_h, 0.8, alpha(inks.ink, 0.5));
        for (k, (key, name, points)) in friends.iter().enumerate().take(rows * 2) {
            let (col, row) = (k / rows, k % rows);
            let x = x0 + col as f32 * (col_w + 30.0);
            let y = top + row as f32 * row_h;
            // The portrait, framed (its colours tinted toward the ink, as a drawing in sepia).
            let pr = Rect::new(x, y + 2.0, 30.0, 30.0);
            draw_rectangle(pr.x, pr.y, pr.w, pr.h, alpha(inks.paper, 0.6));
            match faces.get(key).and_then(Option::as_ref).and_then(|a| self.model_bust(a)) {
                Some(cell) => {
                    let tint = Color::new(0.55 + inks.paper.r * 0.4, 0.5 + inks.paper.g * 0.4, 0.42 + inks.paper.b * 0.4, 1.0);
                    self.assets.models.draw_in(&cell, Rect::new(pr.x + 2.0, pr.y + 2.0, pr.w - 4.0, pr.h - 4.0), tint);
                }
                None => {
                    // No one to show: the name's first letter, as a monogram.
                    let initial: String = name.chars().take(1).collect();
                    let iw = measure_plain(&initial, 20.0).width;
                    letter(&initial, pr.x + (pr.w - iw) / 2.0, pr.y + 22.0, 20.0, alpha(inks.ink, 0.7));
                }
            }
            draw_rectangle_lines(pr.x, pr.y, pr.w, pr.h, 1.2, inks.ink);
            let hx = x + col_w - 10.0 * (heart + gap);
            letter(&fit_plain(name, NAME, hx - x - 48.0), x + 40.0, y + 23.0, NAME, inks.ink);
            let empty = alpha(inks.ink, 0.2);
            for h in 0..10 {
                let at = hx + h as f32 * (heart + gap);
                let filled = points - h * 10;
                super::combat::draw_heart(at, y + 10.0, heart, if filled >= 5 { inks.red } else { empty });
                if (5..10).contains(&filled) {
                    // (A half heart: its right half paper again, then faint like an empty one.)
                    super::combat::draw_heart_right_half(at, y + 10.0, heart, Color { a: 1.0, ..inks.paper });
                    super::combat::draw_heart_right_half(at, y + 10.0, heart, empty);
                }
            }
            rule(x + 40.0, x + col_w, y + row_h - 2.0, 0.5, alpha(inks.ink, 0.25));
        }
    }

    /// The dialog log tab: who said what, newest at the bottom, from the scroll position up.
    fn draw_dialog_log(&self, r: Rect, inks: Inks) {
        let log = &self.world.story.dialog_log;
        if log.is_empty() {
            Self::draw_empty_page("Nothing said yet. Conversations you have are kept here.", r, inks);
            return;
        }
        let (top, bottom) = (r.y + TOP, r.bottom() - BOTTOM - 18.0);
        let x = r.x + LIST_X + 8.0;
        let w = r.right() - RIGHT - 24.0 - x;
        let newest = log.len() - 1 - self.journal.log_scroll.min(log.len() - 1);
        // An entry's wrapped lines and height; only entries near the view are wrapped.
        let layout = |k: usize| {
            let line = &log[k];
            let lines = lines(&line.text, TEXT, w - 24.0);
            let head = if line.speaker.is_empty() { 0.0 } else { 21.0 };
            let h = head + lines.len() as f32 * 20.0 + 9.0;
            (k, lines, h)
        };
        let avail = bottom - top;
        // How far up scrolling is useful: until the oldest entries fill the page from the top.
        let mut fit = 0.0;
        let mut top_last = 0;
        for k in 0..log.len() {
            fit += layout(k).2;
            if fit > avail {
                break;
            }
            top_last = k;
        }
        self.journal.log_max.set(log.len() - 1 - top_last);
        // From the newest shown entry upwards while they fit.
        let mut shown = vec![layout(newest)];
        let mut used = shown[0].2;
        while shown[0].0 > 0 {
            let e = layout(shown[0].0 - 1);
            if used + e.2 > avail {
                break;
            }
            used += e.2;
            shown.insert(0, e);
        }
        // At the oldest entries the page fills from the top (newer ones below).
        let mut y = bottom - used;
        if shown[0].0 == 0 {
            while let Some(last) = shown.last().map(|e| e.0).filter(|&k| k + 1 < log.len()) {
                let e = layout(last + 1);
                if used + e.2 > avail {
                    break;
                }
                used += e.2;
                shown.push(e);
            }
            y = top;
        }
        let last_shown = shown.last().map_or(newest, |e| e.0);
        for (k, lines, h) in &shown {
            let line = &log[*k];
            let mut ly = y + 17.0;
            // The player's answers in red ink, as their marks on the map.
            let col = if line.answer { inks.red } else { inks.ink };
            if !line.speaker.is_empty() {
                letter(&line.speaker, x, ly, NAME, col);
                ly += 21.0;
            }
            for (n, l) in lines.iter().enumerate() {
                if line.answer && n == 0 {
                    letter("»", x + 8.0, ly, TEXT, col);
                }
                letter(l, x + if line.answer { 24.0 } else { 12.0 }, ly, TEXT, if line.answer { col } else { alpha(inks.ink, 0.92) });
                ly += 20.0;
            }
            y += h;
        }
        // Scroll bar: the shown part of the whole log, a ruled line with an inked thumb.
        let (bx, bh) = (r.right() - RIGHT - 6.0, bottom - top);
        rule_v(bx, top, bottom, 0.8, alpha(inks.ink, 0.35));
        let n = log.len() as f32;
        let thumb = (bh * (8.0 / n).min(1.0)).max(18.0);
        let pos = (last_shown as f32 + 1.0) / n; // 1 = at the newest line
        let ty = top + (bh - thumb) * pos;
        draw_rectangle(bx - 2.0, ty, 5.0, thumb, alpha(inks.ink, 0.75));
        let below = log.len() - 1 - last_shown;
        if below > 0 {
            draw_text(&format!("{below} newer line(s) below - Down / End")[..], x, r.bottom() - BOTTOM, SMALL, alpha(inks.ink, 0.7));
        }
    }
}

impl Game {
    /// A journal page's text while it has no entries, wrapped to the page.
    fn draw_empty_page(text: &str, r: Rect, inks: Inks) {
        let t = crate::lang::tr_ui(text);
        for (k, line) in wrap(&t, 20.0, r.w - 2.0 * LIST_X - 20.0).iter().enumerate() {
            letter(line, r.x + LIST_X + 10.0, r.y + TOP + 34.0 + k as f32 * 26.0, 20.0, alpha(inks.ink, 0.85));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text's width in the built-in lettering (IM FELL English Italic) at `size` pixels a line,
    /// from the font's own advances; a character it lacks as the fallbacks draw it at most (a
    /// Chinese or Japanese one a full square, any other six tenths of one).
    fn measure(text: &str, size: f32) -> f32 {
        let face = ttf_parser::Face::parse(super::super::text::LETTERING_FONT, 0).unwrap();
        let em = face.units_per_em() as f32;
        text.chars()
            .map(|c| match face.glyph_index(c).filter(|g| g.0 != 0).and_then(|g| face.glyph_hor_advance(g)) {
                Some(a) => a as f32 / em * size,
                None if super::super::text::breaks_anywhere(c) => size,
                None => size * 0.6,
            })
            .sum()
    }

    /// The journal's lettering fits its places in every built-in language: the pages' names in a
    /// row between the title and the close mark, none on another and none too small; the
    /// bestiary table's labels beside their values, the page's section labels, the roll log's
    /// column heads in their columns.
    #[test]
    fn the_pages_fit_in_every_language() {
        let r = Rect::new(0.0, 0.0, W, H);
        for code in crate::lang::builtin_codes() {
            let ui = crate::lang::builtin_ui(code);
            let tr = |k: &str| ui.get(k).cloned().filter(|v| !v.is_empty()).unwrap_or_else(|| k.to_string());
            let labels = JournalTab::ALL.map(|t| tr(t.label()));
            let h = heading_with(r, tr("Journal"), labels.clone(), &measure);
            assert!(h.title_size >= 22.0, "{code}: the title at {}", h.title_size);
            let title_end = r.x + LIST_X + 8.0 + measure(&h.title, h.title_size);
            let mut prev = title_end;
            for (k, (_, hit, x, label)) in h.tabs.iter().enumerate() {
                let w = measure(label, h.tab_size);
                assert!(*x >= prev + 8.0, "{code}: {label} at {x} overlaps what is before it (ends at {prev})");
                assert!(hit.x <= *x && hit.right() >= x + w, "{code}: {label}'s click rectangle covers it");
                prev = x + w;
                if k == 4 {
                    assert!(prev <= close_rect(r).x - 8.0, "{code}: the names end at {prev}, the close mark is at {}", close_rect(r).x);
                }
            }
            assert!(h.tab_size >= 16.0, "{code}: the pages' names at {} px", h.tab_size);
            // The bestiary's table beside the frame: labels in their share of the width.
            for l in ["Armor class", "Hit points", "Speed", "Challenge", "Size", "Alignment", "Defeated"] {
                let t = tr(l);
                assert!(measure(&t, SMALL + 1.0) <= table_w() * 0.62, "{code}: {t:?} ({:.0} px) in the table's {:.0}", measure(&t, SMALL + 1.0), table_w() * 0.62);
            }
            for l in ["Attacks", "Traits", "Drops"] {
                let t = tr(l);
                assert!(measure(&t, SMALL + 1.0) <= 110.0, "{code}: the section label {t:?}");
            }
            // The roll log's heads and result words in their columns.
            let w = W - 34.0 - 38.0;
            let cols = [0.0, 0.40, 0.62, 0.72, 0.80, 1.0];
            for (k, l) in ["Roll", "Dice", "Total", "DC", "Result"].iter().enumerate() {
                let t = tr(l);
                assert!(measure(&t, 15.0) <= (cols[k + 1] - cols[k]) * w - 6.0, "{code}: the column head {t:?}");
            }
            for l in ["natural 20", "natural 1", "success", "failure"] {
                let t = tr(l);
                assert!(measure(&t, 16.0) <= (1.0 - 0.80) * w, "{code}: {t:?} in the result column");
            }
        }
    }
}
