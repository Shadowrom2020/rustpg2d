//! The travel screen: a world map (`worldmaps.rs`, `defs/world_maps.ron`) drawn on parchment like
//! the map screen (`parchment.rs`), with the known places, the routes between them and the
//! party's mark. A *World exit* zone, the action *Open world map* or a script opens it. The player
//! picks a place (pointer or arrow keys) and confirms: the journey plays by itself (the mark moves
//! along the route, the clock advances by the route's hours and the survival rules run over them:
//! meals from the pack at each day's end, the forced march, a night's camp on routes counted in
//! days); a key skips to the end. The party arrives at the place's map and spawn. The journey is
//! saved (`WorldState::journey`): a game loaded in the middle of one opens the screen again and
//! goes on. Leaving without travelling puts the hero beside the exit zone it came by.
//!
//! The screen pauses the world as the map screen does; it is a window (`hud_part`): the world
//! under it gets no clicks.

use gfx::prelude::*;

use super::input::{self, Act};
use super::parchment::{self, Inks};
use super::text::{draw_plain, measure_plain, role, Role};
use super::{skin, ui::panel, Arrival, Game};
use crate::worldmaps::{Journey, Point, Route, WorldMapDef, WorldPlace};

const MARGIN: f32 = 24.0;
const HEAD: f32 = 56.0;
const FOOT: f32 = 36.0;
/// The column beside the map with the place picked and its route.
const SIDE: f32 = 300.0;
/// A place's mark reacts to the pointer this near (screen pixels).
const PICK_RADIUS: f32 = 16.0;

/// The open travel screen (not saved: the journey under way is, in `WorldState`).
pub(super) struct Travel {
    /// The world map shown.
    pub world: String,
    /// The place the party is at ("" = none of the world's places: the mark isn't shown).
    pub at: String,
    /// The place picked (a known place's id).
    pub pick: Option<String>,
    /// The *World exit* zone it was opened by (on leaving, the hero steps beside it).
    pub exit: Option<u32>,
    /// Why the last confirmed pick was refused (a closed route).
    pub refused: Option<String>,
    /// The world's picture, by file (`None` inside: it can't be read; plain parchment).
    picture: Option<(String, Option<Texture2D>)>,
}

/// The seconds a journey of `hours` plays for (a key skips it).
pub(super) fn journey_seconds(hours: f32) -> f32 {
    (1.5 + hours / 6.0).clamp(2.0, 8.0)
}

/// How much food and water (days' worth) one use of `item` gives: its *Eat / drink* actions.
fn nourishment(db: &crate::defs::Database, item: &str) -> (f32, f32) {
    let Some(d) = db.item(item) else { return (0.0, 0.0) };
    let (mut food, mut water) = (0.0, 0.0);
    for t in &d.on_use {
        crate::events::walk_actions(&t.actions, &mut |a| {
            if let crate::events::Action::Nourish { food: f, water: w } = a {
                food += f.max(0.0);
                water += w.max(0.0);
            }
        });
    }
    (food, water)
}

fn panel_rect() -> Rect {
    Rect::new(MARGIN, MARGIN, (screen_width() - 2.0 * MARGIN).max(400.0), (screen_height() - 2.0 * MARGIN).max(300.0))
}

/// The area the world is drawn in.
fn view_rect() -> Rect {
    let p = panel_rect();
    Rect::new(p.x + 12.0, p.y + HEAD, p.w - 36.0 - SIDE, p.h - HEAD - FOOT)
}

/// The column beside the world.
fn side_rect() -> Rect {
    let v = view_rect();
    Rect::new(v.right() + 12.0, v.y, SIDE, v.h)
}

fn close_rect() -> Rect {
    let p = panel_rect();
    Rect::new(p.right() - 12.0 - 30.0, p.y + 12.0, 30.0, 30.0)
}

fn travel_button_rect() -> Rect {
    let s = side_rect();
    Rect::new(s.x + 12.0, s.bottom() - 52.0, s.w - 24.0, 40.0)
}

/// Where the world (`w` x `h` points) lies in the view: as large as it fits, centred.
fn world_rect(w: &WorldMapDef) -> Rect {
    let v = view_rect();
    let (ww, wh) = (w.width.max(1.0), w.height.max(1.0));
    let k = ((v.w - 24.0) / ww).min((v.h - 24.0) / wh).max(0.01);
    Rect::new(v.x + (v.w - ww * k) / 2.0, v.y + (v.h - wh * k) / 2.0, ww * k, wh * k)
}

