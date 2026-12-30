//! How the inventory window ([`super::inventory_ui`]) lies on the screen and looks: the hero's inside the character
//! window, a party member's with the second bag beside it, a container's with the bag of whoever opened it. One sheet (the figure, the
//! slots around it, the numbers) for whoever wears the things.

use gfx::prelude::*;

use super::input;
use super::inventory_ui::Side;
use super::text::{draw_text, measure_text};
use super::who::Who;
use super::ui::{panel, slot_grid, slot_grid_size, PAD, SLOT};
use super::{skin, Game};
use crate::defs::EquipSlot;

/// The worn magic items' slots: a row of smaller slots under the figure.
const WORN_SLOT: f32 = 38.0;
const WORN_GAP: f32 = 4.0;
/// The worn row's row number in [`equip_cell`].
pub(super) const WORN_ROW: usize = 4;
const SHEET_W: f32 = 324.0;

/// Where an equipment slot sits around the figure (it faces the viewer: its right hand is on
/// the left): (column 0 = left / 1 = right, row from the top).
pub(super) fn equip_cell(slot: EquipSlot) -> (usize, usize) {
    match slot {
        EquipSlot::Head => (0, 0),
        EquipSlot::Body => (0, 1),
        EquipSlot::Weapon => (0, 2),
        EquipSlot::Tool => (0, 3),
        EquipSlot::Back => (1, 0),
        EquipSlot::Clothing => (1, 1),
        EquipSlot::Offhand => (1, 2),
        EquipSlot::Ammo => (1, 3),
        // (The worn row: columns 2 to 8.)
        s => (2 + EquipSlot::WORN.iter().position(|w| *w == s).unwrap_or(0), WORN_ROW),
    }
}

/// The index (in [`EquipSlot::ALL`]) of the slot at a cell.
pub(super) fn equip_at(col: usize, row: usize) -> Option<usize> {
    EquipSlot::ALL.iter().position(|s| equip_cell(*s) == (col, row))
}

/// A slot's caption under it.
fn equip_caption(slot: EquipSlot) -> &'static str {
    match slot {
        EquipSlot::Weapon => "Right hand",
        EquipSlot::Ring2 => "Ring",
        EquipSlot::Ammo => "Ammo",
        s => s.label(),
    }
}

/// A slot's caption as it is drawn: its text (cut only when it is too wide at the smallest size), its size, its place.
pub struct Caption {
    pub text: String,
    pub size: f32,
    /// Its left end, and its baseline.
    pub at: Vec2,
    pub width: f32,
    /// What it may take of the line under its slot: from, to.
    pub room: (f32, f32),
}

/// The room of `slot`'s caption (the slot's rectangle `r`) in a sheet's panel `p`: never past the slots' own outer edge,
/// where a panel's frame begins; inwards to the figure beside the upper two rows, to the panel's middle under it.
fn caption_room(slot: EquipSlot, r: Rect, p: Rect) -> (f32, f32) {
    if slot.worn() {
        return ((r.x - 1.0).max(p.x + PAD), (r.right() + 1.0).min(p.right() - PAD));
    }
    let (col, row) = equip_cell(slot);
    let inwards = if row < 2 { PAD + SLOT + FIGURE_GAP } else { p.w / 2.0 - 6.0 };
    if col == 0 { (p.x + PAD, p.x + inwards) } else { (p.right() - inwards, p.right() - PAD) }
}

/// `text` as `slot`'s caption: under the middle of its slot as far as its room lets it, smaller, then cut, when wider.
fn caption(slot: EquipSlot, text: &str, r: Rect, p: Rect) -> Caption {
    let (from, to) = caption_room(slot, r, p);
    let full = if slot.worn() { 13.0 } else { 15.0 };
    let size = super::text::fit_size(text, full, to - from, 10.0);
    let text = super::text::fit_plain(text, size, to - from);
    let width = super::text::measure_plain(&text, size).width;
    let x = (r.x + r.w / 2.0 - width / 2.0).min(to - width).max(from);
    Caption { text, size, at: vec2(x, r.y + r.h + full - 1.0), width, room: (from, to) }
}

