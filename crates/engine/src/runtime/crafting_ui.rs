//! Crafting window (*Open crafting* action / `open_crafting(station)`): the station's recipes,
//! one per row with the result, the ingredients (what the player has of each) and a *Make*
//! button, greyed when something is missing.
//!
//! Click a row to select it, click *Make* (or double-click the row, or press Enter / E) to make
//! one; hold Shift for up to ten. Up / Down or the mouse wheel select, Esc closes.

use gfx::prelude::*;

use super::input::{self, Act};
use super::ui::{panel, ListClick, ScrollList, PAD};
use super::{skin, Game};
use crate::crafting::{Missing, RecipeDef};
use super::text::{draw_text, measure_text};

const ROW: f32 = 58.0;
const ROWS: usize = 7;
const W: f32 = 640.0;
const TITLE_H: f32 = 44.0;
const FOOT_H: f32 = 84.0;
const BTN_W: f32 = 92.0;

#[derive(Default)]
pub(super) struct CraftingUi {
    /// Open station and the window's title.
    open: Option<(String, String)>,
    /// Station to open once the current event sequence has finished.
    pub pending: Option<(String, String)>,
    /// The station's prop (the trigger's owner; `RecipeDef::station_state` looks at it).
    prop: Option<u32>,
    pending_prop: Option<u32>,
    /// Who crafts (0.44): the party member who opened the station (its runtime uid), None = the hero. Its bag gives the
    /// ingredients and tools and takes the product; its proficiencies and checks count.
    who: Option<u32>,
    list: ScrollList,
    /// Result of the last attempt (shown in the footer) and when it happened.
    msg: Option<(String, bool, f64)>,
}

impl CraftingUi {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
    pub fn close(&mut self) {
        self.open = None;
        self.pending = None;
    }
}

struct Layout {
    panel: Rect,
    list: Rect,
    close: Rect,
    foot: Rect,
}

fn layout() -> Layout {
    let (sw, sh) = (screen_width(), screen_height());
    let h = TITLE_H + ROWS as f32 * ROW + FOOT_H + 3.0 * PAD;
    let x = ((sw - W) / 2.0).max(4.0).round();
    let y = ((sh - h) / 2.0).max(4.0).round();
    Layout {
        panel: Rect::new(x, y, W, h),
        list: Rect::new(x + PAD, y + TITLE_H + PAD, W - 2.0 * PAD, ROWS as f32 * ROW),
        close: Rect::new(x + W - 30.0, y + 8.0, 22.0, 22.0),
        foot: Rect::new(x + PAD, y + TITLE_H + 2.0 * PAD + ROWS as f32 * ROW, W - 2.0 * PAD, FOOT_H),
    }
}

fn row_rect(list: Rect, k: usize) -> Rect {
    Rect::new(list.x, list.y + k as f32 * ROW, list.w, ROW - 4.0)
}

fn button_rect(row: Rect) -> Rect {
    Rect::new(row.x + row.w - BTN_W - 6.0, row.y + 10.0, BTN_W, row.h - 20.0)
}

impl Game {
    pub(super) fn crafting_open(&self) -> bool {
        self.crafting.is_open()
    }

    /// Queues the crafting window of `station` (opens once the current events have finished).
    pub(super) fn open_crafting(&mut self, station: &str, title: &str, owner: Option<u32>) {
        let title = if title.is_empty() { "Crafting".to_string() } else { crate::lang::tr(title) };
        self.crafting.pending = Some((station.to_string(), title));
        self.crafting.pending_prop = owner;
    }

    /// What is missing to make recipe `r` here: the station's state, then skill, tools, items.
    fn recipe_missing(&self, r: &RecipeDef) -> Option<Missing> {
        if !r.station_state.is_empty() {
            let state = self.crafting.prop.and_then(|uid| self.loaded.entities.iter().find(|e| e.uid == uid)).and_then(|e| self.project.db.prop(&e.def).map(|d| d.state_name(e.state).to_string()));
            if state.as_deref() != Some(r.station_state.as_str()) {
                return Some(Missing::StationState(r.station_state.clone()));
            }
        }
        match self.crafter_view() {
            Some((_, view)) => r.missing(&view, &self.project.db.tool_kinds()),
            None => r.missing(&self.world, &self.project.db.tool_kinds()),
        }
    }

