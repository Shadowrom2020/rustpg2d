//! Painted ground: a map's ground is a grid of 8 px cells, each holding a material (grass, dirt,
//! water…). Materials ([`MaterialDef`], `defs/materials.ron`) say what a cell looks like (a seamless
//! texture, how its edges meet other materials) and what it does (walkable, solid, footsteps).
//! `render::ground` draws the grid with a shader; the runtime collides with the cells.
//!
//! The grid is chunked like the tile layers (`map::CHUNK_SIZE` tiles a chunk side, `CELLS` cells a
//! tile side); a chunk of one material is stored as that one value. A cell holds the material's
//! slot in the map's `materials` list plus one; 0 = no ground (the tiles or the background show).

use serde::{Deserialize, Serialize};

use crate::map::CHUNK_SIZE;

/// Size of a ground cell in pixels.
pub const CELL: u32 = 8;
/// Cells along a tile's side (`TILE_SIZE / CELL`).
pub const CELLS: u32 = crate::project::TILE_SIZE / CELL;
/// Cells along a chunk's side.
pub const CHUNK_CELLS: u32 = CHUNK_SIZE * CELLS;
const CHUNK_CELL_AREA: usize = (CHUNK_CELLS * CHUNK_CELLS) as usize;
/// The most materials one map can use (the ground shader's table).
pub const MAX_MATERIALS: usize = 64;

/// How a material's edge meets the materials under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Edge {
    /// A wide, soft fade into the neighbour, wandering with noise (natural ground).
    #[default]
    Soft,
    /// Exactly along the 8 px cells: straight lines and square corners (floors, carpets, plazas,
    /// tiles); a rim is a border just outside them.
    Straight,
    /// A hard edge like *Straight*, but along the painted shape smoothed: circles and curves
    /// stay round instead of showing the cells' steps, diagonals are lines, corners a little
    /// rounded (a round plaza, a curved paved path, a round rug); a rim is a border just outside.
    Round,
}

/// What a material does to things moving over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Walk {
    #[default]
    Walk,
    /// Blocks walking, shots and sight (a cliff, a void).
    Solid,
    /// Blocks walking only: shots and sight pass (water, a chasm).
    Low,
}

impl Walk {
    pub const ALL: [Walk; 3] = [Walk::Walk, Walk::Solid, Walk::Low];
    pub fn label(self) -> &'static str {
        match self {
            Walk::Walk => "Walkable",
            Walk::Solid => "Solid",
            Walk::Low => "Low (blocks walking, not shots)",
        }
    }
    pub fn blocks_walking(self) -> bool {
        self != Walk::Walk
    }
}

/// A fringe drawn just outside a material's edge (a sandy band round a pond).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rim {
    pub color: [u8; 3],
    /// Width in pixels (1..8).
    pub width: u8,
}

/// A colour a material turns toward near its border with other ground, fading out over a few
/// tiles into the open (water lighter and greener in its shallows, lava cooler at its banks).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Shore {
    /// The colour at the border.
    pub color: [u8; 3],
    /// How far from the border the colour fades out, in tiles (up to 15).
    pub width: f32,
    /// How far the material turns toward the colour right at the border: 0 = not at all, 1 = all
    /// the way (its own picture no longer shows there).
    pub strength: f32,
}

impl Default for Shore {
    fn default() -> Self {
        Shore { color: [128, 160, 150], width: 3.0, strength: 0.5 }
    }
}

/// The farthest a [`Shore`] reaches, in tiles (the cell textures keep the distance to the border
/// in quarter cells, a byte).
pub const SHORE_MAX_TILES: f32 = 15.0;

/// How a material is drawn as water (0.41): deep and dark away from the bank and clear over its
/// bed near it, the sky of the hour and what stands at the bank mirrored in it, ripples that drift
/// with the wind or run along a stream, foam at the banks and round what stands in it, rings where
/// rain falls. Nothing is painted for it: the depth is the distance from the bank. The material's
/// own picture, its animation frames and its drift are not used for its look then (the minimap and
/// the map screen still draw it as water).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct WaterLook {
    /// The colour of the water far from the bank, where nothing of its bed shows.
    pub deep: [u8; 3],
    /// The colour of the shallows: the water near the bank, laid over the bed seen through it.
    pub shallow: [u8; 3],
    /// How far from the bank the bed is still seen through the water, in pixels (a tile is 32): a
    /// small number for murky water, a large one for a clear brook.
    pub clearness: f32,
    /// How fast a stream runs in its middle, in pixels a second (slower toward its banks; it
    /// follows the water's own course, the way set on the map with the Terrain tool's *Water's
    /// way*). 0 = still water, which only the map's wind moves. Wide water (a lake, the sea) and
    /// water that doesn't reach the map's edge (a pond) stay still whatever this says, unless the
    /// map sets a way on it.
    pub flow: f32,
    /// How much foam there is at the banks and round what stands in the water: 0 = none, 1 = a
    /// bright band.
    pub foam: f32,
    /// How strongly the water mirrors the sky and what stands at or over it: 0 = not at all, 1 =
    /// like a mirror.
    pub reflect: f32,
    /// The ground seen through the shallows (a material's id). Empty = the ground at the bank
    /// nearest to each place.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bed: String,
    /// The sea (0.42): a long swell travelling with the map's wind, waves coming in toward every
    /// shore, deeper and bluer water far out and a haze where it meets the map's edge.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sea: bool,
    /// The sea's waves break at every shore as surf: white water and foam that stays a while, the
    /// water running up the bank and drawing back, the ground beside it wet and dark. Off: the
    /// waves come in without breaking. Only the sea has surf.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub surf: bool,
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

impl Default for WaterLook {
    fn default() -> Self {
        WaterLook { deep: [9, 31, 41], shallow: [36, 84, 80], clearness: 15.0, flow: 0.0, foam: 0.6, reflect: 0.3, bed: String::new(), sea: false, surf: true }
    }
}

/// A ground material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct MaterialDef {
    pub id: String,
    pub name: String,
    /// Seamless picture repeated over the ground (path relative to the project; width and
    /// height up to 1024 px, sizes in steps of 8).
    pub texture: String,
    /// How many of the texture's pixels make one world pixel along a side (1 = a 128 px texture
    /// covers four tiles; the new look's painted ground has 4: a 1024 px texture over eight).
    #[serde(skip_serializing_if = "is_one_f")]
    pub texels: f32,
    pub edge: Edge,
    /// How ragged the edge is: how far noise moves it, in pixels (0..4).
    pub edge_noise: f32,
    /// A fringe outside the edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rim: Option<Rim>,
    /// Where two materials meet, the higher one is drawn over the lower one.
    pub priority: u8,
    pub walk: Walk,
    /// Footstep sound (sound id; "" = the tiles' or none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub step: String,
    /// The texture drifts this many pixels per second (flowing water).
    #[serde(skip_serializing_if = "is_still")]
    pub scroll: [f32; 2],
    /// Animation frames: the texture is this many frames side by side (1 = a still picture).
    #[serde(skip_serializing_if = "is_one")]
    pub frames: u8,
    /// Animation frames shown per second (0 = the first frame only).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub fps: f32,
    /// Difficult terrain in fights: a step onto it costs double movement (mud, deep snow,
    /// shallow water, rubble).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub difficult: bool,
    /// How the ground is drawn on a map drawn in ink (the map screen and the minimap, when the
    /// UI skin has a map look): water with wave lines, a road between two lines, paving dotted…
    /// *Auto* guesses from the material: water that moves, ground that is a hole or a wall
    /// (nothing drawn), a floor laid along the cells; everything else is plain paper.
    #[serde(skip_serializing_if = "MapKind::is_auto")]
    pub map_kind: MapKind,
    /// A second seamless picture mixed into the first in soft patches that wander over the ground
    /// (dry grass among green, damp sand among dry), so a large area doesn't show the first
    /// picture's repeat. It covers as much ground as one repeat of the first picture (a smaller
    /// file is drawn coarser). Empty = none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub second_texture: String,
    /// How large the second picture's patches are: about one patch and one gap across this many
    /// tiles.
    #[serde(skip_serializing_if = "is_patch_default")]
    pub patch_size: f32,
    /// How much of the ground the second picture takes: 0 = none, 0.5 = about half of it, in
    /// patches, 1 = all of it.
    #[serde(skip_serializing_if = "is_half")]
    pub second_share: f32,
    /// A grey picture laid over the ground very large and multiplied in: mid grey changes
    /// nothing, lighter parts brighten the ground and darker ones darken it. Slow changes of light
    /// and dark that hide the repeat (a soft, cloudy picture that joins itself at its edges).
    /// Empty = none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// How many tiles the detail picture covers along its side.
    #[serde(skip_serializing_if = "is_detail_default")]
    pub detail_size: f32,
    /// A colour the material turns toward near its border with other ground, fading out into the
    /// open (shallows: water lighter and greener toward the land, deep in the middle). Not drawn
    /// over the rim, which stays a thin band outside the edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shore: Option<Shore>,
    /// Lies over the ground beside it (a deck, a pier, a bridge): the shore fades of the materials
    /// round it go on under it as if it weren't there, so water stays deep along a pier.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lies_over: bool,
    /// Drawn as water: depth, reflection and a free flow (see its fields). Its texture, frames,
    /// drift and shore fade are then not used for the look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub water: Option<WaterLook>,
    /// How deep the ground falls away where this material is painted, in world pixels (a tile is
    /// 32 px, 5 ft): above 0 it is a chasm, a ravine or a pit. The ground is cut out along the
    /// painted edge, rock walls go down from it and the floor lies this deep. Nobody walks onto a
    /// chasm, whatever *Walk* says, but sight and shots cross it. Seen from the game's camera the
    /// floor of a narrow, deep chasm is never seen (only its far wall, fading into the dark); a
    /// shallow one (64 px or so) shows its floor. 0 = flat ground.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub depth: f32,
    /// What lies at the bottom of the chasm (only with a depth).
    #[serde(skip_serializing_if = "ChasmFloor::is_dark")]
    pub floor: ChasmFloor,
    /// A fall into the chasm kills (a deep chasm); else it deals falling damage and the one who
    /// fell climbs out (a shallow ravine).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deadly: bool,
    /// The Dexterity saving throw's DC to catch the edge for one who would be moved into the
    /// chasm against their will and whose push has no DC of its own.
    #[serde(skip_serializing_if = "is_fall_dc")]
    pub fall_dc: u8,
    /// A seamless picture of rock for the chasm's walls: one repeat of it covers 256 world pixels
    /// (8 tiles) along the wall and as far down; the walls still darken with depth over it.
    /// Empty = the built-in rock.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wall_texture: String,
}