/// Between a column of slots and the figure.
const FIGURE_GAP: f32 = 12.0;
/// Vertical distance of the equipment slots (a slot and its caption).
const EQUIP_STEP: f32 = 70.0;
/// The slots' first row below the panel's top (under its title).
const EQUIP_TOP: f32 = 50.0;
/// The worn row's top below the panel's top (under the tool's caption).
const WORN_TOP: f32 = EQUIP_TOP + 4.0 * EQUIP_STEP - 6.0;
/// Height of the character sheet panel.
const SHEET_H: f32 = 544.0;
/// The hero's bag's columns, and those of the bag beside a member's.
const COLS: usize = 6;
/// Container panels are at least this wide (title + "Take all" button).
const MIN_CONTAINER_W: f32 = 300.0;
/// Between the panels of a member's window.
const PANEL_GAP: f32 = 16.0;
/// The width of the leader button.
const LEAD_W: f32 = 170.0;
/// The room at the sheet's bottom for it.
const LEAD_H: f32 = 38.0;
/// The row of names above the second bag (the hero, the other members), when the party has more than two.
const TABS_H: f32 = 30.0;
/// The line under a bag in a member's window: what its owner carries.
const LOAD_H: f32 = 30.0;

/// Help line of the hero's inventory (Character tab).
const INVENTORY_HINT: &str = "Double-click / {key:confirm}: use · Drag to slots · {key:drop}: drop ({key:run}+{key:drop}: one) · {key:take_all}: attune · {key:next_tab}: next tab · {key:cancel}: close";
/// The hint while a weapon the left hand takes is selected (*Hold in the left hand*).
const LEFT_HAND_HINT: &str = "Double-click / {key:confirm}: right hand · {key:run}+{key:confirm}: hold in the left hand · Drag to slots · {key:drop}: drop · {key:cancel}: close";
/// A member's window: as the hero's, and what goes to and from the bag beside it.
const MEMBER_HINT: &str = "Double-click / {key:confirm}: use or equip · Drag (right-click: one): give · Click on the right: take · {key:drop}: drop · {key:take_all}: attune · {key:next_tab}: next panel · {key:cancel}: close";
/// The same on the member's own turn in a fight, when its bag's items are used (0.44).
const TURN_HINT: &str = "Double-click / {key:confirm}: use or equip · Drag: give / take · {key:next_tab}: next panel · {key:cancel}: close";
const LOOT_HINT: &str = "Click: take/store stack · Right-click: one · Drag: move · {key:take_all}: take all · {key:cancel}: close";

/// A member's bag's columns: four, more for a big bag (a backpack worn), so that it stays eight rows high.
fn bag_cols(n: usize) -> usize {
    n.div_ceil(8).max(4)
}

pub(super) struct Grid {
    side: Side,
    title: String,
    panel: Rect,
    pub(super) slots: Vec<Rect>,
    pub(super) cols: usize,
}

pub(super) struct Layout {
    /// The window around the panels (none while looting).
    window: Option<Rect>,
    grids: Vec<Grid>,
    pub(super) take_all: Option<Rect>,
    pub(super) close: Rect,
    detail: Rect,
    /// *Make leader* / *Take the lead back* (0.44), in a member's window.
    pub(super) lead: Option<Rect>,
    /// The names above the second bag, when there are others than the hero's to choose.
    pub(super) tabs: Vec<(Who, Rect)>,
}

impl Layout {
    pub(super) fn hit(&self, p: Vec2) -> Option<(Side, usize)> {
        self.grids.iter().find_map(|g| g.slots.iter().position(|r| r.contains(p)).map(|i| (g.side, i)))
    }
    pub(super) fn grid(&self, side: Side) -> Option<&Grid> {
        self.grids.iter().find(|g| g.side == side)
    }
    pub(super) fn contains(&self, p: Vec2) -> bool {
        self.window.is_some_and(|w| w.contains(p)) || self.grids.iter().any(|g| g.panel.contains(p)) || self.detail.contains(p)
    }
}

/// The character sheet's panel at `at`, its slots around the figure.
fn sheet_grid(title: String, at: Vec2, h: f32) -> Grid {
    let slots = EquipSlot::ALL
        .iter()
        .map(|s| {
            let (col, row) = equip_cell(*s);
            if row == WORN_ROW {
                return Rect::new(at.x + PAD + (col - 2) as f32 * (WORN_SLOT + WORN_GAP), at.y + WORN_TOP, WORN_SLOT, WORN_SLOT);
            }
            let x = if col == 0 { at.x + PAD } else { at.x + SHEET_W - PAD - SLOT };
            Rect::new(x, at.y + EQUIP_TOP + row as f32 * EQUIP_STEP, SLOT, SLOT)
        })
        .collect();
    Grid { side: Side::Gear, title, panel: Rect::new(at.x, at.y, SHEET_W, h), slots, cols: 1 }
}

