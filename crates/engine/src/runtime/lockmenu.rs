//! A locked door, gate or chest (0.42): pointing at it says that it is locked (a short popup over
//! it, the outline round it in the locked colour); using it (E, a click, a right-click walk that
//! ends in the use) opens a small menu beside it with what the hero can do about it now: *Use the
//! key* (carried), *Pick the lock* (thieves' tools; its DC), *Cast Knock* (prepared, a slot left),
//! *Force it open* (Strength (Athletics); its DC) and *Leave it*. Nothing happens until the player
//! chooses; *Leave it*, Esc and a right-click close it. The lock's own *Locked text* stands under
//! the menu's title. With nothing to try, the popup says why
//! (the key missing, a jammed lock). The menu pauses the world, as the orders menu does.
//!
//! What a choice does is what the game did by itself before (`locks.rs`, `objects.rs`
//! `try_force`, Knock's `SpellPart::Unlock`): the lock's events (*Unlocked*) and `OnUnlock` stay
//! as they were; a door that opened goes on opening, a chest goes on to its loot.

use gfx::prelude::*;

use super::input::{self, Act};
use super::skin;
use super::text::{self, draw_plain, draw_text, measure_plain, measure_text, Role};
use super::Game;
use crate::defs::LockSpec;

/// The open menu: the locked thing (uid), what can be tried, the row chosen with the keys.
#[derive(Clone, Debug)]
pub(super) struct LockMenu {
    uid: u32,
    choices: Vec<LockChoice>,
    sel: usize,
    mouse: Vec2,
}

/// What the lock menu offers.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum LockChoice {
    /// The key item, carried.
    Key(String),
    /// Thieves' tools against the lock's DC.
    Pick(u32),
    /// A spell that opens locks (Knock), prepared, with the slot it would take (0: none).
    Knock(String, u32),
    /// Strength (Athletics) against the object's force DC.
    Force(u32),
    Leave,
}

impl LockChoice {
    /// As `status` and the autoplay's `lock` say it.
    fn word(&self) -> String {
        match self {
            LockChoice::Key(_) => "key".into(),
            LockChoice::Pick(dc) => format!("pick:{dc}"),
            LockChoice::Knock(..) => "knock".into(),
            LockChoice::Force(dc) => format!("force:{dc}"),
            LockChoice::Leave => "leave".into(),
        }
    }
}

/// A popup over a thing that says something about its lock: its uid, the text (in the player's
/// language already), when it was shown (`get_time`).
#[derive(Clone, Debug)]
pub(super) struct LockNote {
    uid: u32,
    /// Why (runtime text or content, translated).
    text: String,
    /// The lock's own words under it (its *Locked text*, translated) when the reason is another, else empty.
    more: String,
    at: f64,
}

/// Why a lock that a failed try still holds offers no picking or forcing.
pub(super) const JAMMED: &str = "The lock won't give. Try again later.";

/// Seconds a lock's popup stays.
const NOTE_TIME: f64 = 2.5;

pub(super) const HINT: &str = "{key:up}/{key:down} + {key:confirm} or click · {key:cancel}: leave it";

/// Where the menu's parts are (the interface's pixels).
struct Layout {
    panel: Rect,
    title_y: f32,
    sub_y: f32,
    /// The lock's own words (its *Locked text*), wrapped, and where their first line stands.
    note: Vec<String>,
    note_y: f32,
    rows: Vec<Rect>,
    /// The sizes: title, rows, hint.
    sizes: (f32, f32, f32),
}

impl Game {
    pub(super) fn lock_menu_open(&self) -> bool {
        self.locks.menu.is_some()
    }

    /// The thing whose lock menu is open (it stays outlined as locked while the menu asks).
    pub(super) fn lock_menu_thing(&self) -> Option<usize> {
        self.uid_index(self.locks.menu.as_ref()?.uid)
    }

    /// The hero uses locked entity `i` by hand (E, a click). True when it is open now (it wasn't
    /// locked, or its lock needs neither key nor picking: a door or gate that simply opens); else
    /// the lock menu opens, or the popup over it says why nothing can be tried, and the use waits
    /// for the menu.
    pub(super) fn use_locked(&mut self, i: usize) -> bool {
        let Some(lock) = self.active_lock(i) else { return true };
        if lock.key.is_empty() && lock.pick_dc == 0 {
            return self.try_unlock(i, None);
        }
        let choices = self.lock_choices(i, &lock);
        if choices.is_empty() {
            let msg = self.why_locked(i, &lock);
            self.locked_note(i, msg, &lock);
            return false;
        }
        let uid = self.loaded.entities[i].uid;
        let mut choices = choices;
        choices.push(LockChoice::Leave);
        self.locks.menu = Some(LockMenu { uid, choices, sel: 0, mouse: input::mouse_pos() });
        self.locks.note = None;
        false
    }

