//! Attacking a friendly being is a choice (0.46): a small question beside it, *Attack Tomas?*, with *Leave it* chosen
//! already. Outside a fight the key *Attack someone friendly* asks it about whoever the pointer is on or who stands before
//! or beside the one who walks; in a fight an attack aimed at a friend asks, and so does a spell or breath whose area lies over one. Until the
//! answer nothing is spent; *Leave it*, Esc and a right-click leave everyone in peace. No plain click attacks a friend and
//! no AI does. What a yes sets off is `nerve.rs`'s ([`Game::provoke`]).

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{self, draw_plain, draw_text, measure_plain, measure_text, Role};
use super::turns::{Aim, TurnAct};
use super::who::Who;
use super::Game;
use crate::grid::TilePos;
use crate::lang::{tr, tr_ui};
use crate::skills::SpellPart;

/// The open question.
#[derive(Clone, Debug)]
pub(super) struct AttackAsk {
    /// The friends it is about (uids), the nearest first.
    friends: Vec<u32>,
    then: Then,
    /// *Leave it* (0) or the attack (1).
    sel: usize,
    mouse: Vec2,
}

/// What a yes does.
#[derive(Clone, Debug)]
enum Then {
    /// Goes there and strikes: a fight begins.
    Strike,
    /// The move aimed in the fight goes on: its aim, where, the spell's or act's name.
    Go { who: Who, aim: Aim, cursor: TilePos, name: String },
}

/// What asking came to ([`Game::ask_before`]).
pub(super) enum Asked {
    /// Nobody friendly is in the way: go on.
    No,
    /// The question is open: nothing happens yet.
    Open,
}

const ROWS: usize = 2;

/// Where the question's parts are (the interface's pixels).
struct Layout {
    panel: Rect,
    title: Vec<String>,
    title_y: f32,
    note: Vec<String>,
    note_y: f32,
    rows: Vec<Rect>,
    /// The sizes: title, rows, notes.
    sizes: (f32, f32, f32),
}

impl Game {
    pub(super) fn attack_ask_open(&self) -> bool {
        self.nerves.ask.is_some()
    }

    /// The key that attacks someone friendly, outside fights: the question about whoever the pointer is on, else the one
    /// faced. True = it was pressed.
    pub(super) fn update_attack_friend_key(&mut self, allowed: bool) -> bool {
        if !allowed || self.fight.is_some() || !input::act_pressed(Act::AttackFriend) {
            return false;
        }
        if !self.combat.enabled() || self.player_stunned() || self.climbing() {
            return true;
        }
        if !self.world.person.carrying.is_empty() {
            self.ui.toast("Put down what you carry first.".into());
            return true;
        }
        let who = self.walked_who();
        if crate::srd::conditions::has(self.who_conditions(who), crate::srd::Condition::Charmed) {
            return true;
        }
        // (A member of the party may stand between: the friends alone are looked through, in front first, as E looks for a talk.)
        let friend = |i: usize| self.is_friend(self.loaded.entities[i].who());
        let found = self.pointed_thing().filter(|&i| friend(i)).or_else(|| self.near_by(friend).map(|n| n.0)).or_else(|| self.facing_entity().filter(|&i| friend(i)));
        match found {
            Some(i) => self.ask_attack(i),
            None => self.ui.toast(tr_ui("Nobody friendly to attack there").into_owned()),
        }
        true
    }

    /// Opens the question whether to attack character `i`.
    pub(super) fn ask_attack(&mut self, i: usize) {
        let uid = self.loaded.entities[i].uid;
        self.nerves.ask = Some(AttackAsk { friends: vec![uid], then: Then::Strike, sel: 0, mouse: input::mouse_pos() });
    }

    /// The friendly being on tile `t` that isn't in the fight.
    pub(super) fn friend_at(&self, t: TilePos) -> Option<Who> {
        self.loaded.entities.iter().map(|e| e.who()).find(|w| self.is_friend(*w) && self.who_space(*w).contains(&t))
    }