/// A bag's or container's panel at `at` with `n` slots, as high as they need.
fn bag_grid(side: Side, title: String, at: Vec2, n: usize, cols: usize) -> Grid {
    let (slots, size) = slot_grid(at, n, cols);
    Grid { side, title, panel: Rect::new(at.x, at.y, size.x, size.y), slots, cols }
}

impl Game {
    /// The middle of the box of a window's scrolling text drawn last frame (for automated
    /// play-throughs: the wheel there): `name` as `desc_scroll=` names it (`item`, `spell`…), `""`
    /// the first with a bar, else the first.
    pub fn desc_panel_pos(&self, name: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.windows.scrolls.panel_center(name)
    }

    /// From where to where a drag moves the scroll bar's thumb of that text to `frac` of its
    /// track (0 = the top, 1 = the end); `None` without a bar (for automated play-throughs).
    pub fn desc_thumb_drag(&self, name: &str, frac: f32) -> Option<(Vec2, Vec2)> {
        let _in = self.put_in_place();
        self.windows.scrolls.thumb_drag(name, frac)
    }

    /// The equipment slots' captions as the open inventory window (the hero's or a party member's) draws them, for
    /// tests: the whole label, and what is drawn of it and where.
    pub fn slot_captions(&self) -> Vec<(String, Caption)> {
        let _in = self.put_in_place();
        let layout = self.layout();
        let Some(g) = layout.grid(Side::Gear) else { return Vec::new() };
        let of = |(k, r): (usize, &Rect)| {
            let label = crate::lang::tr_ui(equip_caption(EquipSlot::ALL[k])).into_owned();
            let c = caption(EquipSlot::ALL[k], &label, *r, g.panel);
            (label, c)
        };
        g.slots.iter().enumerate().map(of).collect()
    }

    /// Size of the Character tab's contents: character sheet + inventory grid, and the details
    /// line below.
    pub(super) fn character_content_size(&self) -> Vec2 {
        let g = slot_grid_size(self.world.hero.inventory.capacity(), 6);
        vec2(SHEET_W + 24.0 + g.x, g.y.max(SHEET_H) + 6.0 + self.char_detail_h())
    }

    /// The details panel's height in the character window: the usual one, with up to four more
    /// lines for an item's description when the screen has room for a taller window.
    fn char_detail_h(&self) -> f32 {
        let g = slot_grid_size(self.world.hero.inventory.capacity(), 6);
        let usual = super::ui::detail_h();
        let window = g.y.max(SHEET_H) + 6.0 + usual + 2.0 * super::charwin::MARGIN;
        let free = screen_height() - super::charwin::AROUND - window;
        usual + free.clamp(0.0, 4.0 * (18.0 * super::ui::text_scale()).round())
    }

    pub(super) fn layout(&self) -> Layout {
        if self.looting() {
            self.loot_layout()
        } else if self.inv.whose() == Who::HERO {
            self.hero_layout()
        } else {
            self.member_layout()
        }
    }

    /// How many slots the bag of `side` has.
    fn slots_of(&self, side: Side) -> usize {
        self.side_slots(side).map_or(1, |b| b.capacity())
    }

    /// "Inventory  5/30": the hero's bag.
    fn hero_bag_title(&self) -> String {
        let bag = &self.world.hero.inventory;
        crate::lang::tr_ui(&format!("Inventory  {}/{}", bag.used_slots(), bag.capacity())).into_owned()
    }

    /// The title of `who`'s bag: the hero's inventory, "Kit's bag  5/16".
    fn bag_title_of(&self, who: Who) -> String {
        let Some(i) = self.who_index(who) else { return self.hero_bag_title() };
        let used = self.bag_slots(who).map_or(0, |b| b.used_slots());
        format!("{}  {used}/{}", crate::lang::tr_ui(&format!("{}'s bag", self.display_name(i))), self.bag_size(who))
    }

    /// The hero's own window: the character sheet on the left, the bag on the right, in the character window's content area.
    fn hero_layout(&self) -> Layout {
        let c = self.window_content();
        let n = self.slots_of(Side::Bag);
        let size = slot_grid_size(n, COLS);
        let h = size.y.max(SHEET_H);
        let top = c.y + super::charwin::MARGIN;
        let x0 = (c.x + (c.w - (SHEET_W + 24.0 + size.x)) / 2.0).round();
        let mut bag = bag_grid(Side::Bag, self.hero_bag_title(), vec2(x0 + SHEET_W + 24.0, top), n, COLS);
        bag.panel.h = h;
        Layout {
            window: Some(self.window_rect()),
            grids: vec![sheet_grid(crate::lang::tr_ui("Character").into_owned(), vec2(x0, top), h), bag],
            take_all: None,
            close: self.window_close(),
            // (Across the window's content.)
            detail: Rect::new(c.x + super::charwin::MARGIN, top + h + 6.0, c.w - 2.0 * super::charwin::MARGIN, self.char_detail_h()),
            lead: None,
            tabs: Vec::new(),
        }
    }

