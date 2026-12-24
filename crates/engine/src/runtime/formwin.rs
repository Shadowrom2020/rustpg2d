//! The formation window (0.44, design point 11): a row of buttons at the top, one per formation, each drawn as a small
//! pattern of dots (the party's size; the leader's dot bright, the two own ones numbered), and below it a grid of the
//! tiles a formation's slots stand on (`crate::formation`: columns −3 to 3, rows 0 to 7, the front at the top) with the
//! party members' portraits on their slots, in the party's order (the leader on slot 0). A click on a button chooses
//! that formation (as `set_formation`) and shows it; the own ones are edited on the grid: a portrait dragged to a free
//! tile moves its slot, onto another portrait the two swap ([`crate::formation::moved`]); a move that would put one of
//! the shown in front of the leader is refused with a toast. *Reset* puts an own formation back. Changes count at once
//! and are saved with the game (`WorldState.party.formation`).
//!
//! Opened by its key (*Formation window*, G) or *Formation...* in the orders menu, outside fights; it pauses the game as
//! the member window does (`inventory_open`). Esc, its key, the close button or a click outside close it.

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{self, draw_plain, fit_plain, fit_size, measure_plain};
use super::ui::{PAD, TITLE_H};
use super::who::Who;
use super::Game;
use crate::fonts::Role;
use crate::formation::{self as form, Slot};
use crate::lang::tr_ui;

/// A formation button's size at most, and the gap between two.
const BUTTON_W: f32 = 96.0;
const BUTTON_H: f32 = 64.0;
const BUTTON_GAP: f32 = 8.0;
/// A grid tile's side at most / at least (smaller screens shrink it).
const TILE: f32 = 46.0;
const MIN_TILE: f32 = 22.0;
/// The column beside the grid: the formation's name, what can be done, the party in its order, *Reset*.
const SIDE_W: f32 = 250.0;
/// The strip above the grid with the marker of the way the party walks.
const FRONT_H: f32 = 26.0;
/// A row of the party's list beside the grid.
const LIST_ROW: f32 = 30.0;
const HINT_OWN: &str = "Drag a portrait to another tile; onto another portrait, the two swap places.";
const HINT_FIXED: &str = "This formation can't be changed. Your own two can: choose Own formation 1 or 2.";
const HINT_KEYS: &str = "{key:next_tab}: next formation · {key:cancel}: close";

/// The open window.
#[derive(Clone, Debug, Default)]
pub(super) struct FormWin {
    /// A portrait pressed: its place in the order, where the press was, whether it is dragged by now.
    press: Option<(usize, Vec2, bool)>,
}

/// Where the window's parts are (screen pixels).
struct Layout {
    window: Rect,
    close: Rect,
    /// One per formation, in the order of [`form::IDS`].
    buttons: Vec<Rect>,
    /// The grid's top-left tile's corner; a tile's side.
    grid: Rect,
    tile: f32,
    side: Rect,
    reset: Rect,
}

impl Layout {
    /// The rectangle of grid tile `[column, row]`.
    fn tile_rect(&self, s: Slot) -> Rect {
        Rect::new(self.grid.x + (s[0] + form::COLS) as f32 * self.tile, self.grid.y + s[1] as f32 * self.tile, self.tile, self.tile)
    }

    /// The grid tile under `p`.
    fn tile_at(&self, p: Vec2) -> Option<Slot> {
        if !self.grid.contains(p) {
            return None;
        }
        let c = ((p.x - self.grid.x) / self.tile).floor() as i32 - form::COLS;
        let r = ((p.y - self.grid.y) / self.tile).floor() as i32;
        (c.abs() <= form::COLS && (0..form::ROWS).contains(&r)).then_some([c, r])
    }
}

