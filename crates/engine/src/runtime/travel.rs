//! The travel screen: a world map (`worldmaps.rs`, `defs/world_maps.ron`) drawn on parchment like
//! the map screen (`parchment.rs`), with the known places, the routes between them and the
//! party's mark. A *World exit* zone, the action *Open world map* or a script opens it. The player
//! picks a place (pointer or arrow keys) and confirms: the journey plays by itself (the mark moves
//! along the route, the clock advances by the route's hours and the survival rules run over them:
//! meals from the pack at each day's end, the forced march, a night's camp on routes counted in
//! days); a key skips to the end. The party arrives at the place's map and spawn. The journey is
//! saved (`WorldState.travel.journey`): a game loaded in the middle of one opens the screen again and
//! goes on. Leaving without travelling puts the hero beside the exit zone it came by.
//!
//! With vehicles (0.38, `vehicles.rs`): when there is more than one way to a place (on foot, a
//! vehicle of the party's lying here, passage or a mount hired here) the player chooses one (a
//! click, Tab); the journey takes the way's route and hours, its fare or upkeep is paid when it
//! starts, the party's mark is the vehicle's picture, and the party's vehicles are drawn where they
//! lie.
//!
//! A journey by a vehicle (0.41) fades: one started from the map by `travel_by` (or *Open world
//! map* with *By*) casts off, the map fading out before the screen fades in, and every journey
//! with a vehicle ends with the screen fading out before the place's map fades in ([`Cover`]).
//!
//! The screen pauses the world as the map screen does; it is a window (`hud_part`): the world
//! under it gets no clicks.

use gfx::prelude::*;

use super::input::{self, Act};
use super::parchment::{self, Inks};
use super::text::{draw_plain, measure_plain, role, Role};
use super::vehicles::{Way, WayThere};
use super::{skin, ui::panel, Arrival, Game};
use crate::worldmaps::{Journey, Point, Route, WorldMapDef, WorldPlace};

const MARGIN: f32 = 24.0;
const HEAD: f32 = 56.0;
const FOOT: f32 = 36.0;
/// The column beside the map with the place picked and its route.
const SIDE: f32 = 300.0;
/// A place's mark reacts to the pointer this near (screen pixels).
const PICK_RADIUS: f32 = 16.0;
/// A way's row in the side column (its height with the gap below).
const WAY_ROW: f32 = 30.0;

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
    /// The way chosen to travel there (`None`: the first that can be taken, on foot first).
    pub way: Option<Way>,
    /// The world's picture, by file (`None` inside: it can't be read; plain parchment).
    picture: Option<(String, Option<Texture2D>)>,
    /// The black of a journey by a vehicle casting off or arriving.
    pub cover: Cover,
    /// The music that played before the world map's own began (`None`: the world map has none).
    music_before: Option<String>,
}

/// The fades of a journey by a vehicle (0.41): while one plays the journey waits and the screen
/// takes no keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cover {
    None,
    /// Casting off: the map fades to black (`t` up to [`COVER_TIME`]), then the screen fades in.
    CastOff { t: f32 },
    /// Arrived: the screen fades to black, then the place's map fades in (the map change's fade).
    Arrive { t: f32 },
}

/// The seconds each half of a journey's fade takes.
pub(super) const COVER_TIME: f32 = 0.6;