    /// Whose turn it is, when the player plays it, wants to do `aim` on `target` or at `point` in the fight: when a friend would
    /// be struck, the question opens and nothing happens yet. Nothing is asked for a move that can't be made (the move
    /// itself says why), nor again once the player said yes.
    pub(super) fn ask_before(&mut self, aim: &Aim, target: Option<Who>, point: TilePos) -> Asked {
        let Some(me) = self.fight.as_ref().map(|c| c.current().clone()).filter(|m| !m.ai && !self.nerves.granted) else { return Asked::No };
        let (friends, name) = match self.friends_struck(me.who, aim, target, point) {
            Some(f) if !f.0.is_empty() => f,
            _ => return Asked::No,
        };
        let mut friends: Vec<(i32, u32)> = friends.into_iter().filter_map(|w| Some((self.who_dist(me.who, w), w.npc()?))).collect();
        friends.sort();
        friends.dedup();
        self.nerves.ask = Some(AttackAsk { friends: friends.into_iter().map(|f| f.1).collect(), then: Then::Go { who: me.who, aim: aim.clone(), cursor: point, name }, sel: 0, mouse: input::mouse_pos() });
        Asked::Open
    }

    /// The friends the move would strike, with its name as the question says it ("" = an attack). None: it can't be made.
    fn friends_struck(&self, me: Who, aim: &Aim, target: Option<Who>, point: TilePos) -> Option<(Vec<Who>, String)> {
        let friend = |w: Option<Who>| w.filter(|w| self.is_friend(*w)).into_iter().collect::<Vec<_>>();
        match aim {
            Aim::Move | Aim::Help => None,
            Aim::Attack | Aim::OffHand => {
                let hits = friend(target);
                self.act_ready(if *aim == Aim::Attack { TurnAct::Attack } else { TurnAct::OffHand }).ok()?;
                let specs = if *aim == Aim::Attack { self.attack_specs(me) } else { self.offhand_specs(me) };
                hits.first().is_some_and(|t| specs.iter().any(|s| self.can_attack(me, *t, s).is_ok())).then_some((hits, String::new()))
            }
            Aim::Grapple | Aim::Shove => {
                let hits = friend(target);
                self.act_ready(TurnAct::Grapple).ok()?;
                hits.first().is_some_and(|t| self.who_dist(me, *t) <= 1).then_some((hits, String::new()))
            }
            Aim::Cast(id, slot) => {
                let d = self.project.db.spell(id)?.in_mode(self.resolving.mode).at_slot(*slot);
                if !d.offensive() || !self.may_cast_now(me, &d, *slot) {
                    return None;
                }
                let name = tr(&d.name);
                let tiles = self.harm_tiles(me, &d, point);
                if tiles.is_empty() {
                    let hits = friend(target.or_else(|| self.who_at(point)).or_else(|| self.friend_at(point)));
                    return hits.first().is_some_and(|t| self.who_dist(me, *t) <= self.spell_reach(me, &d).max(1) && d.allows_type(&self.who_kind(*t))).then_some((hits, name));
                }
                // (Those the caster chooses are never friends.)
                if d.area.is_some() && (d.target_count(*slot).is_some() || (!d.self_only() && self.dist_to(me, point) > self.spell_reach(me, &d).max(1))) {
                    return None;
                }
                let hits = self.friends_on(&tiles).into_iter().filter(|w| d.allows_type(&self.who_kind(*w)) && self.may_be_taken(me, &d, *w)).collect();
                Some((hits, name))
            }
            Aim::Feature(id) => {
                let a = self.class_acts(me).into_iter().find(|a| a.id == *id)?;
                self.class_act_ready(me, &a).ok()?;
                let tiles = self.breath_tiles(me, id, point);
                if !tiles.is_empty() {
                    return Some((self.friends_on(&tiles), tr(&a.name)));
                }
                let crate::classes::ActTarget::Foe { tiles } = self.act_target(&a) else { return None };
                let hits = friend(target.or_else(|| self.friend_at(point)));
                hits.first().is_some_and(|t| self.who_dist(me, *t) <= tiles).then_some((hits, tr(&a.name)))
            }
        }
    }

