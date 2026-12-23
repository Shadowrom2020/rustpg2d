//! Healing companions: a *Heal* spell or a healing item (one whose *on use* heals) asks whom to
//! heal while companions are on the map: a short pause with a "Heal whom?" bar listing the
//! player and the companions (Left / Right and E, a click on a character or its HUD row; Esc
//! cancels and nothing is spent). Also the party's rows under the player's HUD panel (the hero's
//! first; a left click walks that one alone, `walking.rs`, a right click opens its window) and healing characters by name (`Action::HealCharacter`, `heal_character`).

use gfx::prelude::*;

use super::skin;

use super::input::{self, Act};
use super::{Game, RtEntity};
use crate::defs::UseTarget;
use crate::events::runner::ActionCtx;
use super::Source;
use crate::events::{Action, GameEvent};
use super::text::{draw_text, measure_text};

/// What the chosen character is healed with.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum HealSource {
    Item(String),
    Spell(String),
    /// A class action that heals (Lay on Hands outside a fight), by its id.
    ClassAct(String),
}

/// The open "Heal whom?" choice.
#[derive(Clone, Debug)]
pub(super) struct HealPick {
    source: HealSource,
    /// Who heals: the hero, or the party member who casts or whose item it is (0.44).
    by: super::turns::Who,
    /// The candidates: `None` = the player, else a companion's entity uid.
    choices: Vec<Option<u32>>,
    sel: usize,
    /// Mouse position when last looked at: pointing at a candidate selects it once it moves.
    mouse: Vec2,
}

/// Where the "heal whom?" bar's parts are (screen pixels).
struct BarLayout {
    panel: Rect,
    title: String,
    names: Vec<String>,
    buttons: Vec<Rect>,
}

const HINT: &str = "Click or {key:left} / {key:right} + {key:confirm}: heal   {key:cancel}: cancel";

/// Size of a companion's HUD row (screen pixels).
const ROW_W: f32 = 176.0;
const ROW_H: f32 = 34.0;