impl Cover {
    /// How black it is over the screen, and whether the screen is hidden (the map shows under it).
    fn black(self) -> (f32, bool) {
        match self {
            Cover::None => (0.0, false),
            Cover::CastOff { t } if t < COVER_TIME => (t / COVER_TIME, true),
            Cover::CastOff { t } => ((2.0 - t / COVER_TIME).clamp(0.0, 1.0), false),
            Cover::Arrive { t } => ((t / COVER_TIME).min(1.0), false),
        }
    }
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

/// The row of way `k` of `n` in the side column, above the Travel button.
fn way_rect(k: usize, n: usize) -> Rect {
    let b = travel_button_rect();
    Rect::new(b.x, b.y - 10.0 - (n - k) as f32 * WAY_ROW, b.w, WAY_ROW - 4.0)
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

/// Hours as the screen says them: "6", "1.5" (German "1,5": `lang::number`).
fn hours_text(h: f32) -> String {
    crate::lang::number(h, 1)
}

/// Hours as `status` says them, in every language: "6", "1.5".
fn hours_status(h: f32) -> String {
    format!("{}", (h * 10.0).round() / 10.0)
}

impl Game {
    pub(super) fn travel_open(&self) -> bool {
        self.windows.travel.is_some()
    }

    /// The world map shown on the travel screen.
    fn travel_world(&self) -> Option<&WorldMapDef> {
        self.windows.travel.as_ref().and_then(|t| self.project.db.world_map(&t.world))
    }

    /// Opens the travel screen of world map `world` with the party at `place` ("" = the place
    /// whose map this is, else where the party was last on it); `exit` = the *World exit* zone it
    /// was opened by. False when there is no such world map.
    pub(super) fn open_travel(&mut self, world: &str, place: &str, exit: Option<u32>) -> bool {
        let Some(w) = self.project.db.world_map(world) else {
            crate::say!(Travel, "no world map '{world}'");
            return false;
        };
        let at = self.travel_place_here(w, place);
        if !at.is_empty() {
            self.world.know_place(world, &at);
            self.world.travel.place = Some(WorldPlace { world: world.to_string(), place: at.clone() });
        }
        let music = w.music.clone();
        let (picture, before) = match self.windows.travel.take() {
            Some(t) => (t.picture.filter(|(f, _)| *f == w.picture), t.music_before),
            None => (None, None),
        };
        // (The world map's music: what played before is kept, to come back when the screen is left without a journey.)
        let music_before = if music.is_empty() || self.project.db.sound(&music).is_none() {
            before
        } else {
            let was = before.or_else(|| Some(self.battle.peace.clone()).filter(|p| *p != music));
            self.set_peace_music_fade(&music, 1.0);
            was
        };
        // (A walk the player clicked for ends here: leaving the screen doesn't walk back in.)
        self.player_mut().move_target = None;
        self.mouse.order = None;
        self.windows.travel = Some(Travel { world: world.to_string(), at, pick: None, exit, refused: None, way: None, picture, cover: Cover::None, music_before });
        self.place_unplaced_vehicles();
        self.load_travel_picture();
        // (The windows make way: the journey is seen and asked at once, not after a window closed.)
        self.worldmap_close();
        self.inv.close();
        self.close_window();
        self.audio.play(&self.project.config.sfx.open_container);
        true
    }

    /// The world's picture, read once (the screen keeps it while it shows the same file).
    fn load_travel_picture(&mut self) {
        let Some(file) = self.travel_world().map(|w| w.picture.clone()) else { return };
        let Some(t) = &mut self.windows.travel else { return };
        if file.is_empty() || t.picture.as_ref().is_some_and(|(f, _)| *f == file) {
            return;
        }
        let tex = crate::sys::read(&self.project.path(&file)).ok().and_then(|b| Image::from_file_with_format(&b, Some(ImageFormat::Png)).ok()).map(|img| {
            let tex = Texture2D::from_image(&img);
            tex.set_filter(FilterMode::Linear);
            tex
        });
        if tex.is_none() {
            crate::say!(Travel, "the world map's picture {file} can't be read: plain parchment instead");
        }
        t.picture = Some((file, tex));
    }

    /// *Open world map* (the action and the scripts' `open_world_map` / `travel_to` /
    /// `travel_by`): the screen, and with `travel_to` the journey there at once (whatever the route
    /// needs), or the arrival there when no route joins the places; with `by` the journey with
    /// that vehicle ([`Game::travel_by`]).
    pub(super) fn open_world_map_action(&mut self, world: &str, place: &str, travel_to: &str, by: &str) {
        if !by.is_empty() && !travel_to.is_empty() {
            if self.world.travel.journey.is_none() {
                self.travel_by(world, place, travel_to, by);
            }
            return;
        }
        if self.world.travel.journey.is_some() || !self.open_travel(world, place, None) {
            return;
        }
        if travel_to.is_empty() {
            return;
        }
        let (at, w) = match (self.windows.travel.as_ref().map(|t| t.at.clone()), self.project.db.world_map(world)) {
            (Some(at), Some(w)) => (at, w),
            _ => return,
        };
        if w.place(travel_to).is_none() {
            crate::say!(Travel, "world map '{world}' has no place '{travel_to}'");
            return;
        }
        // (The story's journey is on foot: a road, else any route between the places.)
        match w.route_for(&at, travel_to, crate::vehicles::FOOT).or_else(|| w.route_between(&at, travel_to)).cloned() {
            Some(r) if at != travel_to => self.start_journey(&r, &at, travel_to, r.hours(), None),
            _ => {
                let j = Journey { world: world.to_string(), route: String::new(), from: at, to: travel_to.to_string(), hours: 0.0, done: 0.0, ..Default::default() };
                self.world.travel.journey = Some(j);
                self.journey_arrive();
            }
        }
    }

    /// The place of world map `w` the party is at: `place` when it has one, else the place whose
    /// map this is, else where the party was last on it ("" for none).
    fn travel_place_here(&self, w: &WorldMapDef, place: &str) -> String {
        if w.place(place).is_some() {
            return place.to_string();
        }
        if !place.is_empty() {
            crate::say!(Travel, "world map '{}' has no place '{place}'", w.id);
        }
        let last = self.world.travel.place.as_ref().filter(|p| p.world == w.id && w.place(&p.place).is_some()).map(|p| p.place.clone());
        w.place_on_map(&self.loaded.map.name).map(|p| p.id.clone()).or(last).unwrap_or_default()
    }

    /// The journey to `to` with vehicle `by` (0.41: `travel_by`, *Open world map* with *By*): a
    /// vehicle of the party's of that kind lying where it is, else the passage on one sold there;
    /// its fare or upkeep is paid ("Paid …"), and the map fades out before the screen shows the
    /// journey. No such way, a closed route or too little money: a message, and nothing more.
    fn travel_by(&mut self, world: &str, place: &str, to: &str, by: &str) {
        let Some(w) = self.project.db.world_map(world).cloned() else {
            crate::say!(Travel, "no world map '{world}'");
            return;
        };
        let at = self.travel_place_here(&w, place);
        if w.place(to).is_none() {
            crate::say!(Travel, "world map '{world}' has no place '{to}'");
            return;
        }
        let ways = if at.is_empty() { Vec::new() } else { self.ways_there(&w, &at, to) };
        let own = ways.iter().find(|x| matches!(&x.way, Way::Owned(v) if v == by));
        let Some(way) = own.or_else(|| ways.iter().find(|x| matches!(&x.way, Way::Passage(v) if v == by))).cloned() else {
            crate::say!(Travel, "no way by '{by}' from '{}' to '{to}' on world map '{world}'", if at.is_empty() { "-" } else { &at });
            return;
        };
        if let Some(why) = &way.refused {
            self.ui.toast(why.clone());
            return;
        }
        if !self.open_travel(world, &at, None) {
            return;
        }
        let Some(vehicle) = self.pay_way(&way, world, &at) else {
            self.travel_music_back();
            self.windows.travel = None;
            self.ui.toast(crate::lang::tr_ui("You can't pay for it.").into_owned());
            return;
        };
        self.start_journey(&way.route, &at, to, way.hours, vehicle);
        if let Some(t) = &mut self.windows.travel {
            t.cover = Cover::CastOff { t: 0.0 };
        }
    }

    /// The journey along `route` from `from` to `to` starts, taking `hours`, with `vehicle`.
    fn start_journey(&mut self, route: &Route, from: &str, to: &str, hours: f32, vehicle: Option<crate::vehicles::JourneyVehicle>) {
        let Some(t) = &mut self.windows.travel else { return };
        t.pick = Some(to.to_string());
        t.refused = None;
        self.world.travel.journey = Some(Journey { world: t.world.clone(), route: route.id.clone(), from: from.to_string(), to: to.to_string(), hours, done: 0.0, vehicle, ..Default::default() });
        self.audio.play(&self.project.config.sfx.portal);
    }

    /// Why route `r` is closed: what it needs and the party hasn't (`None`: open).
    pub(super) fn route_refusal(&self, r: &Route) -> Option<String> {
        let n = &r.needs;
        let flag_missing = !n.flag.is_empty() && !self.world.flag(&n.flag);
        let item_missing = !n.item.is_empty() && self.world.item_count(&n.item) == 0;
        if !flag_missing && !item_missing {
            return None;
        }
        // (The text is the content's, translated with the database.)
        Some(if !n.text.is_empty() {
            n.text.clone()
        } else if item_missing {
            let name = self.project.db.item(&n.item).map_or(n.item.clone(), |d| d.name.clone());
            crate::lang::tr_ui(&format!("You need {name}.")).into_owned()
        } else {
            crate::lang::tr_ui("The way is closed.").into_owned()
        })
    }

    /// The ways from where the party is to `to` (none when it is there, or nothing leads there).
    fn travel_ways(&self, to: &str) -> Vec<WayThere> {
        match (&self.windows.travel, self.travel_world()) {
            (Some(t), Some(w)) if !t.at.is_empty() && to != t.at => self.ways_there(w, &t.at, to),
            _ => Vec::new(),
        }
    }

    /// The way chosen among `ways`: the one picked, else the first that can be taken (on foot
    /// first), else the first.
    fn chosen_way<'a>(&self, ways: &'a [WayThere]) -> Option<&'a WayThere> {
        let picked = self.windows.travel.as_ref().and_then(|t| t.way.as_ref()).and_then(|w| ways.iter().find(|x| x.way == *w));
        picked.or_else(|| ways.iter().find(|x| x.refused.is_none())).or(ways.first())
    }