/// What lies at the bottom of a chasm ([`MaterialDef::floor`]). New kinds go at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ChasmFloor {
    /// Darkness: the walls fade into black and the floor, where it is seen at all, is nearly black.
    #[default]
    Dark,
    /// Glowing lava: the material's own picture (best an animated lava) on the floor, the floor and
    /// the walls' lower part glowing orange by day and by night.
    Lava,
    /// Water: drawn with the engine's water look (the material's own *Drawn as water* settings, or a
    /// dark, murky water when it has none), its banks at the foot of the walls.
    Water,
}

impl ChasmFloor {
    pub const ALL: [ChasmFloor; 3] = [ChasmFloor::Dark, ChasmFloor::Lava, ChasmFloor::Water];

    pub fn is_dark(&self) -> bool {
        *self == ChasmFloor::Dark
    }

    /// Its number in the renderer's tables and shaders (0 = no chasm).
    pub fn code(self) -> u8 {
        match self {
            ChasmFloor::Dark => 1,
            ChasmFloor::Lava => 2,
            ChasmFloor::Water => 3,
        }
    }
}

/// [`MaterialDef::fall_dc`]'s default.
pub const FALL_DC: u8 = 12;

fn is_fall_dc(n: &u8) -> bool {
    *n == FALL_DC
}

/// The water a chasm with a [`ChasmFloor::Water`] floor shows when its material has no water look
/// of its own: dark and murky, little foam, a faint mirror of the sky.
pub fn chasm_water() -> WaterLook {
    WaterLook { deep: [6, 22, 28], shallow: [18, 46, 48], clearness: 4.0, flow: 0.0, foam: 0.25, reflect: 0.2, bed: String::new(), sea: false, surf: true }
}

/// [`MaterialDef::patch_size`]'s default.
pub const PATCH_SIZE: f32 = 8.0;
/// [`MaterialDef::detail_size`]'s default.
pub const DETAIL_SIZE: f32 = 16.0;

fn is_patch_default(n: &f32) -> bool {
    *n == PATCH_SIZE
}

fn is_detail_default(n: &f32) -> bool {
    *n == DETAIL_SIZE
}

fn is_half(n: &f32) -> bool {
    *n == 0.5
}

/// What a ground material is on a map drawn in ink ([`MaterialDef::map_kind`]). New kinds go at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MapKind {
    /// Guessed from the material (see [`MaterialDef::map_kind`]).
    #[default]
    Auto,
    /// Nothing drawn: grass, meadows, forest floor, snow.
    Plain,
    /// Inked shore, lines following it and fine wave strokes.
    Water,
    /// A way between two lines (dirt roads, paths).
    Road,
    /// A paved way or square: two lines and a dotted fill.
    Paving,
    /// Ploughed land: ruled lines.
    Field,
    /// A floor inside: faint boards.
    Floor,
    /// A rug or carpet: hatched.
    Rug,
    /// Sand, gravel, mud: fine dots.
    Sand,
    /// Rough rock underfoot: short hatching.
    Rock,
    /// No ground at all (darkness around a room, a chasm): left blank, its edge drawn as a wall.
    Void,
    /// A deck over water (a bridge's planks): the water's lines run on under it.
    Bridge,
}

impl MapKind {
    pub const ALL: [MapKind; 12] =
        [MapKind::Auto, MapKind::Plain, MapKind::Water, MapKind::Road, MapKind::Paving, MapKind::Field, MapKind::Floor, MapKind::Rug, MapKind::Sand, MapKind::Rock, MapKind::Void, MapKind::Bridge];

    pub fn is_auto(&self) -> bool {
        *self == MapKind::Auto
    }

    /// Lower-case name (`status`, tests).
    pub fn name(self) -> &'static str {
        match self {
            MapKind::Auto => "auto",
            MapKind::Plain => "plain",
            MapKind::Water => "water",
            MapKind::Road => "road",
            MapKind::Paving => "paving",
            MapKind::Field => "field",
            MapKind::Floor => "floor",
            MapKind::Rug => "rug",
            MapKind::Sand => "sand",
            MapKind::Rock => "rock",
            MapKind::Void => "void",
            MapKind::Bridge => "bridge",
        }
    }
}

impl MaterialDef {
    /// The size of one animation frame of a texture `w` x `h` pixels (frames side by side).
    pub fn frame_size(&self, w: u32, h: u32) -> (u32, u32) {
        (w / self.frames.max(1) as u32, h)
    }

    /// What it is on a map drawn in ink: [`MaterialDef::map_kind`], or for *Auto* a guess from
    /// what the material does. Water that moves (frames, flowing, a water look) and can't be walked is water;
    /// solid ground or a hole that can't be walked is nothing (void); a floor laid with a hard
    /// edge (straight or round) is a floor; anything else is plain paper.
    pub fn map_kind(&self) -> MapKind {
        if self.map_kind != MapKind::Auto {
            return self.map_kind;
        }
        // (A chasm is a hole whatever moves at its bottom.)
        if self.is_chasm() {
            return MapKind::Void;
        }
        let moves = self.frames > 1 || self.fps > 0.0 || self.scroll != [0.0, 0.0] || self.water.is_some();
        match self.walk {
            Walk::Low if moves => MapKind::Water,
            Walk::Solid | Walk::Low => MapKind::Void,
            Walk::Walk if matches!(self.edge, Edge::Straight | Edge::Round) => MapKind::Floor,
            Walk::Walk => MapKind::Plain,
        }
    }
}

fn is_still(s: &[f32; 2]) -> bool {
    *s == [0.0, 0.0]
}

fn is_one(n: &u8) -> bool {
    *n == 1
}

fn is_one_f(n: &f32) -> bool {
    *n == 1.0
}

impl Default for MaterialDef {
    fn default() -> Self {
        MaterialDef {
            id: String::new(),
            name: String::new(),
            texture: String::new(),
            texels: 1.0,
            edge: Edge::Soft,
            edge_noise: 3.0,
            rim: None,
            priority: 50,
            walk: Walk::Walk,
            step: String::new(),
            scroll: [0.0, 0.0],
            frames: 1,
            fps: 0.0,
            difficult: false,
            map_kind: MapKind::Auto,
            second_texture: String::new(),
            patch_size: PATCH_SIZE,
            second_share: 0.5,
            detail: String::new(),
            detail_size: DETAIL_SIZE,
            shore: None,
            lies_over: false,
            water: None,
            depth: 0.0,
            floor: ChasmFloor::Dark,
            deadly: false,
            fall_dc: FALL_DC,
            wall_texture: String::new(),
        }
    }
}

impl MaterialDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> Self {
        MaterialDef { id: id.to_string(), name: "New material".into(), ..Default::default() }
    }

    /// The files it names (its texture, the second texture, the detail picture, a chasm's wall
    /// picture), those given.
    pub fn files(&self) -> Vec<&String> {
        [&self.texture, &self.second_texture, &self.detail, &self.wall_texture].into_iter().filter(|f| !f.is_empty()).collect()
    }

    /// [`MaterialDef::files`] to change (paths moved), empty ones too.
    pub fn files_mut(&mut self) -> [&mut String; 4] {
        [&mut self.texture, &mut self.second_texture, &mut self.detail, &mut self.wall_texture]
    }

    /// Whether it is a chasm ([`MaterialDef::depth`] above 0).
    pub fn is_chasm(&self) -> bool {
        self.depth > 0.0
    }

    /// What it does to things moving over it: its [`MaterialDef::walk`], except that a chasm is
    /// never walked on and never stops sight or shots ([`Walk::Low`]) whatever that says.
    pub fn walking(&self) -> Walk {
        if self.is_chasm() {
            Walk::Low
        } else {
            self.walk
        }
    }

    /// How it is drawn as water: its [`MaterialDef::water`]; for a chasm only with a
    /// [`ChasmFloor::Water`] floor (its own look, else [`chasm_water`]), on the floor.
    pub fn water_look(&self) -> Option<WaterLook> {
        if !self.is_chasm() {
            return self.water.clone();
        }
        (self.floor == ChasmFloor::Water).then(|| self.water.clone().unwrap_or_else(chasm_water))
    }

    /// How many cells from its border its [`Shore`] reaches (0 = none): the distances the
    /// ground's cell textures keep for it.
    pub fn shore_cells(&self) -> u8 {
        match self.shore {
            Some(s) if s.width > 0.0 && s.strength > 0.0 => ((s.width.min(SHORE_MAX_TILES) * CELLS as f32).ceil() as u8).saturating_add(1),
            _ => 0,
        }
    }
}

