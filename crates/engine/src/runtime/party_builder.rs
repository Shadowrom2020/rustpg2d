//! The step *Your party* (0.44, `ProjectConfig::party_building`): after the character creator's last page (or at a new
//! game's start when the creator is off) the player chooses the party's members up to its size, the hero included:
//! the ready-made characters the game offers (`PartyBuilding::ready_made`, each placed somewhere in the game) as cards,
//! and, when the game allows it, members of their own made by running the creator again for each
//! (`Game::open_member_creator`). *Begin* is always possible, also alone. The picked ones join once the start map is
//! entered (`Game::update_party_start`): a ready-made one from wherever it is placed, a member the player made as a
//! definition of the game's own (`waiting.rs`); each at the hero's level, in the party's formation.
//!
//! Keyboard: the arrows select (Up / Down a row of cards), Enter picks or drops a card or presses a button, Esc goes
//! back (to the creator's last page, or the title screen). Everything can be clicked; the wheel scrolls the cards.

use gfx::prelude::*;

use super::creator::Creator;
use super::input::{self, Act};
use super::skin;
use super::text::{draw_plain, fit_plain, fit_size, measure_plain};
use super::{ui::panel, Game};
use crate::defs::Appearance;
use crate::lang::{tr, tr_ui};
use crate::state::OwnMember;

/// The step *Your party* of a new game, and those picked on it until they have joined.
#[derive(Default)]
pub(super) struct YourParty {
    /// The step *Your party* after the character creator (0.44, `party_builder.rs`).
    pub(super) builder: Option<Builder>,
    /// The members picked on *Your party*: they join once the new game's start map is entered.
    pub(super) picked: Option<Vec<Pick>>,
    /// The members picked on *Your party* are joining (a new game's start): no toasts, `start` in the hook `party_join`.
    pub(super) joining: bool,
}

const W: f32 = 860.0;
const H: f32 = 640.0;
/// Cards side by side, and rows of them shown at once (more scroll).
const COLS: usize = 2;
const ROWS: usize = 4;
const CARD_W: f32 = 262.0;
const CARD_H: f32 = 98.0;
const GAP: f32 = 10.0;
/// A line of the party's list on the right.
const LINE_H: f32 = 34.0;

/// A ready-made character the step offers.
#[derive(Clone, Debug)]
pub(super) struct Card {
    pub def: String,
    /// Where it is placed.
    pub map: String,
    pub uid: u32,
    pub name: String,
    /// "Human, Fighter, Level 1" in the player's language.
    pub what: String,
    /// The first sentence of its definition's description ("" = none).
    pub line: String,
    pub look: Appearance,
    pub portrait: String,
}

/// A member the player made on the page (in the creator run again): what the game keeps of it (`state::OwnMember`,
/// its uid given when it joins) and the copper pieces it brings to the hero's purse (what its starting store left,
/// its background's gold): the purse is the hero's.
#[derive(Clone, Debug)]
pub(super) struct OwnMade {
    pub member: OwnMember,
    pub gold: u32,
}

/// Who joins at the start (`Game.your_party.picked`).
#[derive(Clone, Debug)]
pub(super) enum Pick {
    /// A ready-made character: where it is placed (map, uid).
    Ready(String, u32),
    /// A member the player made.
    Own(Box<OwnMade>),
}

/// What is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sel {
    Card(usize),
    /// The *Remove* button of a member the player made.
    Remove(usize),
    Create,
    Begin,
    Back,
}

/// The open step.
pub(super) struct Builder {
    /// The hero made in the creator (None: the creator is off), for *Back* and *Begin*.
    hero: Option<Creator>,
    cards: Vec<Card>,
    /// The cards picked, in the order picked.
    picked: Vec<usize>,
    /// The members the player made here.
    own: Vec<OwnMade>,
    sel: Sel,
    /// The first row of cards shown.
    scroll: usize,
    /// A line under the page and how long it stays.
    message: Option<(String, f32, bool)>,
}

struct Layout {
    panel: Rect,
    side: Rect,
    create: Rect,
    begin: Rect,
    back: Rect,
}