    /// Whether the party can travel from where it is to `to`: the way chosen, or why not.
    fn way_to(&self, to: &str) -> Result<WayThere, String> {
        let (Some(t), Some(w)) = (&self.windows.travel, self.travel_world()) else { return Err(String::new()) };
        if to == t.at {
            return Err(crate::lang::tr_ui("You are here.").into_owned());
        }
        if t.at.is_empty() || w.routes_between(&t.at, to).next().is_none() {
            return Err(crate::lang::tr_ui("No road leads there from here.").into_owned());
        }
        let ways = self.travel_ways(to);
        let Some(way) = self.chosen_way(&ways) else { return Err(self.no_way_text(w, &t.at, to)) };
        match &way.refused {
            Some(why) => Err(why.clone()),
            None => Ok(way.clone()),
        }
    }

    /// The next (or previous) way to the place picked (Tab, Shift+Tab).
    fn travel_step_way(&mut self, by: i32) {
        let Some(to) = self.windows.travel.as_ref().and_then(|t| t.pick.clone()) else { return };
        let ways = self.travel_ways(&to);
        if ways.is_empty() {
            return;
        }
        let at = self.chosen_way(&ways).and_then(|c| ways.iter().position(|x| x.way == c.way)).unwrap_or(0);
        let k = (at as i32 + by).rem_euclid(ways.len() as i32) as usize;
        self.travel_choose_way(ways[k].way.clone());
    }

    /// Chooses the way to travel to the place picked.
    fn travel_choose_way(&mut self, way: Way) {
        if let Some(t) = &mut self.windows.travel {
            t.way = Some(way);
            t.refused = None;
        }
    }

    /// The ways' rows to the place picked, when there is a choice to show (more than one way, or
    /// one that isn't on foot).
    fn travel_way_rows(&self) -> Vec<WayThere> {
        let Some(to) = self.windows.travel.as_ref().and_then(|t| t.pick.clone()) else { return Vec::new() };
        let ways = self.travel_ways(&to);
        if ways.len() == 1 && ways[0].way == Way::Foot {
            return Vec::new();
        }
        ways
    }