/// How far each cell of the `w` x `h` cells from (`x0`, `y0`) lies inside material `v`: from its
/// middle to the nearest edge of a cell of anything else, in cells, at most `reach` (0 for cells
/// that aren't `v`). Cells whose value `over` says lies over its neighbours (a deck, a bridge:
/// [`MaterialDef::lies_over`]) count as `v` going on under them, and get their distance too. Past
/// the map's edge its edge cells go on (as the ground is drawn). Exact (Euclidean, over every cell
/// within `reach`), so the same cell gets the same distance whichever part of the map it is asked
/// with: the shore's fade has no seams where chunks meet.
pub fn distances_inside(g: &Ground, v: u8, (x0, y0): (i32, i32), (w, h): (u32, u32), reach: u32, over: &dyn Fn(u8) -> bool) -> Vec<f32> {
    let (gw, gh) = g.size();
    if gw == 0 || gh == 0 {
        return vec![0.0; (w * h) as usize];
    }
    let r = reach as i32;
    let (ww, wh) = (w as i32 + 2 * r, h as i32 + 2 * r);
    let at = |x: i32, y: i32| g.get((x0 - r + x).clamp(0, gw as i32 - 1), (y0 - r + y).clamp(0, gh as i32 - 1));
    // Squared distances to the nearest other cell (Felzenszwalb and Huttenlocher's two passes of
    // lower envelopes of parabolas): along the rows, then along the columns.
    const FAR: f32 = 1e12;
    let mut f = vec![FAR; (ww * wh) as usize];
    for y in 0..wh {
        for x in 0..ww {
            let c = at(x, y);
            if c != v && !over(c) {
                f[(y * ww + x) as usize] = 0.0;
            }
        }
    }
    let n = ww.max(wh) as usize;
    let (mut line, mut out, mut hull, mut cuts) = (vec![0f32; n], vec![0f32; n], vec![0usize; n], vec![0f32; n + 1]);
    let mut pass = |f: &mut [f32], len: usize, idx: &dyn Fn(usize) -> usize| {
        for i in 0..len {
            line[i] = f[idx(i)];
        }
        envelope(&line[..len], &mut out[..len], &mut hull, &mut cuts);
        for i in 0..len {
            f[idx(i)] = out[i];
        }
    };
    for y in 0..wh as usize {
        pass(&mut f, ww as usize, &|x| y * ww as usize + x);
    }
    for x in 0..ww as usize {
        pass(&mut f, wh as usize, &|y| y * ww as usize + x);
    }
    let mut d = vec![0f32; (w * h) as usize];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = ((y + r) * ww + x + r) as usize;
            if f[i] > 0.0 {
                d[(y * w as i32 + x) as usize] = (f[i].sqrt() - 0.5).clamp(0.0, reach as f32);
            }
        }
    }
    d
}

/// The distance (in cells of the grid, exact Euclidean) from the middle of each cell of a `w` x
/// `h` grid where `inside` says yes to the middle of the nearest cell where it says no; 0 where it
/// says no. Past the grid's edge nothing is outside; with no cell outside at all, every distance is
/// `far`. (The water's field, `render::water`.)
pub fn distances_to_outside(inside: &[bool], w: usize, h: usize, far: f32) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let mut f: Vec<f32> = inside.iter().map(|&i| if i { FAR } else { 0.0 }).collect();
    let n = w.max(h);
    let (mut line, mut out, mut hull, mut cuts) = (vec![0f32; n], vec![0f32; n], vec![0usize; n], vec![0f32; n + 1]);
    let mut pass = |f: &mut [f32], len: usize, idx: &dyn Fn(usize) -> usize| {
        for i in 0..len {
            line[i] = f[idx(i)];
        }
        envelope(&line[..len], &mut out[..len], &mut hull, &mut cuts);
        for i in 0..len {
            f[idx(i)] = out[i];
        }
    };
    for y in 0..h {
        pass(&mut f, w, &|x| y * w + x);
    }
    for x in 0..w {
        pass(&mut f, h, &|y| y * w + x);
    }
    f.iter().map(|&d| if d >= FAR * 0.5 { far } else { d.sqrt().min(far) }).collect()
}

/// The one-dimensional squared distance transform of `f` into `d` (`hull`, `cuts`: room for the
/// lower envelope, `f.len()` and one more).
pub(crate) fn envelope(f: &[f32], d: &mut [f32], hull: &mut [usize], cuts: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    hull[0] = 0;
    cuts[0] = f32::NEG_INFINITY;
    cuts[1] = f32::INFINITY;
    for q in 1..n {
        let fq = f[q] + (q * q) as f32;
        let cut = |p: usize| (fq - (f[p] + (p * p) as f32)) / (2.0 * (q - p) as f32);
        let mut s = cut(hull[k]);
        // (cuts[0] is minus infinity: this stops at the first parabola.)
        while s <= cuts[k] {
            k -= 1;
            s = cut(hull[k]);
        }
        k += 1;
        hull[k] = q;
        cuts[k] = s;
        cuts[k + 1] = f32::INFINITY;
    }
    let mut k = 0usize;
    for (q, out) in d.iter_mut().enumerate() {
        while cuts[k + 1] < q as f32 {
            k += 1;
        }
        let p = hull[k];
        let dq = q as f32 - p as f32;
        *out = dq * dq + f[p];
    }
}

/// One chunk of the ground grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum GroundChunk {
    /// Every cell holds this value.
    Fill(u8),
    /// `CHUNK_CELLS` x `CHUNK_CELLS` cells, row by row.
    Cells(Vec<u8>),
}

/// The next edit's number ([`Ground::edition`]): no two edits of any ground in the program get
/// the same one.
static EDITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_edit() -> u64 {
    EDITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A chunk of a ground that changed since a copy of it was made ([`Ground::changes_since`]), to
/// bring the copy up to date ([`Ground::take_changes`]): where it is and its cells.
#[derive(Clone, Debug)]
pub struct ChunkChange {
    pub cx: u32,
    pub cy: u32,
    pub chunk: GroundChunk,
    edit: u64,
    rev: u32,
}

/// A map's painted ground: cells of `CELL` pixels, `CELLS` per tile side.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Ground {
    /// Size in cells.
    w: u32,
    h: u32,
    chunks_w: u32,
    chunks_h: u32,
    chunks: Vec<GroundChunk>,
    /// Edit counter per chunk (the renderer re-uploads a chunk when it changed; not saved).
    #[serde(skip)]
    revs: Vec<u32>,
    /// Which ground this is ([`Ground::edition`]): a number of its own when it is made or read,
    /// kept by its copies (not saved).
    #[serde(skip, default = "next_edit")]
    line: u64,
    /// By chunk: the edit that changed it last (0: none since the ground was made or read; not saved).
    #[serde(skip)]
    edits: Vec<u64>,
    /// The last edit of any chunk (0: none; not saved).
    #[serde(skip)]
    edit: u64,
}

/// Grounds are equal by their cells and their edit counters (as before 0.42: which ground they are
/// and their edits' numbers are left out).
impl PartialEq for Ground {
    fn eq(&self, other: &Self) -> bool {
        (self.w, self.h, self.chunks_w, self.chunks_h) == (other.w, other.h, other.chunks_w, other.chunks_h) && self.chunks == other.chunks && self.revs == other.revs
    }
}

impl Ground {
    /// Empty ground (no material anywhere) for a map of `width` x `height` tiles.
    pub fn new(width: u32, height: u32) -> Self {
        let (chunks_w, chunks_h) = (width.div_ceil(CHUNK_SIZE), height.div_ceil(CHUNK_SIZE));
        let n = (chunks_w * chunks_h) as usize;
        Ground { w: width * CELLS, h: height * CELLS, chunks_w, chunks_h, chunks: vec![GroundChunk::Fill(0); n], revs: vec![0; n], line: next_edit(), edits: vec![0; n], edit: 0 }
    }

    /// About what it holds in memory (bytes): its chunks, the painted ones' cells, the edit counters.
    pub fn bytes(&self) -> usize {
        let cells: usize = self.chunks.iter().map(|c| if let GroundChunk::Cells(v) = c { v.len() } else { 0 }).sum();
        self.chunks.len() * std::mem::size_of::<GroundChunk>() + cells + self.revs.len() * 4 + self.edits.len() * 8
    }

    /// Which ground this is and its last edit, as two numbers: equal for two grounds only when
    /// they hold the same cells (one is a copy of the other, and neither was changed since, or both
    /// had the same edits). What a renderer keys what it made of the ground by (the water's field):
    /// asking whether the ground changed costs a comparison.
    pub fn edition(&self) -> (u64, u64) {
        (self.line, self.edit)
    }

    /// The chunks of this ground that changed since `copy` was made of it (or since it took this
    /// ground's changes last: [`Ground::take_changes`]), with their cells, and this ground's last
    /// edit. None when `copy` is no copy of this ground. Costs a comparison a chunk.
    pub fn changes_since(&self, copy: &Ground) -> Option<(Vec<ChunkChange>, u64)> {
        if copy.line != self.line || (copy.chunks_w, copy.chunks_h, copy.w, copy.h) != (self.chunks_w, self.chunks_h, self.w, self.h) {
            return None;
        }
        let mut out = Vec::new();
        for ci in 0..self.chunks.len() {
            let edit = self.edits.get(ci).copied().unwrap_or(0);
            if edit != copy.edits.get(ci).copied().unwrap_or(0) {
                let (cx, cy) = (ci as u32 % self.chunks_w, ci as u32 / self.chunks_w);
                out.push(ChunkChange { cx, cy, chunk: self.chunks[ci].clone(), edit, rev: self.revs.get(ci).copied().unwrap_or(0) });
            }
        }
        Some((out, self.edit))
    }