fn to_screen(w: &WorldMapDef, p: Point) -> Vec2 {
    let r = world_rect(w);
    vec2(r.x + p.x / w.width.max(1.0) * r.w, r.y + p.y / w.height.max(1.0) * r.h)
}

/// Hours as the screen says them: "6", "1.5".
fn hours_text(h: f32) -> String {
    let r = (h * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 0.05 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}")
    }
}

impl Game {
    pub(super) fn travel_open(&self) -> bool {
        self.travel.is_some()
    }

    /// The world map shown on the travel screen.
    fn travel_world(&self) -> Option<&WorldMapDef> {
        self.travel.as_ref().and_then(|t| self.project.db.world_map(&t.world))
    }

    /// Opens the travel screen of world map `world` with the party at `place` ("" = the place
    /// whose map this is, else where the party was last on it); `exit` = the *World exit* zone it
    /// was opened by. False when there is no such world map.
    pub(super) fn open_travel(&mut self, world: &str, place: &str, exit: Option<u32>) -> bool {
        let Some(w) = self.project.db.world_map(world) else {
            eprintln!("[travel] no world map '{world}'");
            return false;
        };
        let last = self.world.world_place.as_ref().filter(|p| p.world == w.id && w.place(&p.place).is_some()).map(|p| p.place.clone());
        let at = if w.place(place).is_some() {
            place.to_string()
        } else {
            if !place.is_empty() {
                eprintln!("[travel] world map '{world}' has no place '{place}'");
            }
            w.place_on_map(&self.loaded.map.name).map(|p| p.id.clone()).or(last).unwrap_or_default()
        };
        if !at.is_empty() {
            self.world.know_place(world, &at);
            self.world.world_place = Some(WorldPlace { world: world.to_string(), place: at.clone() });
        }
        // (A walk the player clicked for ends here: leaving the screen doesn't walk back in.)
        self.player.move_target = None;
        self.order = None;
        let picture = self.travel.take().and_then(|t| t.picture).filter(|(f, _)| *f == w.picture);
        self.travel = Some(Travel { world: world.to_string(), at, pick: None, exit, refused: None, picture });
        self.load_travel_picture();
        self.worldmap_close();
        self.audio.play(&self.project.config.sfx.open_container);
        true
    }

    /// The world's picture, read once (the screen keeps it while it shows the same file).
    fn load_travel_picture(&mut self) {
        let Some(file) = self.travel_world().map(|w| w.picture.clone()) else { return };
        let Some(t) = &mut self.travel else { return };
        if file.is_empty() || t.picture.as_ref().is_some_and(|(f, _)| *f == file) {
            return;
        }
        let tex = crate::sys::read(&self.project.path(&file)).ok().and_then(|b| Image::from_file_with_format(&b, Some(ImageFormat::Png)).ok()).map(|img| {
            let tex = Texture2D::from_image(&img);
            tex.set_filter(FilterMode::Linear);
            tex
        });
        if tex.is_none() {
            eprintln!("[travel] the world map's picture {file} can't be read: plain parchment instead");
        }
        t.picture = Some((file, tex));
    }

    /// *Open world map* (the action and the scripts' `open_world_map` / `travel_to`): the screen,
    /// and with `travel_to` the journey there at once (whatever the route needs), or the arrival
    /// there when no route joins the places.
    pub(super) fn open_world_map_action(&mut self, world: &str, place: &str, travel_to: &str) {
        if self.world.journey.is_some() || !self.open_travel(world, place, None) {
            return;
        }
        if travel_to.is_empty() {
            return;
        }
        let (at, w) = match (self.travel.as_ref().map(|t| t.at.clone()), self.project.db.world_map(world)) {
            (Some(at), Some(w)) => (at, w),
            _ => return,
        };
        if w.place(travel_to).is_none() {
            eprintln!("[travel] world map '{world}' has no place '{travel_to}'");
            return;
        }
        match w.route_between(&at, travel_to).cloned() {
            Some(r) if at != travel_to => self.start_journey(&r, &at, travel_to),
            _ => {
                let j = Journey { world: world.to_string(), route: String::new(), from: at, to: travel_to.to_string(), hours: 0.0, done: 0.0, ..Default::default() };
                self.world.journey = Some(j);
                self.journey_arrive();
            }
        }
    }