    /// The friends standing on `tiles`.
    fn friends_on(&self, tiles: &[TilePos]) -> Vec<Who> {
        self.loaded.entities.iter().map(|e| e.who()).filter(|w| self.is_friend(*w) && self.who_space(*w).iter().any(|t| tiles.contains(t))).collect()
    }

    /// Whether `who` has what spell `d` costs left this turn (a rough look: the cast itself says what is missing).
    fn may_cast_now(&self, who: Who, d: &crate::skills::SpellDef, slot: u32) -> bool {
        let Some(c) = &self.fight else { return false };
        let item = c.scroll.as_deref() == Some(&d.id) || c.item_cast.as_ref().is_some_and(|x| x.spell.spell == d.id);
        if d.casting == crate::skills::SpellCast::Action && c.turn.action && !c.fighter(who).is_some_and(|f| f.fx.quicken) {
            return false;
        }
        item || self.cast_options(who).iter().any(|(s, l)| *s == d.id && (*l == slot || (slot == 0 && d.level > 0)))
    }

    /// The tiles spell `d` harms aimed at `point`: its area, the line of its wall, the ground round its middle. Empty: it
    /// takes a target, or it spares all but the caster's foes.
    pub(super) fn harm_tiles(&self, me: Who, d: &crate::skills::SpellDef, point: TilePos) -> Vec<TilePos> {
        let lasting = d.parts.iter().find_map(|p| if let SpellPart::Lasting { effect } = p { Some(effect) } else { None });
        if lasting.is_some_and(|e| e.foes_only) {
            return Vec::new();
        }
        match (d.area, lasting) {
            (Some(_), _) => self.area_tiles(me, d, point),
            (None, Some(e)) if e.wall => self.wall_line(me, point, (e.feet / 5).max(2) as i32),
            (None, Some(e)) if !e.follows && !e.cage && e.rolls == 0 && e.feet > 0 => self.circle_tiles(point, (e.feet / 5) as i32),
            _ => Vec::new(),
        }
    }

    /// The question's input (it stops the world). True while it is open.
    pub(super) fn update_attack_ask(&mut self) -> bool {
        let Some(mut m) = self.nerves.ask.clone() else { return false };
        // (Everyone it is about is gone, or the turn is over.)
        let turn = match &m.then {
            Then::Strike => self.fight.is_none(),
            Then::Go { who, .. } => self.fight.as_ref().is_some_and(|c| c.current().who == *who),
        };
        if !turn || !m.friends.iter().any(|u| self.is_friend(Who::of(*u))) {
            self.nerves.ask = None;
            return false;
        }
        if input::act_pressed(Act::Cancel) || input::mouse_pressed(MouseButton::Right) {
            self.nerves.ask = None;
            return true;
        }
        if input::act_pressed(Act::Up) || input::act_pressed(Act::Down) {
            m.sel = 1 - m.sel;
        }
        let mut choose = input::act_pressed(Act::Confirm);
        let p = input::mouse_pos();
        let clicked = input::mouse_pressed(MouseButton::Left);
        if p != m.mouse || clicked {
            if let Some(k) = self.ask_layout(&m).rows.iter().position(|r| r.contains(p)) {
                m.sel = k;
                choose |= clicked;
            }
        }
        m.mouse = p;
        let attack = m.sel == 1;
        self.nerves.ask = Some(m.clone());
        if choose {
            self.nerves.ask = None;
            if attack {
                self.attack_chosen(m);
            }
        }
        true
    }

    /// The player said yes: the friends are none any more, and what was chosen is done.
    fn attack_chosen(&mut self, m: AttackAsk) {
        let friends: Vec<u32> = m.friends.iter().copied().filter(|u| self.is_friend(Who::of(*u))).collect();
        for uid in &friends {
            if let Some(i) = self.uid_index(*uid) {
                self.provoke(i);
            }
        }
        match m.then {
            Then::Strike => {
                if let Some(uid) = friends.first() {
                    self.go_and_strike(*uid);
                }
            }
            Then::Go { aim, cursor, .. } => {
                let Some(c) = &mut self.fight else { return };
                (c.aim, c.cursor) = (aim, cursor);
                self.nerves.granted = true;
                self.confirm_cursor();
                self.nerves.granted = false;
            }
        }
    }