    /// Takes the changes of the ground this is a copy of ([`Ground::changes_since`]; `edit`: its
    /// last edit): afterwards the two are equal again, and [`Ground::edition`] says so.
    pub fn take_changes(&mut self, changes: Vec<ChunkChange>, edit: u64) {
        let n = self.chunks.len();
        self.edits.resize(n, 0);
        self.revs.resize(n, 0);
        for c in changes {
            let ci = (c.cy * self.chunks_w + c.cx) as usize;
            if c.cx < self.chunks_w && ci < n && !matches!(&c.chunk, GroundChunk::Cells(v) if v.len() != CHUNK_CELL_AREA) {
                self.chunks[ci] = c.chunk;
                self.edits[ci] = c.edit;
                self.revs[ci] = c.rev;
            }
        }
        self.edit = edit;
    }

    /// Size in cells.
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    pub fn chunks_size(&self) -> (u32, u32) {
        (self.chunks_w, self.chunks_h)
    }

    /// Checks ground read from a file against the map's size (cells are indexed without bounds
    /// checks inside a chunk).
    pub fn validate(&self, width: u32, height: u32) -> Result<(), String> {
        let (cw, ch) = (width.div_ceil(CHUNK_SIZE), height.div_ceil(CHUNK_SIZE));
        if (self.w, self.h) != (width * CELLS, height * CELLS) || (self.chunks_w, self.chunks_h) != (cw, ch) || self.chunks.len() != (cw * ch) as usize {
            return Err(format!("the ground grid doesn't fit a {width}x{height} map"));
        }
        if self.chunks.iter().any(|c| matches!(c, GroundChunk::Cells(v) if v.len() != CHUNK_CELL_AREA)) {
            return Err("a ground chunk has the wrong number of cells".into());
        }
        Ok(())
    }

    /// Nothing painted anywhere.
    pub fn is_empty(&self) -> bool {
        self.chunks.iter().all(|c| *c == GroundChunk::Fill(0))
    }

    /// The cell's value (0 = no ground; outside the map too).
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return 0;
        }
        let (x, y) = (x as u32, y as u32);
        match &self.chunks[(y / CHUNK_CELLS * self.chunks_w + x / CHUNK_CELLS) as usize] {
            GroundChunk::Fill(v) => *v,
            GroundChunk::Cells(c) => c[((y % CHUNK_CELLS) * CHUNK_CELLS + x % CHUNK_CELLS) as usize],
        }
    }

    /// Sets a cell; returns its old value (cells outside the map are ignored and return `v`).
    pub fn set(&mut self, x: i32, y: i32, v: u8) -> u8 {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return v;
        }
        let (x, y) = (x as u32, y as u32);
        let ci = (y / CHUNK_CELLS * self.chunks_w + x / CHUNK_CELLS) as usize;
        let i = ((y % CHUNK_CELLS) * CHUNK_CELLS + x % CHUNK_CELLS) as usize;
        let chunk = &mut self.chunks[ci];
        let old = match chunk {
            GroundChunk::Fill(f) if *f == v => return v,
            GroundChunk::Fill(f) => {
                let f = *f;
                let mut cells = vec![f; CHUNK_CELL_AREA];
                cells[i] = v;
                *chunk = GroundChunk::Cells(cells);
                f
            }
            GroundChunk::Cells(c) => std::mem::replace(&mut c[i], v),
        };
        if old != v {
            self.touch(ci);
        }
        old
    }

    fn touch(&mut self, ci: usize) {
        if self.revs.len() != self.chunks.len() {
            self.revs.resize(self.chunks.len(), 0);
        }
        self.revs[ci] = self.revs[ci].wrapping_add(1);
        if self.edits.len() != self.chunks.len() {
            self.edits.resize(self.chunks.len(), 0);
        }
        self.edit = next_edit();
        self.edits[ci] = self.edit;
    }

    /// Edit counter of chunk (`cx`, `cy`).
    pub fn rev(&self, cx: u32, cy: u32) -> u32 {
        self.revs.get((cy * self.chunks_w + cx) as usize).copied().unwrap_or(0)
    }

    /// The edit that changed chunk (`cx`, `cy`) last (0: none since the ground was made or read,
    /// or outside the grid): with [`Ground::edition`]'s first number, which cells the chunk holds
    /// (no two edits anywhere get the same number). What a renderer keys what it made of a chunk by
    /// (the chasms' walls, `render::chasm`).
    pub fn chunk_edit(&self, cx: u32, cy: u32) -> u64 {
        if cx >= self.chunks_w || cy >= self.chunks_h {
            return 0;
        }
        self.edits.get((cy * self.chunks_w + cx) as usize).copied().unwrap_or(0)
    }

    /// Chunk (`cx`, `cy`), `None` outside the grid.
    pub fn chunk(&self, cx: u32, cy: u32) -> Option<&GroundChunk> {
        (cx < self.chunks_w && cy < self.chunks_h).then(|| &self.chunks[(cy * self.chunks_w + cx) as usize])
    }

    /// Every cell to `v`.
    pub fn fill(&mut self, v: u8) {
        for ci in 0..self.chunks.len() {
            self.chunks[ci] = GroundChunk::Fill(v);
            self.touch(ci);
        }
    }

    /// Chunks whose cells all hold one value become a single value again (before saving).
    pub fn compact(&mut self) {
        for c in &mut self.chunks {
            if let GroundChunk::Cells(v) = c {
                if v.iter().all(|x| *x == v[0]) {
                    *c = GroundChunk::Fill(v[0]);
                }
            }
        }
    }

    /// The ground of a map resized to `width` x `height` tiles, keeping the top-left area.
    pub fn resized(&self, width: u32, height: u32) -> Ground {
        let mut g = Ground::new(width, height);
        for y in 0..self.h.min(g.h) as i32 {
            for x in 0..self.w.min(g.w) as i32 {
                g.set(x, y, self.get(x, y));
            }
        }
        g.compact();
        g
    }

    /// The values in use (0 included when some cell is empty).
    pub fn used(&self) -> std::collections::BTreeSet<u8> {
        let mut s = std::collections::BTreeSet::new();
        for c in &self.chunks {
            match c {
                GroundChunk::Fill(v) => {
                    s.insert(*v);
                }
                GroundChunk::Cells(v) => s.extend(v.iter().copied()),
            }
        }
        s
    }

    /// Replaces every cell value through `f` (a material left the map's list: renumbering).
    pub fn remap(&mut self, f: impl Fn(u8) -> u8) {
        for ci in 0..self.chunks.len() {
            match &mut self.chunks[ci] {
                GroundChunk::Fill(v) => *v = f(*v),
                GroundChunk::Cells(c) => c.iter_mut().for_each(|v| *v = f(*v)),
            }
            self.touch(ci);
        }
    }

    /// The cells (`x`, `y`, old value) a round brush of `radius` pixels at `center` (world
    /// pixels) changes to `v`; they are set.
    pub fn paint_circle(&mut self, center: (f32, f32), radius: f32, v: u8) -> Vec<(i32, i32, u8)> {
        let c = CELL as f32;
        let r = radius.max(c * 0.5);
        let (x0, x1) = (((center.0 - r) / c).floor() as i32, ((center.0 + r) / c).ceil() as i32);
        let (y0, y1) = (((center.1 - r) / c).floor() as i32, ((center.1 + r) / c).ceil() as i32);
        let mut changed = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = ((x as f32 + 0.5) * c, (y as f32 + 0.5) * c);
                if (px - center.0).powi(2) + (py - center.1).powi(2) <= r * r {
                    let old = self.set(x, y, v);
                    if old != v {
                        changed.push((x, y, old));
                    }
                }
            }
        }
        changed
    }

    /// A stroke from `a` to `b` (world pixels), `width` pixels wide, painted with `v`; returns
    /// the changed cells like [`Ground::paint_circle`].
    pub fn paint_line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, v: u8) -> Vec<(i32, i32, u8)> {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len / (CELL as f32 * 0.5)).ceil().max(1.0) as i32;
        let mut changed = Vec::new();
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            changed.extend(self.paint_circle((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), width / 2.0, v));
        }
        changed
    }

    /// Paints the cells whose centres lie inside the rectangle between corners `a` and `b`
    /// (world pixels, any order) with `v`; returns the changed cells like [`Ground::paint_circle`].
    pub fn paint_rect(&mut self, a: (f32, f32), b: (f32, f32), v: u8) -> Vec<(i32, i32, u8)> {
        let c = CELL as f32;
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        // Cells whose centre (cx + 0.5) * c lies in [x0, x1).
        let (cx0, cx1) = ((x0 / c - 0.5).ceil() as i32, (x1 / c - 0.5).ceil() as i32);
        let (cy0, cy1) = ((y0 / c - 0.5).ceil() as i32, (y1 / c - 0.5).ceil() as i32);
        let mut changed = Vec::new();
        for y in cy0..cy1 {
            for x in cx0..cx1 {
                let old = self.set(x, y, v);
                if old != v {
                    changed.push((x, y, old));
                }
            }
        }
        changed
    }

    /// Paints the cells whose centres lie inside the polygon `points` (world pixels) with `v`;
    /// returns the changed cells like [`Ground::paint_circle`].
    pub fn paint_polygon(&mut self, points: &[(f32, f32)], v: u8) -> Vec<(i32, i32, u8)> {
        if points.len() < 3 {
            return Vec::new();
        }
        let c = CELL as f32;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points {
            (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
        }
        let inside = |px: f32, py: f32| {
            let mut odd = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (a, b) = (points[i], points[j]);
                if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0 {
                    odd = !odd;
                }
                j = i;
            }
            odd
        };
        let mut changed = Vec::new();
        for y in (y0 / c).floor() as i32..=(y1 / c).ceil() as i32 {
            for x in (x0 / c).floor() as i32..=(x1 / c).ceil() as i32 {
                if inside((x as f32 + 0.5) * c, (y as f32 + 0.5) * c) {
                    let old = self.set(x, y, v);
                    if old != v {
                        changed.push((x, y, old));
                    }
                }
            }
        }
        changed
    }

    /// Paints the cells whose centres lie inside the ellipse at `center` with half axes `rx` and
    /// `ry` (world pixels) with `v`; with `ring` (a width in pixels) only those of a band that
    /// wide along its outline (a ring path round a pond). Returns the changed cells like
    /// [`Ground::paint_circle`].
    pub fn paint_ellipse(&mut self, center: (f32, f32), rx: f32, ry: f32, ring: Option<f32>, v: u8) -> Vec<(i32, i32, u8)> {
        let mut changed = Vec::new();
        for (x, y) in ellipse_cells(center, rx, ry, ring) {
            let old = self.set(x, y, v);
            if old != v {
                changed.push((x, y, old));
            }
        }
        changed
    }

    /// Rounds the painted edges inside a round brush of `radius` pixels at `center` (world
    /// pixels): each cell there takes the material most of the cells round it hold (a disc of
    /// [`SMOOTH_REACH`] cells), so stair-steps and corners become curves and lone cells go.
    /// Cells where only one material is near stay as they are. Returns the changed cells (with
    /// their old values: each may have become another value) like [`Ground::paint_circle`].
    pub fn smooth(&mut self, center: (f32, f32), radius: f32) -> Vec<(i32, i32, u8, u8)> {
        let c = CELL as f32;
        let r = radius.max(c * 0.5);
        let reach = SMOOTH_REACH.ceil() as i32;
        let mut new = Vec::new();
        for (x, y) in ellipse_cells(center, r, r, None) {
            let own = self.get(x, y);
            // (Counted on the ground as it was: the dab's result doesn't depend on its order.)
            let mut count: [(u8, u16); 8] = [(0, 0); 8];
            let mut kinds = 0usize;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    if ((dx * dx + dy * dy) as f32) > SMOOTH_REACH * SMOOTH_REACH {
                        continue;
                    }
                    let v = self.get(x + dx, y + dy);
                    match count[..kinds].iter().position(|(k, _)| *k == v) {
                        Some(i) => count[i].1 += 1,
                        None if kinds < count.len() => {
                            count[kinds] = (v, 1);
                            kinds += 1;
                        }
                        None => {}
                    }
                }
            }
            if kinds < 2 {
                continue;
            }
            let mine = count[..kinds].iter().find(|(k, _)| *k == own).map_or(0, |(_, n)| *n);
            // The most common one; a tie keeps the cell's own.
            let (best, n) = count[..kinds].iter().copied().max_by_key(|(_, n)| *n).unwrap_or((own, 0));
            if best != own && n > mine {
                new.push((x, y, best));
            }
        }
        let mut changed = Vec::new();
        for (x, y, v) in new {
            let old = self.set(x, y, v);
            if old != v {
                changed.push((x, y, old, v));
            }
        }
        changed
    }

    /// Fills the area of cells connected to (`x`, `y`) that hold the same value with `v`
    /// (4-neighbourhood); returns the changed cells.
    pub fn flood_fill(&mut self, x: i32, y: i32, v: u8) -> Vec<(i32, i32, u8)> {
        if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h {
            return Vec::new();
        }
        let from = self.get(x, y);
        if from == v {
            return Vec::new();
        }
        let mut changed = Vec::new();
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x as u32 >= self.w || y as u32 >= self.h || self.get(x, y) != from {
                continue;
            }
            self.set(x, y, v);
            changed.push((x, y, from));
            stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        changed
    }

    /// How many of tile (`tx`, `ty`)'s cells satisfy `f`.
    pub fn count_in_tile(&self, tx: u32, ty: u32, f: impl Fn(u8) -> bool) -> u32 {
        let (x0, y0) = ((tx * CELLS) as i32, (ty * CELLS) as i32);
        let mut n = 0;
        for y in y0..y0 + CELLS as i32 {
            for x in x0..x0 + CELLS as i32 {
                n += f(self.get(x, y)) as u32;
            }
        }
        n
    }

    /// The cells a rectangle (world pixels) overlaps, as (x0, y0, x1, y1) inclusive.
    pub fn cells_of_rect(x: f32, y: f32, w: f32, h: f32) -> (i32, i32, i32, i32) {
        let c = CELL as f32;
        ((x / c).floor() as i32, (y / c).floor() as i32, ((x + w - 0.001) / c).floor() as i32, ((y + h - 0.001) / c).floor() as i32)
    }
}