    /// Whether route `r` of `w` can be travelled at all now: what it needs is there, and it is
    /// walked, or a vehicle of the party's at one of its ends or passage sold there takes it.
    fn route_open(&self, w: &WorldMapDef, r: &Route) -> bool {
        if self.route_refusal(r).is_some() {
            return false;
        }
        if r.allows(crate::vehicles::FOOT) {
            return true;
        }
        let db = &self.project.db;
        let kind_ok = |v: &str| db.vehicle(v).is_some_and(|v| r.allows(&v.kind));
        [&r.from, &r.to].into_iter().any(|end| self.world.vehicles_at(&w.id, end).any(|o| kind_ok(&o.vehicle)) || w.place(end).is_some_and(|p| p.passage.iter().any(|s| s.sold_for(r) && kind_ok(&s.vehicle))))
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
        if let Some(t) = &mut self.windows.travel {
            if t.pick != place {
                t.refused = None;
                t.way = None;
            }
            t.pick = place;
        }
    }

    /// The arrow keys: the nearest known place that way (from the place picked, else the party's).
    fn travel_pick_toward(&mut self, dir: Vec2) {
        let places = self.travel_places();
        let Some(t) = &self.windows.travel else { return };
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
        let Some(to) = self.windows.travel.as_ref().and_then(|t| t.pick.clone()) else { return };
        let paid = self.way_to(&to).and_then(|way| {
            let (world, from) = self.windows.travel.as_ref().map(|t| (t.world.clone(), t.at.clone())).unwrap_or_default();
            // (Checked when the way was offered; a script may have spent the money since.)
            let vehicle = self.pay_way(&way, &world, &from).ok_or_else(|| crate::lang::tr_ui("You can't pay for it.").into_owned())?;
            Ok((way, from, vehicle))
        });
        match paid {
            Ok((way, from, vehicle)) => self.start_journey(&way.route, &from, &to, way.hours, vehicle),
            Err(why) => {
                if !why.is_empty() {
                    self.ui.toast(why.clone());
                }
                if let Some(t) = &mut self.windows.travel {
                    t.refused = Some(why);
                }
            }
        }
    }

    /// Leaves the screen without travelling: the hero steps beside the exit zone (not on it, so it
    /// doesn't open again).
    pub(super) fn leave_travel(&mut self) {
        self.travel_music_back();
        let Some(t) = self.windows.travel.take() else { return };
        let ts = self.ts();
        let m = &self.loaded.map;
        if let Some(z) = t.exit.and_then(|uid| m.zones.iter().find(|z| z.uid == uid)) {
            self.player_mut().pos = z.beside_point(m.width, m.height, ts);
            self.put_down();
        }
    }

    /// The travel screen is left without a journey: the music that played before the world map's comes back.
    fn travel_music_back(&mut self) {
        if let Some(before) = self.windows.travel.as_mut().and_then(|t| t.music_before.take()) {
            self.set_peace_music_fade(&before, 1.0);
        }
    }

    /// The journey is over: the party is at its place, which is known; its map is entered.
    fn journey_arrive(&mut self) {
        let Some(j) = self.world.travel.journey.take() else { return };
        // (The world map's music ends with the journey: the map arrived at plays its own, or none.)
        if self.project.db.world_map(&j.world).is_some_and(|w| !w.music.is_empty() && w.music == self.battle.peace) {
            self.set_peace_music_fade("", 1.0);
        }
        self.vehicle_arrived(&j);
        self.windows.travel = None;
        self.world.know_place(&j.world, &j.to);
        self.world.travel.place = Some(WorldPlace { world: j.world.clone(), place: j.to.clone() });
        let Some(p) = self.project.db.world_map(&j.world).and_then(|w| w.place(&j.to)).cloned() else { return };
        if p.map.is_empty() {
            crate::say!(Travel, "place '{}' of world map '{}' leads to no map", p.id, j.world);
            return;
        }
        // The route's own arrival point at this end (a quay for the ship, a gate for the road), else the place's.
        let (map, spawn) = self.project.db.world_map(&j.world).and_then(|w| w.route(&j.route)).map(|r| r.arrival_at(&p)).unwrap_or((p.map.clone(), p.spawn.clone()));
        self.transition(&map, Arrival::Spawn(spawn));
    }

