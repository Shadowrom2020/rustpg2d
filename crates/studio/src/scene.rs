//! A map as the game draws it, for the map view: the painted ground, flat things on it, then
//! everything standing in depth order, in the game's isometric view. Drawn with the engine's
//! renderer onto whatever is the screen (`gfx::with_screen`).

use gfx::prelude::*;
use rustpg_engine::decks::Decks;
use rustpg_engine::defs::{Appearance, Database};
use rustpg_engine::entity::{EntityInstance, EntityKind, Facing};
use rustpg_engine::map::Map;
use rustpg_engine::render::model::{Gear, PoseReq};
use rustpg_engine::render::{self, iso, Assets};

/// A prop about to be placed (the Place tool's ghost: one prop, the pieces of *Along a line*): its definition, facing,
/// angle beyond the facing (degrees), feet and how high it stands on a deck. [`Scene::draw_objects`] draws it with the
/// map's own, half see-through ([`GHOST`]), so a prop turned freely shows its real angle; nothing goes into the map.
pub type Ghost<'a> = (&'a rustpg_engine::defs::PropDef, Facing, f32, Vec2, f32);

/// The tint of a [`Ghost`] and of every other preview of what is about to be placed (a structure, a character, an
/// item): cooled toward a pale blue and well see-through, so a piece about to stand beside one of its kind (a fence
/// along a fence) is told from it at a glance.
pub const GHOST: Color = Color::new(0.7, 0.85, 1.0, 0.45);

/// Where a view looks and how: the camera of one frame.
#[derive(Clone, Copy)]
pub struct Look {
    /// The world point in the middle.
    pub center: Vec2,
    /// Screen pixels per world pixel (of something upright).
    pub zoom: f32,
    /// The picture's size in pixels.
    pub screen: Vec2,
}

impl Look {
    /// The isometric view (as the game's).
    pub fn iso(&self) -> iso::View {
        iso::View { target: self.center, scale: self.zoom / iso::UPRIGHT, screen: self.screen }
    }

    /// The camera for what lies on the ground.
    pub fn ground(&self) -> Camera2D {
        self.iso().ground()
    }

    /// The pixel of the picture showing world point `p` (on the ground).
    pub fn to_screen(self, p: Vec2) -> Vec2 {
        self.iso().to_screen(p)
    }

    /// The world point (on the ground) under pixel `s`.
    pub fn to_world(self, s: Vec2) -> Vec2 {
        self.iso().to_world(s)
    }

    /// The bounding box (world) of the ground the picture shows.
    pub fn visible(&self) -> Rect {
        let s = self.screen;
        let ps = [vec2(0.0, 0.0), vec2(s.x, 0.0), vec2(0.0, s.y), s].map(|p| self.to_world(p));
        let (mut lo, mut hi) = (ps[0], ps[0]);
        for p in ps {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }

    /// How far the camera's middle moves when the picture is dragged by `d` pixels.
    pub fn pan(&self, d: Vec2) -> Vec2 {
        iso::unproject(d) / self.iso().scale
    }

    /// The zoom at which a map of `w` × `h` world pixels fills a picture of `screen` pixels.
    pub fn fit(w: f32, h: f32, screen: Vec2) -> f32 {
        (screen.x / (w + h)).min(screen.y / ((w + h) * 0.5)) * 0.92 * iso::UPRIGHT
    }
}

/// What a view leaves out of a map's picture.
#[derive(Default)]
pub struct Hide {
    /// Every character, object and item; all scenery (the view's *Layers*).
    pub things: bool,
    pub scenery: bool,
    /// Single things by number, and the scenery of some props by slot (`Decor::def`): the
    /// Outliner's eyes.
    pub uids: std::collections::HashSet<u32>,
    pub slots: std::collections::HashSet<u16>,
}

/// What the map view outlines (0.42): the selection and what a click would select, each in its
/// colour, drawn round the shape of what stands (`render::scene3d::outline`; the line itself by
/// `render::scene3d::draw_outline` after the frame). What lies flat on the ground isn't in the
/// scene: the view frames it.
#[derive(Clone, Default)]
pub struct Outlined {
    /// Placed things by number.
    pub things: Vec<(u32, Color)>,
    /// Scenery, as placed.
    pub scenery: Vec<(rustpg_engine::decor::Decor, Color)>,
}

/// What drawing a map needs besides the map.
pub struct Scene<'a> {
    pub db: &'a Database,
    pub assets: &'a Assets,
    pub look: Look,
    /// The hour shown (the view's light and darkness on): props with states by the hour show
    /// the one it is in ([`rustpg_engine::defs::PropState::hours`]). `None`: as chosen.
    pub hour: Option<f32>,
    /// How soft the shadows are in three dimensions (`ProjectConfig::shadow_softness`).
    pub softness: f32,
    /// Inside a building (a map lit *Indoors*) the near walls are drawn whole, not low as the game
    /// draws them (the map view's *Walls whole* while building).
    pub whole_walls: bool,
    /// What is outlined ([`Outlined`]).
    pub outlined: Outlined,
}

