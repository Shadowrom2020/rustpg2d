//! The fight's screen: the turn order bar (top), the action bar with movement and the action /
//! bonus / reaction marks (bottom), the reachable tiles, the path, the cursor, the hit chance
//! and cover of the target under it, the fight log; and the player's input on their turns.

use gfx::prelude::*;

use super::{Aim, Side, TurnAct, Who};
use crate::grid::TilePos;
use crate::runtime::attackask::Asked;
use crate::runtime::input::{self, Act};
use crate::runtime::skin;
use crate::runtime::text::{self, draw_plain, draw_text, measure_plain, Role};
use crate::runtime::Game;

const BAR_FONT: f32 = 18.0;
const LOG_LINES: usize = 6;
/// A turn order box's width (interface points), and the narrowest it gets before the bar wraps into rows.
const ORDER_W: f32 = 96.0;
const ORDER_MIN_W: f32 = 64.0;
/// A row of turn order boxes: a box (38) and the gap.
const ORDER_ROW_H: f32 = 42.0;

/// Where the turn order bar's boxes go ([`Game::turn_order_layout`]): the first box's corner, a box's width,
/// boxes a row, a row's height, a row's width, where the bar's panel ends.
pub(in crate::runtime) struct TurnOrderLayout {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub per_row: usize,
    pub row_h: f32,
    pub total: f32,
    pub bottom: f32,
}

/// A fighter's ring just inside `r`, its square on the ground.
fn draw_ring(r: Rect, col: Color) {
    draw_rectangle_lines(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 2.0, col);
}

impl Game {
    /// The player's input on a turn they play: the cursor (arrows, mouse), the action bar (1-8,
    /// Tab / Shift+Tab and Attack, clicks), Confirm on the cursor, End turn.
    pub(super) fn turn_input(&mut self) {
        self.refresh_reach();
        // (At the bottom of a chasm: climbing out offered, once a turn.)
        self.chasm_turn_input();
        if self.chasm_menu_open() {
            return;
        }
        // The choice window (Cast, Class, Attack: strike or throw) takes the input while open.
        if self.fight_menu_input() {
            return;
        }
        let ts = self.ts();
        // The action bar: keys and clicks.
        for (k, act) in Act::QUICK.iter().enumerate() {
            if input::act_pressed(*act) {
                self.pick_act(k);
                return;
            }
        }
        if input::act_pressed(Act::EndTurn) {
            self.pick_act(TurnAct::BAR.len() - 1);
            return;
        }
        let n = TurnAct::BAR.len();
        if input::act_pressed(Act::NextTab) {
            let Some(c) = self.fight.as_mut() else { return };
            c.selected = (c.selected + 1) % n;
        }
        if input::act_pressed(Act::PrevTab) {
            let Some(c) = self.fight.as_mut() else { return };
            c.selected = (c.selected + n - 1) % n;
        }
        if input::act_pressed(Act::Attack) {
            let Some(k) = self.fight.as_ref().map(|c| c.selected) else { return };
            self.pick_act(k);
            return;
        }
        let mouse = input::mouse_pos();
        if input::mouse_pressed(MouseButton::Left) {
            if let Some(k) = self.bar_layout().iter().position(|r| r.contains(mouse)) {
                self.pick_act(k);
                return;
            }
        }
        // The pointer over the HUD (the order, the log, the bar, the hero's panel, a minimap):
        // the cursor stays where it is and the clicks don't reach the world; the keys still work.
        let pointer = !self.hud_has_pointer();
        // A right-click on items lying around picks them up (walking next to them first), one on a door opens or shuts it; else
        // it cancels the aimed action.
        if pointer && input::mouse_pressed(MouseButton::Right) {
            let world = self.mouse_world_at(mouse);
            let t = ((world.x / ts).floor() as i32, (world.y / ts).floor() as i32);
            if !self.piles_at(t).is_empty() {
                self.pick_up_or_walk(t);
                return;
            }
            // On a door, nothing aimed: opened or shut.
            let walks = self.fight.as_ref().is_some_and(|c| c.aim == Aim::Move);
            if let Some(d) = self.fight_door_under(world).filter(|_| walks) {
                if let Err(why) = self.use_door_or_walk(d) {
                    self.ui.toast(crate::lang::tr_ui(why).into_owned());
                }
                return;
            }
        }
        if (pointer && input::mouse_pressed(MouseButton::Right)) || input::act_pressed(Act::Cancel) {
            if let Some(c) = &mut self.fight {
                c.aim = Aim::Move;
            }
        }
        // The cursor.
        let Some(c) = self.fight.as_mut() else { return };
        let mut moved = false;
        // (Along the screen: up is the tile straight above on the diamond grid.)
        for (act, d) in [(Act::Left, (-1, 1)), (Act::Right, (1, -1)), (Act::Up, (-1, -1)), (Act::Down, (1, 1))] {
            if input::act_pressed(act) {
                c.cursor = (c.cursor.0 + d.0, c.cursor.1 + d.1);
                moved = true;
            }
        }
        let world = self.mouse_world_at(mouse);
        // (A figure under the cursor: its tile, not the ground behind its body.)
        let over = self.entity_under(world).map(|i| crate::grid::feet_tile(self.loaded.entities[i].body.pos, ts));
        // (The leaf of a shut door: the door's tile, not the floor behind it.)
        let walks = self.fight.as_ref().is_some_and(|c| c.aim == Aim::Move);
        let shut = self.fight_door_under(world).filter(|d| walks && !self.door_open(*d)).and_then(|d| self.entity_tiles(d).first().copied());
        let over = shut.or(over);
        let Some(c) = self.fight.as_mut() else { return };
        if pointer && !moved && (mouse != c.mouse_last || input::mouse_pressed(MouseButton::Left)) && mouse != Vec2::ZERO {
            c.cursor = over.unwrap_or(((world.x / ts).floor() as i32, (world.y / ts).floor() as i32));
        }
        c.mouse_last = mouse;
        if input::act_pressed(Act::Confirm) || (pointer && input::mouse_pressed(MouseButton::Left)) {
            self.confirm_cursor();
        }
    }