/// A button with a runtime text, as the creator's.
fn button(r: Rect, label: &str, selected: bool, hover: bool) {
    let t = tr_ui(label);
    if !skin::button_picture(r, hover || selected) {
        let fill = if hover { skin::button_fill(true, Color::new(0.3, 0.26, 0.14, 1.0)) } else { skin::button_fill(false, Color::new(0.12, 0.12, 0.2, 0.9)) };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if selected { 3.0 } else { 1.5 }, if selected { skin::highlight() } else { skin::line(0.8) });
    } else if selected {
        skin::cursor_picture(r);
    }
    let size = fit_size(&t, 22.0, r.w - 12.0, 12.0);
    let t = fit_plain(&t, size, r.w - 8.0);
    let tw = measure_plain(&t, size).width;
    draw_plain(&t, r.x + (r.w - tw) / 2.0, r.y + r.h / 2.0 + size / 3.0, size, skin::normal());
}

impl Game {
    /// Whether a new game has the step *Your party*: switched on, with ready-made characters or members of the
    /// player's own to offer, and room for more than the hero.
    pub(super) fn party_step(&self) -> bool {
        let c = &self.project.config.party_building;
        c.enabled && (!c.ready_made.is_empty() || c.own_members) && self.party_max() > 1
    }

    /// The ready-made characters offered, as cards (one not placed anywhere isn't: the project check says so).
    fn builder_cards(&mut self) -> Vec<Card> {
        let ids = self.project.config.party_building.ready_made.clone();
        let placed = self.placed_chars().to_vec();
        let db = &self.project.db;
        let mut out = Vec::new();
        for id in ids {
            let Some(p) = placed.iter().find(|p| p.def == id) else {
                crate::say!(Game, "Your party: the ready-made character '{id}' is placed on no map; it isn't offered");
                continue;
            };
            let Some(d) = db.character(&id) else { continue };
            let inst = self.placed_instance(&p.map, p.uid);
            // (A placed name as the party shows a member's: "old_finn" reads "Old Finn".)
            let name = if p.name.trim().is_empty() { tr(&d.name) } else { super::journal::display_name(&tr(p.name.trim())) };
            let look = inst.as_ref().and_then(|e| e.appearance.clone()).map_or_else(|| d.appearance.clone(), |a| Appearance { size: d.appearance.size, ..a });
            let portrait = inst.and_then(|e| e.portrait).filter(|s| !s.is_empty()).unwrap_or_else(|| d.portrait.clone());
            let mut what: Vec<String> = Vec::new();
            if let Some(r) = db.race(&d.race) {
                what.push(tr(&r.name));
            }
            if let Some(c) = d.class.as_ref().and_then(|hc| db.class(&hc.class)) {
                what.push(tr(&c.name));
                what.push(tr_ui("Level {}").replacen("{}", &d.level.max(1).to_string(), 1));
            }
            // (A line of its description: the first sentence.)
            let desc = tr(&d.description);
            let line = desc.split_inclusive(['.', '!', '?']).next().unwrap_or_default().trim().to_string();
            out.push(Card { def: id.clone(), map: p.map.clone(), uid: p.uid, name, what: what.join(", "), line, look, portrait });
        }
        out
    }

    /// Opens the step *Your party* (after the creator, with the hero it made; without the creator: `None`).
    pub(super) fn open_party_builder(&mut self, hero: Option<Creator>) {
        while input::next_char().is_some() {}
        let cards = self.builder_cards();
        let sel = if cards.is_empty() { if self.project.config.party_building.own_members { Sel::Create } else { Sel::Begin } } else { Sel::Card(0) };
        self.your_party.builder = Some(Builder { hero, cards, picked: Vec::new(), own: Vec::new(), sel, scroll: 0, message: None });
    }

    /// The party on the page: the hero, the picked cards, the members made.
    fn builder_count(b: &Builder) -> u32 {
        1 + b.picked.len() as u32 + b.own.len() as u32
    }

    /// A line beside the buttons for three seconds: good news (`good`), or why something was refused.
    fn builder_say(&mut self, text: String, good: bool) {
        if let Some(b) = &mut self.your_party.builder {
            b.message = Some((text, 3.0, good));
        }
    }

    /// Whether a name is one of the party's on the page or one the game knows for a member (a member the player makes
    /// needs its own: scripts know members by name).
    pub(super) fn party_name_taken(&self, name: &str) -> bool {
        let same = |n: &str| n.trim().eq_ignore_ascii_case(name.trim());
        let Some(b) = &self.your_party.builder else { return false };
        // (Nor a name a character is placed under anywhere in the game: a script's `wait_at("mira", …)` would mean that one.)
        let placed = self.other_maps.characters.as_deref().unwrap_or_default().iter().any(|p| !p.name.trim().is_empty() && same(&p.name));
        placed || b.cards.iter().any(|c| same(&c.name)) || b.own.iter().any(|o| same(&o.member.def.name)) || b.hero.as_ref().is_some_and(|h| same(h.name()))
    }