    /// A container's or a store's window: its slots, beside them the bag of whoever opened it.
    fn loot_layout(&self) -> Layout {
        let (sw, sh) = (screen_width(), screen_height());
        let (n, cap) = (self.slots_of(Side::Second), self.slots_of(Side::Bag));
        // (More columns for a large one, so that it stays eight rows high.)
        let cols = n.clamp(1, COLS).max(n.div_ceil(8));
        let (mut a, b) = (slot_grid_size(n, cols), slot_grid_size(cap, COLS));
        a.x = a.x.max(MIN_CONTAINER_W);
        let total = a.x + 24.0 + b.x;
        let top = ((sh - a.y.max(b.y) - super::ui::detail_h()) / 2.0).max(10.0).round();
        let x0 = ((sw - total) / 2.0).round();
        let mut chest = bag_grid(Side::Second, self.second_title(), vec2(x0, top), n, cols);
        chest.panel.w = a.x;
        let bag = bag_grid(Side::Bag, self.bag_title_of(self.inv.whose()), vec2(x0 + a.x + 24.0, top), cap, COLS);
        let last = bag.panel;
        // (The details at least wide enough for the help line.)
        let w = total.max(super::hints::measure_hint(self.window_hint(), 16.0) + 2.0 * PAD);
        Layout {
            window: None,
            take_all: Some(Rect::new(x0 + a.x - 104.0, top + 8.0, 90.0, 26.0)),
            close: Rect::new(last.x + last.w - 30.0, last.y + 8.0, 22.0, 22.0),
            detail: Rect::new((x0 + total / 2.0 - w / 2.0).round(), top + a.y.max(b.y) + 6.0, w, super::ui::detail_h()),
            grids: vec![chest, bag],
            lead: None,
            tabs: Vec::new(),
        }
    }

    /// A party member's window: its sheet and its bag as the hero's, and the bag beside it, with the names above it.
    fn member_layout(&self) -> Layout {
        let (sw, sh) = (screen_width(), screen_height());
        let (n, cap) = (self.slots_of(Side::Bag), self.slots_of(Side::Second));
        let (a, b) = (slot_grid_size(n, bag_cols(n)), slot_grid_size(cap, COLS));
        // (The names only when there is another member to choose.)
        let choices = self.bag_choices();
        let tabs_h = if choices.len() > 1 { TABS_H } else { 0.0 };
        let h = SHEET_H.max(a.y + LOAD_H).max(b.y + tabs_h + LOAD_H);
        let total = SHEET_W + PANEL_GAP + a.x + PANEL_GAP + b.x;
        let x0 = ((sw - total) / 2.0).round();
        let top = ((sh - h - super::ui::detail_h() - 6.0) / 2.0).max(10.0).round();
        let i = self.comp_index();
        let name = i.map(|i| self.display_name(i)).unwrap_or_default();
        // (Its alignment beside its name, as the hero's sheet has the hero's: none when unaligned.)
        let title = match i.and_then(|i| self.companion_alignment(i)) {
            Some(a) => format!("{name}  -  {}", a.shown()),
            None => name.clone(),
        };
        let bag_title = |name: &str| crate::lang::tr_ui(&format!("{name}'s bag")).into_owned();
        let (bx, sx) = (x0 + SHEET_W + PANEL_GAP, x0 + SHEET_W + 2.0 * PANEL_GAP + a.x);
        let mut bag = bag_grid(Side::Bag, self.bag_title_of(self.inv.whose()), vec2(bx, top), n, bag_cols(n));
        let second = match self.inv.other() {
            Some(who) if !who.is_hero() => self.who_index(who).map_or(String::new(), |j| bag_title(&self.display_name(j))),
            _ => self.hero_bag_title(),
        };
        let mut second = bag_grid(Side::Second, second, vec2(sx, top + tabs_h), cap, COLS);
        for g in [&mut bag, &mut second] {
            (g.panel.y, g.panel.h) = (top, h);
        }
        let tab_w = ((b.x - 2.0 * PAD - 4.0 * (choices.len() as f32 - 1.0)) / choices.len().max(1) as f32).floor();
        let tab = |k: usize| Rect::new(sx + PAD + k as f32 * (tab_w + 4.0), top + super::ui::TITLE_H - 2.0, tab_w, TABS_H - 4.0);
        Layout {
            window: Some(Rect::new(x0, top, total, h + 6.0 + super::ui::detail_h())),
            grids: vec![sheet_grid(title, vec2(x0, top), h), bag, second],
            take_all: None,
            close: Rect::new(sx + b.x - 30.0, top + 8.0, 22.0, 22.0),
            detail: Rect::new(x0, top + h + 6.0, total, super::ui::detail_h()),
            lead: Some(Rect::new((x0 + (SHEET_W - LEAD_W) / 2.0).round(), top + h - LEAD_H - 4.0, LEAD_W, 28.0)),
            tabs: if tabs_h > 0.0 { choices.iter().enumerate().map(|(k, (who, _))| (*who, tab(k))).collect() } else { Vec::new() },
        }
    }