    /// Items on tile `t` for the current fighter: taken at once from its tile or next to it, else
    /// it walks next to them and takes them there.
    pub(super) fn pick_up_or_walk(&mut self, t: TilePos) {
        let Some(me) = self.fight.as_ref().map(|c| c.current().who) else { return };
        let here = self.who_tile(me);
        if here.0.abs_diff(t.0) <= 1 && here.1.abs_diff(t.1) <= 1 {
            self.pick_up_at(me, t);
            return;
        }
        let Some(reach) = self.fight.as_ref().map(|c| c.reach.clone()) else { return };
        let goal = reach.iter().filter(|(p, _)| p.0.abs_diff(t.0) <= 1 && p.1.abs_diff(t.1) <= 1).min_by_key(|(_, (cost, _))| *cost).map(|(p, _)| *p);
        match goal {
            Some(g) => {
                let path = Self::path_to(&reach, here, g);
                if let Some(c) = &mut self.fight {
                    c.then_pick_up = Some(t);
                }
                self.walk(path);
            }
            None => self.ui.toast(crate::lang::tr_ui("Too far").into_owned()),
        }
    }

    /// Bar entry `k` was chosen: an instant action happens, a targeted one aims the cursor.
    pub(super) fn pick_act(&mut self, k: usize) {
        let Some(&act) = TurnAct::BAR.get(k) else { return };
        if let Some(c) = &mut self.fight {
            c.selected = k;
        }
        if let Err(why) = self.take_act(act) {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
    }

    /// The cursor is back to walking (after an action aimed with it).
    fn aim_move(&mut self) {
        if let Some(c) = &mut self.fight {
            c.aim = Aim::Move;
        }
    }

    /// Confirm on the cursor: the aimed act on whoever stands there; without an aim, walk there
    /// (a foe: attack it, walking into reach first).
    pub(in crate::runtime) fn confirm_cursor(&mut self) {
        if let Err(why) = self.confirm_at_cursor() {
            self.ui.toast(crate::lang::tr_ui(why).into_owned());
        }
    }

    /// [`Self::confirm_cursor`], or why nothing came of it.
    pub(super) fn confirm_at_cursor(&mut self) -> Result<(), &'static str> {
        let Some(c) = &self.fight else { return Err("No fight") };
        let (cursor, aim, me) = (c.cursor, c.aim.clone(), c.current().clone());
        // A class action: on whoever the cursor is on, itself included (or itself for those that
        // need no target).
        if let Aim::Feature(id) = &aim {
            if let Asked::Open = self.ask_before(&aim, self.who_at(cursor), cursor) {
                return Ok(());
            }
            let on = self.who_at(cursor).or_else(|| self.class_act_default_target(id)).unwrap_or(me.who);
            // (One that aims at a tile: the tile under the cursor.)
            let tile = self.class_acts(me.who).into_iter().find(|a| a.id == *id).is_some_and(|a| matches!(self.act_target(&a), crate::classes::ActTarget::Tile { .. })).then_some(cursor);
            self.use_class_act_at(id, on, tile)?;
            self.aim_move();
            return Ok(());
        }
        // A spell: at the creature or tile under the cursor.
        if let Aim::Cast(id, slot) = &aim {
            if let Asked::Open = self.ask_before(&aim, self.who_at(cursor), cursor) {
                return Ok(());
            }
            self.confirm_spell(id, *slot)?;
            self.aim_move();
            return Ok(());
        }
        let target = self.who_at(cursor).filter(|w| *w != me.who);
        // A wall that attacks can break (Wall of Ice).
        if target.is_none() && matches!(aim, Aim::Move | Aim::Attack) && self.breakable_at(cursor).is_some() {
            self.strike_wall(cursor)?;
            self.aim_move();
            return Ok(());
        }
        // A thing (a crate, a barrel): attacked when Attack was chosen for it, never by a mere click; on fire, Help puts it out.
        if let Some(i) = self.object_at(cursor).filter(|_| target.is_none() && matches!(aim, Aim::Attack | Aim::Help) && self.friend_at(cursor).is_none()) {
            if aim == Aim::Attack {
                self.strike_object_at(cursor)?;
            } else {
                self.put_out_object(me.who, i)?;
            }
            self.aim_move();
            return Ok(());
        }
        if aim != Aim::Move {
            // (Somebody friendly who isn't in the fight: only by the player's choice, `attackask.rs`.)
            let target = target.or_else(|| self.friend_at(cursor).filter(|_| aim != Aim::Help));
            self.act_on(&aim, target.ok_or("No one there")?)?;
            if self.attack_ask_open() {
                return Ok(());
            }
            self.aim_move();
            return Ok(());
        }
        let foe = target.filter(|t| self.fight.as_ref().and_then(|c| c.fighter(*t)).is_some_and(|f| f.side != me.side));
        if let Some(t) = foe {
            self.act_ready(TurnAct::Attack)?;
            // (A click strikes: walking up rather than throwing the weapon; Attack › Throw throws.)
            let reaches = self.plain_specs(me.who).iter().any(|s| self.can_attack(me.who, t, s).is_ok());
            if reaches {
                return self.act_on(&Aim::Attack, t);
            }
            // Walk where it can be attacked first (a bow: the nearest tile that sees it, not next
            // to it), then attack.
            let Some(reach) = self.fight.as_ref().map(|c| c.reach.clone()) else { return Err("No fight") };
            let here = self.who_tile(me.who);
            let goal = self.attack_spot(me.who, t, &reach);
            match goal {
                Some(g) => {
                    let path = Self::path_to(&reach, here, g);
                    if let Some(c) = &mut self.fight {
                        c.then_attack = Some(t);
                    }
                    self.walk(path);
                }
                None => return Err("Out of reach"),
            }
            return Ok(());
        }
        // An ally at 0 HP next to it: a healing potion given (a Bonus Action).
        if let Some(t) = target {
            let down = self.fight.as_ref().and_then(|c| c.fighter(t)).is_some_and(|f| f.down && !f.out);
            if down && self.who_dist(me.who, t) <= 1 {
                return self.give_potion(me.who, t);
            }
            return Ok(());
        }
        // Items there: picked up (from next to them, else walking up first).
        if !self.piles_at(cursor).is_empty() {
            self.pick_up_or_walk(cursor);
            return Ok(());
        }
        // A shut door: opened (walked up to first).
        if let Some(d) = self.fight_door_at(cursor).filter(|d| !self.door_open(*d)) {
            return self.use_door_or_walk(d);
        }
        let Some(reach) = self.fight.as_ref().map(|c| c.reach.clone()) else { return Err("No fight") };
        // (At the bottom of a chasm a move is the climb out, offered again.)
        if self.in_chasm(me.who) {
            self.offer_climb();
            return Ok(());
        }
        if reach.contains_key(&cursor) {
            let here = self.who_tile(me.who);
            let path = Self::path_to(&reach, here, cursor);
            self.walk(path);
            Ok(())
        } else {
            Err("Too far")
        }
    }