    /// A member made in the creator joins the page's party.
    pub(super) fn add_own_member(&mut self, made: OwnMade) {
        let Some(b) = &mut self.your_party.builder else { return };
        let name = made.member.def.name.clone();
        b.own.push(made);
        // (Not on its *Remove*: one Enter too many after the creator would take the new member out again.)
        b.sel = Sel::Begin;
        self.builder_say(tr_ui("{} joins the party.").replacen("{}", &name, 1), true);
    }

    /// Picks or drops card `k` (refused beyond the party's size).
    fn toggle_card(&mut self, k: usize) {
        let max = self.party_max();
        let Some(b) = &mut self.your_party.builder else { return };
        if let Some(at) = b.picked.iter().position(|x| *x == k) {
            b.picked.remove(at);
            return;
        }
        if Self::builder_count(b) >= max {
            let n = Self::builder_count(b);
            self.builder_say(tr_ui("The party is full ({} of {}).").replacen("{}", &n.to_string(), 1).replacen("{}", &max.to_string(), 1), false);
            return;
        }
        b.picked.push(k);
    }

    /// Removes the member made `j` again.
    fn remove_own(&mut self, j: usize) {
        let Some(b) = &mut self.your_party.builder else { return };
        if j < b.own.len() {
            b.own.remove(j);
        }
        b.sel = if b.own.is_empty() { Sel::Create } else { Sel::Remove(j.min(b.own.len() - 1)) };
    }

    /// *Create a member*: the creator again, for a member (refused when the party is full).
    fn builder_create(&mut self) {
        let max = self.party_max();
        let Some(b) = &self.your_party.builder else { return };
        if Self::builder_count(b) >= max {
            let n = Self::builder_count(b);
            self.builder_say(tr_ui("The party is full ({} of {}).").replacen("{}", &n.to_string(), 1).replacen("{}", &max.to_string(), 1), false);
            return;
        }
        self.open_member_creator();
    }

    /// *Back*: to the creator's last page (or, without the creator, the title screen).
    fn builder_back(&mut self) {
        let Some(b) = self.your_party.builder.take() else { return };
        self.creator = b.hero;
    }

    /// *Begin*: the new game starts; the picked members join once its start map is entered.
    fn builder_begin(&mut self) {
        let Some(b) = self.your_party.builder.take() else { return };
        let picks: Vec<Pick> = b.picked.iter().filter_map(|k| b.cards.get(*k)).map(|c| Pick::Ready(c.map.clone(), c.uid)).chain(b.own.into_iter().map(|o| Pick::Own(Box::new(o)))).collect();
        match b.hero {
            Some(c) => {
                self.creator = Some(c);
                self.start_created();
            }
            None => {
                self.new_game();
                self.close_title();
            }
        }
        self.your_party.picked = (!picks.is_empty()).then_some(picks);
    }

    /// Every frame: the members picked on *Your party* join once the new game's start map is there (each at the hero's
    /// level, then all in the party's formation around the hero). Quietly: no toasts of the game's, and the hook
    /// `party_join` says `start` (their *Joined the party* triggers and the hook still run).
    pub(super) fn update_party_start(&mut self) {
        if self.your_party.picked.is_none() || self.on_title() || matches!(self.map_change.fade, super::Fade::Out { .. }) || self.loaded.map.name.is_empty() {
            return;
        }
        let toasts = self.ui.toast_count();
        self.your_party.joining = true;
        for p in self.your_party.picked.take().unwrap_or_default() {
            match p {
                Pick::Ready(map, uid) => {
                    self.join_placed(&map, uid);
                }
                Pick::Own(made) => {
                    // (What its store left, its background's gold: into the hero's purse, the party's.)
                    self.give_cp(made.gold);
                    let uid = self.new_own_member(made.member);
                    self.join_placed(crate::state::OWN_MAP, uid);
                }
            }
        }
        self.your_party.joining = false;
        self.ui.drop_toasts_after(toasts);
        self.place_party();
    }