impl Scene<'_> {
    pub fn ts(&self) -> f32 {
        self.assets.tile_size
    }

    /// The state scenery `d` of prop `p` shows (at the hour shown, unless chosen).
    fn decor_state(&self, p: &rustpg_engine::defs::PropDef, d: &rustpg_engine::decor::Decor) -> usize {
        p.shown_state(d.state_index(), self.hour)
    }

    /// The state placed prop `e` of definition `p` shows (at the hour shown, unless chosen).
    fn placed_state(&self, p: &rustpg_engine::defs::PropDef, e: &EntityInstance) -> usize {
        p.shown_state(p.state_index(&e.state).unwrap_or(0), self.hour)
    }

    /// Runs `f` with the camera of something standing at `feet` (upright at its projected feet),
    /// then puts the ground's camera back.
    pub fn standing<R>(&self, feet: Vec2, f: impl FnOnce() -> R) -> R {
        let v = self.look.iso();
        set_camera(&v.upright(feet));
        let r = f();
        set_camera(&v.ground());
        r
    }

    /// What is walked on above the ground on `map` (piers, bridges): its scenery's and its placed
    /// props' decks, as the game finds them.
    pub fn decks(&self, map: &Map) -> Decks {
        Decks::of_placed(map, self.db)
    }

    /// How high placed thing `e` stands on one of `decks` (world pixels): a prop by its
    /// footprint's middle, not a deck itself.
    pub fn entity_lift(&self, decks: &Decks, e: &EntityInstance) -> f32 {
        if decks.is_empty() {
            return 0.0;
        }
        let feet = vec2(e.x, e.y);
        match (e.kind == EntityKind::Prop).then(|| self.db.prop(&e.def)).flatten() {
            Some(p) if p.walk_on.is_some() => 0.0,
            Some(p) => decks.height_at(rustpg_engine::decks::prop_middle(p, feet, e.facing, false)),
            None => decks.height_at(feet),
        }
    }

    /// How high scenery `d` of `map` stands on one of `decks` (world pixels).
    pub fn decor_lift(&self, decks: &Decks, map: &Map, d: &rustpg_engine::decor::Decor) -> f32 {
        if decks.is_empty() {
            return 0.0;
        }
        let feet = vec2(d.x as f32, d.y as f32);
        match map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)) {
            Some(p) if p.walk_on.is_some() => 0.0,
            Some(p) => decks.height_at(rustpg_engine::decks::prop_middle(p, feet, d.facing(), d.flip)),
            None => decks.height_at(feet),
        }
    }

    /// How many pixels higher on the picture something `h` world pixels up shows.
    fn lift_px(&self, h: f32) -> f32 {
        h * iso::HEIGHT * self.look.iso().upright_scale()
    }

    fn char_look(&self, def: &str, inst: Option<&EntityInstance>) -> Option<(Appearance, Gear)> {
        use rustpg_engine::render::character;
        let d = self.db.character(def)?;
        let a = self.assets.models.look_of(character::appearance_of(d, inst));
        let gear = Gear::of(character::equipment_of(d, inst), "", None);
        Some((a, gear))
    }

    /// Draws a character standing with the bottom-center at `feet`.
    pub fn draw_char(&self, def: &str, inst: Option<&EntityInstance>, facing: Facing, feet: Vec2, tint: Color) -> bool {
        let Some((a, gear)) = self.char_look(def, inst) else { return false };
        let req = PoseReq { look: &a, gear: &gear, anim: "idle", time: 0.0, once: true, facing, turn: 0, bust: false };
        let Some(cell) = self.assets.models.pose(self.db, &req) else { return false };
        // (The race's size times the definition's own.)
        let own = self.db.character(def).map_or(1.0, |d| d.appearance.scale());
        self.assets.models.draw(&cell, feet, self.db.body_size(&a.model) * own, tint);
        true
    }

    fn char_size(&self, def: &str, inst: Option<&EntityInstance>) -> Vec2 {
        let ts = self.ts();
        self.char_look(def, inst).and_then(|(a, _)| self.assets.models.frame_size(&a.model)).map_or(vec2(ts, ts * 1.5), |(w, h)| vec2(w, h))
    }

    /// Draws a definition as it would stand at `feet` when placed (the Place tool's ghost).
    pub fn draw_def(&self, kind: EntityKind, def: &str, feet: Vec2, tint: Color) -> bool {
        match kind {
            EntityKind::Prop => self.db.prop(def).is_some_and(|d| self.assets.draw_prop(self.db, d, 0, Facing::Down, 0.0, feet, false, tint)),
            EntityKind::Character => self.draw_char(def, None, Facing::Down, feet, tint),
            EntityKind::Item => self.db.item(def).is_some_and(|d| self.assets.draw_item(self.db, d, Facing::Down, feet, 0.0, tint)),
        }
    }

    /// The frame an entity is drawn in (world pixels around its feet, upright).
    pub fn entity_rect(&self, e: &EntityInstance) -> Rect {
        let ts = self.ts();
        let size = match e.kind {
            EntityKind::Prop => match self.db.prop(&e.def) {
                Some(d) => return self.assets.prop_rect(d, self.placed_state(d, e), e.facing, e.angle_for(d), vec2(e.x, e.y), ts),
                None => vec2(ts, ts),
            },
            EntityKind::Character => self.char_size(&e.def, Some(e)),
            EntityKind::Item => match self.db.item(&e.def) {
                Some(d) => return self.assets.item_rect(self.db, d, e.facing, vec2(e.x, e.y), ts),
                None => vec2(ts, ts),
            },
        };
        Rect::new(e.x - size.x / 2.0, e.y - size.y, size.x, size.y)
    }

    /// What blocks the way of an entity (props, characters), around its feet.
    pub fn entity_hitbox(&self, e: &EntityInstance) -> Option<Rect> {
        let hb = match e.kind {
            EntityKind::Prop => self.db.prop(&e.def).map(|d| d.hitbox_facing(e.facing))?,
            EntityKind::Character => self.db.character(&e.def).map(|d| d.hitbox)?,
            EntityKind::Item => return None,
        };
        Some(Rect::new(e.x - hb[0] / 2.0, e.y - hb[1], hb[0], hb[1]))
    }

    /// The entities of `map` whose picture covers pixel `at` or that stand on the tile under
    /// it, the one in front first.
    pub fn entities_at(&self, map: &Map, at: Vec2) -> Vec<u32> {
        let ts = self.ts();
        // (On a pier or a bridge: the point of its top seen there, and what stands on it drawn that much higher.)
        let decks = self.decks(map);
        let p = decks.seen_at(self.look.to_world(at));
        let tile = ((p.x / ts).floor() as i32, (p.y / ts).floor() as i32);
        let feet = |e: &EntityInstance| ((e.x / ts).floor() as i32, ((e.y - 0.5) / ts).floor() as i32);
        let hit = |e: &EntityInstance| {
            let prop = (e.kind == EntityKind::Prop).then(|| self.db.prop(&e.def)).flatten();
            if let Some(q) = prop.filter(|q| q.walk_on.is_some()) {
                return rustpg_engine::decks::Deck::of(q, vec2(e.x, e.y), e.facing, false).and_then(|k| k.height_at(p)).is_some();
            }
            let at = at + vec2(0.0, self.lift_px(self.entity_lift(&decks, e)));
            self.covers(self.entity_rect(e), vec2(e.x, e.y), prop.is_some_and(|d| d.flat), prop.map(|d| d.hitbox_facing(e.facing)), at)
        };
        let mut hits: Vec<&EntityInstance> = map.entities.iter().filter(|e| hit(e)).collect();
        // (A deck after what stands on it.)
        let deck = |e: &EntityInstance| e.kind == EntityKind::Prop && self.db.prop(&e.def).is_some_and(|q| q.walk_on.is_some());
        hits.sort_by(|a, b| deck(a).cmp(&deck(b)).then((b.x + b.y).total_cmp(&(a.x + a.y))));
        for e in map.entities.iter().filter(|e| feet(e) == tile) {
            if !hits.iter().any(|x| x.uid == e.uid) {
                hits.push(e);
            }
        }
        hits.iter().map(|e| e.uid).collect()
    }

    /// The frame a piece of scenery is drawn in (world pixels around its feet, upright), and
    /// whether it lies flat on the ground.
    pub fn decor_rect(&self, map: &Map, d: &rustpg_engine::decor::Decor) -> (Rect, bool) {
        let ts = self.ts();
        let feet = vec2(d.x as f32, d.y as f32);
        match map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)) {
            Some(p) => (self.assets.prop_rect(p, self.decor_state(p, d), d.facing(), d.angle_for(p), feet, ts), p.flat || d.layer == rustpg_engine::decor::DecorLayer::Flat),
            None => (Rect::new(feet.x - 8.0, feet.y - 16.0, 16.0, 16.0), false),
        }
    }

    /// A frame around feet (as [`Self::entity_rect`] gives it) in the picture's pixels.
    fn screen_rect(&self, r: Rect, feet: Vec2, flat: bool) -> Rect {
        if !flat {
            let v = self.look.iso();
            let (u, f) = (v.upright_scale(), v.to_screen(feet));
            return Rect::new(f.x + (r.x - feet.x) * u, f.y + (r.y - feet.y) * u, r.w * u, r.h * u);
        }
        let ps = [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x, r.y + r.h), vec2(r.x + r.w, r.y + r.h)].map(|p| self.look.to_screen(p));
        let (mut lo, mut hi) = (ps[0], ps[0]);
        for p in ps {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }

    /// Whether pixel `at` is on something standing at `feet` with picture frame `r`. Small
    /// things are hit by their picture. Big ones (a house, a wall: `hitbox` of more than a
    /// tile) are hit by their shape instead, the footprint raised to the picture's height, so
    /// that the empty corners of a big picture's frame don't catch clicks meant for what
    /// stands beside it; never above the frame (the frame's whole height reaches past the
    /// footprint's far corner: a house four tiles south caught clicks over the houses before it).
    fn covers(&self, r: Rect, feet: Vec2, flat: bool, hitbox: Option<[f32; 2]>, at: Vec2) -> bool {
        let big = self.ts() * 1.25;
        match hitbox {
            Some([w, h]) if !flat && (w >= big || h >= big) => {
                let print = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
                let lift = r.h * self.look.iso().upright_scale();
                self.screen_rect(r, feet, flat).contains(at) && (0..=12).any(|k| print.contains(self.look.to_world(at + vec2(0.0, lift * k as f32 / 12.0))))
            }
            _ => self.screen_rect(r, feet, flat).contains(at),
        }
    }

    /// The scenery of `map` whose picture covers pixel `at`, the one in front first.
    pub fn scenery_at(&self, map: &Map, at: Vec2) -> Vec<rustpg_engine::decor::Decor> {
        let decks = self.decks(map);
        let p = decks.seen_at(self.look.to_world(at));
        // (Pictures reach a few tiles from their feet at most.)
        let reach = rustpg_engine::decor::REACH + 8.0 * self.ts();
        let mut hits: Vec<&rustpg_engine::decor::Decor> = map
            .decor
            .iter()
            .filter(|d| (d.x as f32 - p.x).abs() < reach && (d.y as f32 - p.y).abs() < reach)
            .filter(|d| {
                // (A deck by its top: the one whose footprint the pointer's point is on.)
                if let Some(q) = map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)).filter(|q| q.walk_on.is_some()) {
                    return rustpg_engine::decks::Deck::of(q, vec2(d.x as f32, d.y as f32), d.facing(), d.flip).and_then(|k| k.height_at(p)).is_some();
                }
                let (r, flat) = self.decor_rect(map, d);
                let hitbox = map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)).map(|q| if q.turns() { q.hitbox_facing(d.facing()) } else { q.hitbox });
                let at = at + vec2(0.0, self.lift_px(self.decor_lift(&decks, map, d)));
                self.covers(r, vec2(d.x as f32, d.y as f32), flat, hitbox, at)
            })
            .collect();
        // What hangs above everyone first (it is drawn over all: a window's glow on a house),
        // then what stands in front; what lies on the ground last, and a deck after what stands
        // on it (a lamp on a pier).
        use rustpg_engine::decor::DecorLayer::{Above, Flat};
        let deck = |d: &rustpg_engine::decor::Decor| map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)).is_some_and(|q| q.walk_on.is_some());
        hits.sort_by(|a, b| (b.layer == Above).cmp(&(a.layer == Above)).then((a.layer == Flat).cmp(&(b.layer == Flat))).then(deck(a).cmp(&deck(b))).then((b.x + b.y).cmp(&(a.x + a.y))));
        hits.into_iter().copied().collect()
    }

    /// How brightly `map`'s lived-in buildings' windows glow at the hour shown (none without it).
    fn window_strength(&self, map: &Map) -> f32 {
        self.hour.map_or(0.0, |h| render::lighting::window_light(map.lighting, h))
    }

    fn draw_decor(&self, map: &Map, i: usize, tint: Color) {
        let d = &map.decor[i];
        let feet = vec2(d.x as f32, d.y as f32);
        let drawn = map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)).is_some_and(|p| {
            let state = self.decor_state(p, d);
            let ok = self.assets.draw_prop(self.db, p, state, d.facing(), d.angle_for(p), self.assets.hung_feet(map, self.db, p, state, d.facing(), feet), d.flip, tint);
            if ok {
                self.assets.draw_lit_windows(p, d.facing(), feet, d.flip, self.window_strength(map), tint.a);
            }
            ok
        });
        if !drawn {
            draw_rectangle(d.x as f32 - 8.0, d.y as f32 - 16.0, 16.0, 16.0, Color::new(1.0, 0.0, 1.0, 0.6));
        }
    }

    /// Draws `map`'s decorations and entities as the game does (flat ones on the ground, the rest
    /// upright in depth order, blocks as boxes, models and buildings), tinted by `tint`. `faint`:
    /// what hangs over everyone is drawn see-through (while painting under it).
    /// `hide`: what is left out (layers switched off, things hidden in the Outliner). `ghosts`: props about to be
    /// placed, drawn in the same scene (a second scene in one frame would spoil it).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_objects(&self, map: &Map, view: Rect, overview: bool, tint: Color, faint: bool, hide: &Hide, ghosts: &[Ghost]) {
        let ts = self.ts();
        use rustpg_engine::decor::DecorLayer;
        let reach = rustpg_engine::decor::REACH;
        let near_view = |x: f32, y: f32| x > view.x - reach && x < view.x + view.w + reach && y > view.y - reach && y < view.y + view.h + reach;
        let decor_in = |layer: DecorLayer| {
            let mut v: Vec<usize> = map.decor.iter().enumerate().filter(|(_, d)| !hide.scenery && !hide.slots.contains(&d.def) && d.layer == layer && near_view(d.x as f32, d.y as f32)).map(|(i, _)| i).collect();
            v.sort_by_key(|&i| map.decor[i].y);
            v
        };
        if !overview {
            for i in decor_in(DecorLayer::Flat) {
                self.draw_decor(map, i, tint);
            }
        }
        // Flat props and flat decorations lie on the ground under everyone; the rest stand, in
        // depth order (`iso::order` with footprints, as the game draws them), each drawn upright
        // where its feet are.
        let db = self.db;
        let iso = self.look.iso();
        let near = Rect::new(view.x - 6.0 * ts, view.y - 6.0 * ts, view.w + 8.0 * ts, view.h + 8.0 * ts);
        let ents: Vec<&EntityInstance> = map.entities.iter().filter(|e| !hide.things && !hide.uids.contains(&e.uid) && near.contains(vec2(e.x, e.y))).collect();
        let flat = |e: &EntityInstance| e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(|d| d.flat);
        let big = ts * 1.25;
        let footprint = |feet: Vec2, hitbox: Option<[f32; 2]>| match hitbox {
            Some([w, h]) if w >= big || h >= big => iso::Footprint::at_feet(feet, w, h),
            _ => iso::Footprint::at_feet(feet, 0.0, 0.0),
        };
        enum Drawn<'a> {
            Ent(&'a EntityInstance),
            Decor(usize),
            /// A sector of a round room (the decoration, the sector): drawn apart, as the game does.
            Sector(usize, usize),
        }
        let mut flats: Vec<&EntityInstance> = ents.iter().copied().filter(|e| flat(e)).collect();
        flats.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut items: Vec<(Drawn, Vec2, iso::Footprint)> = Vec::new();
        if ents.len() < 5000 {
            for e in ents.iter().copied().filter(|e| !flat(e)) {
                let feet = vec2(e.x, e.y);
                let prop = (e.kind == EntityKind::Prop).then(|| db.prop(&e.def)).flatten();
                let hitbox = prop.map(|d| d.hitbox_facing(e.facing));
                let print = match (prop, hitbox) {
                    (Some(d), Some(hb)) if d.block > 0.0 => iso::Footprint::at_feet(feet, hb[0], hb[1]),
                    _ => footprint(feet, hitbox),
                };
                let print = print.raised(prop.map_or(0.0, |d| d.raised_by()));
                items.push((Drawn::Ent(e), feet, print));
            }
        } else {
            flats.clear();
        }
        if !overview {
            for i in decor_in(DecorLayer::Sorted) {
                let d = &map.decor[i];
                let prop = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id));
                let feet = vec2(d.x as f32, d.y as f32);
                if prop.is_some_and(|p| p.flat) {
                    self.draw_decor(map, i, tint);
                } else {
                    let hitbox = prop.map(|p| if p.turns() { p.hitbox_facing(d.facing()) } else { p.hitbox });
                    // (A round room stands as its sectors: whole, it would stand in front of what
                    // is inside it.)
                    if let Some((p, shape)) = prop.and_then(|p| Some((p, p.building.as_ref().filter(|b| b.is_room())?))) {
                        let facing = if p.turns() { d.facing() } else { Facing::Down };
                        let placed = rustpg_engine::building::Placed { shape, hitbox: p.hitbox, feet, facing };
                        for (k, r) in placed.sectors(d.flip).into_iter().enumerate() {
                            let at = vec2(r.center().x, r.bottom());
                            items.push((Drawn::Sector(i, k), at, iso::Footprint::at_feet(at, r.w, r.h)));
                        }
                        continue;
                    }
                    let print = match (prop, hitbox) {
                        (Some(p), Some(hb)) if p.block > 0.0 => iso::Footprint::at_feet(feet, hb[0], hb[1]),
                        _ => footprint(feet, hitbox),
                    };
                    let print = print.raised(prop.map_or(0.0, |p| p.raised_by()));
                    items.push((Drawn::Decor(i), feet, print));
                }
            }
        }
        let draw_ent = |e: &EntityInstance| {
            let col = if e.active { tint } else { Color { a: tint.a * 0.4, ..tint } };
            let pos = vec2(e.x, e.y);
            let drawn = match e.kind {
                EntityKind::Prop => db.prop(&e.def).is_some_and(|d| {
                    let state = self.placed_state(d, e);
                    let ok = self.assets.draw_prop(db, d, state, e.facing, e.angle_for(d), self.assets.hung_feet(map, db, d, state, e.facing, pos), false, col);
                    if ok && e.active {
                        self.assets.draw_lit_windows(d, e.facing, pos, false, self.window_strength(map), col.a);
                    }
                    ok
                }),
                EntityKind::Character => self.draw_char(&e.def, Some(e), e.facing, pos, col),
                EntityKind::Item => db.item(&e.def).is_some_and(|d| self.assets.draw_item(db, d, e.facing, pos, 0.0, col)),
            };
            if !drawn {
                draw_rectangle(e.x - ts / 2.0, e.y - ts, ts, ts, Color::new(1.0, 0.0, 1.0, 0.6));
            }
        };
        for e in flats {
            draw_ent(e);
        }
        let order: Vec<usize> = iso::order(&items.iter().map(|it| it.2).collect::<Vec<_>>(), 0.5);
        // What stands on a pier's deck or a bridge is drawn on its top (as the game does).
        let decks = self.decks(map);
        let lift = |what: &Drawn| match what {
            Drawn::Ent(e) => self.entity_lift(&decks, e),
            Drawn::Decor(i) => self.decor_lift(&decks, map, &map.decor[*i]),
            Drawn::Sector(..) => 0.0,
        };
        // The ground shadows of props: soft patches under 3D ones and blocks (not under those that
        // cast no shadow, `PropDef::shadow`), under everything standing.
        {
            for (what, feet, _) in &items {
                // (Not under what stands on a deck: it would lie on the ground under it.)
                if lift(what) > 0.0 {
                    continue;
                }
                match what {
                    Drawn::Ent(e) if e.kind == EntityKind::Prop => {
                        if let Some(p) = db.prop(&e.def) {
                            self.assets.draw_prop_contact(p, self.placed_state(p, e), e.facing, e.angle_for(p), *feet, tint.a);
                        }
                    }
                    Drawn::Ent(e) if e.kind == EntityKind::Item => {
                        if let Some(d) = db.item(&e.def) {
                            self.assets.draw_item_contact(db, d, e.facing, *feet, tint.a);
                        }
                    }
                    Drawn::Decor(i) => {
                        let d = &map.decor[*i];
                        if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
                            self.assets.draw_prop_contact(p, self.decor_state(p, d), d.facing(), d.angle_for(p), *feet, tint.a);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Inside a building the near walls are low as the game draws them (`rustpg_engine::rooms`),
        // a door in one down to its threshold, and what hangs on them (a window) not drawn; with
        // *Walls whole* they stand.
        let rooms = (map.lighting.mode == rustpg_engine::map::LightMode::Indoors && !self.whole_walls).then(|| rustpg_engine::rooms::Rooms::of(map, db)).filter(|r| r.count > 0);
        let near = |p: &rustpg_engine::defs::PropDef, facing: Facing, feet: Vec2| rooms.as_ref().is_some_and(|r| rustpg_engine::rooms::is_wall(p) && r.near(rustpg_engine::rooms::footprint(p, facing, feet)) && !rustpg_engine::rooms::way_out(map, p, rustpg_engine::rooms::footprint(p, facing, feet)));
        let low: Vec<Rect> = match &rooms {
            Some(_) => items
                .iter()
                .filter_map(|(what, feet, _)| {
                    let (p, facing) = match what {
                        Drawn::Ent(e) if e.kind == EntityKind::Prop => (db.prop(&e.def)?, e.facing),
                        Drawn::Decor(i) => {
                            let d = &map.decor[*i];
                            let p = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id))?;
                            (p, if p.turns() { d.facing() } else { Facing::Down })
                        }
                        _ => return None,
                    };
                    near(p, facing, *feet).then(|| rustpg_engine::rooms::footprint(p, facing, *feet))
                })
                .collect(),
            None => Vec::new(),
        };
        // (What hangs on a low wall: a prop in the air whose middle is on it.)
        let on_low = |p: &rustpg_engine::defs::PropDef, facing: Facing, feet: Vec2| {
            !low.is_empty() && p.block <= 0.0 && self.assets.models.in_the_air(&p.model_at(0)) && {
                let mid = feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0);
                low.iter().any(|r| r.contains(mid))
            }
        };
        // Walls and counters drawn as blocks: boxes on their hitbox, at full height.
        let block = |p: &rustpg_engine::defs::PropDef, state: usize, facing, feet: Vec2| -> bool {
            if p.block <= 0.0 {
                return false;
            }
            let height = if near(p, facing, feet) { p.block.min(if p.door { iso::DOORWAY } else { iso::STUB }) } else { p.block };
            set_default_camera();
            self.assets.draw_prop_block(&iso, p, state, facing, feet, height, tint);
            set_camera(&iso.ground());
            true
        };
        // (A ghost that lies flat lies on the ground with the rest.)
        for &(p, facing, angle, feet, _) in ghosts.iter().filter(|g| g.0.flat) {
            self.assets.draw_prop(db, p, 0, facing, angle, feet, false, GHOST);
        }
        // What stands is collected and drawn as a scene, as the game does (`Game::draw`), on the
        // ground with what lies on it.
        render::scene3d::flats_end();
        let premul = self.assets.models.premultiplied_material();
        render::scene3d::begin(iso, &[(&premul, gfx::scene::Look::Premultiplied)]);
        for k in order {
            let (what, feet, _) = &items[k];
            render::scene3d::set_anchor(*feet);
            render::scene3d::raise(lift(what));
            let outline = match what {
                Drawn::Ent(e) => self.outlined.things.iter().find(|(u, _)| *u == e.uid).map(|(_, c)| *c),
                Drawn::Decor(i) | Drawn::Sector(i, _) => self.outlined.scenery.iter().find(|(d, _)| *d == map.decor[*i]).map(|(_, c)| *c),
            };
            if let Some(c) = outline {
                render::scene3d::outline(c);
            }
            let shadowless = match what {
                Drawn::Ent(e) => e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(|p| !p.shadow),
                Drawn::Decor(i) | Drawn::Sector(i, _) => map.decor_defs.get(map.decor[*i].def as usize).and_then(|id| db.prop(id)).is_some_and(|p| !p.shadow),
            };
            if shadowless {
                render::scene3d::casts_no_shadow();
            }
            let blocked = match what {
                Drawn::Ent(e) => e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(|d| block(d, self.placed_state(d, e), e.facing, *feet)),
                Drawn::Decor(i) => {
                    let d = &map.decor[*i];
                    map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| block(p, self.decor_state(p, d), if p.turns() { d.facing() } else { Facing::Down }, *feet))
                }
                Drawn::Sector(i, k) => {
                    let d = &map.decor[*i];
                    if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) {
                        let facing = if p.turns() { d.facing() } else { Facing::Down };
                        self.assets.draw_room_sector(p, self.decor_state(p, d), facing, vec2(d.x as f32, d.y as f32), d.flip, *k, false, tint);
                    }
                    true
                }
            };
            if blocked {
                continue;
            }
            let hangs_on_low = match what {
                Drawn::Ent(e) => e.kind == EntityKind::Prop && db.prop(&e.def).is_some_and(|p| on_low(p, e.facing, *feet)),
                Drawn::Decor(i) => {
                    let d = &map.decor[*i];
                    map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).is_some_and(|p| on_low(p, if p.turns() { d.facing() } else { Facing::Down }, *feet))
                }
                Drawn::Sector(..) => false,
            };
            if hangs_on_low {
                continue;
            }
            self.standing(*feet, || match what {
                Drawn::Ent(e) => draw_ent(e),
                Drawn::Decor(i) => self.draw_decor(map, *i, tint),
                Drawn::Sector(..) => {}
            });
        }
        // The ghosts, at their real angle, casting no shadow.
        for &(p, facing, angle, feet, lift) in ghosts.iter().filter(|g| !g.0.flat) {
            render::scene3d::set_anchor(feet);
            render::scene3d::raise(lift);
            render::scene3d::casts_no_shadow();
            // (A wall drawn as a block is a block here too, at its full height, as it will stand.)
            if p.block > 0.0 {
                set_default_camera();
                self.assets.draw_prop_block(&iso, p, 0, facing, feet, p.block, GHOST);
                set_camera(&iso.ground());
                continue;
            }
            self.standing(feet, || self.assets.draw_prop(db, p, 0, facing, angle, self.assets.hung_feet(map, db, p, 0, facing, feet), false, GHOST));
        }
        if render::scene3d::capturing() {
            let mut sky = render::scene3d::Sky::of(map.lighting, self.hour.unwrap_or(12.0), self.softness);
            sky.wind = map.wind.blowing(map.lighting, map.weather);
            render::scene3d::finish(self.assets, sky);
            set_camera(&iso.ground());
        }
        if !overview {
            let over = if faint { Color { a: tint.a * 0.6, ..tint } } else { tint };
            for i in decor_in(DecorLayer::Above) {
                self.standing(vec2(map.decor[i].x as f32, map.decor[i].y as f32), || self.draw_decor(map, i, over));
            }
        }
    }

    /// The lights of `map` for the lighting preview: decorations, placed props, characters and
    /// items. What `hide` leaves out of the picture gives no light either (a lamp hidden in the
    /// Outliner, the scenery or the things switched off as layers).
    pub fn lights(&self, map: &Map, hide: &Hide) -> Vec<rustpg_engine::light::Light> {
        use rustpg_engine::light::Light;
        let ts = self.ts();
        let db = self.db;
        let mut out = Vec::new();
        for d in map.decor.iter().filter(|d| !hide.scenery && !hide.slots.contains(&d.def)) {
            let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)) else { continue };
            let state = self.decor_state(p, d);
            if let Some(l) = p.state_light(state) {
                let lift = self.assets.prop_lift(db, p, state, ts);
                out.push(Light::of(vec2(d.x as f32, d.y as f32), lift, l));
            }
        }
        for e in map.entities.iter().filter(|e| e.active && !hide.things && !hide.uids.contains(&e.uid)) {
            let (spec, lift) = match e.kind {
                EntityKind::Prop => {
                    let Some(d) = db.prop(&e.def) else { continue };
                    let i = self.placed_state(d, e);
                    let lift = self.assets.prop_lift(db, d, i, ts);
                    (e.light.clone().or_else(|| d.state_light(i).cloned()), lift)
                }
                EntityKind::Character => (e.light.clone().or_else(|| db.character(&e.def).and_then(|d| d.light.clone())), ts * 0.6),
                EntityKind::Item => (e.light.clone().or_else(|| db.item(&e.def).and_then(|d| d.light.clone())), ts * 0.35),
            };
            if let Some(l) = spec {
                out.push(Light::of(vec2(e.x, e.y), lift, &l));
            }
        }
        let strength = self.window_strength(map);
        if strength > 0.0 {
            self.each_window_light(map, hide, |w| out.push(Light { spec: rustpg_engine::defs::LightSpec { intensity: w.spec.intensity * strength, ..w.spec.clone() }, ..w }));
        }
        out
    }

    /// The panes of `map`'s lit windows the view shows at the hour shown, for the light pass (as
    /// the game: [`rustpg_engine::building::glows`]).
    pub fn window_panes(&self, map: &Map, hide: &Hide) -> Vec<render::lighting::LitPane> {
        let mut out = Vec::new();
        if self.window_strength(map) > 0.0 {
            for d in map.decor.iter().filter(|d| !hide.scenery && !hide.slots.contains(&d.def)) {
                if let Some(p) = map.decor_defs.get(d.def as usize).and_then(|id| self.db.prop(id)).filter(|p| p.building.is_some()) {
                    out.extend(self.assets.lit_panes(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip));
                }
            }
            for e in map.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop && !hide.things && !hide.uids.contains(&e.uid)) {
                if let Some(p) = self.db.prop(&e.def).filter(|p| p.building.is_some()) {
                    out.extend(self.assets.lit_panes(p, e.facing, vec2(e.x, e.y), false));
                }
            }
        }
        out
    }

    /// The light of every lit window of `map`'s buildings (scenery and placed props `hide` leaves in) at full strength.
    fn each_window_light(&self, map: &Map, hide: &Hide, mut f: impl FnMut(rustpg_engine::light::Light)) {
        use rustpg_engine::building::{glows, map_glows};
        // (The scenery's as the game finds them when the map is entered.)
        if !hide.scenery {
            map_glows(map, self.db, |d| !hide.slots.contains(&d.def), |_| false).into_iter().filter_map(|g| g.0).for_each(&mut f);
        }
        for e in map.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop && !hide.things && !hide.uids.contains(&e.uid)) {
            let Some(p) = self.db.prop(&e.def).filter(|p| p.building.is_some()) else { continue };
            glows(p, e.facing, vec2(e.x, e.y), false).filter_map(|g| g.0).for_each(&mut f);
        }
    }
}

