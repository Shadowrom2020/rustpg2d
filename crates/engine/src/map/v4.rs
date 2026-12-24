//! The reader of map format 4 as it was until 0.45.0, for the one conversion of the shipped maps (`examples/convert_maps.rs`).
#![allow(dead_code)]

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use super::{EdgeLinks, Map, Zone, MAX_MAP_SIZE};
use crate::entity::EntityInstance;
use crate::events::Trigger;

const MAGIC: &[u8; 6] = b"R2DMAP";
pub const FORMAT_VERSION: u32 = 4;

/// A decoration as the binary part of a map file holds it (the layout of version 3, frozen):
/// [`crate::decor::Decor`] without its angle, which goes into [`Meta::decor_angles`].
#[derive(Clone, Copy, Serialize, Deserialize)]
struct FileDecor {
    def: u16,
    x: i32,
    y: i32,
    flip: bool,
    state: u8,
    layer: crate::decor::DecorLayer,
}

impl FileDecor {
    fn decor(self) -> crate::decor::Decor {
        crate::decor::Decor { def: self.def, x: self.x, y: self.y, flip: self.flip, state: self.state, layer: self.layer, angle: 0 }
    }
}

/// The painted ground and decorations (postcard: fields by position; the layout of version 3,
/// frozen).
#[derive(Deserialize)]
struct Core3 {
    name: String,
    width: u32,
    height: u32,
    collision: Vec<u8>,
    meta: String,
    materials: Vec<String>,
    ground: crate::ground::Ground,
    decor_defs: Vec<String>,
    decor: Vec<FileDecor>,
}

/// Everything on a map that isn't tile data: the RON part of a map file, and (as
/// `map::MapObjects`) the editor's undo snapshot of it. A new map property is added here, in
/// [`Meta::of`] and [`Meta::apply`], and nowhere else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub entities: Vec<EntityInstance>,
    pub zones: Vec<Zone>,
    pub edges: EdgeLinks,
    pub triggers: Vec<Trigger>,
    pub next_uid: u32,
    pub background: [u8; 3],
    pub music: String,
    pub lighting: crate::map::MapLighting,
    pub fog: bool,
    /// Clear weather isn't written (maps without weather stay as they were).
    #[serde(skip_serializing_if = "crate::map::Weather::is_clear")]
    pub weather: crate::map::Weather,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parallax: Vec<crate::map::ParallaxLayer>,
    /// The map's battle music: None = the project's, `""` = none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battle_music: Option<String>,
    /// The decorations turned by an angle (0.42, [`crate::decor::Decor::angle`]): their place in
    /// the file's list of decorations and the angle. Only in a map file (written by [`encode`],
    /// read by [`decode`]); empty in the editor's snapshots of a map's objects.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decor_angles: Vec<(u32, i16)>,
    /// The map's wind (0.42); the default breeze isn't written.
    #[serde(skip_serializing_if = "crate::map::Wind::is_default")]
    pub wind: crate::map::Wind,
    /// The ways its bodies of water flow (0.42).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub water_ways: Vec<crate::map::WaterWay>,
}

impl Meta {
    /// A copy of the map's objects and settings.
    pub fn of(map: &Map) -> Meta {
        Meta {
            entities: map.entities.clone(),
            zones: map.zones.clone(),
            edges: map.edges.clone(),
            triggers: map.triggers.clone(),
            next_uid: map.next_uid,
            background: map.background,
            music: map.music.clone(),
            lighting: map.lighting,
            fog: map.fog,
            weather: map.weather,
            parallax: map.parallax.clone(),
            battle_music: map.battle_music.clone(),
            decor_angles: Vec::new(),
            wind: map.wind,
            water_ways: map.water_ways.clone(),
        }
    }

    /// Puts these objects and settings onto `map` (its tiles stay).
    pub fn apply(&self, map: &mut Map) {
        map.entities = self.entities.clone();
        map.zones = self.zones.clone();
        map.edges = self.edges.clone();
        map.triggers = self.triggers.clone();
        map.next_uid = self.next_uid;
        map.background = self.background;
        map.music = self.music.clone();
        map.lighting = self.lighting;
        map.fog = self.fog;
        map.weather = self.weather;
        map.parallax = self.parallax.clone();
        map.battle_music = self.battle_music.clone();
        map.wind = self.wind;
        map.water_ways = self.water_ways.clone();
    }
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            entities: vec![],
            zones: vec![],
            edges: EdgeLinks::default(),
            triggers: vec![],
            next_uid: 1,
            background: [20, 20, 28],
            music: String::new(),
            lighting: Default::default(),
            fog: false,
            weather: Default::default(),
            parallax: Vec::new(),
            battle_music: None,
            decor_angles: Vec::new(),
            wind: Default::default(),
            water_ways: Vec::new(),
        }
    }
}

/// `Meta` with its objects kept as text: read when `Meta` itself fails, so one entity, zone or
/// trigger that can't be read (a hand edit, a newer version's variant) costs only itself.
#[derive(Deserialize)]
#[serde(default)]
struct MetaLenient {
    entities: Vec<Box<ron::value::RawValue>>,
    zones: Vec<Box<ron::value::RawValue>>,
    edges: EdgeLinks,
    triggers: Vec<Box<ron::value::RawValue>>,
    next_uid: u32,
    background: [u8; 3],
    music: String,
    lighting: crate::map::MapLighting,
    fog: bool,
    weather: crate::map::Weather,
    parallax: Vec<crate::map::ParallaxLayer>,
    battle_music: Option<String>,
    decor_angles: Vec<(u32, i16)>,
    wind: crate::map::Wind,
    water_ways: Vec<crate::map::WaterWay>,
}