    fn builder_panel() -> Rect {
        let (sw, sh) = (screen_width(), screen_height());
        Rect::new(((sw - W) / 2.0).round().max(0.0), ((sh - H) / 2.0).round().max(0.0), W, H)
    }

    fn builder_layout(&self) -> Layout {
        let p = Self::builder_panel();
        let side = Rect::new(p.x + 590.0, p.y + 80.0, 240.0, 44.0 + 8.0 * LINE_H);
        let foot = skin::hint_baseline(p.bottom()) - 16.0 - 8.0 - 42.0;
        Layout {
            panel: p,
            side,
            create: Rect::new(side.x, side.bottom() + 8.0, side.w, 40.0),
            begin: Rect::new(p.x + 30.0, foot, 260.0, 42.0),
            back: Rect::new(p.x + 302.0, foot, 140.0, 42.0),
        }
    }

    /// Card `k`'s place on the page (None: scrolled out of view).
    fn card_rect(p: Rect, scroll: usize, k: usize) -> Option<Rect> {
        let row = (k / COLS).checked_sub(scroll).filter(|r| *r < ROWS)?;
        let col = k % COLS;
        Some(Rect::new(p.x + 30.0 + col as f32 * (CARD_W + GAP), p.y + 80.0 + row as f32 * (CARD_H + GAP), CARD_W, CARD_H))
    }

    /// The *Remove* button of member made `j` in the party's list (`picked` cards above it).
    fn remove_rect(side: Rect, picked: usize, j: usize) -> Rect {
        let y = side.y + 44.0 + (1 + picked + j) as f32 * LINE_H;
        Rect::new(side.right() - 84.0, y + 2.0, 84.0, LINE_H - 6.0)
    }

    /// What can be selected, in order.
    fn builder_items(&self, b: &Builder) -> Vec<Sel> {
        let mut v: Vec<Sel> = (0..b.cards.len()).map(Sel::Card).collect();
        v.extend((0..b.own.len()).map(Sel::Remove));
        if self.project.config.party_building.own_members {
            v.push(Sel::Create);
        }
        v.extend([Sel::Begin, Sel::Back]);
        v
    }

    /// Keeps the selected card in view.
    fn builder_keep_in_view(b: &mut Builder) {
        let rows = b.cards.len().div_ceil(COLS);
        if let Sel::Card(k) = b.sel {
            let r = k / COLS;
            if r < b.scroll {
                b.scroll = r;
            } else if r >= b.scroll + ROWS {
                b.scroll = r + 1 - ROWS;
            }
        }
        b.scroll = b.scroll.min(rows.saturating_sub(ROWS));
    }

    /// Handles the open step. Returns false when it isn't open.
    pub(super) fn update_party_builder(&mut self, dt: f32) -> bool {
        let Some(b) = &mut self.your_party.builder else { return false };
        if let Some((_, left, _)) = &mut b.message {
            *left -= dt;
            if *left <= 0.0 {
                b.message = None;
            }
        }
        while input::next_char().is_some() {}
        if input::act_pressed(Act::Cancel) {
            self.builder_back();
            return true;
        }
        let Some(b) = &self.your_party.builder else { return true };
        let items = self.builder_items(b);
        let at = items.iter().position(|s| *s == b.sel).unwrap_or(0);
        let n = items.len();
        let mut sel = b.sel;
        let cards = b.cards.len();
        if input::nav_pressed(Act::Right) {
            sel = items[(at + 1) % n];
        }
        if input::nav_pressed(Act::Left) {
            sel = items[(at + n - 1) % n];
        }
        if input::nav_pressed(Act::Down) {
            sel = match sel {
                Sel::Card(k) if k + COLS < cards => Sel::Card(k + COLS),
                Sel::Card(_) => items[cards.min(n - 1)],
                _ => items[(at + 1) % n],
            };
        }
        if input::nav_pressed(Act::Up) {
            sel = match sel {
                Sel::Card(k) if k >= COLS => Sel::Card(k - COLS),
                Sel::Card(_) => sel,
                _ if at == cards && cards > 0 => Sel::Card(cards - 1),
                _ => items[(at + n - 1) % n],
            };
        }
        let wheel = input::wheel();
        let l = self.builder_layout();
        let m = input::mouse_pos();
        if let Some(b) = &mut self.your_party.builder {
            if b.sel != sel {
                b.sel = sel;
                Self::builder_keep_in_view(b);
            }
            let area = Rect::new(l.panel.x + 30.0, l.panel.y + 80.0, COLS as f32 * (CARD_W + GAP), ROWS as f32 * (CARD_H + GAP));
            if wheel != 0.0 && area.contains(m) {
                let rows = b.cards.len().div_ceil(COLS);
                b.scroll = if wheel < 0.0 { (b.scroll + 1).min(rows.saturating_sub(ROWS)) } else { b.scroll.saturating_sub(1) };
            }
        }
        if input::pressed(KeyCode::Enter) {
            self.builder_activate(sel);
            return true;
        }
        if input::mouse_pressed(MouseButton::Left) {
            let Some(b) = &self.your_party.builder else { return true };
            let hit = (0..b.cards.len())
                .find(|k| Self::card_rect(l.panel, b.scroll, *k).is_some_and(|r| r.contains(m)))
                .map(Sel::Card)
                .or_else(|| (0..b.own.len()).find(|j| Self::remove_rect(l.side, b.picked.len(), *j).contains(m)).map(Sel::Remove))
                .or_else(|| (self.project.config.party_building.own_members && l.create.contains(m)).then_some(Sel::Create))
                .or_else(|| l.begin.contains(m).then_some(Sel::Begin))
                .or_else(|| l.back.contains(m).then_some(Sel::Back));
            if let Some(s) = hit {
                if let Some(b) = &mut self.your_party.builder {
                    b.sel = s;
                }
                self.builder_activate(s);
            }
        }
        true
    }