/// The colour a kind of zone is shown in.
pub fn zone_color(k: &rustpg_engine::map::ZoneKind) -> Color {
    use rustpg_engine::map::ZoneKind;
    match k {
        ZoneKind::Spawn => Color::new(0.3, 0.8, 1.0, 1.0),
        ZoneKind::Portal { .. } => Color::new(0.8, 0.4, 1.0, 1.0),
        ZoneKind::Transition { .. } => Color::new(1.0, 0.6, 0.1, 1.0),
        ZoneKind::Trigger => Color::new(1.0, 0.65, 0.2, 1.0),
        ZoneKind::Spawner { .. } => Color::new(1.0, 0.25, 0.3, 1.0),
        ZoneKind::Encounter { .. } => Color::new(0.85, 0.15, 0.55, 1.0),
        ZoneKind::FishingSpot { .. } => Color::new(0.2, 0.55, 1.0, 1.0),
        ZoneKind::Ambience { .. } => Color::new(0.45, 0.9, 0.55, 1.0),
        ZoneKind::Drop { .. } => Color::new(0.55, 0.35, 0.2, 1.0),
        ZoneKind::Trap { .. } => Color::new(0.9, 0.15, 0.15, 1.0),
        ZoneKind::WorldExit { .. } => Color::new(0.95, 0.85, 0.35, 1.0),
    }
}