    /// The journey along `route` from `from` to `to` starts.
    fn start_journey(&mut self, route: &Route, from: &str, to: &str) {
        let Some(t) = &mut self.travel else { return };
        t.pick = Some(to.to_string());
        t.refused = None;
        self.world.journey = Some(Journey { world: t.world.clone(), route: route.id.clone(), from: from.to_string(), to: to.to_string(), hours: route.hours(), done: 0.0, ..Default::default() });
        self.audio.play(&self.project.config.sfx.portal);
    }

    /// Whether the party can take the route from where it is to `to`: the route, or why not.
    fn route_to(&self, to: &str) -> Result<Route, String> {
        let (Some(t), Some(w)) = (&self.travel, self.travel_world()) else { return Err(String::new()) };
        if to == t.at {
            return Err(crate::lang::tr_ui("You are here.").into_owned());
        }
        let Some(r) = (!t.at.is_empty()).then(|| w.route_between(&t.at, to)).flatten() else {
            return Err(crate::lang::tr_ui("No road leads there from here.").into_owned());
        };
        let n = &r.needs;
        let flag_missing = !n.flag.is_empty() && !self.world.flag(&n.flag);
        let item_missing = !n.item.is_empty() && self.world.item_count(&n.item) == 0;
        if flag_missing || item_missing {
            // (The text is the content's, translated with the database.)
            return Err(if !n.text.is_empty() {
                n.text.clone()
            } else if item_missing {
                let name = self.project.db.item(&n.item).map_or(n.item.clone(), |d| d.name.clone());
                crate::lang::tr_ui(&format!("You need {name}.")).into_owned()
            } else {
                crate::lang::tr_ui("The way is closed.").into_owned()
            });
        }
        Ok(r.clone())
    }

    /// The known places of the world shown, with their points on the screen.
    fn travel_places(&self) -> Vec<(String, Vec2)> {
        let Some(w) = self.travel_world() else { return Vec::new() };
        w.places.iter().filter(|p| self.world.knows_place(w, &p.id)).map(|p| (p.id.clone(), to_screen(w, Point { x: p.x, y: p.y }))).collect()
    }

    /// The known place under the pointer.
    fn travel_place_at(&self, m: Vec2) -> Option<String> {
        let mut near: Vec<(f32, String)> = self.travel_places().into_iter().map(|(id, p)| (p.distance(m), id)).filter(|(d, _)| *d <= PICK_RADIUS).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().next().map(|(_, id)| id)
    }

    /// Picks `place` (a known place); confirming travels there.
    fn travel_pick(&mut self, place: Option<String>) {
        if let Some(t) = &mut self.travel {
            if t.pick != place {
                t.refused = None;
            }
            t.pick = place;
        }
    }