/// How far round a cell [`Ground::smooth`] looks, in cells (a disc of this radius: 21 cells).
pub const SMOOTH_REACH: f32 = 2.5;

/// The cells whose centres lie inside the ellipse at `center` with half axes `rx`, `ry` (world
/// pixels; a circle when they are equal), or with `ring` only those of a band that many pixels
/// wide along its outline (half inside, half outside). An ellipse smaller than a cell still has
/// the cell under its middle.
pub fn ellipse_cells(center: (f32, f32), rx: f32, ry: f32, ring: Option<f32>) -> Vec<(i32, i32)> {
    let c = CELL as f32;
    let half = ring.map_or(0.0, |w| w.max(c * 0.5) * 0.5);
    let (ox, oy) = ((rx + half).max(c * 0.5), (ry + half).max(c * 0.5));
    let (ix, iy) = (rx - half, ry - half);
    let inside = |dx: f32, dy: f32, ax: f32, ay: f32| (dx / ax).powi(2) + (dy / ay).powi(2) <= 1.0;
    let (x0, x1) = (((center.0 - ox) / c).floor() as i32, ((center.0 + ox) / c).ceil() as i32);
    let (y0, y1) = (((center.1 - oy) / c).floor() as i32, ((center.1 + oy) / c).ceil() as i32);
    let mut out = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = ((x as f32 + 0.5) * c - center.0, (y as f32 + 0.5) * c - center.1);
            if inside(dx, dy, ox, oy) && !(ring.is_some() && ix > 0.0 && iy > 0.0 && inside(dx, dy, ix, iy)) {
                out.push((x, y));
            }
        }
    }
    if out.is_empty() {
        out.push(((center.0 / c).floor() as i32, (center.1 / c).floor() as i32));
    }
    out
}

/// What the rules need of a chasm material ([`MaterialDef::is_chasm`]): how deep, what lies at
/// the bottom, whether a fall kills, the DC to catch the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chasm {
    /// World pixels (a tile is 32 px, 5 ft).
    pub depth: f32,
    pub floor: ChasmFloor,
    pub deadly: bool,
    pub fall_dc: u8,
}

impl Chasm {
    pub fn of(d: &MaterialDef) -> Option<Chasm> {
        d.is_chasm().then_some(Chasm { depth: d.depth, floor: d.floor, deadly: d.deadly, fall_dc: d.fall_dc })
    }

    /// Its depth in feet, as the rules count it: 5 ft a tile (32 world pixels), rounded down to
    /// whole feet.
    pub fn feet(&self) -> u32 {
        (self.depth.max(0.0) / crate::project::TILE_SIZE as f32 * 5.0) as u32
    }
}

/// Per map slot (a cell value minus one), what each material does: built when a map is
/// entered from its `materials` list and the database.
#[derive(Clone, Debug, Default)]
pub struct MaterialTable {
    /// Indexed by cell value (0 = no ground: walkable).
    pub walk: Vec<Walk>,
    pub step: Vec<String>,
    /// The chasm materials' numbers, by cell value (None: no chasm).
    pub chasm: Vec<Option<Chasm>>,
}

impl MaterialTable {
    pub fn new(materials: &[String], db: &crate::defs::Database) -> Self {
        Self::of_defs(materials, &db.materials)
    }

    /// [`MaterialTable::new`] from the material definitions alone (a map read beside the frame:
    /// `runtime/mapread.rs`).
    pub fn of_defs(materials: &[String], defs: &[MaterialDef]) -> Self {
        let mut t = MaterialTable { walk: vec![Walk::Walk], step: vec![String::new()], chasm: vec![None] };
        for id in materials {
            let d = defs.iter().find(|d| d.id == *id);
            t.walk.push(d.map_or(Walk::Walk, |d| d.walking()));
            t.step.push(d.map_or(String::new(), |d| d.step.clone()));
            t.chasm.push(d.and_then(Chasm::of));
        }
        t
    }

    /// The chasm of cell value `v` (None: no chasm).
    pub fn chasm_of(&self, v: u8) -> Option<Chasm> {
        self.chasm.get(v as usize).copied().flatten()
    }