    /// Help line at the bottom of the window.
    fn window_hint(&self) -> &'static str {
        let selected = || self.inv.sel.filter(|(side, _)| *side == Side::Bag).and_then(|(side, i)| self.slot_stack(side, i));
        match self.inv.whose().npc() {
            _ if self.looting() => LOOT_HINT,
            Some(uid) if self.played_member() == Some(uid) => TURN_HINT,
            Some(_) => MEMBER_HINT,
            // (A weapon the left hand takes: how it gets there.)
            None if selected().is_some_and(|s| crate::hands::slot_takes(&self.project.db, EquipSlot::Offhand, &s.item)) => LEFT_HAND_HINT,
            None => INVENTORY_HINT,
        }
    }

    // ------------------------------------------------------------ drawing

    pub(super) fn draw_inventory_ui(&mut self) {
        let member = self.companion_win_open();
        if member {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        } else if !self.window_over_bar() {
            self.draw_action_bar();
        }
        self.draw_window(member);
    }

    fn draw_window(&self, member: bool) {
        let m = input::mouse_pos();
        let layout = self.layout();
        let hover = layout.hit(m);
        let dragging = self.inv.drag.dragging();
        for (k, g) in layout.grids.iter().enumerate() {
            let p = g.panel;
            // (Inside the character window its sides are sections of it; the others stand alone.)
            if self.inv.whose() == Who::HERO && !self.looting() {
                skin::section(p.x, p.y, p.w, p.h);
            } else {
                panel(p.x, p.y, p.w, p.h);
            }
            // (Smaller, then cut, when wider than its panel, which may hold a button too.)
            let button = [layout.take_all, Some(layout.close)].into_iter().flatten().find(|r| p.contains(r.center()));
            let room = button.map_or(p.right() - PAD, |r| r.x - 6.0) - p.x - PAD;
            let size = super::text::fit_size(&g.title, 26.0, room, 16.0);
            super::text::draw_plain(&super::text::fit_plain(&g.title, size, room), p.x + PAD, p.y + 28.0, size, skin::title());
            if g.side == Side::Gear {
                self.draw_sheet(g, layout.lead.is_some(), hover, dragging);
                continue;
            }
            for (i, r) in g.slots.iter().enumerate() {
                self.draw_slot((g.side, i), r, hover, dragging);
            }
            if member {
                self.draw_load(p, if k == 1 { Some(self.inv.whose()) } else { self.inv.other() }.unwrap_or(Who::HERO));
            }
        }
        if let Some(r) = layout.take_all {
            let h = r.contains(m);
            if !skin::button_picture(r, h) {
                draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(h, Color::new(0.3, 0.25, 0.1, if h { 1.0 } else { 0.8 })));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, skin::highlight());
            }
            draw_text("Take all (T)", r.x + 6.0, r.y + 18.0, 16.0, skin::normal());
        }
        // The leader button (outside fights the leader's checks are the party's).
        if let (Some(r), Some(i)) = (layout.lead, self.comp_index()) {
            let leads = self.leader_uid() == Some(self.loaded.entities[i].uid);
            draw_button(r, &crate::lang::tr_ui(if leads { "Take the lead back" } else { "Make leader" }), 17.0, r.contains(m), None);
        }
        // Whose bag stands at the right: the hero's or another member's.
        let choices = self.bag_choices();
        for (who, r) in &layout.tabs {
            let name = choices.iter().find(|(c, _)| c == who).map_or("", |(_, n)| n.as_str());
            draw_button(*r, name, 15.0, r.contains(m), Some(self.inv.other() == Some(*who)));
        }
        if layout.lead.is_some() || layout.take_all.is_some() {
            let c = layout.close;
            draw_text("x", c.x + 6.0, c.y + 17.0, 24.0, if c.contains(m) { skin::normal() } else { skin::disabled() });
        }

        // Details of the hovered or selected stack, and the help line.
        let stack = hover.or(self.inv.sel).and_then(|(side, i)| self.slot_stack(side, i));
        super::ui::draw_item_detail(&self.project.db, layout.detail, PAD, stack.as_ref(), self.window_hint(), &self.attuned_of(self.inv.whose()), &self.windows.scrolls);

        // The stack being dragged follows the cursor.
        if let Some(def) = dragging.and_then(|(side, i)| self.slot_stack(side, i)).and_then(|s| self.project.db.item(&s.item)) {
            self.assets.draw_icon_in(&def.icon, Rect::new(m.x - 16.0, m.y - 16.0, 32.0, 32.0), WHITE);
        }
    }

    /// A slot's frame and what lies in it: its icon (faded while dragged) and how many.
    fn draw_slot(&self, key: (Side, usize), r: &Rect, hover: Option<(Side, usize)>, dragging: Option<(Side, usize)>) {
        let selected = self.inv.sel == Some(key);
        let worn = key.0 == Side::Gear;
        let bg = if hover == Some(key) { Color::new(1.0, 1.0, 1.0, 0.16) } else { Color::new(0.0, 0.0, 0.0, 0.35) };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        if !(selected && skin::cursor_picture(*r)) {
            let (plain, thick) = if worn { (skin::line(0.6), 1.5) } else { (skin::line(0.35), 1.0) };
            draw_rectangle_lines(r.x, r.y, r.w, r.h, if selected { 3.0 } else { thick }, if selected { skin::highlight() } else { plain });
        }
        let Some(stack) = self.slot_stack(key.0, key.1) else { return };
        let Some(d) = self.project.db.item(&stack.item) else {
            if !worn {
                draw_text("?", r.x + 18.0, r.y + 32.0, 24.0, RED);
            }
            return;
        };
        let tint = if dragging == Some(key) { Color::new(1.0, 1.0, 1.0, 0.3) } else { WHITE };
        self.assets.draw_icon_in(&d.icon, Rect::new(r.x + (r.w - 32.0) / 2.0, r.y + (r.h - 32.0) / 2.0, 32.0, 32.0), tint);
        // An attuned item: a small mark in the corner.
        if worn && self.is_attuned(self.inv.whose(), &d.id) {
            draw_circle(r.x + r.w - 6.0, r.y + 6.0, 3.5, skin::highlight());
        }
        if stack.count > 1 {
            let t = stack.count.to_string();
            let w = measure_text(&t, None, 18, 1.0).width;
            draw_text(&t, r.x + r.w - w - 3.0, r.y + r.h - 4.0, 18.0, skin::normal());
        }
    }

    /// Under a bag in a member's window: what its owner carries against their own capacity.
    fn draw_load(&self, p: Rect, who: Who) {
        let (carried, cap, load) = match self.who_index(who) {
            Some(i) => self.member_load(i),
            None => (self.carried_weight(), self.hero_capacity(), self.hero_load()),
        };
        let y = p.bottom() - 12.0;
        let value = format!("{} / {}", crate::lang::pounds_number(carried.round()), crate::lang::pounds(cap as i64 as f32));
        let vw = super::text::measure_plain(&value, 17.0).width;
        super::text::draw_plain(&super::text::fit_plain(&crate::lang::tr_ui("Carried"), 15.0, (p.w - 2.0 * PAD - vw - 8.0).max(20.0)), p.x + PAD, y, 15.0, skin::dim());
        let warn = load != crate::srd::survival::Load::Light;
        super::text::draw_plain(&value, p.right() - PAD - vw, y, 17.0, if warn { skin::highlight() } else { skin::normal() });
    }

    /// The figure of whoever the window is opened for, as dressed now, in its idle front pose.
    fn draw_figure(&self, dest: Rect) {
        let (look, gear) = match self.comp_index() {
            Some(i) => {
                let e = &self.loaded.entities[i];
                if !e.person.appearance.has_look() {
                    return;
                }
                (e.person.appearance.clone(), self.character_gear(self.shown_gear(e), &e.person.carrying, None))
            }
            None => match self.player_appearance() {
                Some(a) => (a, self.player_gear()),
                None => return,
            },
        };
        let (fw, fh) = self.character_frame_size(&look);
        let scale = (dest.w / fw).min(dest.h / fh).floor().max(1.0);
        let (w, h) = (fw * scale, fh * scale);
        self.draw_character_in(&look, &gear, Rect::new(dest.x + (dest.w - w) / 2.0, dest.y + dest.h - h, w, h));
    }

    /// Character sheet: figure, equipment slots and numbers (`lead`: above the leader button).
    fn draw_sheet(&self, g: &Grid, lead: bool, hover: Option<(Side, usize)>, dragging: Option<(Side, usize)>) {
        let p = g.panel;
        // The figure between the two columns of slots, as tall as three rows.
        let fig_x = p.x + PAD + SLOT + FIGURE_GAP;
        let fig = Rect::new(fig_x, p.y + EQUIP_TOP, p.x + p.w - PAD - SLOT - FIGURE_GAP - fig_x, 3.0 * EQUIP_STEP - 14.0);
        draw_rectangle(fig.x, fig.y, fig.w, fig.h, Color::new(0.0, 0.0, 0.0, 0.18));
        self.draw_figure(fig);
        let who = self.inv.whose();
        let Some(gear) = self.gear(who) else { return };
        for (k, r) in g.slots.iter().enumerate() {
            self.draw_slot((Side::Gear, k), r, hover, dragging);
            let slot = EquipSlot::ALL[k];
            let item = gear.item(slot).and_then(|id| self.project.db.item(id));
            // A two-handed weapon fills the left hand too: shown faded there.
            if slot == EquipSlot::Offhand && item.is_none() {
                let both = gear.item(EquipSlot::Weapon).and_then(|id| self.project.db.item(id)).filter(|d| d.weapon.as_ref().is_some_and(|w| w.has(crate::defs::WeaponProperty::TwoHanded)));
                if let Some(d) = both {
                    self.assets.draw_icon_in(&d.icon, Rect::new(r.x + 8.0, r.y + 8.0, 32.0, 32.0), Color::new(1.0, 1.0, 1.0, 0.3));
                }
            }
            // The caption under it (the item's name and numbers are in the details line).
            let c = caption(slot, &crate::lang::tr_ui(equip_caption(slot)), *r, p);
            let colour = if item.is_some() { skin::dim() } else { skin::disabled() };
            super::text::draw_plain(&c.text, c.at.x.round(), c.at.y, c.size, colour);
        }
        let me = self.comp_index().map(|i| &self.loaded.entities[i]);
        let (hp, max_hp, ac) = (me.map_or_else(|| self.hp(), |e| self.hp_of(e)), me.map_or_else(|| self.player_max_hp(), |e| e.max_hp), self.who_ac(who));
        // (Each line with its first value: label and values go into two columns.)
        // The SRD's numbers: the attack's bonus and damage, the armor class, the walking speed, the
        // weapon's reach or its range (feet, or metres: `lang::feet`).
        let spec = self.attack_specs(who).into_iter().next();
        let attack = spec.as_ref().map_or("-".to_string(), |a| format!("{:+}, {}", a.bonus, crate::lang::dice(&a.dice)));
        let speed = crate::lang::feet(self.who_speed(who) as f32);
        let reach = match &spec {
            Some(a) if a.ranged => {
                let v = format!("{}/{}", crate::lang::feet_number((a.range * 5) as f32), crate::lang::feet((a.long.max(a.range) * 5) as f32));
                (format!("Range       {v}"), v)
            }
            a => {
                let v = crate::lang::feet((a.as_ref().map_or(1, |a| a.reach.max(1)) * 5) as f32);
                (format!("Reach       {v}"), v)
            }
        };
        let mut lines = vec![
            (format!("Health      {} / {}", hp, max_hp), hp.to_string()),
            (format!("Attack      {attack}"), attack.clone()),
            (format!("Armor class {ac}"), ac.to_string()),
            (format!("Speed       {speed}"), speed.clone()),
            reach,
        ];
        if let Some(e) = me {
            // (Its magical contagions once they show, as the hero's badge on the HUD: 0.44.)
            let sick = self.member_sick_with(e.uid).join(", ");
            if !sick.is_empty() {
                lines.push((format!("Contagion  {sick}"), sick));
            }
            if self.project.db.character(&e.def).is_some_and(|d| d.gear_locked) {
                lines.push(("Can't wear gear".into(), String::new()));
            }
        }
        // The purse: every coin by its worth.
        if me.is_none() && !self.world.party.coins.is_empty() {
            let money = Self::format_cp(self.money_cp());
            lines.push((format!("Money       {money}"), money));
        }
        if me.is_none() && self.progression_on() {
            let (have, need) = self.xp_progress();
            let level = self.world.player_level();
            lines.insert(0, (format!("Level       {level}  (XP {have} / {need})"), level.to_string()));
        }
        let y0 = p.y + WORN_TOP + WORN_SLOT + 28.0;
        draw_line(p.x + PAD, y0 - 12.0, p.x + p.w - PAD, y0 - 12.0, 1.0, skin::line(0.4));
        // The lines share the room down to the frame (smaller when there are many), and a line
        // wider than the panel gets a smaller font. (Taller fallback glyphs, e.g. Japanese labels,
        // get the room they need.)
        let first = y0 + 8.0;
        let room = p.bottom() - if lead { LEAD_H + 10.0 } else { skin::inset() + 4.0 } - first;
        let step = (room / (lines.len().max(2) - 1) as f32).clamp(16.0, 22.0);
        let size = (step - 3.0).min(19.0);
        let mut y = first;
        let texts: Vec<String> = lines.iter().map(|(l, _)| crate::lang::tr_ui(l).into_owned()).collect();
        let split: Vec<Option<(&str, &str)>> = texts.iter().zip(&lines).map(|(t, (_, v))| super::text::split_label(t, v)).collect();
        // The values' column: after the widest label (the text smaller when a line would overflow).
        let room = p.w - 2.0 * PAD;
        let mut s = size;
        let col = loop {
            let label_w = split.iter().flatten().map(|(l, _)| super::text::measure_plain(l, s).width).fold(0.0, f32::max);
            let col = (label_w + s * 0.7).ceil();
            let widest = texts.iter().zip(&split).map(|(t, sp)| sp.map_or(super::text::measure_plain(t, s).width, |(_, v)| col + super::text::measure_plain(v, s).width)).fold(0.0, f32::max);
            if widest <= room || s <= 12.0 {
                break col;
            }
            s -= 1.0;
        };
        for (t, sp) in texts.iter().zip(&split) {
            match sp {
                Some((label, value)) => {
                    super::text::draw_plain(label, p.x + PAD, y, s, skin::dim());
                    super::text::draw_plain(value, p.x + PAD + col, y, s, skin::normal());
                }
                None => {
                    super::text::draw_plain(&super::text::fit_plain(t, s, room), p.x + PAD, y, s, skin::normal());
                }
            }
            y += super::text::line_step(t, s, step);
        }
    }
}