impl Game {
    /// Companions on this map that can be healed (entity indices).
    pub(super) fn healable_companions(&self) -> Vec<usize> {
        (0..self.loaded.entities.len()).filter(|&i| self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].active && self.loaded.entities[i].max_hp > 0).collect()
    }

    /// Whether an item heals when used (a *Heal player* among its *on use* actions).
    pub(super) fn heals(&self, item: &str) -> bool {
        fn any_heal(actions: &[Action]) -> bool {
            let mut found = false;
            crate::events::walk_actions(actions, &mut |a| {
                if let Action::Heal { amount } = a {
                    found |= *amount > 0;
                }
            });
            found
        }
        let ev = GameEvent::UseItem { item: item.to_string() };
        self.item_use_heals(item) || self.project.db.item(item).is_some_and(|d| d.on_use.iter().any(|t| t.on.matches(&ev) && any_heal(&t.actions)))
    }

    /// Starts the target choice for a healing item or a Heal spell when there is someone besides
    /// the player to heal. Returns true when the use is taken care of (the choice is open, or the
    /// item went straight to its only possible target / can't be used); false = heal the player
    /// at once, as without companions.
    pub(super) fn start_heal_pick(&mut self, source: HealSource) -> bool {
        self.start_heal_pick_by(super::turns::Who::Player, source)
    }

    /// [`Self::start_heal_pick`] for a heal by `by`: the hero, or a party member casting or using an item of its own bag
    /// (0.44; the hero is among those it may heal). False = `by` heals itself at once.
    pub(super) fn start_heal_pick_by(&mut self, by: super::turns::Who, source: HealSource) -> bool {
        let use_on = match &source {
            HealSource::Item(id) => {
                if !self.heals(id) {
                    return false;
                }
                self.project.db.item(id).map_or(UseTarget::Player, |d| d.use_on)
            }
            HealSource::Spell(_) | HealSource::ClassAct(_) => UseTarget::Choose,
        };
        if use_on == UseTarget::Player {
            return false;
        }
        let mut choices: Vec<Option<u32>> = self.healable_companions().into_iter().map(|i| Some(self.loaded.entities[i].uid)).collect();
        // In a fight a potion is given to an ally within reach (the SRD: an action within 5 ft).
        let fight_far = self.fight.is_some() && matches!(source, HealSource::Item(_)) && !choices.is_empty();
        if self.fight.is_some() && matches!(source, HealSource::Item(_)) {
            choices.retain(|c| c.is_some_and(|uid| self.who_dist(super::turns::Who::Player, super::turns::Who::Npc(uid)) <= 1));
        }
        if use_on == UseTarget::Choose {
            choices.insert(0, None);
        }
        match choices.len() {
            0 if fight_far => {
                // (Nothing given: what it took stays, the Bonus Action of a potion, else the action.)
                let bonus = matches!(&source, HealSource::Item(id) if self.project.db.item(id).is_some_and(super::drunk_as_bonus));
                if let Some(c) = &mut self.fight {
                    if bonus {
                        c.turn.bonus = false;
                    } else {
                        c.turn.action = false;
                    }
                }
                self.ui.toast(crate::lang::tr_ui("Too far away").into_owned());
                true
            }
            0 => {
                let name = match &source {
                    HealSource::Item(id) => self.project.db.item(id).map_or(id.clone(), |d| d.name.clone()),
                    HealSource::Spell(id) | HealSource::ClassAct(id) => id.clone(),
                };
                self.ui.toast(format!("{name} is for companions - none is here."));
                true
            }
            // Only the player (no companion here): as before.
            1 if choices[0].is_none() => false,
            1 => {
                self.apply_heal(&source, by, choices[0]);
                true
            }
            _ => {
                // The most hurt one first (by share of HP), so E heals whoever needs it most.
                let share = |c: &Option<u32>| match c {
                    None => self.hp() as f32 / self.player_max_hp().max(1) as f32,
                    Some(uid) => self.loaded.entities.iter().find(|e| e.uid == *uid).map_or(1.0, |e| e.hp as f32 / e.max_hp.max(1) as f32),
                };
                let sel = (0..choices.len()).min_by(|a, b| share(&choices[*a]).total_cmp(&share(&choices[*b]))).unwrap_or(0);
                self.heal_pick = Some(HealPick { source, by, choices, sel, mouse: input::mouse_pos() });
                true
            }
        }
    }

    pub(super) fn heal_picking(&self) -> bool {
        self.heal_pick.is_some()
    }

    /// The choice's input (it pauses the world). Returns true while it is open.
    pub(super) fn update_heal_pick(&mut self) -> bool {
        let Some(pick) = &self.heal_pick else { return false };
        let n = pick.choices.len();
        let mut sel = pick.sel;
        if input::act_pressed(Act::Cancel) || input::mouse_pressed(MouseButton::Right) {
            self.heal_pick = None;
            self.ui.toast("Cancelled".into());
            return true;
        }
        if input::act_pressed(Act::Left) || input::act_pressed(Act::Up) {
            sel = (sel + n - 1) % n;
        }
        if input::act_pressed(Act::Right) || input::act_pressed(Act::Down) {
            sel = (sel + 1) % n;
        }
        let mut chosen = input::act_pressed(Act::Confirm) || input::act_pressed(Act::Attack);
        // The mouse: pointing at a candidate selects it, a click heals it at once.
        let (m, moved) = (input::mouse_pos(), input::mouse_pos() != pick.mouse);
        let under = self.heal_choice_at(m);
        if let Some(k) = under.filter(|_| moved || input::mouse_pressed(MouseButton::Left)) {
            sel = k;
            chosen |= input::mouse_pressed(MouseButton::Left);
        }
        let pick = self.heal_pick.as_mut().expect("checked above");
        pick.sel = sel;
        pick.mouse = m;
        if chosen {
            let (source, by, target) = (pick.source.clone(), pick.by, pick.choices[sel]);
            self.heal_pick = None;
            self.apply_heal(&source, by, target);
        }
        true
    }

    /// The choice under a screen point: a name in the bar, a HUD row, a companion or the player
    /// on the map.
    fn heal_choice_at(&self, p: Vec2) -> Option<usize> {
        let pick = self.heal_pick.as_ref()?;
        let bar = self.heal_bar(pick);
        if let Some(k) = bar.buttons.iter().position(|r| r.contains(p)) {
            return Some(k);
        }
        if bar.panel.contains(p) {
            return None;
        }
        for (who, r) in self.party_rows() {
            if r.contains(p) {
                let uid = who.map(|k| self.loaded.entities[k].uid);
                return pick.choices.iter().position(|c| *c == uid);
            }
        }
        let w = self.mouse_world_at(p);
        if let Some(i) = self.entity_under(w) {
            let uid = self.loaded.entities[i].uid;
            if let Some(k) = pick.choices.iter().position(|c| *c == Some(uid)) {
                return Some(k);
            }
        }
        let ts = self.ts();
        let me = Rect::new(self.player.pos.x - ts / 2.0, self.player.pos.y - ts * 1.5, ts, ts * 1.5);
        me.contains(w).then(|| pick.choices.iter().position(Option::is_none)).flatten()
    }

    /// `by` heals `target` (None = the player) with the item or spell.
    fn apply_heal(&mut self, source: &HealSource, by: super::turns::Who, target: Option<u32>) {
        let who = target.filter(|uid| self.uid_index(*uid).is_some()).map_or(super::turns::Who::Player, super::turns::Who::Npc);
        match source {
            HealSource::Spell(id) => {
                self.cast_heal_on(id, by, who);
            }
            // (A member's item comes out of its own bag, 0.44.)
            HealSource::Item(item) if by != super::turns::Who::Player => self.member_item_on(item, by, who),
            HealSource::Item(item) => match target.and_then(|uid| self.uid_index(uid)) {
                None => self.use_item_now(item),
                Some(i) => self.use_item_on(item, i),
            },
            HealSource::ClassAct(id) => {
                if let Err(why) = self.class_heal_outside(id, by, who) {
                    self.ui.toast(crate::lang::tr_ui(why).into_owned());
                }
            }
        }
    }

    /// Uses a healing item on character `i`: its *on use* actions run with the character as
    /// "self", and *Heal player* heals it instead.
    fn use_item_on(&mut self, item: &str, i: usize) {
        let uid = self.loaded.entities[i].uid;
        let anim = self.project.db.item(item).map(|d| d.use_anim.clone()).unwrap_or_default();
        self.animate_on(&anim, super::animations::AnimTarget::Npc(uid));
        let actions = self.collect(&GameEvent::UseItem { item: item.to_string() }, &Source::Item(item.to_string()));
        // A magic item's own effect (a potion's healing) on the character.
        if self.use_magic_item(item, super::turns::Who::Npc(uid)) {
            for (a, _) in actions {
                let a = redirect_heals(a);
                self.runner.push(&[a], &ActionCtx { owner: Some(uid), ..Default::default() });
            }
            if self.project.db.item(item).is_some_and(|d| d.consumable) {
                self.world.take_item(item, 1);
            }
            return;
        }
        if actions.is_empty() {
            self.ui.toast("Nothing happens.".into());
            return;
        }
        for (a, _) in actions {
            let a = redirect_heals(a);
            self.runner.push(&[a], &ActionCtx { owner: Some(uid), ..Default::default() });
        }
        if self.project.db.item(item).is_some_and(|d| d.consumable) {
            self.world.take_item(item, 1);
        }
    }

    /// Heals character `i` by `amount` (negative hurts it); a companion's HP is saved.
    pub(super) fn heal_entity(&mut self, i: usize, amount: i32) {
        let e = &self.loaded.entities[i];
        if e.max_hp <= 0 {
            return;
        }
        if amount < 0 {
            self.damage_entity(i, -amount);
            return;
        }
        let name = self.entity_display_name(e.uid).unwrap_or_else(|| e.name.clone());
        let target = self.loaded.entities[i].name.clone();
        let amount = self.heal_hook(&target, amount);
        if amount <= 0 {
            return;
        }
        // In a fight a fighter is healed the fight's way: at 0 HP it gets up again (no longer
        // unconscious, its death saves cleared), and keeps fighting.
        let who = super::turns::Who::Npc(self.loaded.entities[i].uid);
        if self.fight.as_ref().is_some_and(|c| c.fighter(who).is_some()) {
            self.combat_heal(who, amount);
        } else {
            let e = &mut self.loaded.entities[i];
            e.hp = (e.hp + amount).min(e.max_hp);
        }
        self.ui.toast(format!("{name} +{amount} HP"));
        self.companion_healed(i);
    }

    /// The `heal` script hook: how much healing `target` ("player" or a character's name) gets.
    pub(super) fn heal_hook(&mut self, target: &str, amount: i32) -> i32 {
        if !self.hooked("heal") {
            return amount;
        }
        let m = self.hook("heal", crate::hooks::map([("target", target.into()), ("amount", (amount as i64).into())]));
        crate::hooks::int(&m, "amount", amount as i64).clamp(0, i32::MAX as i64) as i32
    }

    /// `Action::HealCharacter`: `"player"` heals the player.
    pub(super) fn heal_character(&mut self, target: &str, amount: i32, owner: Option<u32>) {
        if target.eq_ignore_ascii_case("player") {
            self.heal(amount);
        } else if let Some(i) = self.entity_index(target, owner) {
            self.heal_entity(i, amount);
        } else {
            eprintln!("[events] Heal character: no character '{target}' here");
        }
    }

    /// The party's HUD rows under the player's panel while companions are here: the hero's first (`None`), then one per
    /// companion (its entity index); (who, screen rect).
    pub(super) fn party_rows(&self) -> Vec<(Option<usize>, Rect)> {
        if self.ui_hidden || !self.combat.enabled() {
            return Vec::new();
        }
        let members = self.healable_companions();
        if members.is_empty() {
            return Vec::new();
        }
        let top = self.hud_bottom.get() + 6.0;
        std::iter::once(None).chain(members.into_iter().map(Some)).enumerate().map(|(k, who)| (who, Rect::new(10.0, top + k as f32 * (ROW_H + 4.0), ROW_W, ROW_H))).collect()
    }

    /// A click on a party row (`walking.rs`): the left button walks that one alone (on the one walked alone: the whole
    /// party again), the right opens its window (the hero's: the character window). In a fight the left opens the
    /// window too (walking alone waits for the fight's end). Returns true if a row was clicked.
    pub(super) fn click_companion_row(&mut self) -> bool {
        let (left, right) = (input::mouse_pressed(MouseButton::Left), input::mouse_pressed(MouseButton::Right));
        if !left && !right {
            return false;
        }
        let m = input::mouse_pos();
        let Some((who, _)) = self.party_rows().into_iter().find(|(_, r)| r.contains(m)) else { return false };
        match who {
            _ if left && self.fight.is_none() => self.row_walk(who),
            Some(i) => self.open_companion_window(i),
            None => self.open_tab(super::charwin::WinTab::Character),
        }
        true
    }

    /// Screen center of a party row (automated play-throughs): "player" (or "hero") the hero's, else a member's by
    /// name.
    pub fn party_row_pos(&self, name: &str) -> Option<Vec2> {
        let hero = name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("hero");
        self.party_rows()
            .into_iter()
            .find(|(who, _)| match who {
                None => hero,
                Some(i) => !hero && (self.loaded.entities[*i].name.eq_ignore_ascii_case(name) || self.display_name(*i).eq_ignore_ascii_case(name)),
            })
            .map(|(_, r)| r.center())
    }

    /// One row per companion: head, name and an HP bar; highlighted while chosen to be healed, and in a fight while
    /// the player plays its turn (the button's hot fill and a bright edge).
    pub(super) fn draw_companion_rows(&self) {
        let chosen = self.heal_pick.as_ref().and_then(|p| p.choices[p.sel]);
        let acting = self.played_member();
        let gold = Color::new(0.85, 0.72, 0.38, 1.0);
        let m = input::mouse_pos();
        let rows = self.party_rows();
        // (Pointed at outside a fight: what its clicks do, under the rows.)
        if let Some((who, _)) = rows.iter().find(|(_, r)| r.contains(m)).filter(|_| self.fight.is_none() && self.mouse.world) {
            let last = rows.last().map_or(0.0, |(_, r)| r.bottom());
            let hint = if self.row_walked(*who) { "Click: the whole party again   Right-click: window" } else { "Click: walk alone   Right-click: window" };
            let d = draw_text(hint, 12.0, last + 16.0, 14.0, skin::dim());
            self.hud_text(12.0, last + 16.0, d);
        }
        for (who, r) in rows {
            let walked = self.row_walked(who);
            let Some(i) = who else {
                self.draw_hero_row(r, walked, chosen.is_none() && self.heal_pick.is_some());
                continue;
            };
            let e = &self.loaded.entities[i];
            let lit = chosen == Some(e.uid);
            self.hud_part(r);
            let turn = acting == Some(e.uid);
            draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(turn || walked, Color::new(0.05, 0.05, 0.1, 0.78)));
            let (width, edge) = if lit { (2.5, Color::new(0.5, 1.0, 0.55, 1.0)) } else if turn { (3.0, Color::new(1.0, 0.86, 0.45, 1.0)) } else if walked { (3.0, skin::highlight()) } else { (1.5, gold) };
            draw_rectangle_lines(r.x, r.y, r.w, r.h, width, edge);
            let head = Rect::new(r.x + 3.0, r.y + 3.0, r.h - 6.0, r.h - 6.0);
            draw_rectangle(head.x, head.y, head.w, head.h, Color::new(0.0, 0.0, 0.0, 0.45));
            self.draw_entity_portrait(e.uid, head);
            let name = self.entity_display_name(e.uid).unwrap_or_else(|| e.name.clone());
            let tx = head.right() + 6.0;
            let (hp, hp_col) = if self.is_down(i) { (crate::lang::tr_ui("DOWN").into_owned(), skin::text(skin::Text::Negative, Color::new(1.0, 0.35, 0.35, 1.0))) } else { (format!("{}/{}", e.hp, e.max_hp), skin::dim()) };
            let hp_w = super::text::measure_plain(&hp, 14.0).width;
            // (The name, content, cut short before the HP: "Elfischer Waldläufer".)
            let name = super::text::fit_plain(&name, 16.0, r.right() - hp_w - 12.0 - tx);
            super::text::draw_plain(&name, tx, r.y + 14.0, 16.0, Color::new(1.0, 0.86, 0.45, 1.0));
            // Its orders, when not the usual (attack, following).
            if let Some(l) = &e.companion {
                let mut tag = match l.order {
                    crate::state::Order::Attack => String::new(),
                    o => o.label().to_uppercase(),
                };
                if l.post.is_some() {
                    tag = if tag.is_empty() { "STAY".into() } else { format!("{tag} STAY") };
                }
                // (Only when it fits between the name and the HP.)
                let tag = crate::lang::tr_ui(&tag).into_owned();
                let nw = super::text::measure_plain(&name, 16.0).width;
                if !tag.is_empty() && tx + nw + 6.0 + super::text::measure_plain(&tag, 12.0).width <= r.right() - hp_w - 10.0 {
                    super::text::draw_plain(&tag, tx + nw + 6.0, r.y + 13.0, 12.0, Color::new(0.55, 0.8, 1.0, 1.0));
                }
            }
            let (bw, by) = (r.right() - tx - 6.0, r.y + 20.0);
            let share = (e.hp as f32 / e.max_hp.max(1) as f32).clamp(0.0, 1.0);
            draw_rectangle(tx - 1.0, by - 1.0, bw + 2.0, 9.0, Color::new(0.0, 0.0, 0.0, 0.7));
            let col = if share > 0.5 { Color::new(0.3, 0.8, 0.35, 1.0) } else if share > 0.25 { Color::new(0.9, 0.7, 0.2, 1.0) } else { Color::new(0.9, 0.2, 0.2, 1.0) };
            draw_rectangle(tx, by, bw * share, 7.0, col);
            // Ammunition of a bow the player gave it (red when out).
            if let Some((kind, n)) = self.companion_ammo(i) {
                let icon = self.project.db.item(&kind).map(|d| d.icon.clone());
                let ax = r.right() + 4.0;
                draw_rectangle(ax, r.y, 54.0, r.h, Color::new(0.05, 0.05, 0.1, 0.78));
                if let Some(s) = icon {
                    self.assets.draw_icon_in(&s, Rect::new(ax + 2.0, r.y + 7.0, 20.0, 20.0), WHITE);
                }
                draw_text(format!("x{n}"), ax + 24.0, r.y + 22.0, 16.0, if n == 0 { Color::new(1.0, 0.35, 0.35, 1.0) } else { skin::normal() });
            }
            super::text::draw_plain(&hp, r.right() - hp_w - 6.0, r.y + 14.0, 14.0, hp_col);
        }
    }

    /// The hero's party row (`walking.rs`): portrait, name and HP bar as a member's; highlighted while the hero walks
    /// alone (`walked`), or chosen to be healed (`lit`).
    fn draw_hero_row(&self, r: Rect, walked: bool, lit: bool) {
        self.hud_part(r);
        draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(walked, Color::new(0.05, 0.05, 0.1, 0.78)));
        let (width, edge) = if lit { (2.5, Color::new(0.5, 1.0, 0.55, 1.0)) } else if walked { (3.0, skin::highlight()) } else { (1.5, Color::new(0.85, 0.72, 0.38, 1.0)) };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, width, edge);
        let head = Rect::new(r.x + 3.0, r.y + 3.0, r.h - 6.0, r.h - 6.0);
        draw_rectangle(head.x, head.y, head.w, head.h, Color::new(0.0, 0.0, 0.0, 0.45));
        if let Some(a) = self.player_appearance() {
            let (fw, fh) = self.character_frame_size(&a);
            let scale = ((head.w - 2.0) / fw).min((head.h - 2.0) / fh);
            let (w, h) = (fw * scale, fh * scale);
            self.draw_character_in(&a, &self.player_gear(), Rect::new(head.x + (head.w - w) / 2.0, head.bottom() - 1.0 - h, w, h));
        }
        let name = if self.world.player_name.trim().is_empty() { crate::lang::tr_ui("Hero").into_owned() } else { self.world.player_name.trim().to_string() };
        let (hp, max) = (self.shown_hp(super::turns::Who::Player).0.max(0), self.player_max_hp().max(1));
        let hp_text = format!("{hp}/{max}");
        let tx = head.right() + 6.0;
        let hp_w = super::text::measure_plain(&hp_text, 14.0).width;
        let name = super::text::fit_plain(&name, 16.0, r.right() - hp_w - 12.0 - tx);
        super::text::draw_plain(&name, tx, r.y + 14.0, 16.0, Color::new(1.0, 0.86, 0.45, 1.0));
        let (bw, by) = (r.right() - tx - 6.0, r.y + 20.0);
        let share = (hp as f32 / max as f32).clamp(0.0, 1.0);
        draw_rectangle(tx - 1.0, by - 1.0, bw + 2.0, 9.0, Color::new(0.0, 0.0, 0.0, 0.7));
        let col = if share > 0.5 { Color::new(0.3, 0.8, 0.35, 1.0) } else if share > 0.25 { Color::new(0.9, 0.7, 0.2, 1.0) } else { Color::new(0.9, 0.2, 0.2, 1.0) };
        draw_rectangle(tx, by, bw * share, 7.0, col);
        super::text::draw_plain(&hp_text, r.right() - hp_w - 6.0, r.y + 14.0, 14.0, skin::dim());
    }

    /// The bar's layout: a title, one button per candidate (name and HP), the hint; at the
    /// bottom of the screen (toasts use the top).
    fn heal_bar(&self, pick: &HealPick) -> BarLayout {
        let label = |c: &Option<u32>| match c {
            None => format!("{} {}/{}", self.world.player_name.trim(), self.hp(), self.player_max_hp()),
            Some(uid) => self.loaded.entities.iter().find(|e| e.uid == *uid).map_or("?".into(), |e| format!("{} {}/{}", self.entity_display_name(e.uid).unwrap_or_else(|| e.name.clone()), e.hp, e.max_hp)),
        };
        let what = match &pick.source {
            HealSource::Item(id) => self.project.db.item(id).map_or(id.clone(), |d| d.name.clone()),
            HealSource::Spell(id) => self.project.db.spell(id).map_or(id.clone(), |d| d.name.clone()),
            HealSource::ClassAct(id) => self.class_acts(super::turns::Who::Player).into_iter().find(|a| a.id == *id).map_or(id.clone(), |a| a.name),
        };
        let title = format!("{what}: heal whom?");
        let names: Vec<String> = pick.choices.iter().map(label).collect();
        let widths: Vec<f32> = names.iter().map(|n| measure_text(n, None, 20, 1.0).width + 24.0).collect();
        let row_w = widths.iter().sum::<f32>() + 8.0 * (names.len() as f32 - 1.0);
        let w = row_w.max(super::hints::measure_hint(HINT, 16.0)).max(measure_text(&title, None, 22, 1.0).width) + 32.0;
        let h = 96.0;
        let panel = Rect::new((screen_width() - w) / 2.0, screen_height() - h - 24.0, w, h);
        let mut cx = panel.x + (w - row_w) / 2.0;
        let buttons = widths
            .iter()
            .map(|bw| {
                let r = Rect::new(cx, panel.y + 36.0, *bw, 28.0);
                cx += bw + 8.0;
                r
            })
            .collect();
        BarLayout { panel, title, names, buttons }
    }

    /// The "Heal whom?" bar and a ring around the chosen character.
    pub(super) fn draw_heal_pick(&self) {
        let Some(pick) = &self.heal_pick else { return };
        let t = get_time() as f32;
        let BarLayout { panel: p, title, names, buttons } = self.heal_bar(pick);
        draw_rectangle(p.x, p.y, p.w, p.h, Color::new(0.05, 0.05, 0.1, 0.88));
        draw_rectangle_lines(p.x, p.y, p.w, p.h, 2.5, Color::new(0.85, 0.72, 0.38, 1.0));
        let tw = measure_text(&title, None, 22, 1.0).width;
        draw_text(&title, p.x + (p.w - tw) / 2.0, p.y + 26.0, 22.0, Color::new(1.0, 0.86, 0.45, 1.0));
        for (k, (n, r)) in names.iter().zip(&buttons).enumerate() {
            let lit = k == pick.sel;
            draw_rectangle(r.x, r.y, r.w, r.h, if lit { Color::new(0.2, 0.45, 0.25, 0.95) } else { Color::new(0.15, 0.15, 0.2, 0.9) });
            if lit {
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color::new(0.5, 1.0, 0.55, 1.0));
            }
            draw_text(n, r.x + 12.0, r.y + 20.0, 20.0, skin::normal());
        }
        let hw = super::hints::measure_hint(HINT, 16.0);
        super::hints::draw_hint(HINT, p.x + (p.w - hw) / 2.0, skin::hint_baseline(p.y + p.h), 16.0, skin::dim());
        // The chosen character on the map.
        let pos = match pick.choices[pick.sel] {
            None => Some(self.player.pos),
            Some(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map(|e: &RtEntity| e.body.pos),
        };
        if let Some(p) = pos {
            let s = self.seen_on_screen(p);
            let scale = self.view_scale();
            let pulse = 0.6 + 0.3 * (t * 6.0).sin();
            draw_ellipse_lines(s.x, s.y - 2.0 * scale, 16.0 * scale, 7.0 * scale, 0.0, 2.5, Color::new(0.5, 1.0, 0.55, pulse));
            let top = self.above(p, self.ts() * 1.6);
            let bob = (t * 5.0).sin() * 3.0;
            draw_triangle(vec2(top.x - 8.0, top.y - 12.0 + bob), vec2(top.x + 8.0, top.y - 12.0 + bob), vec2(top.x, top.y + bob), Color::new(0.5, 1.0, 0.55, 0.95));
        }
    }

    /// `status()`: the chosen target while choosing (`heal:<name>`), else `-`.
    pub(super) fn heal_pick_status(&self) -> String {
        let Some(p) = &self.heal_pick else { return "-".into() };
        match p.choices[p.sel] {
            None => "heal:player".into(),
            Some(uid) => format!("heal:{}", self.loaded.entities.iter().find(|e| e.uid == uid).map_or("?".into(), |e| e.name.clone())),
        }
    }
}