    /// What the one who acts can try on the lock of entity `i` now (without *Leave it*): its key when
    /// carried, picking with thieves' tools, Knock when prepared with a slot left, forcing; picking
    /// and forcing not while a failed try still holds the lock.
    fn lock_choices(&self, i: usize, lock: &LockSpec) -> Vec<LockChoice> {
        let mut out = Vec::new();
        // (The key the one who acts carries: the hero's, or the member's own, 0.44.)
        if !lock.key.is_empty() && self.carried_count(self.actor(), &lock.key) > 0 {
            out.push(LockChoice::Key(lock.key.clone()));
        }
        let jammed = self.lock_jammed(i);
        if lock.pick_dc > 0 && self.has_lock_tools() && !jammed {
            out.push(LockChoice::Pick(lock.pick_dc));
        }
        if let Some((spell, slot)) = self.knock_ready() {
            out.push(LockChoice::Knock(spell, slot));
        }
        let force = self.object_of(i).map_or(0, |o| o.force_dc);
        if force > 0 && !jammed {
            out.push(LockChoice::Force(force));
        }
        out
    }

    /// A spell that opens locks the one who acts ([`Game::actor`]: the hero, a member walked alone) can cast now outside
    /// a fight (prepared or known, a slot left, or a ritual it may cast as one): its id and the slot it would take (0:
    /// none).
    fn knock_ready(&self) -> Option<(String, u32)> {
        let who = self.actor();
        let opens = |d: &crate::skills::SpellDef| d.parts.iter().any(|p| matches!(p, crate::skills::SpellPart::Unlock));
        self.project.db.spells.iter().filter(|d| opens(d)).find_map(|d| {
            if d.ritual && self.ritual_ready(who, &d.id) {
                return Some((d.id.clone(), 0));
            }
            if !self.can_cast(who, &d.id) {
                return None;
            }
            if d.level == 0 {
                return Some((d.id.clone(), 0));
            }
            self.lowest_slot(who, d.level).map(|s| (d.id.clone(), s))
        })
    }

    /// Why nothing can be tried on the lock of entity `i`: that a failed try still holds it (the
    /// lock's own text then goes under it: [`Game::locked_note`]), else the lock's own text, the key
    /// it needs, the tools.
    fn why_locked(&self, i: usize, lock: &LockSpec) -> String {
        if self.lock_jammed(i) {
            return JAMMED.into();
        }
        if !lock.locked_text.is_empty() {
            return crate::lang::tr(&lock.locked_text);
        }
        if !lock.key.is_empty() {
            return format!("It's locked. You need the {}.", self.item_name(&lock.key));
        }
        if lock.pick_dc > 0 && !self.has_lock_tools() {
            return "You need thieves' tools to pick this lock.".into();
        }
        "It's locked.".into()
    }

    /// Shows `text` (English runtime text or content, translated here) in a popup over entity `i`
    /// for a moment.
    pub(super) fn lock_note(&mut self, i: usize, text: String) {
        let text = crate::lang::tr_ui(&text).into_owned();
        self.locks.note = Some(LockNote { uid: self.loaded.entities[i].uid, text, more: String::new(), at: get_time() });
    }

    /// [`Game::lock_note`] with the reason `text` first and the lock's own words (its *Locked
    /// text*) under it, when they are not the reason already: a jammed lock says so, and still
    /// what its creator wrote.
    pub(super) fn locked_note(&mut self, i: usize, text: String, lock: &LockSpec) {
        self.lock_note(i, text);
        let own = crate::lang::tr(&lock.locked_text);
        if let Some(n) = self.locks.note.as_mut().filter(|n| !own.trim().is_empty() && n.text != own) {
            n.more = own;
        }
    }