impl Default for MetaLenient {
    fn default() -> Self {
        let d = Meta::default();
        MetaLenient { entities: vec![], zones: vec![], edges: d.edges, triggers: vec![], next_uid: d.next_uid, background: d.background, music: d.music, lighting: d.lighting, fog: d.fog, weather: d.weather, parallax: d.parallax, battle_music: None, decor_angles: Vec::new(), wind: d.wind, water_ways: Vec::new() }
    }
}

/// The map's objects: all of them, or (when one can't be read) all the others, each left-out
/// one reported through `warn`.
fn parse_meta(text: &str, warn: &mut dyn FnMut(String)) -> Result<Meta> {
    let whole = match ron::from_str::<Meta>(text) {
        Ok(m) => return Ok(m),
        Err(e) => e,
    };
    let l: MetaLenient = ron::from_str(text).with_context(|| format!("parsing map objects: {whole}"))?;
    let mut m = Meta { entities: vec![], zones: vec![], edges: l.edges, triggers: vec![], next_uid: l.next_uid, background: l.background, music: l.music, lighting: l.lighting, fog: l.fog, weather: l.weather, parallax: l.parallax, battle_music: l.battle_music, decor_angles: l.decor_angles, wind: l.wind, water_ways: l.water_ways };
    use crate::project::field_hint;
    for (i, raw) in l.entities.iter().enumerate() {
        match raw.into_rust::<EntityInstance>() {
            Ok(e) => m.entities.push(e),
            Err(e) => warn(format!("entity {} ({}, {}) can't be read and is left out: {e}", i + 1, field_hint(raw.get_ron(), "uid"), field_hint(raw.get_ron(), "def"))),
        }
    }
    for (i, raw) in l.zones.iter().enumerate() {
        match raw.into_rust::<Zone>() {
            Ok(z) => m.zones.push(z),
            Err(e) => warn(format!("zone {} ({}) can't be read and is left out: {e}", i + 1, field_hint(raw.get_ron(), "name"))),
        }
    }
    for (i, raw) in l.triggers.iter().enumerate() {
        match raw.into_rust::<Trigger>() {
            Ok(t) => m.triggers.push(t),
            Err(e) => warn(format!("map trigger {} can't be read and is left out: {e}", i + 1)),
        }
    }
    Ok(m)
}

/// The most tile data a map file may claim to hold (a 1024 x 1024 map with ten full layers is
/// about 40 MiB): a corrupt size prefix can't make the game allocate gigabytes.
const MAX_RAW: u32 = 256 << 20;

/// Reads a map file's bytes. Objects that can't be read are left out and logged (`[map]`);
/// [`decode_with`] hands them to the caller.
pub fn decode(bytes: &[u8]) -> Result<Map> {
    decode_with(bytes, &mut |w| eprintln!("[map] {w}"))
}

/// [`decode`], reporting every object that was left out through `warn`.
pub fn decode_with(bytes: &[u8], warn: &mut dyn FnMut(String)) -> Result<Map> {
    decode_parts(bytes, warn).map(|(map, _)| map)
}

/// The map, and its objects and settings as the file writes them ([`Meta`] in RON).
fn decode_parts(bytes: &[u8], warn: &mut dyn FnMut(String)) -> Result<(Map, String)> {
    if bytes.len() < 14 || &bytes[..6] != MAGIC {
        bail!("not an R(ust)PG map file");
    }
    let version = u32::from_le_bytes(bytes[6..10].try_into().unwrap());
    match version {
        FORMAT_VERSION => {}
        v if v < FORMAT_VERSION => bail!("older"),
        v => bail!("unsupported map format version {v} (newest supported: {FORMAT_VERSION})"),
    }
    let claimed = u32::from_le_bytes(bytes[10..14].try_into().unwrap());
    if claimed > MAX_RAW {
        bail!("corrupt map: {claimed} bytes of tile data claimed");
    }
    let raw = lz4_flex::decompress_size_prepended(&bytes[10..]).context("decompressing map")?;
    let c: Core3 = postcard::from_bytes(&raw).context("deserializing map")?;
    let meta = parse_meta(&c.meta, warn)?;
    let mut decor: Vec<crate::decor::Decor> = c.decor.into_iter().map(FileDecor::decor).collect();
    for &(i, angle) in &meta.decor_angles {
        if let Some(d) = decor.get_mut(i as usize) {
            d.angle = angle;
        }
    }
    let map = Map {
        name: c.name,
        width: c.width,
        height: c.height,
        materials: c.materials,
        ground: c.ground,
        decor_defs: c.decor_defs,
        decor,
        collision: c.collision,
        entities: meta.entities,
        zones: meta.zones,
        edges: meta.edges,
        triggers: meta.triggers,
        next_uid: meta.next_uid,
        background: meta.background,
        music: meta.music,
        lighting: meta.lighting,
        fog: meta.fog,
        weather: meta.weather,
        parallax: meta.parallax,
        battle_music: meta.battle_music,
        wind: meta.wind,
        water_ways: meta.water_ways,
    };
    if map.width == 0 || map.height == 0 || map.width > MAX_MAP_SIZE || map.height > MAX_MAP_SIZE {
        bail!("corrupt map: {} x {} tiles", map.width, map.height);
    }
    if map.collision.len() != map.width as usize * map.height as usize {
        bail!("corrupt map: collision grid size mismatch");
    }
    if let Err(e) = map.ground.validate(map.width, map.height) {
        bail!("corrupt map: {e}");
    }
    if map.materials.len() > crate::ground::MAX_MATERIALS {
        bail!("corrupt map: {} ground materials", map.materials.len());
    }
    if map.decor.iter().any(|d| d.def as usize >= map.decor_defs.len()) {
        bail!("corrupt map: a decoration without its prop");
    }
    Ok((map, c.meta))
}

