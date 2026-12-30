//! Drawing the game: the view and its cameras, the frame ([`Game::draw`]: ground, the depth-sorted world, light, HUD and
//! windows), decorations and blocks, the see-through cover ([`Game::update_cover`]), entities and the debug view.

use super::*;

/// What draws the map's picture and keeps things on the graphics device for it.
pub(super) struct Painters {
    /// Darkness and light renderer (created on first use).
    pub(super) light: Option<crate::render::lighting::LightPass>,
    /// The colour grade over the world's picture.
    pub(super) grade: crate::render::grade::Grade,
    /// Draws the painted ground (shader, atlas, chunk textures).
    pub(super) ground: crate::render::ground::GroundRenderer,
    /// Rain / snow / fog particles.
    pub(super) weather: crate::render::weather::WeatherFx,
}

impl Painters {
    pub(super) fn new() -> Painters {
        Painters {
            light: None,
            grade: crate::render::grade::Grade::new(),
            ground: crate::render::ground::GroundRenderer::new(),
            weather: Default::default(),
        }
    }
}

/// What the frame being drawn (or the last one) worked out of its view: what is cut down, seen through or gone, and the
/// light at the hero.
pub(super) struct FrameView {
    /// The isometric view of the frame being drawn (set while drawing, so overlays and the
    /// upright cameras agree with the world; `None` between frames), with the interface's scale
    /// it was made at (the view is the same in either: `View::rescaled`).
    pub(super) iso: std::cell::Cell<Option<(crate::render::iso::View, f32)>>,
    /// The light at the hero, worked out once a frame (`Game::light_at_feet`): where they
    /// stood, the hour and the light.
    pub(super) light_here: std::cell::Cell<Option<((Vec2, f32), f32)>>,
    /// Blocks (walls, counters) drawn this frame and how many of them were cut down because they
    /// hide the hero (`status view=`, [`Game::block_cuts`]).
    pub(super) blocks_drawn: std::cell::Cell<(u32, u32)>,
    /// The blocks that covered someone who must stay visible last frame (0 = a decoration, 1 = a
    /// placed prop, and its index; on the map named first), before their runs were added: held
    /// cut a little longer ([`render::iso::HOLD`]) so walking along a wall doesn't flicker.
    pub(super) walls_cut: std::cell::RefCell<(String, std::collections::HashSet<(u8, usize)>)>,
    /// How see-through each prop and decoration in front of someone who must stay visible is now
    /// (fading in and out; by `cover_key`; absent = solid) and the alpha of the one being drawn.
    pub(super) cover: std::cell::RefCell<std::collections::HashMap<(u8, usize), f32>>,
    pub(super) cover_alpha: std::cell::Cell<f32>,
    /// Those of [`Self::cover`] that fade only for someone to talk to behind them (a market stall): still clicked
    /// themselves where nobody is seen through them.
    pub(super) cover_talkers: std::cell::RefCell<std::collections::HashSet<(u8, usize)>>,
    /// What stands on something and follows it this frame (`status on_top=`): `PROP@X,Y>UNDER:stub`
    /// while drawn on a block's stub, `:hidden` while gone with the block it lies on the face of,
    /// `:ALPHA` while as see-through as the prop under it; `|` between them.
    pub(super) on_top: std::cell::RefCell<Vec<String>>,
    /// The placed props not drawn this frame because they lie on the face of a block cut down
    /// ([`Game::supports`]): the pointer doesn't find them.
    pub(super) gone_with_walls: std::cell::RefCell<Vec<usize>>,
    /// The rooms last stood in on this map (its name and rooms' key) by those whose eyes the screen showed: held while
    /// one of them crosses a doorway ([`Game::seen_room`]).
    pub(super) held_room: std::cell::RefCell<((String, u64), std::collections::HashMap<who::Who, u16>)>,
    /// The wall pieces drawn whole inside a building this frame (footprints, heights): what the
    /// pointer sees on their faces is their foot ([`Game::floor_seen`]).
    pub(super) walls_standing: std::cell::RefCell<Vec<(Rect, f32)>>,
}

impl FrameView {
    pub(super) fn new() -> FrameView {
        FrameView {
            iso: std::cell::Cell::new(None),
            light_here: std::cell::Cell::new(None),
            blocks_drawn: std::cell::Cell::new((0, 0)),
            walls_cut: Default::default(),
            cover: Default::default(),
            cover_alpha: std::cell::Cell::new(1.0),
            cover_talkers: Default::default(),
            on_top: Default::default(),
            gone_with_walls: Default::default(),
            held_room: Default::default(),
            walls_standing: Default::default(),
        }
    }
}

/// How black the fade has to be for a frame to count as covered (`render::model::Models::set_covered`):
/// a figure left out of it for a frame is not seen.
const COVERED: f32 = 0.9;

/// How dark the soft shadow under a figure is at its middle (the look study's stronger shadows).
const FIGURE_SHADOW: f32 = 0.55;

/// How see-through a prop is while it covers the hero, a companion or a foe (see `update_cover`).
const COVER_ALPHA: f32 = 0.35;
/// How much of someone to talk to a prop must hide to fade for them (the party's and foes' figures: a sixth is enough).
const COVER_TALKER: f32 = 0.5;
/// Seconds a prop takes to fade to see-through and back.
const COVER_FADE: f32 = 0.25;

/// What a raised thing stands on ([`Game::supports`]): the index among the frame's items of the
/// block or 3D prop under it, and whether it lies on that block's face rather than on its top
/// (its model's lowest point is more than [`ON_TOP_SLACK`] below the block's top: a window on a
/// wall): then it goes with the block while the block is cut down, instead of lying on the stub.
#[derive(Clone, Copy)]
struct Support {
    under: usize,
    face: bool,
}

/// How far (world pixels) a model's lowest point may lie below a block's top and still sit on it
/// ([`Support::face`]): wares on a counter rest on its top within it.
const ON_TOP_SLACK: f32 = 2.0;

/// What one step of the depth-sorted world drawing draws.
#[derive(Clone, Copy)]
pub(super) enum Drawn {
    Player,
    Entity(usize),
    Projectile(usize),
    Fly(usize),
    /// A decoration (index in the map's `decor`).
    Decor(usize),
    /// A sector of a round room standing as a decoration: the decoration's index and the sector's
    /// ([`crate::building::Placed::sectors`]).
    Sector(usize, usize),
}

impl Game {
    /// Starts making what drawing the game needs before its first frame, beside whatever comes
    /// next: the 3D scene's pipelines for the player's options (`render::scene3d::prepare_pipelines`,
    /// on threads). [`Game::new`] calls it.
    pub fn prepare_drawing(project: &Project) {
        let s = crate::settings::Settings::load(&project.config.name);
        render::scene3d::set_choices(s.shadows, s.smoothing, s.reflections);
        render::scene3d::prepare_pipelines();
    }

    /// Whether the HUD is drawn under the fade's black this frame: while a map change fades out
    /// and in (the black where the loading sign shows), so the HUD and its minimap fade with the
    /// map they belong to. Not on the title screen, nor while a window of its own is open (the
    /// inventory, the skills, a shop, the formation: they are drawn as before).
    pub(super) fn hud_under_fade(&self) -> bool {
        self.fade_cover() > 0.0 && !self.on_title() && !self.screen_says(Rule::HudStays)
    }

    /// The HUD: the portrait and bars, the companions' rows, the clock and date, the script's
    /// HUD elements (the minimap among them), the timers (not while the interface is hidden),
    /// and, under a map change's black, the action bar and the buttons too
    /// ([`Game::hud_under_fade`]; else [`Game::draw_screens`] draws them).
    fn draw_hud_layer(&self) {
        self.hud.right.set(0.0);
        if !self.hud.hidden {
            self.draw_hud();
            self.draw_companion_rows();
            self.draw_clock();
            self.draw_script_hud();
            self.draw_timers();
        }
        if self.hud_under_fade() {
            self.draw_bar_and_buttons();
        }
    }

    /// Draws the decorations of `layer` inside `view` (Flat and Above; Sorted ones go through
    /// the depth-sorted list of [`Game::draw`]).
    fn draw_decor_layer(&self, layer: crate::decor::DecorLayer, view: Rect) {
        self.draw_decor_layer_where(layer, view, |_| true);
    }