    /// The menu's input (it pauses the world). Returns true while it is open.
    pub(super) fn update_lock_menu(&mut self) -> bool {
        let Some(mut m) = self.locks.menu.clone() else { return false };
        let Some(i) = self.uid_index(m.uid).filter(|&i| self.loaded.entities[i].active && self.active_lock(i).is_some()) else {
            self.locks.menu = None;
            return false;
        };
        if input::act_pressed(Act::Cancel) || input::mouse_pressed(MouseButton::Right) {
            self.locks.menu = None;
            return true;
        }
        let n = m.choices.len();
        if input::act_pressed(Act::Up) {
            m.sel = (m.sel + n - 1) % n;
        }
        if input::act_pressed(Act::Down) {
            m.sel = (m.sel + 1) % n;
        }
        let mut choose = input::act_pressed(Act::Confirm);
        // The mouse: pointing selects, a click on a row chooses it.
        let p = input::mouse_pos();
        let clicked = input::mouse_pressed(MouseButton::Left);
        if p != m.mouse || clicked {
            if let Some(k) = self.lock_layout(&m, i).rows.iter().position(|r| r.contains(p)) {
                m.sel = k;
                choose |= clicked;
            }
        }
        m.mouse = p;
        let choice = m.choices[m.sel].clone();
        self.locks.menu = Some(m);
        if choose {
            self.choose_lock(i, choice);
        }
        true
    }

    /// The player chose `choice` for locked entity `i`: the menu closes and it is tried; when the
    /// lock opened, the use goes on (a door opens, a chest shows its loot).
    fn choose_lock(&mut self, i: usize, choice: LockChoice) {
        self.locks.menu = None;
        let Some(lock) = self.active_lock(i) else { return };
        let uid = self.loaded.entities[i].uid;
        let opened = match choice {
            LockChoice::Leave => return,
            LockChoice::Key(key) => self.try_unlock(i, Some(&key)),
            LockChoice::Pick(_) => self.pick_lock(i, &lock),
            LockChoice::Force(_) => self.try_force(i, &lock).unwrap_or(false),
            LockChoice::Knock(spell, slot) => {
                self.locks.knock_target = Some(uid);
                let cast = self.cast_out_of_fight(&spell, (slot > 0).then_some(slot), false);
                self.locks.knock_target = None;
                if let Err(why) = cast {
                    self.ui.toast(crate::lang::tr_ui(why).into_owned());
                }
                self.uid_index(uid).is_some_and(|i| self.active_lock(i).is_none())
            }
        };
        let Some(i) = self.uid_index(uid) else { return };
        if !opened || !self.loaded.entities[i].active {
            return;
        }
        if self.is_door(i) {
            // (As unlocking by hand did: a lock that doesn't open the door itself.)
            if !self.door_open(i) {
                self.set_prop_state(i, super::doors::OPEN);
            }
        } else {
            // The rest of the use (its events, the loot), without locking it again at once.
            self.locks.just_unlocked = Some(uid);
            self.interact_entity(i);
            self.locks.just_unlocked = None;
        }
    }

    /// Where the menu stands: beside the locked thing on the screen (right of it, else left),
    /// inside the screen.
    fn lock_layout(&self, m: &LockMenu, i: usize) -> Layout {
        let s = super::ui::text_scale().max(1.0);
        let (title, row, hint) = ((20.0 * s).round(), (18.0 * s).round(), (14.0 * s).round());
        let _font = text::role(Role::Ui);
        let name = self.lock_title(i);
        let labels: Vec<String> = m.choices.iter().map(|c| self.lock_label(c)).collect();
        let pad = skin::inset() + 6.0 * s;
        let row_h = (row * 1.6).round();
        let inner = labels
            .iter()
            .map(|l| measure_text(l, None, row as u16, 1.0).width + 24.0 * s)
            .fold(measure_plain(&name, title).width, f32::max)
            .max(measure_text("Locked", None, row as u16, 1.0).width)
            .max(super::hints::measure_hint(HINT, hint));
        // The lock's own words (a creator's "A guest room. Greta rents it out downstairs."), as
        // wide as the rest or a little wider.
        // A failed try that still holds the lock says so first (why picking and forcing are not offered).
        let said = self.active_lock(i).map(|l| l.locked_text).filter(|t| !t.trim().is_empty()).map(|t| crate::lang::tr(&t));
        let jammed = self.lock_jammed(i).then(|| crate::lang::tr_ui(JAMMED).into_owned());
        let note: Vec<String> = jammed.into_iter().chain(said).flat_map(|t| text::wrap(&t, hint, inner.max(260.0 * s))).collect();
        let inner = note.iter().map(|l| measure_plain(l, hint).width).fold(inner, f32::max);
        let w = inner + 2.0 * pad;
        let top = pad + title * 1.2;
        let sub = top + row * 1.2;
        let note_y = sub + hint * 1.5;
        let line = (hint * 1.3).round();
        let sub_end = if note.is_empty() { sub } else { note_y + line * (note.len() as f32 - 1.0) + hint * 0.3 };
        let h = sub_end + row * 0.6 + row_h * labels.len() as f32 + hint * 1.8 + pad;
        let (sw, sh) = (screen_width(), screen_height());
        let r = self.entity_screen_rect(&self.loaded.entities[i]);
        let gap = 14.0 * s;
        let mut x = r.right() + gap;
        if x + w > sw - 8.0 {
            x = r.x - gap - w;
        }
        let x = x.clamp(8.0, (sw - w - 8.0).max(8.0)).round();
        let y = (r.center().y - h / 2.0).clamp(8.0, (sh - h - 8.0).max(8.0)).round();
        let rows = (0..labels.len()).map(|k| Rect::new(x + pad - 6.0 * s, y + sub_end + row * 0.6 + k as f32 * row_h, w - 2.0 * pad + 12.0 * s, row_h)).collect();
        Layout { panel: Rect::new(x, y, w, h), title_y: y + top, sub_y: y + sub, note, note_y: y + note_y, rows, sizes: (title, row, hint) }
    }