    fn builder_activate(&mut self, s: Sel) {
        match s {
            Sel::Card(k) => self.toggle_card(k),
            Sel::Remove(j) => self.remove_own(j),
            Sel::Create => self.builder_create(),
            Sel::Begin => self.builder_begin(),
            Sel::Back => self.builder_back(),
        }
    }

    /// The card named `arg`: by the character's name (a space as `_` too), definition id or number from 1.
    fn builder_card(b: &Builder, arg: &str) -> Option<usize> {
        let num = arg.parse::<usize>().ok().and_then(|k| k.checked_sub(1));
        num.filter(|k| *k < b.cards.len()).or_else(|| b.cards.iter().position(|c| c.name.eq_ignore_ascii_case(arg) || c.name.replace(' ', "_").eq_ignore_ascii_case(arg) || c.def == arg))
    }

    /// Scrolls the cards of *Your party* so card `arg` (as [`Game::party_builder_pos`] names it) is in view, as the wheel
    /// would (automated play-throughs click it next). False when there is no such card.
    pub fn party_builder_show(&mut self, arg: &str) -> bool {
        let _in = self.put_in_place();
        let Some(b) = &mut self.your_party.builder else { return false };
        let Some(k) = Self::builder_card(b, arg) else { return false };
        let r = k / COLS;
        if r < b.scroll {
            b.scroll = r;
        } else if r >= b.scroll + ROWS {
            b.scroll = r + 1 - ROWS;
        }
        true
    }

    /// Screen position of a control of *Your party* for automated play-throughs: `pick NAME|K` (a card, by the
    /// character's name, definition id or number from 1), `remove NAME|K` (a member made),
    /// `create`, `begin`, `back`. None when there is no such control, or the card is scrolled out of view (the wheel
    /// over the cards scrolls them).
    pub fn party_builder_pos(&self, what: &str, arg: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let l = self.builder_layout();
        let b = self.your_party.builder.as_ref()?;
        let num = arg.parse::<usize>().ok().and_then(|k| k.checked_sub(1));
        match what {
            "pick" => {
                let k = Self::builder_card(b, arg)?;
                Self::card_rect(l.panel, b.scroll, k).map(|r| r.center())
            }
            "remove" => {
                let j = num.filter(|j| *j < b.own.len()).or_else(|| b.own.iter().position(|o| o.member.def.name.eq_ignore_ascii_case(arg)))?;
                Some(Self::remove_rect(l.side, b.picked.len(), j).center())
            }
            "create" => self.project.config.party_building.own_members.then(|| l.create.center()),
            "begin" => Some(l.begin.center()),
            "back" => Some(l.back.center()),
            _ => None,
        }
    }