    /// `hours` more of the journey under way: a delay waited out first, then the way: the clock,
    /// the day's ends (meals from the pack, food and water), the forced march over the hours walked,
    /// a camp's long rest at the end of each day on a route counted in days. It stops where
    /// something happens on the way (an encounter, an event: `roadside.rs`).
    pub(super) fn journey_step(&mut self, hours: f32) {
        let Some(j) = self.world.travel.journey.clone() else { return };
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
            let Some(j) = self.world.travel.journey.clone() else { return };
            let done = j.done;
            let waiting = j.delay > 1e-5;
            if !waiting && j.hours - done <= 1e-5 {
                break;
            }
            let to_midnight = (24.0 - self.world.clock.hour).max(0.0);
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
            // (Carried by a vehicle, the party doesn't march.)
            let walked = if waiting || j.vehicle.is_some() { 0.0 } else { route.walked_between(done, done + step) };
            self.pass_hours(step);
            left -= step;
            let now = if waiting { done } else { done + step };
            if let Some(jj) = &mut self.world.travel.journey {
                if waiting {
                    jj.delay = (jj.delay - step).max(0.0);
                } else {
                    // (What is left after the last step is less than a few seconds of game time.)
                    jj.done = if jj.hours - now < 1e-3 { jj.hours } else { now.min(jj.hours) };
                }
            }
            self.march_hours(walked);
            self.update_survival();
            self.update_upkeep();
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

    /// At a day's end on the road: the hero and each party member here eats and drinks from its own bag what its day lacks
    /// (items whose use gives food or water: rations, a waterskin; what the use gives back, an empty waterskin, goes into
    /// that bag, quietly), when food and water count. What one lacks no other hands over by itself.
    fn travel_meals(&mut self) {
        if !self.project.config.rules.food_water {
            return;
        }
        for who in self.party_here() {
            for _ in 0..8 {
                let Some((need_food, need_water)) = self.sheet(who).map(|c| (c.survival.food < 1.0, c.survival.water < 1.0)) else { break };
                if !need_food && !need_water {
                    break;
                }
                let db = &self.project.db;
                let pick = self.bag_ids(who).into_iter().find(|id| {
                    let (f, w) = nourishment(db, id);
                    (need_food && f > 0.0) || (need_water && w > 0.0)
                });
                let Some(id) = pick else { break };
                let (f, w) = nourishment(db, &id);
                let mut left = Vec::new();
                for t in db.item(&id).map(|d| d.on_use.as_slice()).unwrap_or_default() {
                    crate::events::walk_actions(&t.actions, &mut |a| {
                        if let crate::events::Action::GiveItem { item, count } = a {
                            left.push((item.clone(), *count));
                        }
                    });
                }
                if db.item(&id).is_some_and(|d| d.consumable) {
                    self.bag_take(who, &id, 1);
                }
                for (item, count) in left {
                    self.bag_add(who, crate::inventory::ItemStack::new(&item, count));
                }
                self.nourish(who, f, w);
            }
        }
    }

    /// The travel screen while it is open (and a journey loaded with a game: the screen opens
    /// again). True while it is open: the world is paused.
    pub(super) fn update_travel(&mut self, dt: f32) -> bool {
        if self.windows.travel.is_none() {
            // (Not while it is stopped for an encounter: the battle map is played.)
            let resume = self.world.travel.journey.clone().filter(|j| j.fight.is_none() && !self.on_title() && matches!(self.map_change.fade, super::Fade::None) && !self.loaded.map.name.is_empty());
            let Some(j) = resume else { return false };
            if !self.open_travel(&j.world, &j.from, None) {
                crate::say!(Travel, "the journey's world map '{}' is gone: the journey ends", j.world);
                self.world.travel.journey = None;
                return false;
            }
            if let Some(t) = &mut self.windows.travel {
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
            if self.world.travel.journey.is_none() {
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
                self.ui.toast(format!("Load failed: {}", crate::lang::tr_ui(&e.to_string())));
            }
            return true;
        }
        // A journey by a vehicle casting off or arriving: the fade plays, the journey waits.
        if let Some(t) = &mut self.windows.travel {
            match &mut t.cover {
                Cover::None => {}
                Cover::CastOff { t: c } => {
                    *c += dt;
                    if *c < 2.0 * COVER_TIME {
                        return true;
                    }
                    t.cover = Cover::None;
                }
                Cover::Arrive { t: c } => {
                    *c += dt;
                    if *c >= COVER_TIME {
                        t.cover = Cover::None;
                        self.journey_arrive();
                        // (The screen is black already: the map change starts there.)
                        if let super::Fade::Out { t, .. } = &mut self.map_change.fade {
                            *t = super::FADE_TIME;
                        }
                    }
                    return true;
                }
            }
        }
        let m = input::mouse_pos();
        let click = input::mouse_pressed(MouseButton::Left);
        if let Some(j) = self.world.travel.journey.clone() {
            // A key or a click skips to the end.
            let skip = input::any_act_pressed(&[Act::Confirm, Act::Cancel]) || click;
            let step = if skip { j.hours + j.delay } else { j.hours.max(1.0) * dt / journey_seconds(j.hours) };
            self.journey_step(step);
            // (Stopped on the way: an event runs, or the party is off to a battle map.)
            if self.road_event_running() || self.world.travel.journey.as_ref().is_some_and(|j| j.fight.is_some()) {
                return true;
            }
            if self.world.travel.journey.as_ref().is_none_or(|j| j.finished()) {
                if self.world.travel.journey.as_ref().is_some_and(|j| j.vehicle.is_some()) {
                    if let Some(t) = &mut self.windows.travel {
                        t.cover = Cover::Arrive { t: 0.0 };
                    }
                } else {
                    self.journey_arrive();
                }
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
        // The way there: Tab / Shift+Tab, or a click on its row.
        if input::act_pressed(Act::NextTab) {
            self.travel_step_way(1);
        } else if input::act_pressed(Act::PrevTab) {
            self.travel_step_way(-1);
        }
        let rows = self.travel_way_rows();
        let row_clicked = if click { (0..rows.len()).find(|k| way_rect(*k, rows.len()).contains(m)) } else { None };
        if let Some(k) = row_clicked {
            self.travel_choose_way(rows[k].way.clone());
        } else if input::act_pressed(Act::Confirm) || (click && travel_button_rect().contains(m)) {
            self.travel_confirm();
        } else if click && view_rect().contains(m) {
            match self.travel_place_at(m) {
                // A second click on the place picked travels there.
                Some(id) if self.windows.travel.as_ref().and_then(|t| t.pick.as_ref()) == Some(&id) => self.travel_confirm(),
                found => self.travel_pick(found),
            }
        }
        true
    }

    /// The travel screen over everything but the menus, and the black of a journey's fades.
    pub(super) fn draw_travel(&self) {
        let Some(t) = &self.windows.travel else { return };
        let (black, hidden) = t.cover.black();
        if !hidden {
            self.draw_travel_screen();
        }
        if black > 0.0 {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, black));
        }
    }

    fn draw_travel_screen(&self) {
        let (Some(t), Some(w)) = (&self.windows.travel, self.travel_world()) else { return };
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
        let hot = c.contains(mouse) && self.world.travel.journey.is_none();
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
        if let Some(hint) = self.travel_hint() {
            super::hints::draw_hint_in(hint, p.x + 16.0, skin::hint_baseline(p.bottom()), 16.0, p.w - 32.0, skin::disabled());
        }
    }

    /// The help line at the travel screen's foot: none while an event on the way runs (its dialog
    /// is over the screen, and the keys answer it).
    pub fn travel_hint(&self) -> Option<&'static str> {
        let _in = self.put_in_place();
        if self.windows.travel.as_ref().is_none_or(|t| t.cover != Cover::None) || self.road_event_running() {
            None
        } else if self.world.travel.journey.is_some() {
            Some("{key:confirm} / {key:cancel} or click: skip to the end")
        } else if !self.travel_way_rows().is_empty() {
            Some("Arrows or click: pick a place   {key:next_tab} or click: how to travel   {key:confirm}: travel   {key:cancel}: leave")
        } else {
            Some("Arrows or click: pick a place   {key:confirm} or click again: travel   {key:cancel}: leave")
        }
    }

    /// The routes between known places: red-inked lines through their points (strong when picked
    /// or travelled), dashes of plain ink where closed.
    fn draw_travel_routes(&self, w: &WorldMapDef, t: &Travel, inks: Inks) {
        let journey = self.world.travel.journey.as_ref().filter(|j| j.world == w.id);
        for r in &w.routes {
            if !self.world.knows_place(w, &r.from) || !self.world.knows_place(w, &r.to) {
                continue;
            }
            let Some(line) = w.route_line(r, &r.from) else { continue };
            let pts: Vec<Vec2> = line.iter().map(|p| to_screen(w, *p)).collect();
            let on = journey.is_some_and(|j| j.route == r.id);
            let open = on || self.route_open(w, r);
            // (Picked: the route the chosen way takes, of those between the places.)
            let picked = t.pick.as_ref().is_some_and(|p| r.joins(&t.at, p) && self.chosen_way(&self.travel_ways(p)).is_none_or(|w| w.route.id == r.id));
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
        let hovered = if self.world.travel.journey.is_none() { self.travel_place_at(mouse) } else { None };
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
        // The party's vehicles where they lie (beside their place's ring; not the one travelling).
        let travelling = self.world.travel.journey.as_ref().and_then(|j| j.vehicle.as_ref().filter(|v| v.owned).map(|v| (v.vehicle.clone(), j.from.clone())));
        let mut shown: Vec<(String, usize)> = Vec::new();
        for o in self.world.travel.vehicles.iter().filter(|o| o.world == w.id && self.world.knows_place(w, &o.place)) {
            if travelling.as_ref().is_some_and(|(v, from)| *v == o.vehicle && *from == o.place) {
                continue;
            }
            let (Some(p), Some(v)) = (w.place(&o.place), self.project.db.vehicle(&o.vehicle)) else { continue };
            let k = match shown.iter_mut().find(|(at, _)| *at == o.place) {
                Some((_, n)) => {
                    *n += 1;
                    *n - 1
                }
                None => {
                    shown.push((o.place.clone(), 1));
                    0
                }
            };
            let at = to_screen(w, Point { x: p.x, y: p.y });
            let r = Rect::new(at.x + 10.0 + k as f32 * 32.0, at.y - 40.0, 30.0, 30.0);
            draw_circle(r.center().x, r.center().y, 16.0, Color::new(inks.paper.r, inks.paper.g, inks.paper.b, 0.92));
            draw_circle_lines(r.center().x, r.center().y, 16.0, 1.2, inks.ink);
            self.assets.draw_picture_fit(&v.picture, r);
        }
        let journey = self.world.travel.journey.as_ref().filter(|j| j.world == w.id);
        let mark = match journey {
            // (The way walked so far: on a road of days the mark stands still while the party camps.)
            Some(j) => j.mark(w),
            None => w.place(&t.at).map(|p| Point { x: p.x, y: p.y }),
        };
        if let Some(m) = mark {
            let at = to_screen(w, m);
            // (On the way with a vehicle: its picture is the party's mark.)
            let picture = journey.and(self.journey_vehicle_def()).map(|v| &v.picture).filter(|p| !p.is_empty());
            match picture {
                Some(p) => {
                    draw_circle(at.x, at.y, 20.0, Color::new(inks.paper.r, inks.paper.g, inks.paper.b, 0.9));
                    draw_circle_lines(at.x, at.y, 20.0, 2.0, inks.red);
                    self.assets.draw_picture_fit(p, Rect::new(at.x - 17.0, at.y - 17.0, 34.0, 34.0));
                }
                None => parchment::pin(at, 7.0, inks.red, inks.paper),
            }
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
        if let Some(j) = self.world.travel.journey.as_ref().filter(|j| j.world == w.id) {
            let _font = role(Role::Hud);
            line(&crate::lang::tr_ui(&format!("Travelling to {}", place_name(&j.to))), &mut y, 22.0, skin::highlight());
            if let Some(v) = self.journey_vehicle_def() {
                line(&v.name, &mut y, 18.0, skin::normal());
            }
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
        let route = self.way_to(&pick.id);
        let ways = self.travel_ways(&pick.id);
        let chosen = self.chosen_way(&ways);
        // The route's time and terrain (the way chosen's), also when it is closed.
        let any = chosen.map(|c| (&c.route, c.hours)).or_else(|| w.route_between(&t.at, &pick.id).filter(|_| pick.id != t.at).map(|r| (r, r.hours())));
        if let Some((r, hours)) = any {
            let time = match r.unit {
                crate::worldmaps::TimeUnit::Hours => format!("Hours on the road: {}", hours_text(hours)),
                crate::worldmaps::TimeUnit::Days => format!("Days on the road: {}", hours_text(hours / 24.0)),
            };
            line(&crate::lang::tr_ui(&time), &mut y, 18.0, skin::normal());
            if !r.terrain.is_empty() {
                line(&crate::lang::tr_ui(&format!("Terrain: {}", r.terrain)), &mut y, 18.0, skin::normal());
            }
            y += 6.0;
        }
        self.draw_travel_ways(chosen.map(|c| &c.way));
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

    /// The ways to the place picked, a row each (the chosen one marked): its name, its hours, its
    /// cost; one that can't be taken dim.
    fn draw_travel_ways(&self, chosen: Option<&Way>) {
        let rows = self.travel_way_rows();
        let m = input::mouse_pos();
        for (k, w) in rows.iter().enumerate() {
            let r = way_rect(k, rows.len());
            let on = chosen == Some(&w.way);
            if on {
                if !skin::cursor(r, Color::new(0.85, 0.7, 0.3, 0.22)) {
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, skin::highlight());
                }
            } else if r.contains(m) {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, 0.1));
            }
            let col = if w.refused.is_some() { skin::disabled() } else if on { skin::highlight() } else { skin::normal() };
            let mut right = crate::lang::tr_ui("{} h").replacen("{}", &hours_text(w.hours), 1);
            if w.cost > 0 || !w.items.is_empty() {
                right = format!("{right}  {}", self.cost_text(w.cost, &w.items));
            }
            let size = 16.0;
            let rw = measure_plain(&right, size).width;
            draw_plain(&right, r.right() - 6.0 - rw, r.y + r.h / 2.0 + size * 0.35, size, col);
            let name = self.way_name(w);
            let room = (r.w - rw - 18.0).max(40.0);
            let ns = super::text::fit_size(&name, size, room, 11.0);
            draw_plain(&super::text::fit_plain(&name, ns, room), r.x + 6.0, r.y + r.h / 2.0 + ns * 0.35, ns, col);
        }
    }

    /// Screen position of a known place on the open travel screen (autoplay `travelclick ID`).
    pub fn travel_place_pos(&self, id: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.travel_places().into_iter().find(|(p, _)| p == id).map(|(_, at)| at)
    }

    /// Screen position of the travel screen's buttons, "travel" and "close", and of a way's row,
    /// "way:ID" (`way:foot`, `way:own:boat`, `way:passage:ship`) (autoplay `travelclick …`).
    pub fn travel_button_pos(&self, name: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        self.windows.travel.as_ref()?;
        match name {
            "travel" => Some(travel_button_rect().center()),
            "close" => Some(close_rect().center()),
            _ => {
                let id = name.strip_prefix("way:")?;
                let rows = self.travel_way_rows();
                rows.iter().position(|w| w.way.id() == id).map(|k| way_rect(k, rows.len()).center())
            }
        }
    }

    /// `travel=`: `-` while closed, else `{open world=W at=P pick=P route=R hours=H way=W cost=CP
    /// ways=foot,own:boat closed="why"}` (`way`, `cost` and `ways` where there is a choice; on the
    /// way only the journey's `route` and `hours`: its fare was paid, the ways aren't weighed again).
    pub(super) fn travel_status(&self) -> String {
        let Some(t) = &self.windows.travel else { return "-".into() };
        let mut s = format!("{{open world={} at={} pick={}", t.world, if t.at.is_empty() { "-" } else { &t.at }, t.pick.as_deref().unwrap_or("-"));
        match t.cover {
            Cover::None => {}
            Cover::CastOff { .. } => s.push_str(" fade=cast_off"),
            Cover::Arrive { .. } => s.push_str(" fade=arrive"),
        }
        if let Some(j) = self.world.travel.journey.as_ref().filter(|j| j.world == t.world) {
            s.push_str(&format!(" route={} hours={}", j.route, hours_status(j.hours)));
        } else if let Some(pick) = &t.pick {
            match self.way_to(pick) {
                Ok(w) => s.push_str(&format!(" route={} hours={}", w.route.id, hours_status(w.hours))),
                Err(why) => s.push_str(&format!(" closed={why:?}")),
            }
            let rows = self.travel_way_rows();
            if !rows.is_empty() {
                if let Some(c) = self.chosen_way(&rows) {
                    s.push_str(&format!(" way={} cost={}", c.way.id(), c.cost));
                }
                s.push_str(&format!(" ways={}", rows.iter().map(|w| w.way.id()).collect::<Vec<_>>().join(",")));
            }
        }
        s.push('}');
        s
    }

    /// `journey=`: `-`, or `{route=R from=A to=B progress=0.45 left=3.3h}`.
    pub(super) fn journey_status(&self) -> String {
        match &self.world.travel.journey {
            None => "-".into(),
            Some(j) => {
                // (With a vehicle: ` vehicle=boat(own) paid=12`, `(passage)`.)
                let vehicle = j.vehicle.as_ref().map_or(String::new(), |v| format!(" vehicle={}({}){}", v.vehicle, if v.owned { "own" } else { "passage" }, if v.paid > 0 { format!(" paid={}", v.paid) } else { String::new() }));
                format!("{{route={} from={} to={} progress={:.2} left={}h{vehicle}{}}}", if j.route.is_empty() { "-" } else { &j.route }, j.from, j.to, j.progress(), hours_status(j.hours - j.done), self.road_status(j))
            }
        }
    }

    /// `world_place=`: `WORLD/PLACE` where the party is on a world map, `-` for none.
    pub(super) fn world_place_status(&self) -> String {
        self.world.travel.place.as_ref().map_or("-".into(), |p| format!("{}/{}", p.world, p.place))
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
        let same = self.world.travel.place.as_ref().and_then(|wp| found.iter().find(|(w, _)| *w == wp.world)).or(found.first()).cloned();
        if let Some((world, place)) = same {
            self.world.travel.place = Some(WorldPlace { world, place });
            self.place_unplaced_vehicles();
        }
    }
}

/// A place a travel spell may go to (`SpellPart::Travel`): its name in the window, the map and the spawn point.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SpellTrip {
    pub name: String,
    pub map: String,
    pub spawn: String,
}

impl Game {
    // ------------------------------------------------------------------ travel spells