    /// Where the question stands: beside the nearest of the friends (right of it, else left), inside the screen.
    fn ask_layout(&self, m: &AttackAsk) -> Layout {
        let s = super::ui::text_scale().max(1.0);
        let (title, row, small) = ((20.0 * s).round(), (18.0 * s).round(), (14.0 * s).round());
        let _font = text::role(Role::Ui);
        let pad = skin::inset() + 6.0 * s;
        let room = 330.0 * s;
        let head = text::wrap(&self.ask_title(m), title, room);
        let note: Vec<String> = self.ask_notes(m).iter().flat_map(|t| text::wrap(t, small, room)).collect();
        let widest = |lines: &[String], size: f32| lines.iter().map(|l| measure_plain(l, size).width).fold(0.0, f32::max);
        let inner = (0..ROWS).map(|k| measure_text(self.ask_row(m, k), None, row as u16, 1.0).width + 24.0 * s).fold(widest(&head, title).max(widest(&note, small)), f32::max).max(super::hints::measure_hint(super::lockmenu::HINT, small));
        let (row_h, line) = ((row * 1.6).round(), (small * 1.35).round());
        let w = inner + 2.0 * pad;
        let title_y = pad + title;
        let note_y = title_y + title * 1.25 * (head.len() as f32 - 1.0) + small * 1.7;
        let rows_y = note_y + line * (note.len() as f32 - 1.0) + small * 0.8;
        let h = rows_y + row_h * ROWS as f32 + small * 1.8 + pad;
        let (sw, sh) = (screen_width(), screen_height());
        let r = m.friends.iter().find_map(|u| self.uid_index(*u)).map_or(Rect::new(sw / 2.0, sh / 2.0, 0.0, 0.0), |i| self.entity_screen_rect(&self.loaded.entities[i]));
        let gap = 14.0 * s;
        let mut x = r.right() + gap;
        if x + w > sw - 8.0 {
            x = r.x - gap - w;
        }
        let x = x.clamp(8.0, (sw - w - 8.0).max(8.0)).round();
        let y = (r.center().y - h / 2.0).clamp(8.0, (sh - h - 8.0).max(8.0)).round();
        let rows = (0..ROWS).map(|k| Rect::new(x + pad - 6.0 * s, y + rows_y + k as f32 * row_h, w - 2.0 * pad + 12.0 * s, row_h)).collect();
        Layout { panel: Rect::new(x, y, w, h), title: head, title_y: y + title_y, note, note_y: y + note_y, rows, sizes: (title, row, small) }
    }

    /// "Attack Tomas?", "Fireball would hit friends: Tomas, Mira" (in the player's language).
    fn ask_title(&self, m: &AttackAsk) -> String {
        let mut names: Vec<String> = m.friends.iter().filter_map(|u| self.uid_index(*u)).map(|i| self.friend_name(i)).collect();
        names.dedup();
        let names = names.join(", ");
        match &m.then {
            Then::Go { name, .. } if !name.is_empty() => tr_ui("{} would hit friends: {}").replacen("{}", name, 1).replacen("{}", &names, 1),
            _ => tr_ui("Attack {}?").replacen("{}", &names, 1),
        }
    }

    /// A friend's name as the question says it: the name it was placed with when its quests or its creator call it so, else its definition's.
    pub(super) fn friend_name(&self, i: usize) -> String {
        let e = &self.loaded.entities[i];
        let given = self.project.db.quests.iter().find(|q| !e.name.is_empty() && q.giver == e.name && !q.giver_name.trim().is_empty()).map(|q| tr(&q.giver_name));
        given.unwrap_or_else(|| self.display_name(i))
    }