    /// The step's state for automated play-throughs (`creator=` while it is open): `party N/SIZE cards[NAME* …]
    /// own[NAME …] sel:WHAT` (`*` = picked, a space in a name as `_`; `sel:` `card:NAME`, `remove:NAME`, `create`,
    /// `begin` or `back`), ` create` when members can be made, ` msg:…` while a line shows.
    pub(super) fn party_builder_status(&self) -> Option<String> {
        let b = self.your_party.builder.as_ref()?;
        let us = |s: &str| s.replace(' ', "_");
        let cards: Vec<String> = b.cards.iter().enumerate().map(|(k, c)| format!("{}{}", us(&c.name), if b.picked.contains(&k) { "*" } else { "" })).collect();
        let own: Vec<String> = b.own.iter().map(|o| us(&o.member.def.name)).collect();
        let sel = match b.sel {
            Sel::Card(k) => format!("card:{}", b.cards.get(k).map_or(String::new(), |c| us(&c.name))),
            Sel::Remove(j) => format!("remove:{}", b.own.get(j).map_or(String::new(), |o| us(&o.member.def.name))),
            Sel::Create => "create".into(),
            Sel::Begin => "begin".into(),
            Sel::Back => "back".into(),
        };
        let create = if self.project.config.party_building.own_members { " create" } else { "" };
        Some(format!(
            "party {}/{} cards[{}] own[{}] sel:{sel}{create}{}",
            Self::builder_count(b),
            self.party_max(),
            cards.join(","),
            own.join(","),
            b.message.as_ref().map_or(String::new(), |(m, ..)| format!(" msg:{m}"))
        ))
    }