/// The window's layout on a screen of `sw` x `sh`: centered, the grid's tiles as large as fit.
fn layout(sw: f32, sh: f32) -> Layout {
    let cols = (2 * form::COLS + 1) as f32;
    let rows = form::ROWS as f32;
    let fixed_h = TITLE_H + BUTTON_H + 12.0 + FRONT_H + PAD;
    let tile = ((sh - 20.0 - fixed_h) / rows).clamp(MIN_TILE, TILE).floor();
    let room = sw - 20.0 - 2.0 * PAD;
    let n = form::IDS.len() as f32;
    let bw = ((room - (n - 1.0) * BUTTON_GAP) / n).min(BUTTON_W).floor();
    let side_w = (room - cols * tile - PAD).clamp(120.0, SIDE_W).floor();
    let inner = (n * bw + (n - 1.0) * BUTTON_GAP).max(cols * tile + PAD + side_w);
    let (w, h) = (inner + 2.0 * PAD, fixed_h + rows * tile);
    let (x, y) = (((sw - w) / 2.0).round().max(0.0), ((sh - h) / 2.0).round().max(0.0));
    let bx = x + PAD + ((inner - (n * bw + (n - 1.0) * BUTTON_GAP)) / 2.0).round();
    let buttons = (0..form::IDS.len()).map(|k| Rect::new(bx + k as f32 * (bw + BUTTON_GAP), y + TITLE_H, bw, BUTTON_H)).collect();
    let gy = y + TITLE_H + BUTTON_H + 12.0 + FRONT_H;
    let grid = Rect::new(x + PAD, gy, cols * tile, rows * tile);
    let side = Rect::new(grid.right() + PAD, gy - FRONT_H, x + w - PAD - grid.right() - PAD, rows * tile + FRONT_H);
    let reset = Rect::new(side.x, side.bottom() - 30.0, side.w.min(160.0), 30.0);
    Layout { window: Rect::new(x, y, w, h), close: Rect::new(x + w - 30.0, y + 8.0, 22.0, 22.0), buttons, grid, tile, side, reset }
}

/// Own formation `id`'s index (`own1` = 0), None for a predefined one.
fn own_index(id: &str) -> Option<usize> {
    match id {
        "own1" => Some(0),
        "own2" => Some(1),
        _ => None,
    }
}

impl Game {
    pub(super) fn formation_win_open(&self) -> bool {
        self.windows.formation.is_some()
    }

    /// Opens the window (its key, the orders menu, autoplay's `formwin open`); not in a fight (a toast says so).
    /// Whether it is open now.
    pub(super) fn open_formation_window(&mut self) -> bool {
        if self.fight.is_some() {
            self.ui.toast("Not in a fight".into());
            return false;
        }
        self.inv.close();
        self.windows.formation = Some(FormWin::default());
        self.audio.play(&self.project.config.sfx.open_container);
        true
    }

    /// The key while playing (`allowed`: no window, dialog or event): opens the window. True = it was pressed.
    pub(super) fn update_formation_window_key(&mut self, allowed: bool) -> bool {
        if !allowed || !input::act_pressed(Act::FormationWindow) {
            return false;
        }
        self.open_formation_window();
        true
    }

    /// Who the window shows, in the party's order (the leader first, the hero unless it leads, the members who walk
    /// with the party as they joined), at most [`form::MOST`].
    fn formwin_members(&self) -> Vec<Who> {
        let lead = self.leader_uid().filter(|uid| self.loaded.entities.iter().any(|e| e.uid == *uid && e.active && e.companion.is_some()));
        let mut out = self.party_order_led(lead.map_or(Who::HERO, Who::of));
        out.truncate(form::MOST);
        out
    }

    /// A member's name as the window says it.
    fn formwin_name(&self, who: Who) -> String {
        match self.who_index(who) {
            Some(i) => self.display_name(i),
            None if self.world.person.name.trim().is_empty() => tr_ui("Hero").into_owned(),
            None => self.world.person.name.trim().to_string(),
        }
    }

    /// Formation `id`'s slots for a party of `n` as the grid shows them: a predefined one's, an own one's stored slots
    /// (filled up to `n`: [`form::filled`]).
    fn formwin_slots(&self, id: &str, n: usize) -> Vec<Slot> {
        match own_index(id) {
            Some(j) => form::filled(&self.world.party.formation.own[j], n),
            None => form::predefined(id, n).unwrap_or_default(),
        }
    }