/// A button with `text` (translated) in its middle, smaller, then cut, when it is wider. `on`: one of a row, chosen or not.
fn draw_button(b: Rect, text: &str, size: f32, hot: bool, on: Option<bool>) {
    let lit = on == Some(true);
    if !skin::button_picture(b, hot || lit) {
        let fill = if (hot && on.is_none()) || lit { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.3, 0.24, 0.1, 0.9) };
        draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot || lit, fill));
        draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(if on == Some(false) { 0.4 } else { 0.8 }));
    }
    let size = super::text::fit_size(text, size, b.w - 8.0, 11.0);
    let t = super::text::fit_plain(text, size, b.w - 8.0);
    let w = super::text::measure_plain(&t, size).width;
    super::text::draw_plain(&t, b.x + (b.w - w) / 2.0, b.y + b.h / 2.0 + size * 0.35, size, if lit { skin::highlight() } else { skin::normal() });
}

#[cfg(test)]
mod paperdoll_tests {
    use super::*;

    #[test]
    fn every_slot_has_its_own_place_around_the_figure() {
        let cells: Vec<_> = EquipSlot::ALL.iter().map(|s| equip_cell(*s)).collect();
        for (k, c) in cells.iter().enumerate() {
            assert!(!cells[..k].contains(c), "{:?} shares {c:?}", EquipSlot::ALL[k]);
            assert_eq!(equip_at(c.0, c.1), Some(k));
        }
        // The figure faces the viewer: its right hand (the weapon) is on the left, at the same
        // height as the left hand's item; the head is at the top.
        assert_eq!(equip_cell(EquipSlot::Weapon), (0, 2));
        assert_eq!(equip_cell(EquipSlot::Offhand), (1, 2));
        assert_eq!(equip_cell(EquipSlot::Head).1, 0);
    }
}