    pub(super) fn draw_party_builder(&self) {
        let Some(b) = &self.your_party.builder else { return };
        let _font = super::text::role(super::text::Role::Hud);
        let l = self.builder_layout();
        let (p, m) = (l.panel, input::mouse_pos());
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
        panel(p.x, p.y, p.w, p.h);
        let title = tr_ui("Your party");
        let size = fit_size(&title, 34.0, p.w - 260.0, 16.0);
        let tw = measure_plain(&title, size).width;
        draw_plain(&title, p.x + (p.w - tw) / 2.0, p.y + 50.0, size, skin::highlight());
        // The cards (or, with none, what the page is for).
        if b.cards.is_empty() {
            let say = tr_ui("No ready-made characters here: make members of your own, or begin alone.");
            let mut y = p.y + 110.0;
            for line in super::text::wrap(&say, 18.0, 2.0 * CARD_W + GAP) {
                draw_plain(&line, p.x + 30.0, y, 18.0, skin::dim());
                y += 22.0;
            }
        }
        for (k, c) in b.cards.iter().enumerate() {
            let Some(r) = Self::card_rect(p, b.scroll, k) else { continue };
            self.draw_card(c, r, b.picked.contains(&k), b.sel == Sel::Card(k), r.contains(m));
        }
        // A scroll bar when there are more rows than shown.
        let rows = b.cards.len().div_ceil(COLS);
        if rows > ROWS {
            let (x, y, h) = (p.x + 30.0 + COLS as f32 * (CARD_W + GAP) - 4.0, p.y + 80.0, ROWS as f32 * (CARD_H + GAP) - GAP);
            draw_rectangle(x, y, 4.0, h, skin::line(0.3));
            let part = h * ROWS as f32 / rows as f32;
            draw_rectangle(x, y + h * b.scroll as f32 / rows as f32, 4.0, part, skin::highlight());
        }
        // The party so far: the hero first, then who was picked, then the members made (each removable).
        let s = l.side;
        let head = tr_ui("{} of {}").replacen("{}", &Self::builder_count(b).to_string(), 1).replacen("{}", &self.party_max().to_string(), 1);
        draw_plain(&fit_plain(&tr_ui("In the party"), 20.0, s.w - 70.0), s.x, s.y + 20.0, 20.0, skin::highlight());
        let hw = measure_plain(&head, 18.0).width;
        draw_plain(&head, s.right() - hw, s.y + 20.0, 18.0, skin::normal());
        draw_rectangle(s.x, s.y + 30.0, s.w, 1.5, skin::line(0.6));
        let hero = b.hero.as_ref().map(|h| h.name().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| self.default_player_name());
        let mut names: Vec<(String, Option<usize>)> = vec![(tr_ui("{} (you)").replacen("{}", &hero, 1), None)];
        names.extend(b.picked.iter().filter_map(|k| b.cards.get(*k)).map(|c| (c.name.clone(), None)));
        names.extend(b.own.iter().enumerate().map(|(j, o)| (o.member.def.name.clone(), Some(j))));
        for (n, (name, own)) in names.iter().enumerate() {
            let y = s.y + 44.0 + n as f32 * LINE_H;
            let room = if own.is_some() { s.w - 92.0 } else { s.w };
            draw_plain(&fit_plain(name, 18.0, room), s.x + 4.0, y + LINE_H / 2.0 + 6.0, 18.0, skin::normal());
            if let Some(j) = own {
                let r = Self::remove_rect(s, b.picked.len(), *j);
                button(r, "Remove", b.sel == Sel::Remove(*j), r.contains(m));
            }
        }
        if self.project.config.party_building.own_members {
            button(l.create, "Create a member", b.sel == Sel::Create, l.create.contains(m));
        }
        button(l.begin, "Begin", b.sel == Sel::Begin, l.begin.contains(m));
        button(l.back, "Back", b.sel == Sel::Back, l.back.contains(m));
        if let Some((msg, _, good)) = &b.message {
            let colour = if *good { skin::text(skin::Text::Positive, Color::new(0.6, 0.9, 0.55, 1.0)) } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.5, 0.5, 1.0)) };
            draw_plain(&fit_plain(msg, 18.0, p.right() - l.back.right() - 40.0), l.back.right() + 20.0, l.back.y + 27.0, 18.0, colour);
        } else {
            let more = self.party_max().saturating_sub(1);
            let say = tr_ui("Choose up to {} companions, or begin alone.").replacen("{}", &more.to_string(), 1);
            draw_plain(&fit_plain(&say, 16.0, p.right() - l.back.right() - 40.0), l.back.right() + 20.0, l.back.y + 27.0, 16.0, skin::dim());
        }
        let hint = "{key:left}/{key:right}/{key:up}/{key:down}: select  -  Enter / click: pick or drop  -  {key:cancel}: back";
        let x = p.x + skin::inset().max(20.0) + 10.0;
        super::hints::draw_hint_in(hint, x, skin::hint_baseline(p.bottom()), 16.0, p.right() - x - skin::inset().max(20.0), skin::disabled());
    }

    /// One card: the portrait (its drawn one, else head and shoulders), the name, race, class and level, a line of its
    /// description; picked, its frame lit and "In the party" on it.
    fn draw_card(&self, c: &Card, r: Rect, picked: bool, selected: bool, hover: bool) {
        let fill = if picked { skin::button_fill(true, Color::new(0.32, 0.26, 0.1, 0.95)) } else if hover { skin::button_fill(true, Color::new(0.2, 0.18, 0.12, 0.92)) } else { skin::button_fill(false, Color::new(0.1, 0.1, 0.16, 0.9)) };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        let pic = Rect::new(r.x + 8.0, r.y + 8.0, r.h - 16.0, r.h - 16.0);
        draw_rectangle(pic.x, pic.y, pic.w, pic.h, Color::new(0.0, 0.0, 0.0, 0.35));
        let drawn = !c.portrait.is_empty() && self.assets.draw_picture_fit(&c.portrait, pic);
        if !drawn && c.look.has_look() {
            self.draw_bust(&c.look, pic);
        }
        let (x, w) = (pic.right() + 10.0, r.right() - pic.right() - 18.0);
        draw_plain(&fit_plain(&c.name, 20.0, w), x, r.y + 26.0, 20.0, if picked { skin::highlight() } else { skin::normal() });
        draw_plain(&fit_plain(&c.what, 15.0, w), x, r.y + 46.0, 15.0, skin::normal());
        let mut y = r.y + 64.0;
        let lines = super::text::wrap(&c.line, 14.0, w);
        for (k, line) in lines.iter().take(if picked { 1 } else { 2 }).enumerate() {
            let more = k + 1 == if picked { 1 } else { 2 } && lines.len() > k + 1;
            let line = if more { fit_plain(&format!("{line} ..."), 14.0, w) } else { line.clone() };
            draw_plain(&line, x, y, 14.0, skin::dim());
            y += 16.0;
        }
        if picked {
            let t = tr_ui("In the party");
            let tw = measure_plain(&t, 14.0).width;
            draw_plain(&t, r.right() - tw - 8.0, r.bottom() - 8.0, 14.0, skin::highlight());
        }
        let edge = if selected { 3.0 } else if picked { 2.0 } else { 1.0 };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, edge, if selected || picked { skin::highlight() } else { skin::line(0.6) });
    }
}