    /// The chosen formation (the one shown).
    fn formwin_choose(&mut self, id: &str) {
        if self.world.party.formation.id() != id {
            self.world.party.formation.chosen = id.to_string();
            // (A portrait being dragged stays with the formation it came from.)
            if let Some(w) = self.windows.formation.as_mut() {
                w.press = None;
            }
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// The `k`-th of the order dropped on tile `to` of the shown own formation: moved, swapped or refused.
    fn formwin_drop(&mut self, k: usize, to: Slot) {
        let id = self.world.party.formation.id().to_string();
        let Some(j) = own_index(&id) else { return };
        let n = self.formwin_members().len();
        let slots = self.formwin_slots(&id, n);
        match form::moved(&slots, n, k, to) {
            Ok(new) if new != slots => {
                self.world.party.formation.own[j] = new;
                self.audio.play(&self.project.config.sfx.pickup);
            }
            Ok(_) => {}
            Err(why) => self.ui.toast(why.to_string()),
        }
    }

    /// *Reset*: the shown own formation as it was at first.
    fn formwin_reset(&mut self) {
        if let Some(j) = own_index(self.world.party.formation.id()) {
            self.world.party.formation.own[j] = form::own_default(j);
            self.audio.play(&self.project.config.sfx.pickup);
        }
    }

    /// The window's input. Returns true while it is open (it takes all input).
    pub(super) fn update_formation_window(&mut self) -> bool {
        if self.windows.formation.is_none() {
            return false;
        }
        // (A fight started by an event: the window goes.)
        if self.fight.is_some() || input::act_pressed(Act::Cancel) || input::act_pressed(Act::FormationWindow) {
            self.windows.formation = None;
            return true;
        }
        let l = layout(screen_width(), screen_height());
        let m = input::mouse_pos();
        let now = form::IDS.iter().position(|i| *i == self.world.party.formation.id()).unwrap_or(0);
        let n = form::IDS.len();
        if input::act_pressed(Act::NextTab) || input::act_pressed(Act::Right) {
            self.formwin_choose(form::IDS[(now + 1) % n]);
        } else if input::act_pressed(Act::PrevTab) || input::act_pressed(Act::Left) {
            self.formwin_choose(form::IDS[(now + n - 1) % n]);
        }
        let id = self.world.party.formation.id().to_string();
        let members = self.formwin_members();
        let slots = self.formwin_slots(&id, members.len());
        if input::mouse_pressed(MouseButton::Left) {
            if l.close.contains(m) || !l.window.contains(m) {
                self.windows.formation = None;
                return true;
            }
            if let Some(k) = l.buttons.iter().position(|r| r.contains(m)) {
                self.formwin_choose(form::IDS[k]);
                return true;
            }
            if own_index(&id).is_some() && l.reset.contains(m) {
                self.formwin_reset();
                return true;
            }
            // (A portrait of an own formation pressed: it may be dragged. The predefined ones stay as they are.)
            let hit = l.tile_at(m).filter(|_| own_index(&id).is_some()).and_then(|t| slots.iter().take(members.len()).position(|s| *s == t));
            if let (Some(k), Some(w)) = (hit, self.windows.formation.as_mut()) {
                w.press = Some((k, m, false));
            }
        }
        let Some(w) = self.windows.formation.as_mut() else { return true };
        if let Some((k, start, dragging)) = w.press {
            let dragging = dragging || (input::mouse_down(MouseButton::Left) && m.distance(start) > super::ui::DRAG_START);
            w.press = Some((k, start, dragging));
            if input::mouse_released(MouseButton::Left) || !input::mouse_down(MouseButton::Left) {
                w.press = None;
                if let (true, Some(t)) = (dragging, l.tile_at(m)) {
                    self.formwin_drop(k, t);
                }
            }
        }
        true
    }

    /// Screen center of a formation button (automated play-throughs): its id (`columns`, `wedge`, `file`, `diamond`,
    /// `own1`, `own2`).
    pub fn formwin_button_pos(&self, id: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.windows.formation.as_ref()?;
        let k = form::IDS.iter().position(|i| i.eq_ignore_ascii_case(id.trim()))?;
        Some(layout(screen_width(), screen_height()).buttons[k].center())
    }

    /// Screen center of grid tile `[column, row]` of the open window (automated play-throughs).
    pub fn formwin_tile_pos(&self, col: i32, row: i32) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.windows.formation.as_ref()?;
        (col.abs() <= form::COLS && (0..form::ROWS).contains(&row)).then(|| layout(screen_width(), screen_height()).tile_rect([col, row]).center())
    }

    /// The grid tile a member's portrait stands on in the open window: "player" (or "hero") the hero's, else a member's
    /// by name.
    pub fn formwin_member_tile(&self, name: &str) -> Option<(i32, i32)> {
        let _in = self.put_in_place();
        self.windows.formation.as_ref()?;
        let hero = name.eq_ignore_ascii_case("player") || name.eq_ignore_ascii_case("hero");
        let members = self.formwin_members();
        let k = members.iter().position(|who| match self.who_index(*who) {
            None => hero,
            Some(i) => !hero && (self.loaded.entities[i].name.eq_ignore_ascii_case(name) || self.display_name(i).eq_ignore_ascii_case(name)),
        })?;
        let s = *self.formwin_slots(self.world.party.formation.id(), members.len()).get(k)?;
        Some((s[0], s[1]))
    }

    /// Screen center of *Reset* (shown for an own formation) or of the close button: `reset` / `close`.
    pub fn formwin_control_pos(&self, which: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.windows.formation.as_ref()?;
        let l = layout(screen_width(), screen_height());
        match which {
            "reset" => own_index(self.world.party.formation.id()).map(|_| l.reset.center()),
            "close" => Some(l.close.center()),
            _ => None,
        }
    }

    /// `formwin=` for status: `closed`, or the formation shown (`ID` and `:edit` for an own one) and each of the party in
    /// its order on its tile: `NAME@C,R` (`player` for the hero, a space as `_`), `;` between.
    pub(super) fn formwin_status(&self) -> String {
        if self.windows.formation.is_none() {
            return "closed".into();
        }
        let id = self.world.party.formation.id();
        let members = self.formwin_members();
        let slots = self.formwin_slots(id, members.len());
        let mut out = format!("{id}{}", if own_index(id).is_some() { ":edit" } else { "" });
        for (who, s) in members.iter().zip(&slots) {
            let name = match self.who_index(*who) {
                None => "player".to_string(),
                Some(i) => self.loaded.entities[i].name.clone(),
            };
            out.push_str(&format!(";{}@{},{}", name.replace(' ', "_"), s[0], s[1]));
        }
        out
    }

    /// A member's portrait in `r` (the hero's or a member's), on a dark ground.
    fn formwin_portrait(&self, who: Who, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.45));
        match who.npc() {
            Some(uid) => self.draw_entity_portrait(uid, r),
            None => self.draw_hero_portrait(r),
        }
    }

    /// The dots of formation `slots` (the first the leader's) centered in `area`.
    fn formwin_dots(slots: &[Slot], area: Rect) {
        if slots.is_empty() {
            return;
        }
        let (c0, c1) = slots.iter().fold((i32::MAX, i32::MIN), |(a, b), s| (a.min(s[0]), b.max(s[0])));
        let (r0, r1) = slots.iter().fold((i32::MAX, i32::MIN), |(a, b), s| (a.min(s[1]), b.max(s[1])));
        let (cs, rs) = ((c1 - c0 + 1) as f32, (r1 - r0 + 1) as f32);
        let step = (area.w / cs).min(area.h / rs).min(15.0);
        let rad = (step * 0.3).clamp(1.5, 4.5);
        let (ox, oy) = (area.x + (area.w - step * cs) / 2.0 + step / 2.0, area.y + (area.h - step * rs) / 2.0 + step / 2.0);
        for (k, s) in slots.iter().enumerate().rev() {
            let (x, y) = (ox + (s[0] - c0) as f32 * step, oy + (s[1] - r0) as f32 * step);
            if k == 0 {
                draw_circle(x, y, rad + 1.5, skin::highlight());
            } else {
                draw_circle(x, y, rad, skin::normal());
            }
        }
    }

    pub(super) fn draw_formation_window(&self) {
        let Some(w) = &self.windows.formation else { return };
        let _font = text::role(Role::Ui);
        let l = layout(screen_width(), screen_height());
        let m = input::mouse_pos();
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        let p = l.window;
        skin::panel(p.x, p.y, p.w, p.h);
        let id = self.world.party.formation.id();
        let own = own_index(id);
        let members = self.formwin_members();
        let n = members.len();
        let slots = self.formwin_slots(id, n);
        let title = tr_ui("Formation window");
        let room = p.w - 2.0 * PAD - 30.0;
        let size = fit_size(&title, 24.0, room, 16.0);
        draw_plain(&fit_plain(&title, size, room), p.x + PAD, p.y + 28.0, size, skin::highlight());
        let c = l.close;
        draw_plain("x", c.x + 6.0, c.y + 17.0, 24.0, if c.contains(m) { skin::normal() } else { skin::disabled() });

        // The buttons: each formation's dots for this party; the chosen one lit, the own ones numbered.
        let mut tip: Option<String> = None;
        for (k, (b, fid)) in l.buttons.iter().zip(form::IDS).enumerate() {
            let hot = b.contains(m);
            let on = fid == id;
            if !skin::button_picture(*b, hot || on) {
                draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot || on, if on { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.3, 0.24, 0.1, 0.9) }));
            }
            draw_rectangle_lines(b.x, b.y, b.w, b.h, if on { 3.0 } else { 1.0 }, if on { skin::highlight() } else { skin::line(0.4) });
            let pattern: Vec<Slot> = self.formwin_slots(fid, n).into_iter().take(n.max(1)).collect();
            Self::formwin_dots(&pattern, Rect::new(b.x + 18.0, b.y + 7.0, b.w - 36.0, b.h - 14.0));
            if own_index(fid).is_some() {
                let num = if k == 4 { "1" } else { "2" };
                draw_plain(num, b.x + 6.0, b.y + 20.0, 18.0, if on { skin::highlight() } else { skin::normal() });
            }
            if hot {
                tip = Some(tr_ui(form::label(fid)).into_owned());
            }
        }

        // The grid: the front at the top (the marker of the way the party walks), the leader's column in the middle.
        let g = l.grid;
        let mid = l.tile_rect([0, 0]);
        let ay = g.y - FRONT_H / 2.0 - 1.0;
        let ax = mid.center().x;
        draw_triangle(vec2(ax, ay - 7.0), vec2(ax - 8.0, ay + 6.0), vec2(ax + 8.0, ay + 6.0), skin::highlight());
        let front = tr_ui("Front");
        draw_plain(&front, ax + 14.0, ay + 6.0, 16.0, skin::dim());
        let dragged = w.press.filter(|d| d.2).map(|d| d.0);
        let target = dragged.and(l.tile_at(m));
        let allowed = match (dragged, target) {
            (Some(k), Some(t)) => Some(form::moved(&slots, n, k, t).is_ok()),
            _ => None,
        };
        for r in 0..form::ROWS {
            for c in -form::COLS..=form::COLS {
                let t = l.tile_rect([c, r]);
                let fill = if c == 0 { Color::new(0.0, 0.0, 0.0, 0.42) } else { Color::new(0.0, 0.0, 0.0, 0.3) };
                draw_rectangle(t.x, t.y, t.w, t.h, fill);
                draw_rectangle_lines(t.x, t.y, t.w, t.h, 1.0, skin::line(0.22));
            }
        }
        if let (Some(t), Some(ok)) = (target, allowed) {
            let r = l.tile_rect(t);
            let col = if ok { skin::highlight() } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.35, 0.35, 1.0)) };
            draw_rectangle_lines(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, 3.0, col);
        }
        let mut hovered: Option<usize> = None;
        for (k, (who, s)) in members.iter().zip(&slots).enumerate() {
            let t = l.tile_rect(*s);
            let inner = Rect::new(t.x + 3.0, t.y + 3.0, t.w - 6.0, t.h - 6.0);
            if dragged == Some(k) {
                draw_rectangle_lines(inner.x, inner.y, inner.w, inner.h, 1.0, skin::line(0.5));
                continue;
            }
            self.formwin_portrait(*who, inner);
            let (width, edge) = if k == 0 { (2.5, skin::highlight()) } else { (1.0, skin::line(0.7)) };
            draw_rectangle_lines(inner.x, inner.y, inner.w, inner.h, width, edge);
            if t.contains(m) && dragged.is_none() {
                hovered = Some(k);
            }
        }

        // Beside the grid: the formation's name, what can be done here, the party in its order, Reset.
        let s = l.side;
        let mut y = s.y + 18.0;
        let name = tr_ui(form::label(id));
        let size = fit_size(&name, 20.0, s.w, 14.0);
        draw_plain(&fit_plain(&name, size, s.w), s.x, y, size, skin::highlight());
        y += 10.0;
        for line in text::wrap(&tr_ui(if own.is_some() { HINT_OWN } else { HINT_FIXED }), 15.0, s.w).iter().take(4) {
            y += 18.0;
            draw_plain(line, s.x, y, 15.0, skin::dim());
        }
        y += 14.0;
        // (The keys' line at the bottom, over Reset for an own formation.)
        let keys_y = if own.is_some() { l.reset.y - 10.0 } else { s.bottom() - 6.0 };
        let list_bottom = keys_y - 22.0;
        let row = LIST_ROW.min(((list_bottom - y) / n.max(1) as f32).floor()).max(16.0);
        for (k, who) in members.iter().enumerate() {
            let ry = y + k as f32 * row;
            if ry + row > list_bottom + 0.5 {
                break;
            }
            let pic = Rect::new(s.x, ry + 1.0, row - 4.0, row - 4.0);
            let lit = hovered == Some(k) || dragged == Some(k);
            if lit {
                draw_rectangle(s.x - 3.0, ry, s.w + 3.0, row - 2.0, Color::new(1.0, 1.0, 1.0, 0.1));
            }
            self.formwin_portrait(*who, pic);
            let lead = if k == 0 { format!("  ({})", tr_ui("Leader")) } else { String::new() };
            let fs = (row * 0.55).clamp(12.0, 16.0);
            let label = fit_plain(&format!("{}. {}{lead}", k + 1, self.formwin_name(*who)), fs, s.w - pic.w - 8.0);
            draw_plain(&label, pic.right() + 8.0, ry + row / 2.0 + fs * 0.35, fs, if k == 0 { skin::highlight() } else { skin::normal() });
        }
        if own.is_some() {
            let b = l.reset;
            let hot = b.contains(m);
            if !skin::button_picture(b, hot) {
                draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot, if hot { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.3, 0.24, 0.1, 0.9) }));
                draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(0.8));
            }
            let t = tr_ui("Reset");
            let fs = fit_size(&t, 17.0, b.w - 12.0, 12.0);
            let tw = measure_plain(&t, fs).width;
            draw_plain(&t, b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + fs * 0.35, fs, skin::normal());
        }
        super::hints::draw_hint_in(HINT_KEYS, s.x, keys_y, 14.0, s.w, skin::dim());

        // The dragged portrait at the pointer; the name of what the pointer is over.
        if let Some(k) = dragged {
            let side = l.tile - 6.0;
            let r = Rect::new(m.x - side / 2.0, m.y - side / 2.0, side, side);
            self.formwin_portrait(members[k], r);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, skin::highlight());
        }
        if let Some(k) = hovered {
            tip = Some(self.formwin_name(members[k]));
        }
        if let Some(t) = tip {
            let fs = 16.0;
            let tw = measure_plain(&t, fs).width;
            let r = Rect::new((m.x + 14.0).min(screen_width() - tw - 20.0), m.y + 18.0, tw + 16.0, 26.0);
            skin::section(r.x, r.y, r.w, r.h);
            draw_plain(&t, r.x + 8.0, r.y + 18.0, fs, skin::normal());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_wide_and_four_by_three_screens() {
        for (sw, sh) in [(1280.0, 720.0), (960.0, 720.0), (1024.0, 768.0), (800.0, 600.0), (1920.0, 1080.0)] {
            let l = layout(sw, sh);
            let w = l.window;
            assert!(w.x >= 0.0 && w.y >= 0.0 && w.right() <= sw && w.bottom() <= sh, "{sw}x{sh}: {w:?}");
            assert!(l.buttons.iter().all(|b| b.x >= w.x && b.right() <= w.right()), "{sw}x{sh}: the buttons inside");
            assert!(l.grid.bottom() <= w.bottom() && l.side.right() <= w.right() + 0.5 && l.side.x > l.grid.right(), "{sw}x{sh}: {:?} {:?}", l.grid, l.side);
            assert!(l.buttons.windows(2).all(|p| p[0].right() < p[1].x), "{sw}x{sh}: the buttons apart");
            assert!(l.reset.bottom() <= w.bottom(), "{sw}x{sh}: Reset inside");
            // Every tile of the grid is found where it is drawn.
            for r in 0..form::ROWS {
                for c in -form::COLS..=form::COLS {
                    assert_eq!(l.tile_at(l.tile_rect([c, r]).center()), Some([c, r]));
                }
            }
        }
        assert_eq!(layout(1280.0, 720.0).tile, TILE, "full tiles at 720 lines");
    }
}