    /// The locked thing's name for the menu's title (its placed name, else its definition's).
    fn lock_title(&self, i: usize) -> String {
        let e = &self.loaded.entities[i];
        if !e.name.is_empty() {
            return self.entity_display_name(e.uid).unwrap_or_else(|| e.name.clone());
        }
        self.project.db.prop(&e.def).map_or_else(|| e.def.clone(), |d| crate::lang::tr(&d.name))
    }

    /// A choice's row as the player reads it (English: the runtime's `draw_text` translates it).
    fn lock_label(&self, c: &LockChoice) -> String {
        match c {
            LockChoice::Key(key) => format!("Use the {}", self.item_name(key)),
            LockChoice::Pick(dc) => format!("Pick the lock (DC {dc})"),
            LockChoice::Knock(spell, 0) => format!("Cast {}", self.project.db.spell(spell).map_or(spell.clone(), |d| crate::lang::tr(&d.name))),
            LockChoice::Knock(spell, slot) => format!("Cast {} (level {slot} slot)", self.project.db.spell(spell).map_or(spell.clone(), |d| crate::lang::tr(&d.name))),
            LockChoice::Force(dc) => format!("Force it open (DC {dc})"),
            LockChoice::Leave => "Leave it".into(),
        }
    }

    /// The menu beside the locked thing (after the HUD and windows).
    pub(super) fn draw_lock_menu(&self) {
        let Some(m) = &self.locks.menu else { return };
        let Some(i) = self.uid_index(m.uid) else { return };
        let _font = text::role(Role::Ui);
        let lay = self.lock_layout(m, i);
        let p = lay.panel;
        let (title, row, hint) = lay.sizes;
        skin::panel(p.x, p.y, p.w, p.h);
        let pad = skin::inset() + 6.0 * super::ui::text_scale().max(1.0);
        draw_plain(&self.lock_title(i), p.x + pad, lay.title_y, title, skin::title());
        draw_text("Locked", p.x + pad, lay.sub_y, row, skin::outline(skin::Outline::Locked));
        for (k, l) in lay.note.iter().enumerate() {
            draw_plain(l, p.x + pad, lay.note_y + k as f32 * (hint * 1.3).round(), hint, skin::dim());
        }
        for (k, r) in lay.rows.iter().enumerate() {
            let lit = k == m.sel;
            if lit && !skin::cursor(*r, Color::new(0.85, 0.72, 0.38, 0.28)) {
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, skin::line(0.9));
            }
            let c = if lit { skin::highlight() } else { skin::normal() };
            draw_text(self.lock_label(&m.choices[k]), r.x + 12.0, r.y + r.h * 0.5 + row * 0.35, row, c);
        }
        let hw = super::hints::measure_hint(HINT, hint);
        super::hints::draw_hint(HINT, p.x + (p.w - hw) / 2.0, skin::hint_baseline(p.bottom()), hint, skin::dim());
    }

    /// The popup over a locked thing: the lock's note for a moment after a use, else *Locked*
    /// over what the pointer is on (not while a window or the menu is open). In the interface's
    /// pixels, after the world.
    pub(super) fn draw_lock_popup(&self) {
        if self.locks.menu.is_some() || self.on_title() || self.modal() {
            return;
        }
        let note = self.locks.note.as_ref().filter(|n| get_time() - n.at < NOTE_TIME).and_then(|n| Some((self.uid_index(n.uid)?, n.text.clone(), n.more.clone())));
        let (i, msg, more) = match note {
            Some(n) => n,
            None => match self.outline_target() {
                Some((Some(i), skin::Outline::Locked)) => (i, crate::lang::tr_ui("Locked").into_owned(), String::new()),
                _ => return,
            },
        };
        let _font = text::role(Role::Hud);
        let s = super::ui::text_scale().max(1.0);
        let (size, small) = ((17.0 * s).round(), (14.0 * s).round());
        let w = measure_plain(&msg, size).width;
        // The lock's own words under the reason, wrapped about as wide as it (a little wider).
        let more = if more.is_empty() { Vec::new() } else { text::wrap(&more, small, w.max(300.0 * s)) };
        let w = more.iter().map(|l| measure_plain(l, small).width).fold(w, f32::max);
        let line = (small * 1.3).round();
        let pad = (8.0 * s).round();
        let (bw, bh) = (w + 2.0 * pad, size + 1.2 * pad + line * more.len() as f32);
        let r = self.entity_screen_rect(&self.loaded.entities[i]);
        let x = (r.center().x - bw / 2.0).clamp(8.0, (screen_width() - bw - 8.0).max(8.0)).round();
        let y = (r.y - bh - 6.0 * s).clamp(8.0, (screen_height() - bh - 8.0).max(8.0)).round();
        skin::toast_box(Rect::new(x, y, bw, bh), 1.0);
        let base = y + pad * 0.6 + size * 0.8;
        draw_plain(&msg, x + pad, base, size, skin::toast_text(1.0));
        for (k, l) in more.iter().enumerate() {
            draw_plain(l, x + pad, base + (size * 0.3).round() + line * (k as f32 + 1.0), small, skin::dim());
        }
    }

    /// `lock_menu=`: the open menu, `NAME#UID:choice,choice>chosen` (`key`, `pick:DC`, `knock`,
    /// `force:DC`, `leave`; after `>` the row chosen now), else `-`.
    pub(super) fn lock_menu_status(&self) -> String {
        let Some(m) = &self.locks.menu else { return "-".into() };
        let name = self.uid_index(m.uid).map_or(String::new(), |i| {
            let e = &self.loaded.entities[i];
            if e.name.is_empty() { e.def.clone() } else { e.name.clone() }
        });
        let words: Vec<String> = m.choices.iter().map(LockChoice::word).collect();
        format!("{name}#{}:{}>{}", m.uid, words.join(","), m.choices[m.sel].word())
    }

    /// `lock_note=`: the popup over a locked thing while it shows (its text; the lock's own words
    /// under it after ` / `), else empty.
    pub(super) fn lock_note_status(&self) -> String {
        self.locks.note.as_ref().filter(|n| get_time() - n.at < NOTE_TIME).map_or(String::new(), |n| if n.more.is_empty() { n.text.clone() } else { format!("{} / {}", n.text, n.more) })
    }

    /// The open lock menu's note above its rows (the reason a failed try still holds the lock, the
    /// lock's own words), as wrapped lines; empty without a menu or a note.
    pub fn lock_menu_note(&self) -> Vec<String> {
        let _in = self.put_in_place();
        let Some(m) = self.locks.menu.as_ref() else { return Vec::new() };
        self.uid_index(m.uid).map_or_else(Vec::new, |i| self.lock_layout(m, i).note)
    }

    /// Where the open lock menu's row `which` is (`key`, `pick`, `knock`, `force`, `leave`, or its
    /// number from 0), for autoplay's `lock`: the middle of its row on the screen.
    pub fn lock_choice_pos(&self, which: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let m = self.locks.menu.as_ref()?;
        let i = self.uid_index(m.uid)?;
        let k = which.parse::<usize>().ok().filter(|k| *k < m.choices.len()).or_else(|| m.choices.iter().position(|c| c.word().split(':').next() == Some(which)))?;
        let r = self.lock_layout(m, i).rows[k];
        Some(r.center())
    }
}