    /// The party member who crafts (its entity index), None: the hero.
    fn crafter_index(&self) -> Option<usize> {
        let uid = self.crafting.who?;
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// A member who crafts as the recipes read a crafter: its bag (with its size), what it wears and holds, its
    /// proficiencies; with its entity index. None: the hero crafts (the world itself).
    fn crafter_view(&self) -> Option<(usize, crate::state::WorldState)> {
        let i = self.crafter_index()?;
        let e = &self.loaded.entities[i];
        let proficiencies = self.who_block(super::turns::Who::Npc(e.uid)).map(|b| b.proficiencies.iter().map(|p| crate::srd::abilities::proficiency_id(p)).collect()).unwrap_or_default();
        let view = crate::state::WorldState { hero: crate::character::CharacterState { inventory: self.member_bag(i), equipment: e.equipment.clone(), ..Default::default() }, proficiencies, coins: self.world.coins.clone(), ..Default::default() };
        Some((i, view))
    }

    /// How many of `item` the crafter carries (the ingredients' have / need).
    fn crafter_count(&self, item: &str) -> u32 {
        match self.crafter_view() {
            Some((_, view)) => view.item_count(item),
            None => self.world.item_count(item),
        }
    }

    /// A member makes recipe `r` once from its own bag (checked first: nothing is missing and the result fits), `count`
    /// of the result into its bag; the quality check is its own. The item made.
    fn member_crafts(&mut self, r: &RecipeDef, count: u32) -> Option<String> {
        let (i, mut view) = self.crafter_view()?;
        let roll = if r.quality.iter().any(|q| !q.result.is_empty()) {
            let dc = r.quality.iter().map(|q| q.dc).min().unwrap_or(10) as i32;
            let lead = self.speaker_of(self.loaded.entities[i].uid)?.lead;
            self.world.check_as(&lead, &r.check_what(), dc, crate::srd::Mode::Normal, false)
        } else {
            None
        };
        let result = roll.as_ref().map_or(r.result.as_str(), |x| r.result_for_total(x.total)).to_string();
        for s in r.ingredients.iter().filter(|s| !s.item.is_empty()) {
            view.take_item(&s.item, s.count);
        }
        view.give_item(&result, count);
        let e = &mut self.loaded.entities[i];
        e.equipment = view.hero.equipment.clone();
        self.set_member_bag(i, &view.hero.inventory);
        super::npc_items::apply_gear(&self.project.db, &mut self.loaded.entities[i]);
        self.persist_npc_items(i);
        Some(result)
    }

    fn crafting_recipes(&self) -> Vec<RecipeDef> {
        let Some((station, _)) = &self.crafting.open else { return Vec::new() };
        self.project.db.recipes_at(station).filter(|r| !r.result.is_empty()).cloned().collect()
    }

    /// What recipe `r` is called in its row: its result, and what it is made from where two recipes of the station make the
    /// same thing (a sword forged, one reworked): the first ingredient the other one doesn't need, else its first.
    fn recipe_name(&self, r: &RecipeDef, all: &[RecipeDef]) -> String {
        let result = crate::lang::tr(&self.item_name(&r.result));
        let mut twins = all.iter().filter(|o| o.id != r.id && o.result == r.result).peekable();
        let from = match twins.peek() {
            Some(_) => {
                let others: Vec<&RecipeDef> = twins.collect();
                let own = |s: &&crate::inventory::ItemStack| !others.iter().any(|o| o.ingredients.iter().any(|x| x.item == s.item));
                r.ingredients.iter().filter(|s| !s.item.is_empty()).find(own).or(r.ingredients.iter().find(|s| !s.item.is_empty()))
            }
            None => None,
        };
        let name = match from {
            Some(s) => crate::lang::tr_ui_in("{} from {} (recipe)", "{} from {}").replacen("{}", &result, 1).replacen("{}", &crate::lang::tr(&self.item_name(&s.item)), 1),
            None => result.to_string(),
        };
        if r.count > 1 {
            format!("{name} x{}", r.count)
        } else {
            name
        }
    }

    /// The rows of the open crafting window as they are called (tests).
    pub fn crafting_rows(&self) -> Vec<String> {
        let all = self.crafting_recipes();
        all.iter().map(|r| self.recipe_name(r, &all)).collect()
    }

    fn crafting_msg(&mut self, text: String, ok: bool) {
        self.crafting.msg = Some((text, ok, get_time()));
    }

    /// What a missing requirement reads like.
    fn missing_text(&self, m: &Missing) -> String {
        match m {
            Missing::Items(list) => {
                let names: Vec<String> = list.iter().map(|(item, have, need)| format!("{} {have}/{need}", self.item_name(item))).collect();
                format!("Missing: {}", names.join(", "))
            }
            Missing::Proficiency(what) => format!("Needs proficiency: {}", crate::srd::abilities::proficiency_name(&crate::srd::abilities::proficiency_id(what))),
            Missing::Tools(kinds) => format!("Needs a {}", kinds.join(" and a ")),
            Missing::StationState(state) => format!("Needs it {state}"),
        }
    }

    /// Makes up to `n` of recipe row `k`. Returns how many were made.
    fn craft_row(&mut self, k: usize, n: u32) -> u32 {
        let Some(r) = self.crafting_recipes().into_iter().nth(k) else { return 0 };
        // Script hook: how many results one make gives, or no making at all.
        let mut count = r.count.max(1);
        if self.hooked("craft") {
            use crate::hooks::{flag, int, map};
            let m = self.hook("craft", map([("recipe", r.id.clone().into()), ("count", (count as i64).into()), ("cancel", false.into())]));
            if flag(&m, "cancel") {
                self.crafting_msg("You can't make that now.".into(), false);
                return 0;
            }
            count = int(&m, "count", count as i64).max(0) as u32;
        }
        let mut made = 0;
        let mut last = r.result.clone();
        while made < n {
            if let Some(m) = self.recipe_missing(&r) {
                if made == 0 {
                    let text = self.missing_text(&m);
                    self.crafting_msg(text, false);
                }
                break;
            }
            if let Some((i, view)) = self.crafter_view() {
                // (A party member crafts from its own bag, 0.44.)
                if !(RecipeDef { count, ..r.clone() }).fits(&view) {
                    if made == 0 {
                        self.crafting_msg(crate::lang::tr_ui("{}'s bag is full.").replacen("{}", &self.display_name(i), 1), false);
                    }
                    break;
                }
                let Some(result) = self.member_crafts(&r, count) else { break };
                last = result;
                made += 1;
                continue;
            }
            if !r.fits(&self.world) {
                if made == 0 {
                    self.crafting_msg("Your inventory is full.".into(), false);
                }
                break;
            }
            let Ok(c) = r.craft(&mut self.world, &self.project.db.tool_kinds()) else { break };
            let result = c.result;
            last = result.clone();
            // (A hook's count: the difference to the recipe's own.)
            let base = r.count.max(1);
            if count > base {
                self.world.give_item(&result, count - base);
            } else if count < base {
                self.world.take_item(&result, base - count);
            }
            made += 1;
        }
        if made > 0 {
            self.audio.play(&self.project.config.sfx.pickup);
            // (The quality the last roll reached.)
            let name = self.item_name(&last).to_string();
            let total = made * count;
            self.crafting_msg(if total > 1 { format!("Made {total} {name}") } else { format!("Made {name}") }, true);
        }
        made
    }

    fn clamp_crafting(&mut self) {
        let n = self.crafting_recipes().len();
        self.crafting.list.clamp(n, ROWS);
    }

    /// The open crafting window (for automated play-throughs): "station [ids] sel=K msg=…".
    pub(super) fn crafting_status(&self) -> Option<String> {
        let (station, _) = self.crafting.open.as_ref()?;
        let ids: Vec<String> = self.crafting_recipes().iter().map(|r| if self.recipe_missing(r).is_none() { r.id.clone() } else { format!("{}(missing)", r.id) }).collect();
        let msg = self.crafting.msg.as_ref().map_or("", |m| m.0.as_str());
        let by = self.crafter_index().map_or_else(|| "player".to_string(), |i| self.who_key(super::turns::Who::Npc(self.loaded.entities[i].uid)));
        Some(format!("{station} [{}] sel={} msg={msg:?} by={by}", ids.join(" "), self.crafting.list.sel))
    }

    /// Screen position of recipe row `k`'s *Make* button (for automated play-throughs).
    pub fn crafting_button_pos(&self, k: usize) -> Option<Vec2> {
        let vis = k.checked_sub(self.crafting.list.scroll).filter(|v| *v < ROWS)?;
        (k < self.crafting_recipes().len()).then(|| button_rect(row_rect(layout().list, vis)).center())
    }

    /// Handles the crafting window. Returns (key consumed, mouse consumed).
    pub(super) fn update_crafting_ui(&mut self, allow: bool) -> (bool, bool) {
        if !allow {
            return (false, false);
        }
        if let Some(open) = self.crafting.pending.take() {
            self.inv.close();
            self.crafting.open = Some(open);
            self.crafting.prop = self.crafting.pending_prop.take();
            // (Whoever opened it crafts, from its own bag: the one who acts.)
            self.crafting.who = match self.actor() {
                super::turns::Who::Npc(m) if self.loaded.entities.iter().any(|e| e.uid == m && e.companion.is_some()) => Some(m),
                _ => None,
            };
            self.crafting.list = Default::default();
            self.crafting.msg = None;
            self.audio.play(&self.project.config.sfx.open_container);
        }
        if !self.crafting.is_open() {
            return (false, false);
        }
        let l = layout();
        let m = input::mouse_pos();
        if input::any_act_pressed(&[Act::Cancel, Act::Character]) || (input::mouse_pressed(MouseButton::Left) && l.close.contains(m)) {
            self.crafting.close();
            return (true, true);
        }
        let n = if input::act_down(Act::Run) { 10 } else { 1 };
        if input::act_pressed(Act::Down) {
            self.crafting.list.sel += 1;
        }
        if input::act_pressed(Act::Up) {
            self.crafting.list.sel = self.crafting.list.sel.saturating_sub(1);
        }
        // (Over the footer's description when it scrolls, the wheel scrolls that.)
        let wheel = input::wheel();
        if wheel != 0.0 && !self.scrolls.over(input::mouse_pos()) {
            let sel = &mut self.crafting.list.sel;
            *sel = if wheel > 0.0 { sel.saturating_sub(1) } else { *sel + 1 };
        }
        self.clamp_crafting();
        let count = self.crafting_recipes().len();
        if input::act_pressed(Act::Confirm) && count > 0 {
            self.craft_row(self.crafting.list.sel, n);
        }
        if input::mouse_pressed(MouseButton::Left) {
            if let ListClick::Activate(k) = self.crafting.list.click(m, count, ROWS, |vis| row_rect(l.list, vis), button_rect) {
                self.craft_row(k, n);
            }
        }
        (true, l.panel.contains(m) || input::mouse_pressed(MouseButton::Left))
    }

    pub(super) fn draw_crafting_ui(&self) {
        let Some((_, title)) = &self.crafting.open else { return };
        let l = layout();
        let m = input::mouse_pos();
        let p = l.panel;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        panel(p.x, p.y, p.w, p.h);
        let w = draw_text(title, l.list.x, p.y + 32.0, 28.0, skin::highlight()).width;
        // (A party member crafts from its own bag: its name beside the title. A name: no UI lookup.)
        if let Some(i) = self.crafter_index() {
            super::text::draw_plain(&format!("- {}", self.display_name(i)), l.list.x + w + 12.0, p.y + 32.0, 22.0, skin::dim());
        }
        let list = l.list;
        draw_rectangle(list.x, list.y, list.w, list.h, Color::new(0.0, 0.0, 0.0, 0.25));
        let recipes = self.crafting_recipes();
        if recipes.is_empty() {
            draw_text("Nothing can be made here.", list.x + 12.0, list.y + 28.0, 22.0, skin::disabled());
        }
        let db = &self.project.db;
        for (vis, r) in recipes.iter().skip(self.crafting.list.scroll).take(ROWS).enumerate() {
            let k = self.crafting.list.scroll + vis;
            let rr = row_rect(list, vis);
            let selected = self.crafting.list.sel == k;
            let missing = self.recipe_missing(r);
            if selected {
                if !skin::cursor(rr, Color::new(0.85, 0.7, 0.3, 0.22)) {
                    draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 2.0, skin::highlight());
                }
            } else {
                draw_rectangle(rr.x, rr.y, rr.w, rr.h, if rr.contains(m) { Color::new(1.0, 1.0, 1.0, 0.1) } else { Color::new(0.0, 0.0, 0.0, 0.25) });
            }
            let dim = if missing.is_some() { skin::text(skin::Text::Disabled, Color::new(1.0, 1.0, 1.0, 0.45)) } else { skin::normal() };
            let result = r.result.as_str();
            if let Some(d) = db.item(result) {
                self.assets.draw_icon_in(&d.icon, Rect::new(rr.x + 6.0, rr.y + 9.0, 36.0, 36.0), dim);
            }
            let name = self.recipe_name(r, &recipes);
            // The first quality step, as a hint after the name: the check and its DC.
            if let Some(q) = r.quality.iter().filter(|q| !q.result.is_empty()).min_by_key(|q| q.dc) {
                let check = crate::srd::Spec::parse(&r.check_what(), false).map_or(r.check_what(), |s| s.label);
                let hint = crate::lang::tr_ui(&format!("{check} DC {}: {}", q.dc, self.item_name(&q.result))).into_owned();
                let x = rr.x + 58.0 + super::text::measure_plain(&name, 21.0).width;
                let size = super::text::fit_size(&hint, 16.0, button_rect(rr).x - 6.0 - x, 11.0);
                super::text::draw_plain(&hint, x, rr.y + 20.0, size, skin::text(skin::Text::Dim, Color::new(0.75, 0.75, 0.6, 1.0)));
            }
            super::text::draw_plain(&name, rr.x + 50.0, rr.y + 21.0, 21.0, if missing.is_some() { skin::dim() } else { skin::normal() });
            // Ingredients: small icons with have / need, red where short.
            let mut x = rr.x + 50.0;
            for s in r.ingredients.iter().filter(|s| !s.item.is_empty()) {
                let have = self.crafter_count(&s.item);
                if let Some(d) = db.item(&s.item) {
                    self.assets.draw_icon_in(&d.icon, Rect::new(x, rr.y + 28.0, 20.0, 20.0), WHITE);
                }
                let t = format!("{have}/{}", s.count);
                let c = if have >= s.count { skin::text(skin::Text::Positive, Color::new(0.7, 0.95, 0.7, 1.0)) } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.5, 1.0)) };
                draw_text(&t, x + 22.0, rr.y + 44.0, 17.0, c);
                x += 30.0 + measure_text(&t, None, 17, 1.0).width;
            }
            // Tools: an icon of such a tool and its kind, red if the player has none.
            let kinds = db.tool_kinds();
            for kind in r.tools.iter().filter(|t| !t.trim().is_empty()) {
                let have = match self.crafter_view() {
                    Some((_, view)) => crate::crafting::has_tool(&view, &kinds, kind),
                    None => crate::crafting::has_tool(&self.world, &kinds, kind),
                };
                // Named after a tool of that kind (its name is translated), else the kind itself.
                let tool = db.items.iter().find(|d| d.tool.eq_ignore_ascii_case(kind));
                if let Some(d) = tool {
                    self.assets.draw_icon_in(&d.icon, Rect::new(x, rr.y + 28.0, 20.0, 20.0), WHITE);
                }
                let name = tool.map_or(kind.as_str(), |d| d.name.as_str());
                let c = if have { skin::text(skin::Text::Positive, Color::new(0.7, 0.95, 0.7, 1.0)) } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.5, 1.0)) };
                draw_text(name, x + 22.0, rr.y + 44.0, 17.0, c);
                x += 30.0 + measure_text(name, None, 17, 1.0).width;
            }
            if let Some(Missing::Proficiency(..) | Missing::StationState(..)) = &missing {
                draw_text(self.missing_text(missing.as_ref().unwrap()), x + 6.0, rr.y + 44.0, 17.0, skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.5, 1.0)));
            }
            // Make button.
            let b = button_rect(rr);
            let ok = missing.is_none();
            let hot = ok && b.contains(m);
            if !skin::button_picture(b, hot) {
                let fill = if !ok {
                    Color::new(0.25, 0.1, 0.1, 0.8)
                } else if hot {
                    skin::button_fill(true, Color::new(0.45, 0.35, 0.12, 1.0))
                } else {
                    skin::button_fill(false, Color::new(0.3, 0.24, 0.1, 0.9))
                };
                draw_rectangle(b.x, b.y, b.w, b.h, fill);
                draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(0.8));
            }
            let tw = measure_text("Make", None, 18, 1.0).width;
            draw_text("Make", b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + 6.0, 18.0, if ok { skin::normal() } else { skin::text(skin::Text::Negative, Color::new(0.9, 0.5, 0.5, 1.0)) });
        }
        if self.crafting.list.scroll > 0 {
            draw_text("more above", list.x + list.w - 80.0, list.y - 2.0, 14.0, skin::dim());
        }
        if recipes.len() > self.crafting.list.scroll + ROWS {
            draw_text("more below", list.x + list.w - 80.0, list.y + list.h + 12.0, 14.0, skin::dim());
        }
        let c = l.close;
        if !skin::button_picture(c, c.contains(input::mouse_pos())) {
            draw_rectangle_lines(c.x, c.y, c.w, c.h, 1.5, skin::line(1.0));
        }
        draw_line(c.x + 6.0, c.y + 6.0, c.x + c.w - 6.0, c.y + c.h - 6.0, 2.0, skin::normal());
        draw_line(c.x + c.w - 6.0, c.y + 6.0, c.x + 6.0, c.y + c.h - 6.0, 2.0, skin::normal());

        // Footer: the selected result's description, the last message, help.
        let f = l.foot;
        draw_rectangle(f.x, f.y, f.w, f.h, Color::new(0.0, 0.0, 0.0, 0.25));
        if let Some(d) = recipes.get(self.crafting.list.sel).and_then(|r| db.item(&r.result)) {
            draw_text(&d.name, f.x + 10.0, f.y + 22.0, 21.0, skin::highlight());
            // One line of the description (content: translated already); a longer one scrolls.
            let panel = Rect::new(f.x, f.y + 26.0, f.w, 22.0);
            self.scrolls.text("recipe", &d.id, panel, f.x + 10.0, f.y + 42.0, f.y + 42.0, f.w - 20.0, &super::hints::expand_keys(&d.description), 17.0, 17.0, skin::dim());
        }
        if let Some((text, ok, t)) = &self.crafting.msg {
            let age = (get_time() - t) as f32;
            if age < 4.0 {
                let a = (4.0 - age).min(1.0);
                let c = if *ok { skin::text(skin::Text::Positive, Color::new(0.6, 0.95, 0.6, a)) } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.5, a)) };
                let tw = measure_text(text, None, 20, 1.0).width;
                draw_text(text, f.x + f.w - tw - 10.0, f.y + 22.0, 20.0, c);
            }
        }
        super::hints::draw_hint_in("Make / {key:confirm}: make one   {key:run}: ten   Wheel / {key:up} / {key:down}: select   {key:cancel}: close", f.x + 10.0, skin::hint_baseline(f.y + f.h), 16.0, f.w - 20.0, skin::disabled());
    }
}