/// Actions of an item used by / on someone else than the player: *Heal player* heals that
/// character ("self"), effects applied to / cured on "player" go to it instead.
pub(super) fn redirect_heals(a: Action) -> Action {
    match a {
        Action::Heal { amount } => Action::HealCharacter { target: "self".into(), amount },
        Action::ApplyEffect { target, effect } if target == "player" => Action::ApplyEffect { target: "self".into(), effect },
        Action::CureEffect { target, kind } if target == "player" => Action::CureEffect { target: "self".into(), kind },
        Action::If { conditions, then, otherwise } => Action::If { conditions, then: then.into_iter().map(redirect_heals).collect(), otherwise: otherwise.into_iter().map(redirect_heals).collect() },
        a => a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heals_are_redirected_inside_ifs() {
        let a = Action::If { conditions: vec![], then: vec![Action::Heal { amount: 4 }], otherwise: vec![Action::Heal { amount: -1 }, Action::Autosave] };
        let Action::If { then, otherwise, .. } = redirect_heals(a) else { panic!() };
        assert_eq!(then, vec![Action::HealCharacter { target: "self".into(), amount: 4 }]);
        assert_eq!(otherwise[0], Action::HealCharacter { target: "self".into(), amount: -1 });
        assert_eq!(otherwise[1], Action::Autosave);
    }
}