    /// [`Game::draw_decor_layer`] of the decorations whose feet's `y` `keep` likes (a band of the
    /// map's picture).
    fn draw_decor_layer_where(&self, layer: crate::decor::DecorLayer, view: Rect, keep: impl Fn(f32) -> bool) {
        let m = &self.loaded.map;
        use crate::decor::DecorLayer;
        let flat_too = |i: u32| layer == DecorLayer::Flat && m.decor[i as usize].layer == DecorLayer::Sorted && self.decor_flat(i as usize);
        let mut list: Vec<u32> = self.loaded.decor_index.near(view.x, view.y, view.w, view.h, crate::decor::REACH).filter(|&i| (m.decor[i as usize].layer == layer || flat_too(i)) && keep(m.decor[i as usize].y as f32)).collect();
        list.sort_by(|&a, &b| {
            let (a, b) = (&m.decor[a as usize], &m.decor[b as usize]);
            render::iso::depth(vec2(a.x as f32, a.y as f32)).total_cmp(&render::iso::depth(vec2(b.x as f32, b.y as f32)))
        });
        for i in list {
            let d = &m.decor[i as usize];
            if layer == DecorLayer::Flat {
                self.draw_decor(i as usize);
            } else {
                // (Above: canopies, roof edges, window glows stand like everything else.)
                let at = vec2(d.x as f32, d.y as f32);
                self.upright_from(at, self.deck_height(at), || self.draw_decor(i as usize));
            }
        }
    }

    /// Whether decoration `i` lies flat on the ground: its prop is *flat* (rugs, the black filler
    /// around rooms).
    fn decor_flat(&self, i: usize) -> bool {
        let m = &self.loaded.map;
        m.decor_defs.get(m.decor[i].def as usize).and_then(|id| self.project.db.prop(id)).is_some_and(|p| p.flat)
    }

    /// Draws prop `p` as a block at `feet` (window pixels: sets the default camera), cut down to a
    /// stub when `cut` ([`Game::block_cuts`]); counted for `status view=`.
    fn draw_block(&self, p: &crate::defs::PropDef, state: usize, facing: Facing, feet: Vec2, tint: Color, cut: bool) {
        let (n, c) = self.view.blocks_drawn.get();
        self.view.blocks_drawn.set((n + 1, c + cut as u32));
        set_default_camera();
        // (Inside a building a door in a near wall goes down to its threshold: a doorway in the low
        // course.)
        let low = if p.door && self.indoors() { render::iso::DOORWAY } else { render::iso::STUB };
        let height = if cut { p.block.min(low) } else { p.block };
        self.assets.draw_prop_block(&self.view(), p, state, facing, feet, height, tint);
    }