    /// A spell's `SpellPart::Travel` cast by `caster` (only the hero's moves the party): `mark` marks where the hero
    /// stands as the spell's place, `marked` goes there, else the window asks where to go, among `places` or,
    /// with none, the world maps' places the party has found (not those on this map).
    pub(super) fn spell_travel(&mut self, caster: super::who::Who, spell: &crate::skills::SpellDef, places: &[crate::skills::SpellPlace], mark: bool, marked: bool) {
        if caster != super::who::Who::HERO {
            return;
        }
        let here = self.loaded.map.name.clone();
        if mark {
            let p = self.player().pos;
            self.world.travel.marked_places.insert(spell.id.clone(), crate::state::MarkedPlace { map: here.clone(), x: p.x, y: p.y });
            let line = crate::lang::tr_ui("{}: this place is marked").replacen("{}", &crate::lang::tr(&spell.name), 1);
            self.trip_note(line);
            return;
        }
        if marked {
            match self.world.travel.marked_places.get(&spell.id).cloned() {
                Some(m) => {
                    self.trip_note(format!("{}: {}", crate::lang::tr(&spell.name), self.map_title(&m.map)));
                    self.transition(&m.map, Arrival::Pos(vec2(m.x, m.y)));
                }
                None => self.trip_note(crate::lang::tr_ui("No place is marked for this spell").into_owned()),
            }
            return;
        }
        let trips: Vec<SpellTrip> = if places.is_empty() {
            let mut out = Vec::new();
            for w in &self.project.db.world_maps {
                for p in w.places.iter().filter(|p| self.world.knows_place(w, &p.id) && !p.map.is_empty() && p.map != here) {
                    if !out.iter().any(|t: &SpellTrip| t.map == p.map && t.spawn == p.spawn) {
                        out.push(SpellTrip { name: crate::lang::tr(&p.name), map: p.map.clone(), spawn: p.spawn.clone() });
                    }
                }
            }
            out
        } else {
            places
                .iter()
                .filter(|p| !p.map.is_empty() && p.map != here)
                .map(|p| SpellTrip { name: if p.name.is_empty() { self.map_title(&p.map) } else { crate::lang::tr(&p.name) }, map: p.map.clone(), spawn: p.spawn.clone() })
                .collect()
        };
        if trips.is_empty() {
            self.trip_note(crate::lang::tr_ui("Nowhere to go").into_owned());
            return;
        }
        // (A row's detail: the map's name, when it isn't the place's own.)
        let rows: Vec<(String, String)> = trips.iter().map(|t| (t.name.clone(), Some(self.map_title(&t.map)).filter(|m| *m != t.name).unwrap_or_default())).collect();
        self.windows.spell_places = Some(trips);
        if self.fight.is_some() {
            use super::turns::menu::{MenuKind, MenuPick, MenuRow};
            let rows = rows.into_iter().enumerate().map(|(k, (label, detail))| MenuRow { label, detail, why: None, pick: MenuPick::Place(k) }).collect();
            self.open_fight_menu(MenuKind::Place, rows);
        } else {
            let rows = rows.into_iter().enumerate().map(|(k, (label, detail))| super::actionbar::BarRow { label, detail, why: None, pick: super::actionbar::BarPick::Place(k) }).collect();
            self.open_bar_list(crate::menus::BarEntry::Custom { label: crate::lang::tr(&spell.name), function: String::new(), detail: String::new() }, rows);
        }
    }

    /// Place `k` of the travel spell's window chosen: the party goes there.
    pub(super) fn pick_spell_place(&mut self, k: usize) {
        let Some(trips) = self.windows.spell_places.take() else { return };
        let Some(t) = trips.into_iter().nth(k) else { return };
        if let Some(c) = &mut self.fight {
            c.menu = None;
        }
        self.trip_note(format!("{} {}", crate::lang::tr_ui("Travelling to"), t.name));
        self.transition(&t.map, Arrival::Spawn(t.spawn));
    }

    /// A travel spell's line: the fight's log, else a toast.
    fn trip_note(&mut self, line: String) {
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
    }

    /// `spell_marks=` for `status`: the places spells marked, `spell>map@x,y` (`-` without).
    pub(super) fn spell_marks_status(&self) -> String {
        if self.world.travel.marked_places.is_empty() {
            return "-".into();
        }
        self.world.travel.marked_places.iter().map(|(s, m)| format!("{s}>{}@{:.0},{:.0}", m.map, m.x, m.y)).collect::<Vec<_>>().join(",")
    }
}