    /// The map's chasm tiles: tile -> the cell value of its chasm. A tile is a chasm where at
    /// least half its cells are (as [`MaterialTable::tile_blocked`] counts a tile blocked) and the
    /// collision layer doesn't paint it *Walkable* (walked as ground: a deck is the way to bridge a
    /// chasm, the project check warns of such a tile no deck covers); one painted *Solid* is still a
    /// chasm (nobody walks in, whoever is pushed in falls); its chasm
    /// is the one of its middle cell, else the one most of its cells have. Found a chunk at a
    /// time, as [`MaterialTable::apply_to_tiles`]; nothing to look at on a map without one.
    pub fn chasm_tiles(&self, map: &crate::map::Map) -> std::collections::HashMap<(i32, i32), u8> {
        let mut out = std::collections::HashMap::new();
        let g = &map.ground;
        if g.is_empty() || self.chasm.iter().all(Option::is_none) {
            return out;
        }
        let auto = |tx: u32, ty: u32| map.collision_at(tx, ty) != crate::map::CollisionOverride::Walkable;
        let half = CELLS * CELLS;
        let (cw, ch) = g.chunks_size();
        for cy in 0..ch {
            for cx in 0..cw {
                let (tx0, ty0) = (cx * CHUNK_SIZE, cy * CHUNK_SIZE);
                let (tx1, ty1) = ((tx0 + CHUNK_SIZE).min(map.width), (ty0 + CHUNK_SIZE).min(map.height));
                match g.chunk(cx, cy) {
                    None => {}
                    Some(GroundChunk::Fill(v)) => {
                        if self.chasm_of(*v).is_some() {
                            for ty in ty0..ty1 {
                                for tx in tx0..tx1 {
                                    if auto(tx, ty) {
                                        out.insert((tx as i32, ty as i32), *v);
                                    }
                                }
                            }
                        }
                    }
                    Some(GroundChunk::Cells(_)) => {
                        for ty in ty0..ty1 {
                            for tx in tx0..tx1 {
                                if !auto(tx, ty) || g.count_in_tile(tx, ty, |v| self.chasm_of(v).is_some()) * 2 < half {
                                    continue;
                                }
                                let mid = g.get((tx * CELLS + CELLS / 2) as i32, (ty * CELLS + CELLS / 2) as i32);
                                let v = if self.chasm_of(mid).is_some() {
                                    mid
                                } else {
                                    let mut counts = [0u32; 256];
                                    for y in ty * CELLS..(ty + 1) * CELLS {
                                        for x in tx * CELLS..(tx + 1) * CELLS {
                                            counts[g.get(x as i32, y as i32) as usize] += 1;
                                        }
                                    }
                                    (0..=255u8).filter(|v| self.chasm_of(*v).is_some()).max_by_key(|v| counts[*v as usize]).unwrap_or(mid)
                                };
                                out.insert((tx as i32, ty as i32), v);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether the cell under world point (`x`, `y`) is a chasm's.
    pub fn chasm_cell(&self, g: &Ground, x: f32, y: f32) -> Option<Chasm> {
        let c = CELL as f32;
        self.chasm_of(g.get((x / c).floor() as i32, (y / c).floor() as i32))
    }

    /// [`MaterialTable::rect_blocked`] for a flier: chasm cells don't block it (it flies over).
    pub fn rect_blocked_flying(&self, g: &Ground, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (x0, y0, x1, y1) = Ground::cells_of_rect(x, y, w, h);
        (y0..=y1).any(|cy| {
            (x0..=x1).any(|cx| {
                let v = g.get(cx, cy);
                self.chasm_of(v).is_none() && self.walk_of(v).blocks_walking()
            })
        })
    }

    pub fn walk_of(&self, v: u8) -> Walk {
        self.walk.get(v as usize).copied().unwrap_or(Walk::Walk)
    }

    /// A tile counts as blocked for route planning when at least half its cells are (A* and
    /// the tile grid); movement itself tests the cells.
    pub fn tile_blocked(&self, g: &Ground, tx: u32, ty: u32) -> bool {
        g.count_in_tile(tx, ty, |v| self.walk_of(v).blocks_walking()) * 2 >= CELLS * CELLS
    }

    /// A tile stops shots when at least half its cells are solid.
    pub fn tile_blocks_shot(&self, g: &Ground, tx: u32, ty: u32) -> bool {
        g.count_in_tile(tx, ty, |v| self.walk_of(v) == Walk::Solid) * 2 >= CELLS * CELLS
    }

    /// Adds the ground to a map's tile grids (`solid`, `shot`: one entry per tile, from the tile
    /// layers and the collision overrides); tiles painted *Walkable* in the collision layer stay
    /// free, *Solid* ones are already set.
    ///
    /// The same answer as [`MaterialTable::tile_blocked`] / [`MaterialTable::tile_blocks_shot`]
    /// tile by tile, found a chunk at a time: a chunk of one value answers for all its tiles at
    /// once, the others count their own cells (a map of 1,024 x 1,024 tiles took 50 ms asking
    /// every tile's cells one by one, in the frame a map is entered).
    pub fn apply_to_tiles(&self, map: &crate::map::Map, solid: &mut [bool], shot: &mut [bool]) {
        let g = &map.ground;
        if g.is_empty() {
            return;
        }
        // What each value does, looked up once.
        let (mut blocks, mut stops) = ([false; 256], [false; 256]);
        for v in 0..256 {
            let w = self.walk_of(v as u8);
            (blocks[v], stops[v]) = (w.blocks_walking(), w == Walk::Solid);
        }
        let half = CELLS * CELLS;
        let mut mark = |tx: u32, ty: u32, walls: bool, shots: bool| {
            if map.collision_at(tx, ty) != crate::map::CollisionOverride::Auto {
                return;
            }
            let i = (ty * map.width + tx) as usize;
            if let Some(s) = solid.get_mut(i) {
                *s |= walls;
            }
            if let Some(s) = shot.get_mut(i) {
                *s |= shots;
            }
        };
        let (cw, ch) = g.chunks_size();
        for cy in 0..ch {
            for cx in 0..cw {
                let (tx0, ty0) = (cx * CHUNK_SIZE, cy * CHUNK_SIZE);
                let (tx1, ty1) = ((tx0 + CHUNK_SIZE).min(map.width), (ty0 + CHUNK_SIZE).min(map.height));
                match g.chunk(cx, cy) {
                    None => {}
                    Some(GroundChunk::Fill(v)) => {
                        let (walls, shots) = (blocks[*v as usize], stops[*v as usize]);
                        if walls || shots {
                            for ty in ty0..ty1 {
                                for tx in tx0..tx1 {
                                    mark(tx, ty, walls, shots);
                                }
                            }
                        }
                    }
                    Some(GroundChunk::Cells(cells)) => {
                        for ty in ty0..ty1 {
                            for tx in tx0..tx1 {
                                let (mut walls, mut shots) = (0, 0);
                                let (lx, ly) = ((tx - tx0) * CELLS, (ty - ty0) * CELLS);
                                for y in ly..ly + CELLS {
                                    for &v in &cells[(y * CHUNK_CELLS + lx) as usize..(y * CHUNK_CELLS + lx + CELLS) as usize] {
                                        walls += blocks[v as usize] as u32;
                                        shots += stops[v as usize] as u32;
                                    }
                                }
                                mark(tx, ty, walls * 2 >= half, shots * 2 >= half);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The footstep sound of the ground under a point (world pixels), if its material has one.
    pub fn step_at(&self, g: &Ground, x: f32, y: f32) -> Option<&str> {
        let c = CELL as f32;
        let v = g.get((x / c).floor() as i32, (y / c).floor() as i32);
        self.step.get(v as usize).filter(|s| !s.is_empty()).map(String::as_str)
    }

    /// Whether any cell under the rectangle (world pixels) blocks walking.
    pub fn rect_blocked(&self, g: &Ground, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (x0, y0, x1, y1) = Ground::cells_of_rect(x, y, w, h);
        (y0..=y1).any(|cy| (x0..=x1).any(|cx| self.walk_of(g.get(cx, cy)).blocks_walking()))
    }

    /// [`MaterialTable::rect_blocked`] where a cell that blocks walking stops only when `stops` says
    /// so of its value and its middle (world pixels): a deck over a chasm's cells.
    pub fn rect_blocked_where(&self, g: &Ground, x: f32, y: f32, w: f32, h: f32, stops: impl Fn(u8, gfx::prelude::Vec2) -> bool) -> bool {
        let (x0, y0, x1, y1) = Ground::cells_of_rect(x, y, w, h);
        let c = CELL as f32;
        (y0..=y1).any(|cy| {
            (x0..=x1).any(|cx| {
                let v = g.get(cx, cy);
                self.walk_of(v).blocks_walking() && stops(v, gfx::prelude::vec2((cx as f32 + 0.5) * c, (cy as f32 + 0.5) * c))
            })
        })
    }
}

/// A map's tile grids for walking and shots: the collision layer's solid tiles, with the painted
/// ground's ([`MaterialTable::apply_to_tiles`]) and without (`walls`). Pure data of the map and
/// the material definitions, so a map read beside the frame has them made there too.
pub struct TileGrids {
    pub solid: Vec<bool>,
    pub shot: Vec<bool>,
    pub walls: Vec<bool>,
    pub table: MaterialTable,
    /// The chasm tiles ([`MaterialTable::chasm_tiles`]).
    pub chasms: std::collections::HashMap<(i32, i32), u8>,
}

impl TileGrids {
    pub fn of(map: &crate::map::Map, defs: &[MaterialDef]) -> TileGrids {
        let mut solid = map.compute_solid();
        let mut shot = solid.clone();
        let walls = solid.clone();
        let table = MaterialTable::of_defs(&map.materials, defs);
        table.apply_to_tiles(map, &mut solid, &mut shot);
        let chasms = table.chasm_tiles(map);
        TileGrids { solid, shot, walls, table, chasms }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ground's tiles found a chunk at a time are the tiles found one by one: whole chunks of
    /// one value, painted chunks, the map's last part chunk, the collision layer's overrides.
    #[test]
    fn tiles_from_chunks_are_tiles_one_by_one() {
        let mut db = crate::defs::Database::default();
        for (id, walk) in [("water", Walk::Low), ("rock", Walk::Solid), ("grass", Walk::Walk)] {
            let mut m = MaterialDef::fresh(id);
            m.walk = walk;
            db.materials.push(m);
        }
        db.reindex();
        let mut map = crate::map::Map::new("m", CHUNK_SIZE * 3 + 5, CHUNK_SIZE * 2 + 3);
        map.materials = vec!["grass".into(), "water".into(), "rock".into()];
        map.ground.fill(1);
        // A whole chunk of rock, a whole one of water, and blots of each across chunk borders.
        let span = (CHUNK_SIZE * crate::project::TILE_SIZE) as f32;
        map.ground.paint_rect((span, 0.0), (span * 2.0 - 1.0, span - 1.0), 3);
        map.ground.paint_rect((span * 2.0, span), (span * 3.0 - 1.0, span * 2.0 - 1.0), 2);
        let mut seed = 7u32;
        for _ in 0..60 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let (x, y) = ((seed >> 8) % (map.width * 32), (seed >> 4) % (map.height * 32));
            map.ground.paint_circle((x as f32, y as f32), 10.0 + (seed % 40) as f32, 1 + (seed % 3) as u8);
        }
        map.set_collision(1, 1, crate::map::CollisionOverride::Walkable);
        map.set_collision(CHUNK_SIZE + 2, 3, crate::map::CollisionOverride::Walkable);
        let t = MaterialTable::new(&map.materials, &db);
        let n = (map.width * map.height) as usize;
        let (mut solid, mut shot) = (vec![false; n], vec![false; n]);
        t.apply_to_tiles(&map, &mut solid, &mut shot);
        let mut walls = 0;
        for ty in 0..map.height {
            for tx in 0..map.width {
                let i = (ty * map.width + tx) as usize;
                let auto = map.collision_at(tx, ty) == crate::map::CollisionOverride::Auto;
                assert_eq!(solid[i], auto && t.tile_blocked(&map.ground, tx, ty), "walking at {tx},{ty}");
                assert_eq!(shot[i], auto && t.tile_blocks_shot(&map.ground, tx, ty), "shots at {tx},{ty}");
                walls += solid[i] as u32;
            }
        }
        assert!(walls > CHUNK_SIZE * CHUNK_SIZE && walls < n as u32, "a mix of blocked and free tiles: {walls}");
        assert!(!solid[(map.width + 1) as usize], "painted walkable stays free");
    }

    /// The distance of a cell inside a material to its border is the one found by looking at every
    /// other cell, capped at the reach, the same whichever window it is asked with (chunks meet
    /// without seams), and none outside the material; past the map's edge the material goes on.
    #[test]
    fn distances_inside_are_exact_and_the_same_from_every_window() {
        let mut g = Ground::new(24, 20);
        g.fill(1);
        g.paint_ellipse((380.0, 300.0), 260.0, 170.0, None, 2);
        g.paint_circle((330.0, 260.0), 20.0, 1);
        g.paint_rect((0.0, 0.0), (90.0, 639.0), 2);
        let (gw, gh) = g.size();
        let reach = 13u32;
        let slowly = |x: i32, y: i32| -> f32 {
            if g.get(x, y) != 2 {
                return 0.0;
            }
            let mut best = f32::MAX;
            for yy in y - reach as i32 - 1..=y + reach as i32 + 1 {
                for xx in x - reach as i32 - 1..=x + reach as i32 + 1 {
                    if g.get(xx.clamp(0, gw as i32 - 1), yy.clamp(0, gh as i32 - 1)) != 2 {
                        best = best.min((((xx - x).pow(2) + (yy - y).pow(2)) as f32).sqrt());
                    }
                }
            }
            (best - 0.5).clamp(0.0, reach as f32)
        };
        let whole = distances_inside(&g, 2, (0, 0), (gw, gh), reach, &|_| false);
        for y in 0..gh as i32 {
            for x in 0..gw as i32 {
                let d = whole[(y * gw as i32 + x) as usize];
                assert!((d - slowly(x, y)).abs() < 1e-3, "cell {x},{y}: {d} against {}", slowly(x, y));
            }
        }
        // A window elsewhere (reaching past the map's edge) finds the same distances.
        let (x0, y0, w, h) = (-3, 37, 40u32, 30u32);
        let part = distances_inside(&g, 2, (x0, y0), (w, h), reach, &|_| false);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let (cx, cy) = (x0 + x, y0 + y);
                if cx < 0 || cy < 0 || cx >= gw as i32 || cy >= gh as i32 {
                    continue;
                }
                assert!((part[(y * w as i32 + x) as usize] - whole[(cy * gw as i32 + cx) as usize]).abs() < 1e-3, "cell {cx},{cy}");
            }
        }
        // The deep middle is capped at the reach; the cells along the left edge of the map, inside
        // the band of material 2 there, see no border past the edge.
        assert!(whole.contains(&(reach as f32)));
        assert!(whole[(10 * gw) as usize] > 5.0, "no border at the map's edge");
        assert_eq!(whole[(5 * gw + 60) as usize], 0.0, "grass has no distance");
    }

    /// A deck over water (a material that lies over its neighbours) is no border: the water beside
    /// it is as far from the shore as without it, the deck's cells get the water's distance, and a
    /// deck reaching the land still meets it there.
    #[test]
    fn a_deck_over_water_is_no_border() {
        let mut g = Ground::new(12, 12);
        g.fill(1);
        g.paint_rect((0.0, 0.0), (383.0, 95.0), 2);
        // Water below the shore (rows 12..), a deck strip from the shore into it (columns 20..24).
        g.paint_rect((0.0, 96.0), (383.0, 383.0), 1);
        g.paint_rect((160.0, 96.0), (199.0, 300.0), 3);
        let (gw, gh) = g.size();
        let reach = 20;
        let plain = distances_inside(&g, 1, (0, 0), (gw, gh), reach, &|_| false);
        let over = distances_inside(&g, 1, (0, 0), (gw, gh), reach, &|c| c == 3);
        let at = |d: &[f32], x: u32, y: u32| d[(y * gw + x) as usize];
        // Beside the deck: without the option the deck is a border, with it only the shore is.
        assert!(at(&plain, 18, 30) < 2.0, "{}", at(&plain, 18, 30));
        assert!((at(&over, 18, 30) - (30.0 - 12.0 + 0.5)).abs() < 1e-3, "{}", at(&over, 18, 30));
        // Water far from both: the same.
        assert_eq!(at(&plain, 5, 20), at(&over, 5, 20));
        // The deck's cells take the water's distance; next to the shore it is near.
        assert!((at(&over, 22, 30) - 18.5).abs() < 1e-3 && at(&over, 22, 12) < 1.0);
        assert_eq!(at(&plain, 22, 30), 0.0, "a deck without the option has none");
        // The same from another window (chunks agree).
        let part = distances_inside(&g, 1, (10, 20), (20, 20), reach, &|c| c == 3);
        assert!((0..20).all(|y| (0..20).all(|x| (part[(y * 20 + x) as usize] - at(&over, x + 10, y + 20)).abs() < 1e-3)));
    }

    /// A material's fade reaches its width in cells and a little more; none without a shore.
    #[test]
    fn a_shore_reaches_its_width() {
        let mut m = MaterialDef::fresh("water");
        assert_eq!(m.shore_cells(), 0);
        m.shore = Some(Shore { width: 3.0, ..Default::default() });
        assert_eq!(m.shore_cells(), 13);
        m.shore = Some(Shore { width: 99.0, ..Default::default() });
        assert!(m.shore_cells() as f32 * 4.0 <= 255.0, "the cell textures keep it in a byte");
        m.shore = Some(Shore { strength: 0.0, ..Default::default() });
        assert_eq!(m.shore_cells(), 0);
    }

    #[test]
    fn rectangles_take_the_cells_inside() {
        let mut g = Ground::new(4, 4);
        // A 1 x 2 tile rectangle at tile (1, 1): 4 x 8 cells, either corner first.
        let n = g.paint_rect((64.0, 96.0), (32.0, 32.0), 3).len();
        assert_eq!(n, 4 * 8);
        assert_eq!((g.get(4, 4), g.get(7, 11), g.get(8, 4), g.get(4, 12), g.get(3, 4)), (3, 3, 0, 0, 0));
        // An empty one paints nothing.
        assert!(g.paint_rect((40.0, 40.0), (40.0, 90.0), 5).is_empty());
    }

    #[test]
    fn cells_across_chunks_and_compaction() {
        let mut g = Ground::new(40, 40);
        assert!(g.is_empty());
        assert_eq!(g.size(), (160, 160));
        for &(x, y) in &[(0, 0), (127, 127), (128, 127), (159, 159)] {
            assert_eq!(g.set(x, y, 3), 0);
            assert_eq!(g.get(x, y), 3);
        }
        assert_eq!(g.get(-1, 0), 0);
        assert_eq!(g.get(160, 0), 0);
        assert_eq!(g.set(500, 0, 7), 7, "outside: ignored");
        assert!(g.rev(0, 0) > 0 && g.rev(1, 1) > 0);
        g.fill(2);
        g.set(5, 5, 9);
        g.set(5, 5, 2);
        g.compact();
        assert_eq!(g.chunk(0, 0), Some(&GroundChunk::Fill(2)));
        assert_eq!(g.used().into_iter().collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn round_trip_through_postcard() {
        let mut g = Ground::new(70, 33);
        g.fill(1);
        g.paint_circle((300.0, 200.0), 40.0, 4);
        let back: Ground = postcard::from_bytes(&postcard::to_stdvec(&g).unwrap()).unwrap();
        assert_eq!(back.validate(70, 33), Ok(()));
        assert_eq!(back.size(), g.size());
        for y in 0..g.size().1 as i32 {
            for x in 0..g.size().0 as i32 {
                assert_eq!(back.get(x, y), g.get(x, y));
            }
        }
        assert!(back.validate(71, 33).is_err());
    }

    #[test]
    fn brushes_lines_and_fill() {
        let mut g = Ground::new(10, 10);
        let c = g.paint_circle((80.0, 80.0), 12.0, 1);
        assert!(!c.is_empty() && c.iter().all(|&(_, _, old)| old == 0));
        assert_eq!(g.get(10, 10), 1, "the centre cell");
        assert_eq!(g.get(0, 0), 0);
        g.paint_line((0.0, 300.0), (319.0, 300.0), 16.0, 2);
        assert!((0..40).all(|x| g.get(x, 37) == 2), "a road across the map");
        // The road cuts the map in two: filling above it leaves the cells below.
        let filled = g.flood_fill(0, 0, 3);
        assert!(!filled.is_empty());
        assert_eq!(g.get(0, 0), 3);
        assert_eq!(g.get(0, 39), 0);
        assert_eq!(g.get(10, 10), 1, "another material isn't filled");
    }

    /// An ellipse fills exactly the cells whose middles lie in it; a ring only those of its band;
    /// a circle is an ellipse with equal half axes.
    #[test]
    fn ellipses_and_rings_take_the_cells_of_their_area() {
        let in_ellipse = |x: i32, y: i32, cx: f32, cy: f32, rx: f32, ry: f32| (((x as f32 + 0.5) * 8.0 - cx) / rx).powi(2) + (((y as f32 + 0.5) * 8.0 - cy) / ry).powi(2) <= 1.0;
        let mut g = Ground::new(16, 16);
        let changed = g.paint_ellipse((200.0, 180.0), 120.0, 64.0, None, 4);
        let (w, h) = g.size();
        let mut n = 0;
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let inside = in_ellipse(x, y, 200.0, 180.0, 120.0, 64.0);
                assert_eq!(g.get(x, y) == 4, inside, "cell {x},{y}");
                n += inside as usize;
            }
        }
        assert_eq!(changed.len(), n);
        // Wider than tall, and symmetric about its middle (25, 22.5 in cells).
        assert_eq!(g.get(25 - 14, 22), 4);
        assert_eq!(g.get(25, 22 - 14), 0);
        assert_eq!(g.get(25 - 14, 22), g.get(24 + 14, 22));
        // A ring 16 px wide along a circle of 80: the middle is left, the band is painted.
        let mut r = Ground::new(16, 16);
        r.paint_ellipse((256.0, 256.0), 80.0, 80.0, Some(16.0), 2);
        assert_eq!(r.get(32, 32), 0, "the middle stays");
        assert_eq!(r.get(32 + 9, 31), 2, "on the circle");
        assert_eq!(r.get(32 + 12, 31), 0, "past the band");
        // A tiny one still paints the cell under its middle.
        assert_eq!(r.paint_ellipse((4.0, 4.0), 1.0, 1.0, None, 3).len(), 1);
    }

    /// Smoothing takes off a square's corners and fills a notch, but leaves a plain area and
    /// a straight edge alone.
    #[test]
    fn smoothing_rounds_corners_and_keeps_straight_edges() {
        let mut g = Ground::new(8, 8);
        g.fill(1);
        g.paint_rect((64.0, 64.0), (192.0, 192.0), 2);
        let corner = (8, 8);
        assert_eq!(g.get(corner.0, corner.1), 2);
        let changed = g.smooth((64.0, 64.0), 24.0);
        assert_eq!(g.get(corner.0, corner.1), 1, "the corner cell went");
        assert!(changed.iter().all(|c| c.2 == 2 && c.3 == 1));
        // Along the middle of an edge nothing changes.
        assert!(g.smooth((128.0, 64.0), 8.0).is_empty(), "a straight edge stays");
        // Inside, one material only: nothing.
        assert!(g.smooth((128.0, 128.0), 16.0).is_empty());
        // A notch of one cell in the square is filled.
        g.set(15, 8, 1);
        g.smooth((15.0 * 8.0 + 4.0, 8.0 * 8.0 + 4.0), 4.0);
        assert_eq!(g.get(15, 8), 2);
    }

    #[test]
    fn polygons_fill_the_cells_inside() {
        let mut g = Ground::new(4, 4);
        // A triangle over the top-left tile's diagonal half.
        let c = g.paint_polygon(&[(0.0, 0.0), (32.0, 0.0), (0.0, 32.0)], 5);
        assert_eq!(g.get(0, 0), 5);
        assert_eq!(g.get(3, 3), 0, "past the diagonal");
        assert_eq!(c.len(), 6, "cells with their centres inside: 3 + 2 + 1");
        assert!(g.paint_polygon(&[(0.0, 0.0), (32.0, 0.0)], 5).is_empty());
    }

    #[test]
    fn tiles_count_blocked_when_half_their_cells_are() {
        let mut g = Ground::new(4, 4);
        let t = MaterialTable { walk: vec![Walk::Walk, Walk::Walk, Walk::Low, Walk::Solid], step: vec![String::new(); 4], ..Default::default() };
        g.fill(1);
        // Tile (0,0): 8 of 16 cells water.
        for y in 0..2 {
            for x in 0..4 {
                g.set(x, y, 2);
            }
        }
        assert!(t.tile_blocked(&g, 0, 0));
        assert!(!t.tile_blocks_shot(&g, 0, 0), "water lets shots pass");
        // Tile (1,0): 4 cells of rock: walkable for planning, but a hitbox over them is blocked.
        for y in 0..2 {
            for x in 4..6 {
                g.set(x, y, 3);
            }
        }
        assert!(!t.tile_blocked(&g, 1, 0));
        assert!(t.rect_blocked(&g, 34.0, 2.0, 10.0, 10.0));
        assert!(!t.rect_blocked(&g, 50.0, 20.0, 10.0, 10.0));
        assert!(!t.tile_blocked(&g, 3, 3));
    }

    /// A material without the chasm's fields is flat ground; the fields left out of a file are the
    /// `Default`'s, and only those that differ from it are written.
    #[test]
    fn chasm_fields_default_and_read_back() {
        let m: MaterialDef = ron::from_str(r#"(id: "g", name: "G", texture: "materials/g.png")"#).unwrap();
        assert_eq!(m, MaterialDef { id: "g".into(), name: "G".into(), texture: "materials/g.png".into(), ..Default::default() });
        assert!(!m.is_chasm() && m.depth == 0.0 && m.floor == ChasmFloor::Dark && !m.deadly && m.fall_dc == FALL_DC && m.wall_texture.is_empty());
        assert_eq!(MaterialDef::fresh("x").fall_dc, 12);
        let text = ron::to_string(&m).unwrap();
        for field in ["depth", "floor", "deadly", "fall_dc", "wall_texture"] {
            assert!(!text.contains(field), "{field} written at its default: {text}");
        }
        let pit = MaterialDef { depth: 320.0, floor: ChasmFloor::Lava, deadly: true, fall_dc: 15, wall_texture: "materials/rock.png".into(), ..m.clone() };
        assert_eq!(ron::from_str::<MaterialDef>(&ron::to_string(&pit).unwrap()).unwrap(), pit);
        assert!(pit.files().contains(&&"materials/rock.png".to_string()));
        assert_eq!(ChasmFloor::ALL.map(ChasmFloor::code), [1, 2, 3]);
    }

    /// A chasm is never walked on and never stops sight or shots, whatever its *Walk* says; it is
    /// a hole on the inked map; only a water floor draws it as water.
    #[test]
    fn a_chasm_is_low_whatever_its_walk_says() {
        for walk in Walk::ALL {
            let m = MaterialDef { walk, depth: 64.0, ..MaterialDef::fresh("c") };
            assert_eq!(m.walking(), Walk::Low, "{walk:?}");
            let flat = MaterialDef { depth: 0.0, ..m.clone() };
            assert_eq!(flat.walking(), walk);
            let t = MaterialTable::of_defs(&["c".into()], std::slice::from_ref(&m));
            let mut g = Ground::new(1, 1);
            g.fill(1);
            assert!(t.tile_blocked(&g, 0, 0) && !t.tile_blocks_shot(&g, 0, 0), "{walk:?}");
        }
        let lava = MaterialDef { depth: 200.0, floor: ChasmFloor::Lava, frames: 4, fps: 4.0, ..MaterialDef::fresh("l") };
        assert_eq!(lava.map_kind(), MapKind::Void, "moving lava at the bottom is still a hole");
        assert!(lava.water_look().is_none());
        let wet = MaterialDef { floor: ChasmFloor::Water, ..lava.clone() };
        assert_eq!(wet.water_look(), Some(chasm_water()));
        let own = WaterLook { clearness: 30.0, ..chasm_water() };
        assert_eq!(MaterialDef { water: Some(own.clone()), ..wet.clone() }.water_look(), Some(own.clone()));
        assert!(MaterialDef { water: Some(own.clone()), ..lava }.water_look().is_none(), "the floor decides");
        assert_eq!(MaterialDef { water: Some(own.clone()), ..MaterialDef::fresh("pond") }.water_look(), Some(own));
    }
}