    /// The prop of decoration `i` when it is a round room, with how it stands
    /// ([`crate::building::Placed`]) and whether it is mirrored.
    fn room_of(&self, i: usize) -> Option<(&crate::defs::PropDef, crate::building::Placed<'_>, bool)> {
        let d = self.loaded.map.decor.get(i)?;
        let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id))?;
        let shape = p.building.as_ref().filter(|b| b.is_room() && !p.flat)?;
        let facing = if p.turns() { d.facing() } else { Facing::Down };
        Some((p, crate::building::Placed { shape, hitbox: p.hitbox, feet: vec2(d.x as f32, d.y as f32), facing }, d.flip))
    }

    /// The ground each sector of decoration `i` covers when it is a round room
    /// ([`crate::building::Placed::sectors`]); None for anything else.
    fn room_sectors(&self, i: usize) -> Option<Vec<Rect>> {
        self.room_of(i).map(|(_, placed, flip)| placed.sectors(flip))
    }

    /// Draws sector `k` of round room `i` (a decoration), whole or cut down to its kerb when
    /// `cut` ([`Game::block_cuts`]); counted with the blocks for `status view=`.
    fn draw_sector(&self, i: usize, k: usize, cut: bool) {
        let Some((p, placed, flip)) = self.room_of(i) else { return };
        let (n, c) = self.view.blocks_drawn.get();
        self.view.blocks_drawn.set((n + 1, c + cut as u32));
        if !p.shadow {
            render::scene3d::casts_no_shadow();
        }
        self.assets.draw_room_sector(p, self.loaded.map.decor[i].state_index(), placed.facing, placed.feet, flip, k, cut, WHITE);
    }

    /// Which of `items` are blocks cut down to a stub this frame: those whose drawn box covers
    /// the hero or, in a fight, the one whose eyes the screen shows and the one whose turn it is ([`render::iso::hides`]; held a little
    /// longer once cut), with their neighbours in the same straight run of wall
    /// ([`render::iso::with_runs`]); inside a building also the near walls but for the inner walls
    /// of other rooms ([`Game::near_walls`]). Worked out once a frame, so the block, what stands on it and the
    /// status agree.
    fn block_cuts(&self, items: &[(Drawn, Vec2, render::iso::Footprint)]) -> Vec<bool> {
        let mut watched = Vec::new();
        if !self.on_title() {
            // (In a fight the one whose eyes the screen shows, `turns/eyes.rs`.)
            watched.push(if self.fight.is_some() { self.eyes_pos() } else { self.player().pos });
            // (A member walked alone: the walls before it are cut too, `walking.rs`.)
            if let Some(i) = self.walked().filter(|_| self.fight.is_none()) {
                watched.push(self.loaded.entities[i].body.pos);
            }
            if let Some(who) = self.fight.as_ref().and_then(|f| f.order.get(f.current)).map(|f| f.who).filter(|w| *w != who::Who::HERO) {
                watched.push(self.who_pos(who));
            }
        }
        // The blocks among the items: their index, key and footprint (a round room's sectors among
        // them, keyed by the room and the sector).
        let blocks: Vec<(usize, (u8, usize), Rect, f32)> = items
            .iter()
            .enumerate()
            .filter_map(|(k, (drawn, _, print))| {
                let key = match *drawn {
                    Drawn::Decor(i) => (0u8, i),
                    Drawn::Entity(i) => (1u8, i),
                    Drawn::Sector(i, s) => {
                        let (p, ..) = self.room_of(i)?;
                        return Some((k, (2u8, (i << 10) | s), print.rect, p.building.as_ref().map_or(0.0, |b| b.height)));
                    }
                    _ => return None,
                };
                let (p, _, facing, feet) = self.drawn_prop(*drawn).filter(|(p, ..)| p.block > 0.0)?;
                let [w, h] = p.hitbox_facing(facing);
                Some((k, key, Rect::new(feet.x - w / 2.0, feet.y - h, w, h), p.block))
            })
            .collect();
        let mut held = self.view.walls_cut.borrow_mut();
        if held.0 != self.loaded.map.name {
            *held = (self.loaded.map.name.clone(), Default::default());
        }
        let bare: Vec<bool> = blocks.iter().map(|(_, key, r, height)| watched.iter().any(|feet| render::iso::hides(*r, *height, *feet, held.1.contains(key)))).collect();
        held.1 = blocks.iter().zip(&bare).filter(|(_, cut)| **cut).map(|((_, key, ..), _)| *key).collect();
        let rects: Vec<Rect> = blocks.iter().map(|b| b.2).collect();
        let may: Vec<bool> = rects.iter().map(|r| watched.iter().any(|feet| render::iso::in_front(*r, *feet))).collect();
        // (A round room's sectors don't run straight: their neighbours round the ring go down
        // with them instead, below.)
        let sector = |b: &(usize, (u8, usize), Rect, f32)| b.1 .0 == 2;
        let straight: Vec<bool> = blocks.iter().zip(&may).map(|(b, m)| *m && !sector(b)).collect();
        let mut cuts = vec![false; items.len()];
        for ((k, ..), cut) in blocks.iter().zip(render::iso::with_runs(&rects, &bare, &straight, render::iso::RUN)) {
            cuts[*k] = cut;
        }
        // Inside a building the near walls are low, but for the inner walls of other rooms.
        let walls: Vec<(Rect, bool, f32)> = blocks.iter().map(|(k, key, r, height)| (*r, key.0 != 2 && self.drawn_prop(items[*k].0).is_some_and(|(p, ..)| crate::rooms::is_wall(p)), *height)).collect();
        for ((k, ..), near) in blocks.iter().zip(self.near_walls(&walls)) {
            cuts[*k] |= near;
        }
        // A door that is the way out stands whole in its low wall, to be seen and clicked.
        for (k, _, r, _) in &blocks {
            if self.drawn_prop(items[*k].0).is_some_and(|(p, ..)| self.exit_door_at(p, *r)) {
                cuts[*k] = false;
            }
        }
        // The wall pieces standing whole inside a building: a click on their faces lands at their foot.
        *self.view.walls_standing.borrow_mut() = if self.indoors() { blocks.iter().zip(&walls).filter(|((k, ..), (_, wall, _))| *wall && !cuts[*k]).map(|(_, (r, _, h))| (*r, *h)).collect() } else { Vec::new() };
        let at: std::collections::HashMap<(u8, usize), usize> = blocks.iter().enumerate().filter(|(_, b)| sector(b)).map(|(j, b)| (b.1, j)).collect();
        for b in blocks.iter().zip(&bare).filter(|(b, cut)| sector(b) && **cut).map(|(b, _)| b) {
            let (room, s) = (b.1 .1 >> 10, b.1 .1 & 1023);
            let count = self.room_of(room).map_or(0, |(_, placed, _)| crate::building::room_sectors(placed.hitbox).len() - 1);
            for step in 1..=render::iso::RUN.min(count / 2) {
                for n in [(s + step) % count.max(1), (s + count - step) % count.max(1)] {
                    if let Some(&o) = at.get(&(2u8, (room << 10) | n)).filter(|&&o| may[o]) {
                        cuts[blocks[o].0] = true;
                    }
                }
            }
        }
        cuts
    }

    /// The prop drawn as `drawn` (a decoration or a placed prop), with its state, facing and feet.
    fn drawn_prop(&self, drawn: Drawn) -> Option<(&crate::defs::PropDef, usize, Facing, Vec2)> {
        match drawn {
            Drawn::Decor(i) => {
                let d = &self.loaded.map.decor[i];
                let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id))?;
                Some((p, d.state_index(), if p.turns() { d.facing() } else { Facing::Down }, vec2(d.x as f32, d.y as f32)))
            }
            Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => {
                let e = &self.loaded.entities[i];
                Some((self.project.db.prop(&e.def)?, e.state, e.body.facing, e.body.pos))
            }
            _ => None,
        }
    }

    /// What each of `items` stands on ([`Support`]): a prop that isn't solid whose 3D model is in
    /// the air (wares on a counter's top, on a stall; a window on a wall) stands on the block or
    /// the 3D prop on the ground whose footprint holds the middle of its own (where its model
    /// stands), and follows it: drawn on the stub while a block is cut down, as see-through as a
    /// prop that fades. One whose model reaches below its block's top ([`Support::face`]: a window
    /// on a wall piece, its hitbox's middle inside the piece whichever way it is turned) lies on
    /// the block's face, not on its top, and goes with it while it is cut.
    fn supports(&self, items: &[(Drawn, Vec2, render::iso::Footprint)]) -> Vec<Option<Support>> {
        let models = &self.assets.models;
        let mut on = vec![None; items.len()];
        // (Its index, the middle of its hitbox, how high its model's lowest point is.)
        let raised: Vec<(usize, Vec2, f32)> = items
            .iter()
            .enumerate()
            .filter_map(|(k, (drawn, _, _))| {
                let (p, state, facing, feet) = self.drawn_prop(*drawn)?;
                let model = self.assets.model_here(p, state, feet);
                (p.block <= 0.0 && !p.flat && !p.state_look(state).1 && models.in_the_air(&model)).then(|| (k, feet - vec2(0.0, p.hitbox_facing(facing)[1] / 2.0), models.lowest(&model).unwrap_or(0.0)))
            })
            .collect();
        if raised.is_empty() {
            return on;
        }
        for (s, (drawn, _, _)) in items.iter().enumerate() {
            let Some((p, state, facing, feet)) = self.drawn_prop(*drawn) else { continue };
            let model = self.assets.model_here(p, state, feet);
            if !(p.block > 0.0 || (models.has(&model) && models.ground_rect(&model, facing).is_some())) {
                continue;
            }
            let [w, h] = p.hitbox_facing(facing);
            let r = Rect::new(feet.x - w / 2.0, feet.y - h, w, h);
            for &(k, mid, lowest) in &raised {
                if on[k].is_none() && k != s && r.contains(mid) {
                    on[k] = Some(Support { under: s, face: p.block > 0.0 && lowest < p.block - ON_TOP_SLACK });                }
            }
        }
        on
    }

    /// Draws decoration `i`; false when nothing could be drawn (a model not loaded yet).
    fn draw_decor(&self, i: usize) -> bool {
        let m = &self.loaded.map;
        let d = &m.decor[i];
        let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)) else { return false };
        let tint = Color { a: self.view.cover_alpha.get(), ..WHITE };
        let feet = self.assets.hung_feet(m, &self.project.db, p, d.state_index(), d.facing(), vec2(d.x as f32, d.y as f32));
        self.assets.draw_prop(&self.project.db, p, d.state_index(), d.facing(), d.angle_for(p), feet, d.flip, tint)
    }

    /// Draws decoration `i` as it stands in the world: [`Game::draw_decor`], a building with its
    /// windows lit from inside at night (not in the map's pictures: the light pass lights them).
    fn draw_decor_lit(&self, i: usize) {
        if !self.draw_decor(i) {
            return;
        }
        let m = &self.loaded.map;
        let d = &m.decor[i];
        if let Some(p) = m.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id)).filter(|p| p.building.is_some()) {
            self.assets.draw_lit_windows(p, d.facing(), vec2(d.x as f32, d.y as f32), d.flip, self.windows_strength(lights::WindowsOf::Decor(i)), self.view.cover_alpha.get());
        }
    }

    /// The isometric view of the world: follows the player, its middle kept over the map
    /// (`render::iso`).
    pub(super) fn view(&self) -> render::iso::View {
        if let Some((v, at)) = self.view.iso.get() {
            return v.rescaled(at / ui_scale());
        }
        let ts = self.ts();
        let m = &self.loaded.map;
        if let Some((center, scale)) = self.photo_view() {
            // Photo mode: wherever the player moved it, at its zoom.
            return render::iso::View::new(center, scale);
        }
        let (mut focus, zoom) = self.camera_focus();
        let scale = self.view_scale() * zoom;
        if self.on_title() && self.title_drifts() {
            // The title screen slowly drifts over its map.
            let t = get_time() as f32;
            focus += vec2((t * 0.07).sin() * 12.0 * ts, (t * 0.05).cos() * 6.0 * ts);
        }
        let (mw, mh) = (m.width as f32 * ts, m.height as f32 * ts);
        let focus = vec2(focus.x.clamp(0.0, mw.max(0.0)), focus.y.clamp(0.0, mh.max(0.0)));
        render::iso::View::new(focus + self.shake_offset(), scale)
    }

    /// The camera of everything lying on the ground (the painted ground, flat decorations, the
    /// fight grid); `world_to_screen` / `screen_to_world` of it are those of the view.
    pub(super) fn camera(&self) -> Camera2D {
        self.view().ground()
    }

    /// Runs `f` with the camera of something standing at `feet` (drawn upright: see
    /// `render::iso`; on a deck, on its top), then goes back to the ground camera.
    pub(super) fn upright<R>(&self, feet: Vec2, f: impl FnOnce() -> R) -> R {
        self.upright_from(feet, self.deck_height(feet) - self.sunk_at(feet), f)
    }

    /// [`Self::upright`] with its feet `h` world pixels up (a deck's top; below 0 a chasm's floor).
    fn upright_from<R>(&self, feet: Vec2, h: f32, f: impl FnOnce() -> R) -> R {
        let v = self.view();
        let cam = v.upright(feet);
        set_camera(&if h != 0.0 { Camera2D { target: cam.target + vec2(0.0, h * render::iso::HEIGHT), ..cam } } else { cam });
        let r = f();
        set_camera(&v.ground());
        r
    }

    /// Screen position of the center of a tile (used by automated play-throughs): on a deck, where
    /// its top shows it.
    pub fn tile_to_screen(&self, tx: f32, ty: f32) -> Vec2 {
        let ts = self.ts();
        let p = vec2((tx + 0.5) * ts, (ty + 0.5) * ts);
        self.camera().world_to_screen(p) - vec2(0.0, self.deck_px(p))
    }

    pub fn draw(&mut self) {
        let _in = self.put_in_place();
        // (A frame nobody would see (`gfx::set_unseen`, the play tests) is one when a save's thumbnail or a photo is
        // taken of it.)
        if self.saving.thumb_request.is_some() || self.photo_taken_now() {
            gfx::set_unseen(false);
        }
        // The world is drawn in the screen's own points (its passes' pictures at the screen's
        // resolution), the HUD and the windows after it at the interface's size.
        set_ui_scale(1.0);
        let full = self.full_window_open();
        self.ui.hold_toasts(full);
        self.view.light_here.set(None);
        // (The HUD's parts say again where they are as they are drawn; so do the scrolling texts.)
        *self.hud.seen.borrow_mut() = std::mem::take(&mut *self.hud.parts.borrow_mut());
        self.windows.scrolls.begin_frame();
        // The view of this frame (kept until the next one: mouse picking and autoplay clicks
        // between frames see what is on the screen).
        self.view.iso.set(None);
        self.view.iso.set(Some((self.view(), ui_scale())));
        self.assets.models.begin_frame();
        // The game's figures are drawn live, in the world and its windows; under the black of a
        // map change's fade-in the first poses of a map's figures are spread over its frames.
        self.assets.models.set_live(true);
        self.assets.models.set_covered(self.fade_cover() >= COVERED);
        // (Renders into a texture: before any camera is set.)
        let t = crate::perf::span("draw_minimap_picture");
        self.prepare_minimap();
        drop(t);
        // Options › Accessibility: text size and high contrast, for everything drawn below.
        self.ui.text_scale = self.settings.text_scale();
        ui::set_contrast(self.settings.high_contrast);
        ui::set_text_scale(self.settings.text_scale());
        let ts = self.ts();
        let m = &self.loaded.map;
        let bg = m.background;
        clear_background(Color::from_rgba(bg[0], bg[1], bg[2], 255));

        let cam = self.camera();
        set_camera(&cam);
        let view = render::camera_view(&cam);

        let t = crate::perf::span("draw_ground");
        // Parallax layers behind the map (seen where nothing is painted and past its edge).
        render::parallax::draw(&self.assets, &m.parallax, false, view, get_time() as f32);
        // The painted ground is part of the scene, with what lies on it (drawn from here until the
        // scene is collected: `render::scene3d::flats_begin`).
        render::scene3d::ground(self.painters.ground.scene_ground(m, &self.project.db, &self.assets, view));
        render::scene3d::flats_begin();
        self.draw_decor_layer(crate::decor::DecorLayer::Flat, view);
        drop(t);
        // The map's border fades into the background (the isometric diamond's edge).
        render::iso::border_fade(m.width as f32 * ts, m.height as f32 * ts, ts, Color::from_rgba(bg[0], bg[1], bg[2], 255));
        // Fish shadows mark the fishing spots' water.
        let now = get_time() as f32;
        for z in m.zones.iter().filter(|z| matches!(z.kind, ZoneKind::FishingSpot { .. })) {
            let r = Rect::new(z.x as f32 * ts, z.y as f32 * ts, z.w as f32 * ts, z.h as f32 * ts);
            if r.overlaps(&view) {
                render::fish::draw_shadows(r, z.shape == crate::map::ZoneShape::Round, z.uid, now, ts);
            }
        }

        // Everything standing, in depth order (`render::iso::order`: by the feet, buildings and
        // other big footprints box to box), each drawn upright where its feet are; what flies
        // (arrows, flying spell sprites) by the ground under it, so a tree crown or a character in
        // front hides it. Flat props lie under everyone, with the Flat decorations.
        let iv = self.view();
        let big = ts * 1.25;
        let footprint = |feet: Vec2, hitbox: Option<[f32; 2]>| match hitbox {
            Some([w, h]) if w >= big || h >= big => render::iso::Footprint::at_feet(feet, w, h),
            _ => render::iso::Footprint::at_feet(feet, 0.0, 0.0),
        };
        // (Blocks are boxes whatever their size: a wall piece is ordered by its whole tile.)
        let block_print = |feet: Vec2, hitbox: [f32; 2]| render::iso::Footprint::at_feet(feet, hitbox[0], hitbox[1]);
        self.view.blocks_drawn.set((0, 0));
        // (Tall things reach far up the screen: look a few tiles beyond the ground in view.)
        let near = Rect::new(view.x - 6.0 * ts, view.y - 6.0 * ts, view.w + 8.0 * ts, view.h + 8.0 * ts);
        let t = crate::perf::span("draw_collect");
        let mut flats: Vec<(f32, usize)> = Vec::new();
        // (What, where its upright camera stands, its footprint.)
        let mut items: Vec<(Drawn, Vec2, render::iso::Footprint)> = Vec::new();
        // (A defeated character's body too, while it is drawn: `bodies.rs`.)
        for (i, e) in self.loaded.entities.iter().enumerate().filter(|(_, e)| e.active || e.lying.fall.is_some() || self.held_figure(e)) {
            let p = e.body.pos;
            // (Nor who is inside a creature: `swallow.rs`.)
            if !near.contains(p) || crate::srd::conditions::swallowed_by(self.effects_of(e)).is_some() {
                continue;
            }
            if e.flat {
                flats.push((p.y, i));
                continue;
            }
            // (The pointer asks the same: what is drawn in front is what it finds.)
            items.push((Drawn::Entity(i), p, self.entity_print(i)));
        }
        if (!self.photo.hide_player || !self.photo_on()) && crate::srd::conditions::swallowed_by(&self.world.hero.effects).is_none() {
            let p = self.player().pos;
            items.push((Drawn::Player, p, footprint(vec2(p.x, self.player_sort_y()), None)));
        }
        // (What flies: in depth order by the ground point under it.)
        for (k, p) in self.effects.projectiles.iter().enumerate() {
            let g = p.ground_point();
            items.push((Drawn::Projectile(k), g, footprint(g, None)));
        }
        for (k, g) in self.flying_fx() {
            items.push((Drawn::Fly(k), g, footprint(g, None)));
        }
        // Decorations sorted with everyone (those near the screen); flat ones lie on the ground.
        let dm = &self.loaded.map;
        for i in self.loaded.decor_index.near(near.x, near.y, near.w, near.h, crate::decor::REACH) {
            let d = &dm.decor[i as usize];
            if d.layer != crate::decor::DecorLayer::Sorted || self.decor_flat(i as usize) {
                continue;
            }
            let feet = vec2(d.x as f32, d.y as f32);
            let prop = dm.decor_defs.get(d.def as usize).and_then(|id| self.project.db.prop(id));
            let hitbox = prop.map(|p| if p.turns() { p.hitbox_facing(d.facing()) } else { p.hitbox });
            let print = match (prop, hitbox) {
                (Some(p), Some(hb)) if p.block > 0.0 => block_print(feet, hb),
                // (A building placed mirrored is boxed as it is drawn: width and depth swapped about its middle.)
                (Some(p), Some(_)) if d.flip && p.building.is_some() && self.loaded.decor_looks.get(d.def as usize).is_some() => {
                    let r = self.loaded.decor_looks[d.def as usize].rect_at(d);
                    footprint(vec2(r.0 + r.2 / 2.0, r.1 + r.3), Some([r.2, r.3]))
                }
                _ => footprint(feet, hitbox),
            };
            // (A round room stands as its sectors, each in the order by its own piece of wall.)
            if let Some(sectors) = self.room_sectors(i as usize) {
                for (k, r) in sectors.into_iter().enumerate() {
                    let at = vec2(r.center().x, r.bottom());
                    items.push((Drawn::Sector(i as usize, k), at, render::iso::Footprint::at_feet(at, r.w, r.h)));
                }
                continue;
            }
            // (A roof alone covers what stands under it.)
            let print = print.raised(prop.map_or(0.0, |p| p.raised_by()));
            items.push((Drawn::Decor(i as usize), feet, print));
        }
        drop(t);
        let t = crate::perf::span("draw_flat");
        flats.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in flats {
            self.draw_entity(i, get_time() as f32);
        }
        drop(t);
        let t = crate::perf::span("draw_shadows");
        // (Inside a building no sun casts: the patches under what stands keep their strength.)
        render::scene3d::set_indoors(self.indoors());
        // Soft shadows under the figures, on the ground under everything standing (in three
        // dimensions with the sun's shadows the figures cast their own, and these stay faint).
        set_camera(&self.camera());
        let share = render::scene3d::contact_share();
        for (drawn, _, _) in items.iter() {
            let (pos, hitbox) = match *drawn {
                Drawn::Player if !self.on_title() => (self.player().pos, self.player().hitbox),
                Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Character => (self.loaded.entities[i].body.pos, self.loaded.entities[i].body.hitbox),
                _ => continue,
            };
            // (On a deck its shadow would lie on the water under it: the sun's falls on the deck.)
            if self.deck_height(pos) > 0.0 {
                continue;
            }
            // (A body fading away takes its shadow with it.)
            let alpha = if let Drawn::Entity(i) = *drawn { self.body_shadow(&self.loaded.entities[i]) } else { 1.0 };
            render::iso::blob_shadow(pos - vec2(0.0, hitbox.y * 0.45), hitbox.x.max(ts * 0.5) * 0.85, FIGURE_SHADOW * alpha * share);
        }
        // The ground shadows of props: under 3D ones and blocks a soft patch where they stand (not
        // under those that cast no shadow, `PropDef::shadow`), under everything standing.
        let db = &self.project.db;
        let prop_of = |drawn: &Drawn| -> Option<(&crate::defs::PropDef, usize, Facing, f32, bool)> {
            match *drawn {
                Drawn::Decor(i) => {
                    let d = &self.loaded.map.decor[i];
                    let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id))?;
                    Some((p, d.state_index(), d.facing(), d.angle_for(p), d.flip))
                }
                Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => {
                    let e = &self.loaded.entities[i];
                    Some((db.prop(&e.def)?, e.state, e.body.facing, e.body.turned, false))
                }
                _ => None,
            }
        };
        for (drawn, feet, _) in &items {
            // (Not under what stands on a deck: it would lie on the ground under the deck.)
            if self.drawn_lift(*drawn, *feet) > 0.0 {
                continue;
            }
            if let Some((p, state, facing, angle, _)) = prop_of(drawn) {
                self.assets.draw_prop_contact(p, state, facing, angle, *feet, 1.0);
            }
            // (Items on the ground drawn from their 3D models too.)
            if let Drawn::Entity(i) = *drawn {
                let e = &self.loaded.entities[i];
                if let Some(d) = (e.kind == EntityKind::Item && !self.pile_waits(e.uid)).then(|| db.item(&e.def)).flatten() {
                    self.assets.draw_item_contact(db, d, e.body.facing, *feet, 1.0);
                }
            }
        }
        drop(t);
        let t = crate::perf::span("draw_sort");
        let prints: Vec<render::iso::Footprint> = items.iter().map(|it| it.2).collect();
        // What stands on something is drawn right after it (a window whose feet are its wall
        // piece's: by their footprints alone either may come first).
        let on = self.supports(&items);
        let order = render::iso::after_holders(&render::iso::order(&prints, 0.5), &on.iter().map(|s| s.map(|s| s.under)).collect::<Vec<_>>());
        drop(t);
        let t = crate::perf::span("draw_cover");
        let covered = self.update_cover(&items, &iv);
        // What stands on something follows it: on the stub of a block cut down in front of the
        // hero (drawn that much lower), as see-through as a prop fading over them. What lies on a
        // block's face goes with it instead: not drawn while it is cut.
        let cuts = self.block_cuts(&items);
        let mut on_top = Vec::new();
        let mut gone = Vec::new();
        let follow: Vec<Option<(f32, f32)>> = (0..items.len())
            .map(|k| {
                let Some(Support { under: s, face }) = on[k] else { return Some((covered[k], 0.0)) };
                let below = self.drawn_prop(items[s].0);
                let cut = below.is_some_and(|(p, ..)| p.block > 0.0) && cuts[s];
                let drop = below.filter(|_| cut && !face).map_or(0.0, |(p, ..)| p.block - p.block.min(render::iso::STUB));
                let alpha = covered[k].min(covered[s]);
                if cut || alpha < 1.0 {
                    let (what, under) = (self.drawn_prop(items[k].0).map_or("?", |(p, ..)| p.id.as_str()), below.map_or("?", |(p, ..)| p.id.as_str()));
                    let at = self.tile_of(items[k].1);
                    let how = if cut && face { "hidden".to_string() } else if cut { "stub".to_string() } else { format!("{alpha:.2}") };
                    on_top.push(format!("{what}@{},{}>{under}:{how}", at.0, at.1));
                }
                if cut && face {
                    if let Drawn::Entity(i) = items[k].0 {
                        gone.push(i);
                    }
                    return None;
                }
                Some((alpha, drop * render::iso::HEIGHT))
            })
            .collect();
        *self.view.on_top.borrow_mut() = on_top;
        *self.view.gone_with_walls.borrow_mut() = gone;
        drop(t);
        let standing = crate::perf::span("draw_standing");
        let t = get_time() as f32;
        // What stands is collected and drawn as a scene, with what is drawn flat among it (the
        // poses' material: a figure in a bed; the hit flash).
        render::scene3d::flats_end();
        let premul = self.assets.models.premultiplied_material();
        let mut kept = vec![(&premul, gfx::scene::Look::Premultiplied)];
        if let Some(white) = self.white_material() {
            kept.push((white, gfx::scene::Look::Silhouette));
        }
        render::scene3d::begin(iv, &kept);
        // What the pointer is on (or a fight's cursor) is outlined by the scene.
        let outline_now = self.outline_target();
        for k in order {
            let (drawn, anchor, _) = items[k];
            let Some((alpha, drop)) = follow[k] else { continue };
            let base = iv.upright(anchor);
            let base = if drop > 0.0 { Camera2D { target: base.target - vec2(0.0, drop), ..base } } else { base };
            set_camera(&base);
            render::scene3d::set_anchor(anchor);
            // On a pier's deck, a bridge: drawn standing on its top.
            render::scene3d::raise(self.drawn_lift(drawn, anchor));
            if let Some((_, kind)) = outline_now.filter(|(who, _)| match drawn {
                Drawn::Entity(i) => *who == Some(i),
                Drawn::Player => who.is_none(),
                _ => false,
            }) {
                render::scene3d::outline(skin::outline(kind));
            }
            if prop_of(&drawn).is_some_and(|(p, ..)| !p.shadow) {
                render::scene3d::casts_no_shadow();
            }
            self.view.cover_alpha.set(alpha);
            let idx = match drawn {
                Drawn::Projectile(k) => {
                    self.draw_projectile(k);
                    continue;
                }
                Drawn::Fly(k) => {
                    self.draw_one_fx(k);
                    continue;
                }
                Drawn::Sector(i, s) => {
                    self.draw_sector(i, s, cuts[k]);
                    continue;
                }
                Drawn::Decor(i) => {
                    let (m, db) = (&self.loaded.map, &self.project.db);
                    let d = &m.decor[i];
                    match m.decor_defs.get(d.def as usize).and_then(|id| db.prop(id)).filter(|p| p.block > 0.0) {
                        Some(p) => {
                            let facing = if p.turns() { d.facing() } else { Facing::Down };
                            self.draw_block(p, d.state_index(), facing, vec2(d.x as f32, d.y as f32), WHITE, cuts[k]);
                            set_camera(&base);
                        }
                        None => self.draw_decor_lit(i),
                    }
                    continue;
                }
                Drawn::Player => None,
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    if let Some(p) = (e.kind == EntityKind::Prop).then(|| self.project.db.prop(&e.def)).flatten().filter(|p| p.block > 0.0) {
                        self.draw_block(p, e.state, e.body.facing, e.body.pos, WHITE, cuts[k]);
                        set_camera(&base);
                        continue;
                    }
                    Some(i)
                }
            };
            // A walker jumping on a move route: drawn higher (the camera shifted for it alone).
            let hop = self.route_hop(idx.map_or(crate::character::Who::HERO, |i| self.loaded.entities[i].who()));
            if hop > 0.0 {
                set_camera(&Camera2D { target: base.target + vec2(0.0, hop), ..base });
            }
            match idx {
                None if self.on_title() => {}
                None => {
                    // Blink while invulnerable after being hit (not falling, nor while a menu holds
                    // the world: it would hold the hero unseen).
                    if self.combat.ran && self.loaded.entities.hero.fighter.invuln > 0.0 && (self.loaded.entities.hero.fighter.invuln * 12.0) as i32 % 2 == 0 && self.loaded.entities.hero.lying.fall.is_none() {
                        continue;
                    }
                    // (The hero's cloth swings on from frame to frame.)
                    let _who = render::sway::owner(PLAYER_SWAY);
                    let anim = self.player_anim();
                    let mut tint = Self::effect_tint(&self.world.hero.effects).unwrap_or(WHITE);
                    tint.a *= Self::effect_alpha(&self.world.hero.effects);
                    let gear = self.player_gear();
                    // Fallen: its `die` clip, else (prone or unconscious) on its side; defeated
                    // without the clip it stands as before.
                    let lying = !self.world.hero.effects.is_empty() && crate::srd::conditions::rules(&self.world.hero.effects).lying;
                    // (Held standing until the blow that fells the hero lands: `shown.rs`; prone, they keep hold of what is in their hands.)
                    let holds = self.game_over.is_none() && bodies::holds_lying(&self.world.hero.effects, self.hp());
                    let held = self.held(who::Who::HERO);
                    // (Standing up again: the fall played back, `bodies.rs`.)
                    let fallen = |a: &crate::defs::Appearance| !held && self.player_fall_t().is_some_and(|t| self.draw_fallen(a, gear.clone(), holds, self.player().facing, t, self.player().pos, tint, lying));
                    let drawn = self.draw_seated_player(tint) || self.player_appearance().is_some_and(|a| fallen(&a)) || self.player_appearance().is_some_and(|a| self.draw_character_turned(&a, &gear, (self.player().facing, anim), self.walk_turn(self.player(), anim), self.player().pos, tint));
                    if !drawn {
                        let r = self.player().rect();
                        draw_rectangle(r.x, r.y - ts * 0.5, r.w, r.h + ts * 0.5, YELLOW);
                    }
                    // Just hit in a fight: the white flash over the hero, as over a character; an animation's flash: the
                    // hero shines in its colour.
                    let hit = (self.loaded.entities.hero.fighter.flash > 0.0 && self.loaded.entities.hero.lying.fall.is_none()).then(|| Color::new(1.0, 1.0, 1.0, (self.loaded.entities.hero.fighter.flash / juice::HIT_FLASH).min(1.0) * 0.85));
                    if let Some(c) = hit.or_else(|| self.tint_flash_of(crate::character::Who::HERO)).filter(|_| drawn) {
                        self.draw_white(|| {
                            if let Some(a) = self.player_appearance() {
                                self.draw_character_turned(&a, &gear, (self.player().facing, anim), self.walk_turn(self.player(), anim), self.player().pos, c);
                            }
                        });
                    }
                }
                Some(i) => {
                    let _who = render::sway::owner(self.loaded.entities[i].uid as u64);
                    self.draw_entity(i, t)
                }
            }
        }

        // Darkness (map, time of day, cut-scene dimming), then the weather's tint on top.
        let mut dark = self.scene_ambient(render::lighting::ambient(self.loaded.map.lighting, self.world.clock.hour));
        // Darkvision sees dark places as dim ones (not during a cut-scene's dimming): that of the one whose eyes the
        // screen shows (`turns/eyes.rs`: the one walked, in a fight the one of the party whose turn it is).
        if !self.scene_dimmed() {
            dark = dark.map(|c| self.as_seen(c));
        }
        let scene_light = self.weather_ambient(dark);
        // (The light map lies over what is drawn before it: the marks of a move and the ring of whose turn it is come after it then.)
        let dimmed = scene_light.is_some();
        // Lights show only where it is dark: weather alone (by day) just tints the scene.
        let lights = if scene_light.is_some() && dark.is_some() { self.lights() } else { Vec::new() };
        // Inside a building: the daylight through the windows and the rooms it fills, and the
        // nearest lights that cast (`render::interior`).
        let inside = self.indoors().then(|| self.indoor_light());
        if render::scene3d::capturing() {
            // (The lamps light the scene's surfaces from their sides: `scene3d::lamps`; inside, over
            // the light of the hero's room.)
            if let Some(ambient) = scene_light {
                let base = match (&inside, self.scene_dimmed()) {
                    (Some(i), false) => self.as_seen(i.fill),
                    _ => ambient,
                };
                render::scene3d::lamps(base, &lights, ts, get_time());
            }
            if let Some(i) = &inside {
                let casters = if render::scene3d::casts() && !self.on_title() { render::interior::casters(self.eyes_pos(), &self.standing_lamps(), &self.windows(), &i.patches, self.world.clock.hour) } else { Vec::new() };
                render::scene3d::indoor(i.patches.clone(), casters);
            }
            let mut sky = render::scene3d::Sky::of(self.loaded.map.lighting, self.world.clock.hour, self.project.config.shadow_softness);
            // (Rings on the water where it rains.)
            let w = self.weather();
            if w.active() && w.kind == crate::map::WeatherKind::Rain && sky.outdoor {
                sky.rain = w.intensity;
            }
            sky.wind = self.wind();
            render::scene3d::finish(&self.assets, sky);
        }
        drop(standing);
        let t = crate::perf::span("draw_overlays");
        self.view.cover_alpha.set(1.0);
        set_camera(&cam);
        // (Its parts timed one by one: `RUSTPG_PERF`'s `overlay_*`.)
        let part = crate::perf::span("overlay_combat");
        self.draw_areas();
        self.draw_detected();
        self.draw_fight_world(dimmed);
        if !dimmed {
            self.draw_move_marks();
        }
        // (Over the fight's tinted squares: the bars and badges over the heads stay clear.)
        self.draw_combat_world();
        drop(part);
        let part = crate::perf::span("overlay_emotes");
        self.draw_emotes();
        drop(part);
        let part = crate::perf::span("overlay_activities");
        self.draw_gather();
        self.draw_activities();
        drop(part);
        let part = crate::perf::span("overlay_fx");
        self.draw_fx();
        self.draw_animations();
        drop(part);
        if !self.on_title() {
            let part = crate::perf::span("overlay_mouse");
            if !dimmed {
                self.draw_mouse_world();
            }
            self.draw_traps();
            drop(part);
        }

        let part = crate::perf::span("overlay_decor");
        self.draw_decor_layer(crate::decor::DecorLayer::Above, view);
        drop(part);
        // Parallax layers over the map (cloud shadows, mist), lit like the rest of the scene.
        let part = crate::perf::span("overlay_parallax");
        render::parallax::draw(&self.assets, &m.parallax, true, view, get_time() as f32);
        drop(part);

        drop(t);
        let t = crate::perf::span("draw_lights");
        if let Some(ambient) = scene_light {
            let panes = if dark.is_some() { self.window_panes() } else { Vec::new() };
            let (fills, patches) = inside.as_ref().map_or((&[][..], &[][..]), |i| (&i.fills[..], &i.patches[..]));
            self.painters.light.get_or_insert_with(render::lighting::LightPass::new).draw_indoors(&cam, ambient, fills, patches, &lights, &panes, ts, get_time());
            // The lamps' streaks on the water, after the light map: the night doesn't dim them.
            render::scene3d::draw_glow();
            set_camera(&cam);
            // The ring of whose turn it is, the marks of a move and the pointer's, after the light map: read in the dark as by day.
            self.draw_turn_ring();
            self.draw_move_marks();
            if !self.on_title() {
                self.draw_mouse_world();
            }
        }
        drop(t);
        let t = crate::perf::span("draw_weather");
        // Rain, snow, fog over the lit scene (and in save thumbnails).
        self.draw_weather(view, scene_light);
        drop(t);
        // `RUSTPG_PERF`: the world's deferred drawing goes to the card under a span of its own; the
        // grade's screen copy would send it otherwise and be charged for it. (Off, the copy sends
        // it as before: no frame does anything more.)
        if crate::perf::on() {
            let _t = crate::perf::span("draw_submit");
            gfx::flush();
        }
        // The colour grade and the vignette over the world (saves' thumbnails and photos too).
        let t = crate::perf::span("draw_grade");
        self.painters.grade.apply();
        set_camera(&cam);
        drop(t);
        // A save's thumbnail: the world as it is now, before overlays, HUD and menus.
        self.capture_thumbnail();
        if self.photo_on() {
            // Photo mode: the picture is the world alone; only the hint bar goes over it.
            self.capture_photo();
            self.interface_on();
            set_default_camera();
            self.draw_screens(Layer::Photo..=Layer::Console);
            return;
        }

        if self.debug {
            self.draw_debug(view);
        }
        self.draw_overlays(view);

        // The outline round what the pointer is on, over the finished world (the night and the
        // grade don't dim it; not in a save's picture nor a photo), in the scene's own pixels.
        set_default_camera();
        render::scene3d::draw_outline();
        if !self.on_title() {
            self.draw_door_outline();
        }
        self.interface_on();
        set_default_camera();
        let _hud = crate::perf::span("draw_hud");
        if !self.on_title() {
            self.draw_overlay_labels();
            self.draw_lock_popup();
            self.draw_barks(&cam);
            self.draw_quest_markers(&cam);
            self.draw_offer_marks(&cam);
            self.draw_damage_numbers(&cam);
        }
        // Picture layers: above the map, below the HUD (and under fades); the screen tint over
        // both, then a flash and the fade cover.
        self.draw_pictures(&cam);
        self.draw_screen_tint();
        self.draw_screen_cover();
        let alpha = self.fade_cover();
        // (The HUD goes under a map change's black, fading out and in with it.)
        let under = self.hud_under_fade();
        if under {
            self.draw_hud_layer();
        }
        if alpha > 0.0 {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0., 0., 0., alpha));
            self.draw_loading_sign(alpha);
        }
        self.draw_hurt_flash();
        self.draw_blinded();
        if !self.on_title() {
            if !under {
                self.draw_hud_layer();
            }
            self.draw_fight_hud(&cam);
            self.draw_screens(Layer::Journey..=Layer::Choice);
            self.draw_aim_cursor();
        }
        self.draw_cutscene_bars();
        self.draw_fps();
        self.draw_image(false);
        // (Over a picture an event waits for and the dark of a night's sleep, for those who read what is heard.)
        let captions_last = self.layer_open(Layer::Picture..=Layer::Scene);
        if !captions_last {
            self.draw_captions();
        }
        // (One stack at the top middle: shown timers, "Achievement unlocked", then the toasts.)
        for r in self.ui.draw_toasts(self.toasts_top()) {
            self.hud_part(r);
        }
        // (Over the toasts: a level-up's "Level 5!" would cover its title.)
        if !self.on_title() {
            self.draw_screens(Layer::LevelUp..=Layer::LevelUp);
        }
        self.draw_game_over();
        self.draw_screens(Layer::Front..=Layer::Scene);
        if captions_last {
            self.draw_captions();
        }
        self.draw_achievement_toasts();
        self.draw_screens(Layer::Console..=Layer::Console);
        if self.debug {
            let p = self.player().pos / ts;
            draw_text(
                format!("{}  tile {:.0},{:.0}  fps {}", self.loaded.map.name, p.x.floor(), p.y.floor(), get_fps()),
                8.0,
                screen_height() - 8.0,
                20.0,
                WHITE,
            );
        }
    }

    /// The see-through cover: props and decorations in front of the hero, a companion or a
    /// hostile character near the hero, covering them as drawn, fade to [`COVER_ALPHA`] while they
    /// do and back afterwards; so do those hiding most of someone to talk to near the hero (a
    /// quest giver behind a market stall), buildings and the counter they keep aside. Returns each
    /// item's alpha this frame.
    fn update_cover(&self, items: &[(Drawn, Vec2, render::iso::Footprint)], iv: &render::iso::View) -> Vec<f32> {
        let ts = self.ts();
        let db = &self.project.db;
        let u = iv.upright_scale();
        let on_screen = |feet: Vec2, r: Rect| {
            let s = iv.to_screen(feet);
            Rect::new(s.x + (r.x - feet.x) * u, s.y + (r.y - feet.y) * u, r.w * u, r.h * u)
        };
        // Who must stay visible: their body on the screen (on a deck, that much higher).
        let body = |feet: Vec2| {
            let r = on_screen(feet, Rect::new(feet.x - ts * 0.3, feet.y - ts * 1.3, ts * 0.6, ts * 1.3));
            Rect { y: r.y - self.deck_px(feet), ..r }
        };
        // (Foes near the one walked: a member walked alone, else the hero.)
        let hero = self.walked_body().pos;
        let near = ts * 12.0;
        // (Whether each is falling or lying: then in three dimensions its pose's own box is asked.)
        let watched: Vec<(Rect, Vec2, bool)> = items
            .iter()
            .filter_map(|(drawn, at, _)| match *drawn {
                Drawn::Player if !self.on_title() => Some((body(*at), *at, self.loaded.entities.hero.lying.fall.is_some())),
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    // (A body falling near the hero too: its fall is seen through the trees.)
                    let falling = !e.active && e.lying.fall.is_some() && e.body.pos.distance(hero) < near;
                    let shown = e.kind == EntityKind::Character && (e.companion.is_some() || (e.hostile && self.hp_of(e) > 0 && e.body.pos.distance(hero) < near) || self.fighting(e.uid) || falling);
                    shown.then(|| (body(e.body.pos), e.body.pos, e.lying.fall.is_some()))
                }
                _ => None,
            })
            .collect();
        // What covers a figure is asked of what is drawn: its model's triangles or its picture's
        // pixels nearer the camera than the figure (the body above, as tall as it stands in the
        // world).
        let tall = ts * 1.3 / render::model::ELEVATION.to_radians().cos();
        // (A body falling or lying, as it was drawn last frame: someone in a bed is drawn on their back.)
        let bodies: Vec<render::scene3d::Body> = watched
            .iter()
            .map(|(_, at, fallen)| {
                let pose = render::scene3d::drawn_figure(*at).filter(|(_, lying)| *fallen || *lying).map(|(b, _)| b);
                render::scene3d::Body { pose, lift: self.deck_height(*at), ..render::scene3d::Body::standing(*at, ts * 0.6, tall) }
            })
            .collect();
        // Who else is there to talk to (whether they have something to say is asked last: `talker`).
        let quiet = self.on_title() || self.fight.is_some();
        let others: Vec<(usize, Rect, render::scene3d::Body)> = items
            .iter()
            .filter_map(|(drawn, ..)| match *drawn {
                Drawn::Entity(i) if !quiet => {
                    let e = &self.loaded.entities[i];
                    let there = e.active && e.kind == EntityKind::Character && e.companion.is_none() && !e.hostile && e.routine.npc_seat.is_none() && e.body.pos.distance(hero) < near;
                    there.then(|| (i, body(e.body.pos), render::scene3d::Body { lift: self.deck_height(e.body.pos), ..render::scene3d::Body::standing(e.body.pos, ts * 0.6, tall) }))
                }
                _ => None,
            })
            .collect();
        let key = |d: Drawn| match d {
            Drawn::Decor(i) => Some((0u8, i)),
            Drawn::Entity(i) if self.loaded.entities[i].kind == EntityKind::Prop => Some((1u8, i)),
            _ => None,
        };
        let mut want: std::collections::HashMap<(u8, usize), bool> = std::collections::HashMap::new();
        let mut for_talkers = self.view.cover_talkers.borrow_mut();
        for (drawn, _, _) in items {
            let Some(id) = key(*drawn) else { continue };
            let (prop, state, facing, angle, feet, flip) = match *drawn {
                Drawn::Decor(i) => {
                    let d = &self.loaded.map.decor[i];
                    let p = self.loaded.map.decor_defs.get(d.def as usize).and_then(|id| db.prop(id));
                    (p, d.state_index(), d.facing(), p.map_or(0.0, |p| d.angle_for(p)), vec2(d.x as f32, d.y as f32), d.flip)
                }
                Drawn::Entity(i) => {
                    let e = &self.loaded.entities[i];
                    (db.prop(&e.def), e.state, e.body.facing, e.body.turned, e.body.pos, false)
                }
                _ => continue,
            };
            // (Walls are cut down instead; flat things lie under everyone.)
            let Some(p) = prop.filter(|p| p.block <= 0.0 && !p.flat) else { continue };
            // (Where it is really drawn: a 3D prop reaches beyond its hitbox, over who stands
            // behind its front, e.g. a market stall's awning over the tiles behind its counter.)
            // (On a deck: drawn that much higher, so asked with the bodies that much lower.)
            let lift = self.drawn_lift(*drawn, feet);
            let r = on_screen(feet, self.assets.prop_drawn_rect(p, state, facing, angle, feet, flip, ts));
            let r = if lift > 0.0 { Rect { y: r.y - lift * render::iso::HEIGHT * u, ..r } } else { r };
            let lowered = |b: &render::scene3d::Body| render::scene3d::Body { lift: b.lift - lift, pose: b.pose.map(|(lo, hi)| (lo - Vec3::Y * lift, hi - Vec3::Y * lift)), ..*b };
            let covers = watched.iter().zip(&bodies).any(|((b, ..), body)| (body.pose.is_some() || r.overlaps(b)) && self.assets.prop_cover(p, state, facing, angle, feet, flip, &lowered(body)) > 0.15);
            let hides_talker = !covers
                && p.building.is_none()
                && others.iter().any(|(who, b, body)| {
                    r.overlaps(b)
                        && self.assets.prop_cover(p, state, facing, angle, feet, flip, &lowered(body)) > COVER_TALKER
                        && self.talker(*who)
                        && !(id.0 == 1 && self.counter_keeper(id.1, 2) == Some(*who))
                });
            if covers {
                for_talkers.remove(&id);
            } else if hides_talker {
                for_talkers.insert(id);
            }
            want.insert(id, covers || hides_talker);
        }
        let step = get_frame_time().min(0.1) / COVER_FADE;
        let mut cover = self.view.cover.borrow_mut();
        for (id, covers) in &want {
            let a = cover.get(id).copied().unwrap_or(1.0);
            let a = if *covers { (a - step).max(COVER_ALPHA) } else { (a + step).min(1.0) };
            if a < 1.0 {
                cover.insert(*id, a);
            } else {
                cover.remove(id);
            }
        }
        cover.retain(|id, _| want.contains_key(id));
        for_talkers.retain(|id| cover.contains_key(id));
        items.iter().map(|(drawn, _, _)| key(*drawn).and_then(|id| cover.get(&id).copied()).unwrap_or(1.0)).collect()
    }

    /// `cover=N[def@x,y|…]`: how many props and decorations are see-through now, and which
    /// (their definitions and tiles, sorted; nothing in brackets when none).
    pub(super) fn cover_status(&self) -> String {
        let on = self.view.on_top.borrow();
        let ts = self.ts();
        let mut faded: Vec<String> = self
            .view.cover
            .borrow()
            .keys()
            .filter_map(|&(kind, i)| {
                let (def, feet) = if kind == 0 {
                    let d = self.loaded.map.decor.get(i)?;
                    (self.loaded.map.decor_defs.get(d.def as usize)?.as_str(), vec2(d.x as f32, d.y as f32))
                } else {
                    let e = self.loaded.entities.get(i)?;
                    (e.def.as_str(), e.body.pos)
                };
                let (x, y) = crate::grid::feet_tile(feet, ts);
                Some(format!("{def}@{x},{y}"))
            })
            .collect();
        faded.sort();
        let named = if faded.is_empty() { String::new() } else { format!("[{}]", faded.join("|")) };
        format!("cover={}{named} on_top={}", faded.len(), if on.is_empty() { "-".to_string() } else { on.join("|") })
    }

    /// Where entity `e` is drawn: at its feet, but for a prop that hangs on a house's wall ([`render::Assets::hung_feet`]).
    pub(super) fn drawn_feet(&self, e: &super::RtEntity) -> Vec2 {
        match self.project.db.prop(&e.def).filter(|_| e.kind == EntityKind::Prop) {
            Some(p) => self.assets.hung_feet(&self.loaded.map, &self.project.db, p, e.state, e.body.facing, e.body.pos),
            None => e.body.pos,
        }
    }

    /// Draws entity `i` (its index of this frame).
    fn draw_entity(&self, i: usize, t: f32) {
        let ts = self.ts();
        let db = &self.project.db;
        let e = &self.loaded.entities[i];
        let effects = self.effects_of(e);
        let mut tint = Self::effect_tint(effects).unwrap_or(WHITE);
        tint.a *= Self::effect_alpha(effects);
        // A foe the hero can't see in a fight (darkness, fog): drawn faded.
        if self.fight.is_some() && e.kind == EntityKind::Character && e.active && self.unseen_foe(e.uid) {
            tint.a *= 0.35;
        }
        let lying = !effects.is_empty() && crate::srd::conditions::rules(effects).lying;
        let drawn = match e.kind {
            EntityKind::Prop => db.prop(&e.def).is_some_and(|d| {
                let ok = self.assets.draw_prop(db, d, e.state, e.body.facing, e.body.turned, self.drawn_feet(e), false, Color { a: self.view.cover_alpha.get(), ..WHITE });
                if ok {
                    self.assets.draw_lit_windows(d, e.body.facing, e.body.pos, false, self.windows_strength(lights::WindowsOf::Entity(e.uid)), self.view.cover_alpha.get());
                }
                if e.prop.planted.is_some() {
                    self.draw_crop(i);
                }
                ok
            }),
            // Held standing until the blow that fells it lands (`shown.rs`).
            EntityKind::Character if self.held_figure(e) => self.draw_character_entity(i, tint),
            // A defeated character's body (`bodies.rs`).
            EntityKind::Character if !e.active => self.draw_body(e, tint),
            EntityKind::Character if super::companions::down_in(&self.world, e) => self.draw_downed(e),
            // Lying (prone, unconscious) or down at 0 HP in a fight (a troll regenerating): its
            // `die` clip, else (lying) its standing pose on its side.
            EntityKind::Character if lying || (e.lying.fall.is_some() && self.die_len(&e.person.appearance).is_some()) => {
                let gear = self.character_gear(self.gear_of(e), &e.person.carrying, None);
                self.draw_fallen(&e.person.appearance, gear, bodies::holds_lying(effects, self.hp_of(e)), e.body.facing, e.lying.fall.map_or(0.0, |f| f.t), e.body.pos, tint, true)
            }
            // Standing up again: its fall played back (`bodies.rs`), holding what it held.
            EntityKind::Character if self.rise_t(e).is_some() => {
                let gear = self.character_gear(self.gear_of(e), &e.person.carrying, None);
                self.rise_t(e).is_some_and(|t| self.draw_fallen(&e.person.appearance, gear, true, e.body.facing, t, e.body.pos, tint, false))
            }
            EntityKind::Character => {
                let ok = self.draw_character_entity(i, tint);
                // Just hit: the white flash over it.
                if ok && e.fighter.flash > 0.0 {
                    let a = (e.fighter.flash / juice::HIT_FLASH).min(1.0) * 0.85;
                    self.draw_white(|| {
                        self.draw_character_entity(i, Color::new(1.0, 1.0, 1.0, a));
                    });
                }
                // An animation's flash: the figure shines in its colour.
                if let Some(c) = self.tint_flash_of(e.who()).filter(|_| ok) {
                    self.draw_white(|| {
                        self.draw_character_entity(i, c);
                    });
                }
                ok
            }
            // A thrown weapon's pile still in the air (`shown.rs`).
            EntityKind::Item if self.pile_waits(e.uid) => true,
            // Its 3D model lying on the ground; an icon (without one) bobs a little.
            EntityKind::Item => db.item(&e.def).is_some_and(|d| {
                let u = self.u();
                let bob = ((t * 3.0 + (e.uid % 1024) as f32).sin() * 1.5 * u).round();
                self.assets.draw_item(db, d, e.body.facing, e.body.pos, bob + 2.0 * u, WHITE)
            }),
        };
        if !drawn {
            let r = e.body.rect();
            draw_rectangle(r.x, r.y - ts * 0.5, r.w, r.h + ts * 0.5, MAGENTA);
        }
    }

    /// Draws character `i` (standing, walking, at work or on furniture) tinted `tint`.
    fn draw_character_entity(&self, i: usize, tint: Color) -> bool {
        let e = &self.loaded.entities[i];
        match (&e.routine.npc_seat, self.current_activity(i)) {
            (Some(s), _) => {
                self.draw_on_furniture(&e.person.appearance, &self.character_gear(self.gear_of(e), &e.person.carrying, None), (s.pose, s.pos, s.facing), (&s.cover, s.prop_feet), tint);
                true
            }
            (None, Some((act, _))) => {
                // Models play the activity's clip ("fish", "farm"…) on its stroke clock, so a clip as
                // long as the stroke meets its effects; figures swing their arms.
                let col = self.activity_frame(i).unwrap_or(0);
                let pose = (e.body.facing, paperdoll::Anim::Extra(self.activity_anim(i, &act), col));
                let gear = self.character_gear(self.gear_of(e), &e.person.carrying, self.activity_tool(i).as_deref());
                self.draw_character_at(&e.person.appearance, &gear, pose, self.work_clock(i), e.body.pos, tint)
            }
            (None, None) => {
                self.project.db.character(&e.def).is_some() && {
                    let anim = self.npc_anim(i);
                    let gear = self.thrown_back(e.who(), render::model::Gear { ready: self.npc_in_combat(i), ..self.character_gear(self.gear_of(e), &e.person.carrying, None) });
                    self.draw_character_turned(&e.person.appearance, &gear, (e.body.facing, anim), self.walk_turn(&e.body, anim), e.body.pos, tint)
                }
            }
        }
    }

    fn draw_debug(&self, view: Rect) {
        let ts = self.ts();
        let m = &self.loaded.map;
        self.draw_solid_tiles(view);
        for z in &m.zones {
            let r = z.pixel_rect(ts);
            match z.shape {
                crate::map::ZoneShape::Rectangle => draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, SKYBLUE),
                crate::map::ZoneShape::Round => draw_ellipse_lines(r.center().x, r.center().y, r.w / 2.0, r.h / 2.0, 0.0, 1.0, SKYBLUE),
            }
        }
        for e in Edge::ALL {
            if let Some(r) = m.edges.strip_rect(e, m.width, m.height, ts) {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0., 1., 0., 0.15));
            }
        }
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            let r = e.body.rect();
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, ORANGE);
        }
        let r = self.player().rect();
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, GREEN);
    }
}

impl Game {
    /// `status()`: `cloth=3+12+0:0.41`: the sheets of cloth moved in the last frame, finely, lightly and held out of sight, then how fast
    /// the hero's swings (standing heights a second, `-` when nothing the hero wears is such cloth).
    pub(super) fn cloth_status(&self) -> String {
        let ([full, light, held], swing) = render::moving::report(PLAYER_SWAY);
        format!("{full}+{light}+{held}:{}", swing.map_or("-".to_string(), |s| format!("{s:.2}")))
    }
}

/// The hero's number among the owners of swaying cloth ([`render::sway::owner`]; entities go by their uid).
const PLAYER_SWAY: u64 = u64::MAX;