    /// Recomputes the current fighter's reachable tiles when its turn or position changed.
    pub(super) fn refresh_reach(&mut self) {
        let Some(c) = &self.fight else { return };
        let who = c.current().who;
        // (Where the others stand counts too: a foe that died or moved no longer blocks a tile.)
        let others = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.fighter_tiles(who).iter().map(|(_, s, t)| (*s == Side::Party, *t)).collect::<Vec<_>>().hash(&mut h);
            h.finish()
        };
        // (An attack ends a run-up, `Turn::run`.)
        let key = (c.current, c.round, c.turn.moved, c.turn.speed, self.who_tile(who), c.turn.run.len(), others);
        if c.reach_key == Some(key) {
            return;
        }
        let reach = self.reachable(who);
        let Some(c) = self.fight.as_mut() else { return };
        c.reach = reach;
        c.reach_key = Some(key);
    }

    // ---------------------------------------------------------------------------- drawing

    /// The action bar's buttons (screen rectangles).
    pub(in crate::runtime) fn bar_layout(&self) -> Vec<Rect> {
        let _font = text::role(Role::Hud);
        let gap = 4.0;
        let widths: Vec<f32> = TurnAct::BAR.iter().enumerate().map(|(k, a)| measure_plain(&self.bar_text(k, *a), BAR_FONT).width + 16.0).collect();
        // More rows when a row would reach under the HUD buttons in the corner (a narrow screen,
        // a language with long words).
        let room = (2.0 * self.hud_buttons_left() - screen_width() - 16.0).max(200.0);
        let n = widths.len();
        let row_width = |rows: usize| {
            let per = n.div_ceil(rows);
            widths.chunks(per).map(|ws| ws.iter().sum::<f32>() + gap * (ws.len() as f32 - 1.0)).fold(0.0, f32::max)
        };
        let rows = (1..=3).find(|r| row_width(*r) <= room).unwrap_or(3);
        let per = n.div_ceil(rows);
        let h = 28.0;
        let mut out = Vec::new();
        for r in 0..rows {
            let ws = &widths[r * per..((r + 1) * per).min(widths.len())];
            let row_w: f32 = ws.iter().sum::<f32>() + gap * (ws.len() as f32 - 1.0);
            let mut x = (screen_width() - row_w) / 2.0;
            let y = screen_height() - 12.0 - (rows - r) as f32 * (h + gap);
            for w in ws {
                out.push(Rect::new(x, y, *w, h));
                x += w + gap;
            }
        }
        out
    }

    /// Where a button of the fight's action bar is on the screen (its middle; for tests), by its id as
    /// `turn action ID` has it (`attack`, `magic`, `offhand`, `end`…). None outside a fight.
    pub fn fight_button_pos(&self, id: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.fight.as_ref()?;
        let act = TurnAct::parse(id)?;
        let k = TurnAct::BAR.iter().position(|a| *a == act)?;
        self.bar_layout().get(k).map(|r| r.center())
    }

    fn bar_text(&self, k: usize, a: TurnAct) -> String {
        // (Held by a grapple or a restraint with an escape DC: Grapple is Escape.)
        let me = self.fight.as_ref().map(|c| c.current().who).filter(|_| a == TurnAct::Grapple);
        let escape = me.is_some_and(|w| self.escape_dc(w).is_some());
        // (On fire: it is Put out.)
        let burns = me.is_some_and(|w| super::conditions::burning(self.who_conditions(w)));
        let label = crate::lang::tr_ui(if escape { "Escape" } else if burns { "Put out" } else { a.label() });
        match k {
            0..=7 => format!("{} {label}", k + 1),
            _ if a == TurnAct::EndTurn => format!("{label} [{}]", crate::keys::key_text("end_turn").unwrap_or_default()),
            _ => label.into_owned(),
        }
    }

    /// The square a fighter's ring goes round (in the world camera): a big creature's whole space.
    fn ring_rect(&self, who: Who) -> Rect {
        let ts = self.ts();
        let (a, n) = (self.space_anchor(who), self.space_n(who));
        let r = self.on_deck(Rect::new(a.0 as f32 * ts, a.1 as f32 * ts, ts * n as f32, ts * n as f32));
        // (At the bottom of a chasm: round its feet down there.)
        let down = crate::decks::lift(-self.chasm_sink(who));
        Rect::new(r.x + down.x, r.y + down.y, r.w, r.h)
    }

    /// The gold ring of the fighter whose turn it is (in the world camera). Drawn after the light map where there is one, as
    /// [`Self::draw_move_marks`]: where the figure stands is seen in the dark too. The others' rings are dimmed with the world.
    pub(in crate::runtime) fn draw_turn_ring(&self) {
        let Some(c) = &self.fight else { return };
        let me = c.current();
        if !me.out {
            // (Inside a creature: that one's.)
            draw_ring(self.ring_rect(self.swallower(me.who).unwrap_or(me.who)), Color::new(1.0, 0.85, 0.3, 0.9));
        }
    }

    /// Overlays on the map (in the world camera): everyone's ring, what a breath covered. `dimmed`: the light map comes over
    /// them, and the ring of whose turn it is after it (`draw_turn_ring`).
    pub(in crate::runtime) fn draw_fight_world(&self, dimmed: bool) {
        let Some(c) = &self.fight else { return };
        let ts = self.ts();
        let me = c.current();
        // (On a pier or a bridge the marks lie on its top.)
        let tile_rect = |t: TilePos| self.on_deck(Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts));
        // Everyone's ring: party blue, foes red, the current one gold.
        for f in c.order.iter().filter(|f| !f.out) {
            if f.who != me.who && self.swallowed(f.who) {
                continue;
            }
            let r = self.ring_rect(f.who);
            if f.who != me.who {
                draw_ring(r, if f.side == Side::Party { Color::new(0.35, 0.6, 1.0, 0.6) } else { Color::new(1.0, 0.3, 0.25, 0.6) });
            } else if !dimmed {
                self.draw_turn_ring();
            }
            // (A foe the hero can't see: a question mark over its space.)
            if let Some(uid) = f.who.npc() {
                if self.unseen_foe(uid) {
                    // (Standing over its space.)
                    let at = vec2(r.x + r.w / 2.0, r.bottom()) - self.deck_shift(r.center());
                    self.upright(at, || draw_text("?", at.x - 5.0, at.y - r.h - 4.0, 26.0, Color::new(1.0, 0.85, 0.4, 0.95)));
                }
            }
        }
        // (What a breath has just covered.)
        if c.covered.1 > 0.0 {
            for t in &c.covered.0 {
                let r = tile_rect(*t);
                draw_rectangle(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, Color::new(1.0, 0.45, 0.15, 0.34 * c.covered.1.min(1.0)));
            }
        }
    }

    /// The marks of the player's turn on the ground (in the world camera): reachable tiles, the path, a spell's area, the
    /// cursor. Drawn after the light map where there is one: they aren't of the world, and are read in the dark as by day.
    pub(in crate::runtime) fn draw_move_marks(&self) {
        let Some(c) = self.fight.as_ref().filter(|_| self.players_turn()) else { return };
        let (ts, me) = (self.ts(), c.current());
        let tile_rect = |t: TilePos| self.on_deck(Rect::new(t.0 as f32 * ts, t.1 as f32 * ts, ts, ts));
        // Reachable tiles; those whose way leaves a foe's reach (an opportunity attack) in red.
        let here = self.who_tile(me.who);
        let threats = self.threatening_foes(me.who);
        let mn = self.space_n(me.who);
        let provokes = |t: TilePos| !c.turn.disengaged && threats.iter().any(|(f, fnn, r)| crate::srd::combat::space_dist(crate::srd::combat::space_anchor(t, mn), mn, *f, *fnn) > *r);
        // Those reached by a jump over a gap in green, the landings framed.
        let jumped = c.reach.jumped();
        for t in c.reach.keys() {
            let r = tile_rect(*t);
            let jump = jumped.contains(t);
            let col = if *t != here && provokes(*t) { Color::new(1.0, 0.35, 0.25, 0.2) } else if jump { Color::new(0.35, 0.95, 0.5, 0.2) } else { Color::new(0.3, 0.6, 1.0, 0.16) };
            draw_rectangle(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, col);
            if c.reach.leaps.contains_key(t) {
                draw_rectangle_lines(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 2.0, Color::new(0.45, 1.0, 0.6, 0.6));
            }
        }
        if c.aim == Aim::Move && c.reach.contains_key(&c.cursor) && self.who_at(c.cursor).is_none() {
            // (A big mover: the square it would take there.)
            if mn > 1 {
                let a = crate::srd::combat::space_anchor(c.cursor, mn);
                let r = self.on_deck(Rect::new(a.0 as f32 * ts + 2.0, a.1 as f32 * ts + 2.0, ts * mn as f32 - 4.0, ts * mn as f32 - 4.0));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color::new(1.0, 1.0, 1.0, 0.7));
            }
            let path = Self::path_to(&c.reach, here, c.cursor);
            let col = if path.iter().any(|t| provokes(*t)) { Color::new(1.0, 0.45, 0.35, 0.85) } else { Color::new(1.0, 1.0, 1.0, 0.7) };
            let on = |p: Vec2| p + self.deck_shift(p);
            let mut prev = on(vec2((here.0 as f32 + 0.5) * ts, (here.1 as f32 + 0.5) * ts));
            for t in path {
                let p = on(vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts));
                draw_line(prev.x, prev.y, p.x, p.y, 3.0, col);
                prev = p;
            }
        }
        // A teleport's squares (Misty Step, Teleport in a fight): the free ones within its range.
        if let Aim::Cast(id, _) = &c.aim {
            if let Some(d) = self.project.db.spell(id) {
                for t in self.hop_tiles(me.who, d) {
                    let r = tile_rect(t);
                    draw_rectangle(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, Color::new(0.7, 0.4, 1.0, 0.22));
                }
            }
        }
        // A spell's area under the cursor.
        for t in self.aimed_area() {
            let r = tile_rect(t);
            draw_rectangle(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, Color::new(1.0, 0.45, 0.15, 0.28));
        }
        let r = tile_rect(c.cursor);
        let col = match c.aim {
            Aim::Move => Color::new(1.0, 1.0, 1.0, 0.95),
            _ => Color::new(1.0, 0.55, 0.2, 0.95),
        };
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, col);
    }

    /// The tiles of the foes next to `who` that would take an opportunity attack when it leaves
    /// their reach (standing, able to act, their reaction not spent, a melee attack).
    pub(super) fn threatening_foes(&self, who: Who) -> Vec<(TilePos, i32, i32)> {
        let Some(c) = &self.fight else { return Vec::new() };
        let Some(me) = c.fighter(who) else { return Vec::new() };
        // (Each with its space and its melee reach: a glaive's two tiles.)
        c.order
            .iter()
            .filter(|f| f.side != me.side && !f.out && !f.down && self.may_react(f))
            .filter(|f| self.can_strike_leaving(f.who) && !self.apart(f.who))
            .filter_map(|f| Some((f.who, self.melee_spec(f.who)?.reach.max(1))))
            .filter(|(f, r)| self.who_dist(*f, who) <= *r && !self.spaces_walled_off((self.space_anchor(*f), self.space_n(*f)), (self.space_anchor(who), self.space_n(who))))
            .map(|(f, r)| (self.space_anchor(f), self.space_n(f), r))
            .collect()
    }

    /// Where the turn order bar and its *Round* line end (0 outside a fight): toasts go below.
    pub(in crate::runtime) fn fight_bar_bottom(&self) -> f32 {
        match &self.fight {
            // (The bar's panel ends 4 below its last row, the *Round* line's 16-pixel text stands 18 lower.)
            Some(c) if !self.on_title() => self.turn_order_layout(c.order.iter().filter(|f| !f.out).count()).bottom + 22.0,
            _ => 0.0,
        }
    }

    /// Where the turn order bar's boxes go for `n` fighters: between the hero's HUD frame and the screen's right
    /// edge, centred on the screen when there is room; the boxes narrow down to [`ORDER_MIN_W`], then wrap into
    /// rows of the same length.
    pub(in crate::runtime) fn turn_order_layout(&self, n: usize) -> TurnOrderLayout {
        let (gap, y) = (4.0, 8.0);
        let left = (self.hud.right.get() + 12.0).max(8.0);
        let room = (screen_width() - 8.0 - left).max(ORDER_MIN_W);
        let n = n.max(1);
        // (As many boxes in a row as fit at the narrowest; the rows as even as can be.)
        let fit = (((room + gap) / (ORDER_MIN_W + gap)).floor() as usize).max(1);
        let rows = n.div_ceil(fit);
        let per_row = n.div_ceil(rows);
        let w = ((room + gap) / per_row as f32 - gap).clamp(ORDER_MIN_W, ORDER_W);
        let total = per_row as f32 * (w + gap) - gap;
        // (Centred on the screen, unless that reaches into the frame.)
        let x = ((screen_width() - total) / 2.0).max(left);
        TurnOrderLayout { x, y, w, per_row, row_h: ORDER_ROW_H, total, bottom: y + rows as f32 * ORDER_ROW_H - gap + 4.0 }
    }

    /// The bars, the log and the target's hit chance (screen space, after the world).
    pub(in crate::runtime) fn draw_fight_hud(&self, cam: &Camera2D) {
        let Some(c) = &self.fight else { return };
        let _font = text::role(Role::Hud);
        // Turn order (top middle, right of the hero's frame; in rows when many fight).
        let alive: Vec<&super::Fighter> = c.order.iter().filter(|f| !f.out).collect();
        let lay = self.turn_order_layout(alive.len());
        let (x0, y, w) = (lay.x, lay.y, lay.w);
        let panel_h = lay.bottom - (y - 4.0);
        // (Each part of the fight's screen is the HUD's: the pointer there doesn't reach the world.)
        self.hud_part(Rect::new(x0 - 6.0, y - 4.0, lay.total + 12.0, panel_h));
        skin::panel(x0 - 6.0, y - 4.0, lay.total + 12.0, panel_h);
        let d = draw_text(format!("{} {}", crate::lang::tr_ui("Round"), c.round), x0 - 4.0, lay.bottom + 14.0, 16.0, skin::dim());
        self.hud_text(x0 - 4.0, lay.bottom + 14.0, d);
        for (k, f) in alive.iter().enumerate() {
            let cur = f.who == c.current().who;
            let (col, row) = (k % lay.per_row, k / lay.per_row);
            let r = Rect::new(x0 + col as f32 * (w + 4.0), y + row as f32 * lay.row_h, w, 38.0);
            draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(cur, Color::new(0.15, 0.15, 0.2, 0.9)));
            if cur {
                skin::cursor(r, Color::new(1.0, 0.86, 0.45, 1.0));
            }
            // (Smaller, then cut, when wider than its box.)
            let name = self.who_name(f.who);
            let size = text::fit_size(&name, 15.0, w - 8.0, 11.0);
            let name = text::fit_plain(&name, size, w - 8.0);
            let color = if f.side == Side::Party { skin::normal() } else { Color::new(1.0, 0.6, 0.55, 1.0) };
            draw_plain(&name, r.x + 4.0, r.y + 15.0, size, color);
            let (hp, max) = self.shown_hp(f.who);
            skin::color_bar(r.x + 4.0, r.y + 22.0, w - 8.0, 6.0, if max > 0 { hp.max(0) as f32 / max as f32 } else { 0.0 }, Some(if f.side == Side::Party { Color::new(0.3, 0.8, 0.35, 1.0) } else { Color::new(0.85, 0.25, 0.2, 1.0) }));
            let mark = if f.down { format!("{} {}/{}", crate::lang::tr_ui("down"), f.saves.successes, f.saves.failures) } else { format!("{}", f.init) };
            // (Time Stop: the turns in a row its caster has left.)
            let mark = match c.stopped {
                Some((w, n)) if w == f.who => format!("{mark}  +{n} {}", crate::lang::tr_ui("turns")),
                _ => mark,
            };
            // (Inside a creature, which isn't seen on the map: said here.)
            let inside = self.swallowed(f.who);
            let mark = if inside && f.down { format!("{}, {mark}", crate::lang::tr_ui("swallowed")) } else if inside { crate::lang::tr_ui("swallowed").into_owned() } else { mark };
            draw_plain(&mark, r.x + 4.0, r.y + 36.0, text::fit_size(&mark, 12.0, w - 8.0, 9.0), if inside { skin::text(skin::Text::Negative, Color::new(1.0, 0.45, 0.35, 1.0)) } else { skin::dim() });
        }
        // The fight log (bottom left, over the map).
        let lines: Vec<&String> = c.log.iter().rev().take(LOG_LINES).collect();
        let ly = screen_height() - 90.0 - LOG_LINES as f32 * 18.0;
        if !lines.is_empty() {
            let lw = lines.iter().map(|l| measure_plain(l, 16.0).width).fold(0.0, f32::max).min(screen_width() * 0.6) + 12.0;
            self.hud_part(Rect::new(6.0, ly - 16.0, lw, lines.len() as f32 * 18.0 + 8.0));
            draw_rectangle(6.0, ly - 16.0, lw, lines.len() as f32 * 18.0 + 8.0, Color::new(0.0, 0.0, 0.0, 0.45));
        }
        for (k, l) in lines.iter().rev().enumerate() {
            draw_plain(l, 12.0, ly + k as f32 * 18.0, 16.0, Color::new(1.0, 1.0, 1.0, 0.92));
        }
        if !self.players_turn() {
            let who = self.who_name(c.current().who);
            let t = format!("{who}...");
            let tw = measure_plain(&t, 20.0).width;
            skin::toast_box(Rect::new((screen_width() - tw) / 2.0 - 12.0, screen_height() - 44.0, tw + 24.0, 28.0), 1.0);
            let d = draw_plain(&t, (screen_width() - tw) / 2.0, screen_height() - 24.0, 20.0, skin::highlight());
            self.hud_text((screen_width() - tw) / 2.0, screen_height() - 24.0, d);
            // (The Reaction window asks on others' turns.)
            self.draw_fight_menu();
            return;
        }
        // The action bar with the turn's economy above it.
        let rects = self.bar_layout();
        for (k, (act, r)) in TurnAct::BAR.iter().zip(&rects).enumerate() {
            let ok = self.act_ready(*act).is_ok();
            self.hud_part(*r);
            let picked = k == c.selected || matches!((&c.aim, act), (Aim::Attack, TurnAct::Attack) | (Aim::Cast(..), TurnAct::Magic) | (Aim::Feature(_), TurnAct::Class) | (Aim::Help, TurnAct::Help) | (Aim::Grapple, TurnAct::Grapple) | (Aim::Shove, TurnAct::Shove) | (Aim::OffHand, TurnAct::OffHand));
            if !skin::button_picture(*r, picked) {
                draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(picked, Color::new(0.12, 0.12, 0.18, 0.92)));
            }
            if picked {
                skin::cursor(*r, Color::new(1.0, 0.86, 0.45, 1.0));
            }
            draw_plain(&self.bar_text(k, *act), r.x + 8.0, r.y + 19.0, BAR_FONT, if ok || picked { skin::normal() } else { skin::disabled() });
        }
        let top = rects.first().map_or(screen_height() - 40.0, |r| r.y) - 8.0;
        let t = &c.turn;
        let pip = |used: bool| if used { "-" } else { "o" };
        let me = c.current();
        let reacted = !self.may_react(me);
        let econ = format!(
            "{}: {} {}/{}   {} {}   {} {}   {} {}",
            self.who_name(me.who),
            crate::lang::tr_ui("Move"),
            crate::lang::feet_number(t.speed.saturating_sub(t.moved) as f32),
            crate::lang::feet(t.speed as f32),
            crate::lang::tr_ui("Action"),
            pip(t.action),
            crate::lang::tr_ui("Bonus"),
            pip(t.bonus),
            crate::lang::tr_ui("Reaction"),
            pip(reacted)
        );
        // (On a box of the skin's: read over any ground, sand too. The line of the spell or the class action aimed above it.)
        let line = |t: &str, y: f32, color: Color| {
            let w = measure_plain(t, 18.0).width;
            let x = (screen_width() - w) / 2.0;
            skin::toast_box(Rect::new(x - 12.0, y - 19.0, w + 24.0, 26.0), 1.0);
            self.hud_text(x, y, draw_plain(t, x, y, 18.0, color));
        };
        line(&econ, top, skin::highlight());
        if let Aim::Cast(s, slot) = &c.aim {
            let name = self.spell_aim_line(s, *slot);
            line(&name, top - 27.0, skin::normal());
        }
        // The class action chosen: its name, cost, uses left, and why not when it can't be used.
        if let Aim::Feature(id) = &c.aim {
            if let Some(a) = self.class_acts(me.who).into_iter().find(|a| a.id == *id) {
                let mut act = format!("{} ({})", crate::lang::tr(&a.name), crate::lang::tr_ui(a.cost.label()));
                if let Some((left, max)) = (!a.resource.is_empty()).then(|| self.uses(me.who, &a.resource)).flatten() {
                    act += &format!("  {left}/{max}");
                }
                let ready = self.class_act_ready(me.who, &a);
                if let Err(why) = ready {
                    act += &format!("  - {}", crate::lang::tr_ui(why));
                }
                line(&act, top - 27.0, if ready.is_ok() { skin::normal() } else { skin::disabled() });
            }
        }
        self.draw_fight_menu();
        // The target under the cursor: hit chance and cover. (Beside the cursor, it follows it: no
        // part of the HUD, or the pointer moving onto it would stop the cursor.)
        if let Some(t) = self.who_at(c.cursor).filter(|t| *t != me.who) {
            let foe = c.fighter(t).is_some_and(|f| f.side != me.side);
            let mut lines = vec![self.who_name(t)];
            let (hp, max) = self.shown_hp(t);
            lines.push(format!("{} {hp}/{max}  {} {}", crate::lang::tr_ui("HP"), crate::lang::tr_ui("AC"), self.who_ac(t)));
            if foe && matches!(c.aim, Aim::Move | Aim::Attack | Aim::OffHand) {
                let throw = c.aim == Aim::Attack && c.attack_mode == Some(true);
                let specs: Vec<_> = if c.aim == Aim::OffHand { self.offhand_specs(me.who) } else { if throw { self.attack_specs(me.who).into_iter().filter(|s| s.thrown).collect() } else { self.plain_specs(me.who) } };
                let spec = specs.iter().find(|s| self.can_attack(me.who, t, s).is_ok()).or_else(|| specs.first()).cloned();
                if let Some(s) = spec {
                    // (Without an aimed action a click on a foe out of melee reach walks there first.)
                    match self.can_attack(me.who, t, &s) {
                        Err(why) if c.aim != Aim::Move || s.ranged => lines.push(crate::lang::tr_ui(why).into_owned()),
                        _ => lines.push(format!("{} {:.0}%", crate::lang::tr_ui("Hit"), self.hit_chance(me.who, t, &s) * 100.0)),
                    }
                }
                let cover = self.cover(me.who, t);
                if cover != crate::srd::combat::Cover::None {
                    lines.push(format!("{} {}", crate::lang::tr_ui("Cover:"), crate::lang::tr_ui(cover.id())));
                }
            }
            let _ = cam;
            self.draw_cursor_panel(c.cursor, &lines);
        } else if let Some(i) = self.object_at(c.cursor) {
            // (A thing the aimed attack or bolt would go at, or whose fire Help puts out.)
            let aimed = match &c.aim {
                Aim::Attack => true,
                Aim::Help => self.object_burns(i),
                Aim::Cast(id, _) => self.project.db.spell(id).is_some_and(|d| self.may_strike_object(d, c.cursor)),
                _ => false,
            };
            if let (true, Some((hp, max)), Some(o)) = (aimed, self.object_hp(i), self.object_of(i)) {
                let mut lines = vec![self.object_name(i), format!("{} {hp}/{max}  {} {}", crate::lang::tr_ui("HP"), crate::lang::tr_ui("AC"), o.armor_class())];
                if self.object_burns(i) {
                    lines.push(crate::lang::tr_ui("Burning").into_owned());
                }
                self.draw_cursor_panel(c.cursor, &lines);
            }
        }
    }

    /// `lines` in a small panel beside the cursor's tile (the first is a name).
    fn draw_cursor_panel(&self, cursor: TilePos, lines: &[String]) {
        let ts = self.ts();
        let p = self.seen_on_screen(vec2((cursor.0 as f32 + 1.0) * ts + 4.0, cursor.1 as f32 * ts));
        let w = lines.iter().map(|l| measure_plain(l, 16.0).width).fold(0.0, f32::max) + 36.0;
        let h = lines.len() as f32 * 18.0 + 12.0;
        let x = p.x.min(screen_width() - w - 4.0);
        skin::panel(x, p.y, w, h);
        for (k, l) in lines.iter().enumerate() {
            draw_plain(l, x + 10.0, p.y + 20.0 + k as f32 * 18.0, 16.0, if k == 0 { skin::highlight() } else { skin::normal() });
        }
    }
}