    /// What it leads to: they turn on the party; the standing a death costs; the quests that would be cancelled.
    fn ask_notes(&self, m: &AttackAsk) -> Vec<String> {
        let mut out = vec![tr_ui("They will not forgive it.").into_owned()];
        let (mut said, mut quests) = (Vec::new(), Vec::new());
        for i in m.friends.iter().filter_map(|u| self.uid_index(*u)) {
            // (Nobody's death: nothing it would cost.)
            if self.cannot_die(i) {
                out.push(tr_ui("{} can't be killed.").replacen("{}", &self.friend_name(i), 1));
                continue;
            }
            let e = &self.loaded.entities[i];
            let id = self.faction_id(e);
            if let Some(f) = self.project.config.factions.get(&id).filter(|f| !f.kills_dont_matter && !said.contains(&id)) {
                out.push(tr_ui("A death costs standing with {}.").replacen("{}", &tr(&f.name), 1));
                said.push(id);
            }
            for q in self.project.db.quests.iter().filter(|q| q.has_giver() && !q.goes_on_without_giver && (q.giver == e.name || q.giver == e.def)) {
                if self.world.quest(&q.id).is_some_and(|p| p.status == crate::quest::QuestStatus::Active) && !quests.contains(&q.id) {
                    out.push(tr_ui("A death cancels the quest {}.").replacen("{}", &tr(&q.title), 1));
                    quests.push(q.id.clone());
                }
            }
        }
        out
    }

    /// Row `k` (English: the runtime's `draw_text` translates it).
    fn ask_row(&self, m: &AttackAsk, k: usize) -> &'static str {
        match (k, &m.then) {
            (0, _) => "Leave it",
            (_, Then::Go { name, .. }) if !name.is_empty() => "Do it anyway",
            _ => "Attack",
        }
    }

    pub(super) fn draw_attack_ask(&self) {
        let Some(m) = &self.nerves.ask else { return };
        let _font = text::role(Role::Ui);
        let lay = self.ask_layout(m);
        let p = lay.panel;
        let (title, row, small) = lay.sizes;
        skin::panel(p.x, p.y, p.w, p.h);
        let pad = skin::inset() + 6.0 * super::ui::text_scale().max(1.0);
        for (k, l) in lay.title.iter().enumerate() {
            draw_plain(l, p.x + pad, lay.title_y + k as f32 * title * 1.25, title, skin::title());
        }
        for (k, l) in lay.note.iter().enumerate() {
            draw_plain(l, p.x + pad, lay.note_y + k as f32 * (small * 1.35).round(), small, skin::dim());
        }
        for (k, r) in lay.rows.iter().enumerate() {
            let lit = k == m.sel;
            if lit && !skin::cursor(*r, Color::new(0.85, 0.72, 0.38, 0.28)) {
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, skin::line(0.9));
            }
            let c = if k == 1 { skin::outline(skin::Outline::Foe) } else if lit { skin::highlight() } else { skin::normal() };
            draw_text(self.ask_row(m, k), r.x + 12.0, r.y + r.h * 0.5 + row * 0.35, row, c);
        }
        let hint = super::lockmenu::HINT;
        let hw = super::hints::measure_hint(hint, small);
        super::hints::draw_hint(hint, p.x + (p.w - hw) / 2.0, skin::hint_baseline(p.bottom()), small, skin::dim());
    }

    /// `attack_ask=`: the open question, `NAME,NAME:leave|attack` (the row chosen now), else `-`.
    pub(super) fn attack_ask_status(&self) -> String {
        let Some(m) = &self.nerves.ask else { return "-".into() };
        let names: Vec<String> = m
            .friends
            .iter()
            .filter_map(|u| self.uid_index(*u))
            .map(|i| {
                let e = &self.loaded.entities[i];
                if e.name.is_empty() { e.def.clone() } else { e.name.clone() }
            })
            .collect();
        format!("{}:{}", names.join(","), if m.sel == 1 { "attack" } else { "leave" })
    }

    /// What the open question says about the attack (for tests).
    pub fn attack_ask_text(&self) -> Vec<String> {
        let _in = self.put_in_place();
        self.nerves.ask.as_ref().map_or(Vec::new(), |m| self.ask_notes(m))
    }

    /// Screen position of an answer of the open question (`yes`, `no`), for automated play.
    pub fn attack_answer_pos(&self, which: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let m = self.nerves.ask.as_ref()?;
        let k = match which {
            "no" | "leave" => 0,
            "yes" | "attack" => 1,
            _ => return None,
        };
        Some(self.ask_layout(m).rows[k].center())
    }
}