    /// The arrow keys: the nearest known place that way (from the place picked, else the party's).
    fn travel_pick_toward(&mut self, dir: Vec2) {
        let places = self.travel_places();
        let Some(t) = &self.travel else { return };
        let from = t.pick.as_ref().or(Some(&t.at)).and_then(|id| places.iter().find(|(p, _)| p == id)).map(|(_, p)| *p);
        let Some(from) = from else {
            let first = places.first().map(|(id, _)| id.clone());
            self.travel_pick(first);
            return;
        };
        let best = places
            .iter()
            .filter_map(|(id, p)| {
                let d = *p - from;
                let ahead = d.dot(dir);
                // (Within 60 degrees of the way pressed; the side-step counts double.)
                (ahead > 1.0 && ahead >= d.length() * 0.5).then(|| (ahead + 2.0 * (d - dir * ahead).length(), id.clone()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = best {
            self.travel_pick(Some(id));
        }
    }

    /// Confirms the place picked: the journey starts, or the route's refusal is said.
    fn travel_confirm(&mut self) {
        let Some(to) = self.travel.as_ref().and_then(|t| t.pick.clone()) else { return };
        match self.route_to(&to) {
            Ok(r) => {
                let from = self.travel.as_ref().map(|t| t.at.clone()).unwrap_or_default();
                self.start_journey(&r, &from, &to);
            }
            Err(why) => {
                if !why.is_empty() {
                    self.ui.toast(why.clone());
                }
                if let Some(t) = &mut self.travel {
                    t.refused = Some(why);
                }
            }
        }
    }

    /// Leaves the screen without travelling: the hero steps beside the exit zone (not on it, so it
    /// doesn't open again).
    pub(super) fn leave_travel(&mut self) {
        let Some(t) = self.travel.take() else { return };
        let ts = self.ts();
        let m = &self.loaded.map;
        if let Some(z) = t.exit.and_then(|uid| m.zones.iter().find(|z| z.uid == uid)) {
            self.player.pos = z.beside_point(m.width, m.height, ts);
            self.zones_inside = self.zones_at(self.player.pos);
        }
    }

    /// The journey is over: the party is at its place, which is known; its map is entered.
    fn journey_arrive(&mut self) {
        let Some(j) = self.world.journey.take() else { return };
        self.travel = None;
        self.world.know_place(&j.world, &j.to);
        self.world.world_place = Some(WorldPlace { world: j.world.clone(), place: j.to.clone() });
        let Some(p) = self.project.db.world_map(&j.world).and_then(|w| w.place(&j.to)).cloned() else { return };
        if p.map.is_empty() {
            eprintln!("[travel] place '{}' of world map '{}' leads to no map", p.id, j.world);
            return;
        }
        self.transition(&p.map, Arrival::Spawn(p.spawn.clone()));
    }

    /// `hours` more of the journey under way: a delay waited out first, then the way: the clock,
    /// the day's ends (meals from the pack, food and water), the forced march over the hours walked,
    /// a camp's long rest at the end of each day on a route counted in days. It stops where
    /// something happens on the way (an encounter, an event: `roadside.rs`).
    pub(super) fn journey_step(&mut self, hours: f32) {
        let Some(j) = self.world.journey.clone() else { return };
        if j.fight.is_some() {
            return;
        }
        let route = self.project.db.world_map(&j.world).and_then(|w| w.route(&j.route)).cloned().unwrap_or_default();
        let days = route.unit == crate::worldmaps::TimeUnit::Days;
        let mut left = hours.min(j.hours - j.done + j.delay).max(0.0);
        // (What is due where it stands: its start, or a journey loaded there.)
        if j.delay <= 1e-5 && self.road_points() {
            return;
        }
        // (A step ends at a midnight, at a camp's end and where something may happen on the way,
        // so each is seen once.)
        for _ in 0..10_000 {
            if left <= 1e-5 {
                break;
            }
            let Some(j) = self.world.journey.clone() else { return };
            let done = j.done;
            let waiting = j.delay > 1e-5;
            if !waiting && j.hours - done <= 1e-5 {
                break;
            }
            let to_midnight = (24.0 - self.world.hour).max(0.0);
            let next_camp = ((done / 24.0).floor() + 1.0) * 24.0;
            let to_camp = if days { next_camp - done } else { f32::INFINITY };
            let to_point = if waiting { f32::INFINITY } else { self.road_next_point().map_or(f32::INFINITY, |p| p - done) };
            let mut step = if waiting { left.min(j.delay) } else { left.min(to_camp).min(to_point).min(j.hours - done) };
            let midnight = to_midnight <= step;
            if midnight {
                // (Just past it: the day ends with this step.)
                step = (to_midnight + 1e-4).min(left);
                self.travel_meals();
            }
            let walked = if waiting { 0.0 } else { route.walked_between(done, done + step) };
            self.world.advance_hours(step);
            self.water_crops(step);
            left -= step;
            let now = if waiting { done } else { done + step };
            if let Some(jj) = &mut self.world.journey {
                if waiting {
                    jj.delay = (jj.delay - step).max(0.0);
                } else {
                    // (What is left after the last step is less than a few seconds of game time.)
                    jj.done = if jj.hours - now < 1e-3 { jj.hours } else { now.min(jj.hours) };
                }
            }
            self.march_hours(walked);
            self.update_survival();
            if !waiting && days && now + 1e-4 >= next_camp && now < j.hours + 1e-4 {
                // The night's camp ends: a long rest. (Its sleep is the camp's last eight hours: the
                // evening before counts as awake, so each day's camp is a day after the last one.)
                self.long_rest_effects(8.0);
            }
            if !waiting && self.road_points() {
                return;
            }
        }
    }

    /// At a day's end on the road: the party eats and drinks from the pack what the day lacks
    /// (items whose use gives food or water: rations, a waterskin; what the use gives back, an
    /// empty waterskin, goes into the bag), when food and water count.
    fn travel_meals(&mut self) {
        if !self.project.config.rules.food_water {
            return;
        }
        for _ in 0..8 {
            let s = &self.world.survival;
            let (need_food, need_water) = (s.food < 1.0, s.water < 1.0);
            if !need_food && !need_water {
                return;
            }
            let db = &self.project.db;
            let pick = self.world.inventory.slots.iter().flatten().map(|s| s.item.clone()).find(|id| {
                let (f, w) = nourishment(db, id);
                (need_food && f > 0.0) || (need_water && w > 0.0)
            });
            let Some(id) = pick else { return };
            let (f, w) = nourishment(db, &id);
            // (What the use leaves stays in the bag: an empty waterskin.)
            let mut left = Vec::new();
            for t in db.item(&id).map(|d| d.on_use.as_slice()).unwrap_or_default() {
                crate::events::walk_actions(&t.actions, &mut |a| {
                    if let crate::events::Action::GiveItem { item, count } = a {
                        left.push((item.clone(), *count));
                    }
                });
            }
            if db.item(&id).is_some_and(|d| d.consumable) {
                self.world.take_item(&id, 1);
            }
            for (item, count) in left {
                self.world.give_item(&item, count);
            }
            self.nourish(f, w);
        }
    }

    /// The travel screen while it is open (and a journey loaded with a game: the screen opens
    /// again). True while it is open: the world is paused.
    pub(super) fn update_travel(&mut self, dt: f32) -> bool {
        if self.travel.is_none() {
            // (Not while it is stopped for an encounter: the battle map is played.)
            let resume = self.world.journey.clone().filter(|j| j.fight.is_none() && !self.on_title() && matches!(self.fade, super::Fade::None) && !self.loaded.map.name.is_empty());
            let Some(j) = resume else { return false };
            if !self.open_travel(&j.world, &j.from, None) {
                eprintln!("[travel] the journey's world map '{}' is gone: the journey ends", j.world);
                self.world.journey = None;
                return false;
            }
            if let Some(t) = &mut self.travel {
                t.pick = Some(j.to.clone());
            }
        }
        // An event on the way runs: the rest of the frame plays it (its dialogs and windows over
        // the screen), the journey waits.
        if self.road_event_running() {
            if self.road_event_busy() {
                return false;
            }
            self.road_event_done();
            if self.world.journey.is_none() {
                return true;
            }
        }
        if input::act_pressed(Act::QuickSave) {
            match self.save_beside("quick") {
                Ok(()) => self.ui.toast("Game saved".into()),
                Err(e) => self.ui.toast(format!("Save failed: {e}")),
            }
        }
        if input::act_pressed(Act::QuickLoad) {
            if let Err(e) = self.load_game("quick") {
                self.ui.toast(format!("Load failed: {e}"));
            }
            return true;
        }
        let m = input::mouse_pos();
        let click = input::mouse_pressed(MouseButton::Left);
        if let Some(j) = self.world.journey.clone() {
            // A key or a click skips to the end.
            let skip = input::any_act_pressed(&[Act::Confirm, Act::Cancel]) || click;
            let step = if skip { j.hours + j.delay } else { j.hours.max(1.0) * dt / journey_seconds(j.hours) };
            self.journey_step(step);
            // (Stopped on the way: an event runs, or the party is off to a battle map.)
            if self.road_event_running() || self.world.journey.as_ref().is_some_and(|j| j.fight.is_some()) {
                return true;
            }
            if self.world.journey.as_ref().is_none_or(|j| j.finished()) {
                self.journey_arrive();
            }
            return true;
        }
        if input::act_pressed(Act::Cancel) || (click && close_rect().contains(m)) {
            self.leave_travel();
            return true;
        }
        for (act, dir) in [(Act::Left, vec2(-1.0, 0.0)), (Act::Right, vec2(1.0, 0.0)), (Act::Up, vec2(0.0, -1.0)), (Act::Down, vec2(0.0, 1.0))] {
            if input::act_pressed(act) {
                self.travel_pick_toward(dir);
            }
        }
        if input::act_pressed(Act::Confirm) || (click && travel_button_rect().contains(m)) {
            self.travel_confirm();
        } else if click && view_rect().contains(m) {
            match self.travel_place_at(m) {
                // A second click on the place picked travels there.
                Some(id) if self.travel.as_ref().and_then(|t| t.pick.as_ref()) == Some(&id) => self.travel_confirm(),
                found => self.travel_pick(found),
            }
        }
        true
    }

    /// The travel screen over everything but the menus.
    pub(super) fn draw_travel(&self) {
        let (Some(t), Some(w)) = (&self.travel, self.travel_world()) else { return };
        let look = parchment::look();
        let inks = parchment::inks(&look);
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.6));
        let p = panel_rect();
        panel(p.x, p.y, p.w, p.h);
        self.hud_part(p);
        let title_size = super::text::fit_size(&w.name, 30.0, p.w - 80.0, 16.0);
        draw_plain(&w.name, p.x + 16.0, p.y + 36.0, title_size, skin::highlight());
        let mouse = input::mouse_pos();
        // Close.
        let c = close_rect();
        let hot = c.contains(mouse) && self.world.journey.is_none();
        if !skin::button_picture(c, hot) {
            draw_rectangle(c.x, c.y, c.w, c.h, skin::button_fill(hot, Color::new(1.0, 1.0, 1.0, if hot { 0.18 } else { 0.06 })));
            draw_rectangle_lines(c.x, c.y, c.w, c.h, 1.5, skin::line(1.0));
        }
        let cc = c.center();
        draw_line(cc.x - 7.0, cc.y - 7.0, cc.x + 7.0, cc.y + 7.0, 2.0, skin::normal());
        draw_line(cc.x + 7.0, cc.y - 7.0, cc.x - 7.0, cc.y + 7.0, 2.0, skin::normal());

        // The world on parchment.
        let v = view_rect();
        let wr = world_rect(w);
        parchment::draw_paper(&look, v, wr.point(), parchment::paper_repeat(&look));
        if let Some((_, Some(tex))) = &t.picture {
            draw_texture_ex(tex, wr.x, wr.y, WHITE, DrawTextureParams { dest_size: Some(wr.size()), ..Default::default() });
        }
        parchment::neatline(wr, inks);
        self.draw_travel_routes(w, t, inks);
        self.draw_travel_places(w, t, inks, mouse);
        let cr = 40.0;
        parchment::compass(vec2(v.right() - cr - 18.0, v.bottom() - cr - 16.0), cr, inks);
        parchment::worn_edge(v, inks, 22.0);
        self.draw_travel_side(w, t);
        let hint = if self.world.journey.is_some() {
            "{key:confirm} / {key:cancel} or click: skip to the end"
        } else {
            "Arrows or click: pick a place   {key:confirm} or click again: travel   {key:cancel}: leave"
        };
        super::glyphs::draw_hint_in(hint, p.x + 16.0, skin::hint_baseline(p.bottom()), 16.0, p.w - 32.0, skin::disabled());
    }

    /// The routes between known places: red-inked lines through their points (strong when picked
    /// or travelled), dashes of plain ink where closed.
    fn draw_travel_routes(&self, w: &WorldMapDef, t: &Travel, inks: Inks) {
        let journey = self.world.journey.as_ref().filter(|j| j.world == w.id);
        for r in &w.routes {
            if !self.world.knows_place(w, &r.from) || !self.world.knows_place(w, &r.to) {
                continue;
            }
            let Some(line) = w.route_line(r, &r.from) else { continue };
            let pts: Vec<Vec2> = line.iter().map(|p| to_screen(w, *p)).collect();
            let on = journey.is_some_and(|j| j.route == r.id);
            let open = r.needs.is_empty() || (r.needs.flag.is_empty() || self.world.flag(&r.needs.flag)) && (r.needs.item.is_empty() || self.world.item_count(&r.needs.item) > 0);
            let picked = t.pick.as_ref().is_some_and(|p| r.joins(&t.at, p));
            // (Roads in red ink, faint until picked; a closed one in dashes of plain ink.)
            let col = match (on || picked, open) {
                (true, _) => inks.red,
                (false, true) => Color::new(inks.red.r, inks.red.g, inks.red.b, 0.55),
                (false, false) => Color::new(inks.ink.r, inks.ink.g, inks.ink.b, 0.7),
            };
            let width = if on || picked { 3.5 } else { 2.5 };
            for s in pts.windows(2) {
                if open {
                    draw_line(s[0].x, s[0].y, s[1].x, s[1].y, width, col);
                } else {
                    // Closed: dashes.
                    let (d, len) = ((s[1] - s[0]).normalize_or_zero(), s[0].distance(s[1]));
                    let mut k = 0.0;
                    while k < len {
                        let (a, b) = (s[0] + d * k, s[0] + d * (k + 7.0).min(len));
                        draw_line(a.x, a.y, b.x, b.y, width, col);
                        k += 13.0;
                    }
                }
            }
        }
        // A way off its route (turned back, a detour) in strong red too.
        if let Some(j) = journey.filter(|j| !j.line.is_empty()) {
            for s in j.line.windows(2) {
                let (a, b) = (to_screen(w, s[0]), to_screen(w, s[1]));
                draw_line(a.x, a.y, b.x, b.y, 3.5, inks.red);
            }
        }
    }

    /// The known places (a ring, filled where the party is; the picked one red) with their names,
    /// and the party's mark: on its place, or on the way.
    fn draw_travel_places(&self, w: &WorldMapDef, t: &Travel, inks: Inks, mouse: Vec2) {
        let hovered = if self.world.journey.is_none() { self.travel_place_at(mouse) } else { None };
        let size = 20.0;
        for p in w.places.iter().filter(|p| self.world.knows_place(w, &p.id)) {
            let at = to_screen(w, Point { x: p.x, y: p.y });
            let picked = t.pick.as_deref() == Some(p.id.as_str());
            let col = if picked || hovered.as_deref() == Some(p.id.as_str()) { inks.red } else { inks.ink };
            draw_circle(at.x, at.y, 8.0, inks.paper);
            draw_circle_lines(at.x, at.y, 8.0, 2.0, col);
            if p.id == t.at {
                draw_circle(at.x, at.y, 4.0, col);
            }
            let name = &p.name;
            let tw = parchment::letter_width(name, size);
            parchment::letter(name, at.x - tw / 2.0, at.y + 12.0 + size, size, col, inks.paper);
        }
        let mark = match self.world.journey.as_ref().filter(|j| j.world == w.id) {
            // (The way walked so far: on a road of days the mark stands still while the party camps.)
            Some(j) => j.mark(w),
            None => w.place(&t.at).map(|p| Point { x: p.x, y: p.y }),
        };
        if let Some(m) = mark {
            parchment::pin(to_screen(w, m), 7.0, inks.red, inks.paper);
        }
    }

    /// The column beside the world: the place picked, its description, the route there (its
    /// hours, its terrain, why it is closed) and the Travel button; on the way, the journey.
    fn draw_travel_side(&self, w: &WorldMapDef, t: &Travel) {
        let s = side_rect();
        skin::section(s.x, s.y, s.w, s.h);
        let (x, inner) = (s.x + 12.0, s.w - 24.0);
        let mut y = s.y + 32.0;
        let line = |text: &str, y: &mut f32, size: f32, color: Color| {
            for l in super::text::wrap(text, size, inner) {
                draw_plain(&l, x, *y, size, color);
                *y += size * 1.25;
            }
        };
        let place_name = |id: &str| w.place(id).map_or(id.to_string(), |p| p.name.clone());
        if let Some(j) = self.world.journey.as_ref().filter(|j| j.world == w.id) {
            let _font = role(Role::Hud);
            line(&crate::lang::tr_ui(&format!("Travelling to {}", place_name(&j.to))), &mut y, 22.0, skin::highlight());
            y += 8.0;
            line(&crate::lang::tr_ui(&format!("Hours left: {}", hours_text(j.hours - j.done))), &mut y, 18.0, skin::normal());
            if j.delay > 0.0 {
                line(&crate::lang::tr_ui(&format!("Delayed: {} hours", hours_text(j.delay))), &mut y, 18.0, skin::dim());
            }
            skin::bar(skin::Bar::Xp, x, y, inner, 10.0, j.progress());
            return;
        }
        let Some(pick) = t.pick.as_ref().and_then(|id| w.place(id)) else {
            let _font = role(Role::Hud);
            line(&crate::lang::tr_ui("Pick a place to travel to."), &mut y, 18.0, skin::dim());
            return;
        };
        {
            let _font = role(Role::Hud);
            line(&pick.name, &mut y, 24.0, skin::highlight());
            y += 4.0;
            if !pick.description.is_empty() {
                line(&pick.description, &mut y, 17.0, skin::normal());
                y += 8.0;
            }
        }
        let _font = role(Role::Hud);
        let route = self.route_to(&pick.id);
        // The route's time and terrain, also when it is closed.
        let any = w.route_between(&t.at, &pick.id).filter(|_| pick.id != t.at);
        if let Some(r) = any {
            let time = match r.unit {
                crate::worldmaps::TimeUnit::Hours => format!("Hours on the road: {}", hours_text(r.time)),
                crate::worldmaps::TimeUnit::Days => format!("Days on the road: {}", hours_text(r.time)),
            };
            line(&crate::lang::tr_ui(&time), &mut y, 18.0, skin::normal());
            if !r.terrain.is_empty() {
                line(&crate::lang::tr_ui(&format!("Terrain: {}", r.terrain)), &mut y, 18.0, skin::normal());
            }
            y += 6.0;
        }
        match &route {
            Err(why) => line(why, &mut y, 18.0, skin::text(skin::Text::Negative, Color::new(0.95, 0.55, 0.4, 1.0))),
            Ok(_) => {
                let b = travel_button_rect();
                let hot = b.contains(input::mouse_pos());
                if !skin::button_picture(b, hot) {
                    draw_rectangle(b.x, b.y, b.w, b.h, skin::button_fill(hot, Color::new(1.0, 1.0, 1.0, if hot { 0.18 } else { 0.08 })));
                    draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.5, skin::line(1.0));
                }
                let label = crate::lang::tr_ui("Travel");
                let size = super::text::fit_size(&label, 22.0, b.w - 16.0, 12.0);
                let tw = measure_plain(&label, size).width;
                draw_plain(&label, b.center().x - tw / 2.0, b.center().y + size * 0.35, size, skin::normal());
            }
        }
    }

    /// Screen position of a known place on the open travel screen (autoplay `travelclick ID`).
    pub fn travel_place_pos(&self, id: &str) -> Option<Vec2> {
        self.travel_places().into_iter().find(|(p, _)| p == id).map(|(_, at)| at)
    }

    /// Screen position of the travel screen's buttons, "travel" and "close" (autoplay `travelclick travel|close`).
    pub fn travel_button_pos(&self, name: &str) -> Option<Vec2> {
        self.travel.as_ref()?;
        match name {
            "travel" => Some(travel_button_rect().center()),
            "close" => Some(close_rect().center()),
            _ => None,
        }
    }

    /// `travel=`: `-` while closed, else `{open world=W at=P pick=P route=R closed="why"}`.
    pub(super) fn travel_status(&self) -> String {
        let Some(t) = &self.travel else { return "-".into() };
        let mut s = format!("{{open world={} at={} pick={}", t.world, if t.at.is_empty() { "-" } else { &t.at }, t.pick.as_deref().unwrap_or("-"));
        if let Some(pick) = &t.pick {
            match self.route_to(pick) {
                Ok(r) => s.push_str(&format!(" route={} hours={}", r.id, hours_text(r.hours()))),
                Err(why) => s.push_str(&format!(" closed={why:?}")),
            }
        }
        s.push('}');
        s
    }

    /// `journey=`: `-`, or `{route=R from=A to=B progress=0.45 left=3.3h}`.
    pub(super) fn journey_status(&self) -> String {
        match &self.world.journey {
            None => "-".into(),
            Some(j) => format!("{{route={} from={} to={} progress={:.2} left={}h{}}}", if j.route.is_empty() { "-" } else { &j.route }, j.from, j.to, j.progress(), hours_text(j.hours - j.done), self.road_status(j)),
        }
    }

    /// `world_place=`: `WORLD/PLACE` where the party is on a world map, `-` for none.
    pub(super) fn world_place_status(&self) -> String {
        self.world.world_place.as_ref().map_or("-".into(), |p| format!("{}/{}", p.world, p.place))
    }

    /// `places=`: the known places by world map, `WORLD:a,b;OTHER:c` (`-` without world maps).
    pub(super) fn places_status(&self) -> String {
        let list: Vec<String> = self.project.db.world_maps.iter().map(|w| format!("{}:{}", w.id, w.places.iter().filter(|p| self.world.knows_place(w, &p.id)).map(|p| p.id.as_str()).collect::<Vec<_>>().join(","))).collect();
        if list.is_empty() {
            "-".into()
        } else {
            list.join(";")
        }
    }

    /// Entering a map: the world places it is (the first on each world map) are known, and the
    /// party is there.
    pub(super) fn discover_places_here(&mut self) {
        let map = self.loaded.map.name.clone();
        let found: Vec<(String, String)> = self.project.db.world_maps.iter().filter_map(|w| w.place_on_map(&map).map(|p| (w.id.clone(), p.id.clone()))).collect();
        for (w, p) in &found {
            self.world.know_place(w, p);
        }
        // (Where the party is: on the world map it was on, else the first that has this map.)
        let same = self.world.world_place.as_ref().and_then(|wp| found.iter().find(|(w, _)| *w == wp.world)).or(found.first()).cloned();
        if let Some((world, place)) = same {
            self.world.world_place = Some(WorldPlace { world, place });
        }
    }
}
