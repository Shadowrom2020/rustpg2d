//! Binary map format, version 4 (R(ust)PG 0.41.0; the layout of version 3, painted maps of
//! 0.21, unchanged): `MAGIC | version (u32 LE) |
//! lz4(postcard(Core3))`, where `Core3` holds the painted ground (`materials`, `ground`), the
//! decorations (`decor_defs`, `decor`) and the collision in compact binary form, and everything
//! else (entities, zones, links, triggers, properties) as a RON string ([`Meta`]). RON is
//! self-describing, so new optional fields can be added to [`Meta`] without breaking existing maps.
//!
//! Older versions (maps written before 0.41.0) are refused with `project::MADE_BEFORE_041`.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::{EdgeLinks, Map, Zone, MAX_MAP_SIZE};
use crate::entity::EntityInstance;
use crate::events::Trigger;

const MAGIC: &[u8; 6] = b"R2DMAP";
pub const FORMAT_VERSION: u32 = 4;

#[derive(Serialize)]
struct CoreRef<'a> {
    name: &'a str,
    width: u32,
    height: u32,
    collision: &'a [u8],
    meta: String,
    materials: &'a [String],
    ground: &'a crate::ground::Ground,
    decor_defs: &'a [String],
    decor: Vec<FileDecor>,
}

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
    fn of(d: &crate::decor::Decor) -> FileDecor {
        FileDecor { def: d.def, x: d.x, y: d.y, flip: d.flip, state: d.state, layer: d.layer }
    }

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
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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

pub fn encode(map: &Map) -> Result<Vec<u8>> {
    let mut map = map.clone();
    map.compact();
    let mut meta = Meta::of(&map);
    meta.decor_angles = map.decor.iter().enumerate().filter(|(_, d)| d.angle != 0).map(|(i, d)| (i as u32, d.angle)).collect();
    let core = CoreRef {
        name: &map.name,
        width: map.width,
        height: map.height,
        collision: &map.collision,
        meta: ron::to_string(&meta).context("serializing map objects")?,
        materials: &map.materials,
        ground: &map.ground,
        decor_defs: &map.decor_defs,
        decor: map.decor.iter().map(FileDecor::of).collect(),
    };
    let raw = postcard::to_stdvec(&core).context("serializing map")?;
    let mut out = Vec::with_capacity(raw.len() / 4 + 16);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&lz4_flex::compress_prepend_size(&raw));
    Ok(out)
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
        v if v < FORMAT_VERSION => bail!(crate::project::MADE_BEFORE_041),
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

pub fn save(map: &Map, path: &Path) -> Result<()> {
    let bytes = encode(map)?;
    // (`sys::write` is atomic: a crash never leaves a half-written map.)
    crate::sys::write(path, &bytes).with_context(|| format!("writing {}", path.display()))
}

/// [`load`] with the objects that were left out reported through `warn` (the editor shows them
/// and backs the file up before it saves without them).
pub fn load_with(path: &Path, warn: &mut dyn FnMut(String)) -> Result<Map> {
    load_with_meta(path, warn).map(|(map, _)| map)
}

/// [`load_with`], and the file's objects and settings as they are written there ([`Meta`] in RON): the editor looks for
/// fields nobody reads in them.
pub fn load_with_meta(path: &Path, warn: &mut dyn FnMut(String)) -> Result<(Map, String)> {
    let bytes = crate::sys::read(path).with_context(|| format!("reading {}", path.display()))?;
    decode_parts(&bytes, warn).with_context(|| format!("loading map {}", path.display()))
}

pub fn load(path: &Path) -> Result<Map> {
    let bytes = crate::sys::read(path).with_context(|| format!("reading {}", path.display()))?;
    decode(&bytes).with_context(|| format!("loading map {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::EntityKind;
    use crate::map::CollisionOverride;

    /// Maps of the formats before 0.41.0 (1 and 2: tile maps; 3: the same layout as now) are
    /// refused with the one message; a newer one says so.
    #[test]
    fn maps_of_before_0_41_are_refused() {
        let good = encode(&Map::new("m", 8, 8)).unwrap();
        assert_eq!(u32::from_le_bytes(good[6..10].try_into().unwrap()), FORMAT_VERSION);
        for v in [1u32, 2, 3] {
            let mut old = good.clone();
            old[6..10].copy_from_slice(&v.to_le_bytes());
            assert_eq!(decode(&old).unwrap_err().to_string(), crate::project::MADE_BEFORE_041);
        }
        let mut newer = good.clone();
        newer[6..10].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
        assert!(decode(&newer).unwrap_err().to_string().contains("newest supported"));
    }

    #[test]
    fn battle_music_is_optional_in_maps() {
        // Older maps have none: the project's.
        let old: Meta = ron::from_str("(music: \"theme\")").unwrap();
        assert_eq!(old.battle_music, None);
        assert!(!ron::to_string(&old).unwrap().contains("battle_music"));
        // None at all, or a track of its own.
        for b in [Some(String::new()), Some("drums".to_string())] {
            let m = Meta { battle_music: b.clone(), ..Meta::default() };
            assert_eq!(ron::from_str::<Meta>(&ron::to_string(&m).unwrap()).unwrap().battle_music, b);
        }
    }

    /// A Drop zone (0.32) saves and loads with its height and landing; one without a landing
    /// reads with empty fields.
    #[test]
    fn drop_zones_round_trip() {
        use crate::map::{Zone, ZoneKind};
        let mut m = Map::new("m", 8, 8);
        let kind = ZoneKind::Drop { height_ft: 20, target_map: "cellar".into(), target_spawn: "bottom".into() };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "shaft".into(), x: 2, y: 3, w: 2, h: 2, kind: kind.clone(), triggers: vec![], loot: None, shape: Default::default() });
        assert_eq!(decode(&encode(&m).unwrap()).unwrap().zones[0].kind, kind);
        let bare: ZoneKind = ron::from_str("Drop(height_ft: 10)").unwrap();
        assert_eq!(bare, ZoneKind::Drop { height_ft: 10, target_map: String::new(), target_spawn: String::new() });
    }

    /// A World exit zone (0.38) saves and loads with its world map and place.
    #[test]
    fn world_exit_zones_round_trip() {
        use crate::map::{Zone, ZoneKind};
        let mut m = Map::new("m", 8, 8);
        let kind = ZoneKind::WorldExit { world: "region".into(), place: "village".into() };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "road_out".into(), x: 0, y: 3, w: 1, h: 2, kind: kind.clone(), triggers: vec![], loot: None, shape: Default::default() });
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!((back.zones[0].kind.clone(), back.zones[0].name.as_str()), (kind, "road_out"));
    }

    /// A Trap zone (0.32) saves and loads with its trap; one written with only some fields reads
    /// the rest as the defaults.
    #[test]
    fn trap_zones_round_trip() {
        use crate::map::{Zone, ZoneKind};
        use crate::srd::traps::{Reset, TrapSpec};
        let mut m = Map::new("m", 8, 8);
        let trap = TrapSpec { reset: Reset::After { hours: 24.0 }, ..TrapSpec::preset("poison_darts").unwrap() };
        let kind = ZoneKind::Trap { trap: trap.clone() };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "plate".into(), x: 2, y: 3, w: 1, h: 3, kind: kind.clone(), triggers: vec![], loot: None, shape: Default::default() });
        assert_eq!(decode(&encode(&m).unwrap()).unwrap().zones[0].kind, kind);
        let bare: ZoneKind = ron::from_str("Trap(trap: (fall_ft: 10))").unwrap();
        assert_eq!(bare, ZoneKind::Trap { trap: TrapSpec { fall_ft: 10, ..TrapSpec::default() } });
    }

    /// A spawner's *After time* is minutes of the game's clock: it saves and loads them; one
    /// without them (or with the `seconds` of before) waits an hour.
    #[test]
    fn respawn_minutes_round_trip() {
        use crate::map::{Respawn, Zone, ZoneKind};
        let mut m = Map::new("m", 8, 8);
        let kind = ZoneKind::Spawner { character: "giant-rat".into(), count: 2, respawn: Respawn::After { minutes: 90.0 } };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "den".into(), x: 2, y: 3, w: 4, h: 3, kind: kind.clone(), triggers: vec![], loot: None, shape: Default::default() });
        assert_eq!(decode(&encode(&m).unwrap()).unwrap().zones[0].kind, kind);
        assert!(Meta::of(&m).zones[0].kind == kind && ron::to_string(&Meta::of(&m)).unwrap().contains("After(minutes:90.0)"));
        for old in ["After()", "After(seconds: 30.0)"] {
            assert_eq!(ron::from_str::<Respawn>(old).unwrap(), Respawn::After { minutes: 60.0 }, "{old}");
        }
    }

    /// One map object that can't be read (a newer version's variant, a hand edit) is left out
    /// with a warning; the rest of the map loads.
    #[test]
    fn unreadable_objects_are_left_out() {
        let mut m = Map::new("m", 8, 8);
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "chest", 1.0, 2.0));
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Character, "guard", 3.0, 4.0));
        let core: Core3 = postcard::from_bytes(&lz4_flex::decompress_size_prepended(&encode(&m).unwrap()[10..]).unwrap()).unwrap();
        let broken = core.meta.replace("kind:Character", "kind:Dragon");
        assert_ne!(broken, core.meta);
        let mut warnings = Vec::new();
        let meta = parse_meta(&broken, &mut |w| warnings.push(w)).unwrap();
        assert_eq!(meta.entities.iter().map(|e| e.def.as_str()).collect::<Vec<_>>(), ["chest"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("entity 2 (uid 2, def \"guard\") can't be read"), "{}", warnings[0]);
        assert_eq!(meta.next_uid, m.next_uid);
        // Healthy objects parse in one go.
        parse_meta(&core.meta, &mut |_| panic!("healthy")).unwrap();
    }

    /// Version 3 keeps the painted ground.
    #[test]
    fn painted_ground_round_trips() {
        let mut m = Map::new("g", 50, 40);
        let grass = m.material_value("grass").unwrap();
        let water = m.material_value("water").unwrap();
        m.ground.fill(grass);
        m.ground.paint_circle((400.0, 300.0), 60.0, water);
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!(back.materials, ["grass", "water"]);
        assert_eq!(back.ground.get(50, 37), water);
        assert_eq!(back.ground.get(0, 0), grass);
        // A material nothing is painted with any more leaves the list when saving.
        m.ground.fill(water);
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!(back.materials, ["water"]);
        assert_eq!(back.ground.get(0, 0), 1);
    }

    /// Decorations round trip; props no decoration uses leave the list when saving.
    #[test]
    fn decorations_round_trip() {
        use crate::decor::{Decor, DecorLayer};
        let mut m = Map::new("d", 30, 20);
        let oak = m.decor_slot("oak");
        let gone = m.decor_slot("gone");
        let rock = m.decor_slot("rock");
        assert_eq!((oak, gone, rock), (0, 1, 2));
        m.decor.push(Decor { def: oak, x: 100, y: 200, flip: true, state: 0, layer: DecorLayer::Sorted, angle: 0 });
        m.decor.push(Decor { def: rock, x: -5, y: 640, flip: false, state: 1, layer: DecorLayer::Above, angle: 0 });
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!(back.decor_defs, ["oak", "rock"]);
        assert_eq!(back.decor.len(), 2);
        assert_eq!((back.decor_defs[back.decor[1].def as usize].as_str(), back.decor[1].x, back.decor[1].layer, back.decor[1].state), ("rock", -5, DecorLayer::Above, 1));
        assert!(back.decor[0].flip);
        // A decoration whose prop slot doesn't exist: a corrupt file.
        let mut bad = m.clone();
        bad.decor.push(Decor { def: 9, x: 0, y: 0, flip: false, state: 0, layer: DecorLayer::Flat, angle: 0 });
        let core = CoreRef { name: "d", width: 30, height: 20, collision: &bad.collision, meta: ron::to_string(&Meta::of(&bad)).unwrap(), materials: &[], ground: &bad.ground, decor_defs: &bad.decor_defs, decor: bad.decor.iter().map(FileDecor::of).collect() };
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes.extend_from_slice(&lz4_flex::compress_prepend_size(&postcard::to_stdvec(&core).unwrap()));
        assert!(decode(&bytes).is_err());
    }

    /// Angles beyond quarter turns (props placed freely, 0.42) survive the file: a decoration's in
    /// the RON part beside its frozen binary record, a placed thing's on its own entry; a map
    /// without angles writes none, and its quarter turns read back as they were.
    #[test]
    fn free_angles_round_trip() {
        use crate::decor::{Decor, DecorLayer};
        let mut m = Map::new("a", 20, 20);
        let shelf = m.decor_slot("bread_shelf");
        let mut d = Decor { def: shelf, x: 101, y: 73, flip: false, state: 0, layer: DecorLayer::Sorted, angle: 0 };
        d.set_turn(2);
        m.decor.push(d);
        let plain = encode(&m).unwrap();
        let back = decode(&plain).unwrap();
        assert_eq!((back.decor[0].turn(), back.decor[0].angle, back.decor[0].x), (2, 0, 101), "a quarter turn alone, as before");
        assert!(!ron::to_string(&Meta::of(&back)).unwrap().contains("decor_angles"));
        let mut d2 = d;
        d2.set_degrees(-30);
        m.decor.push(d2);
        let mut e = EntityInstance::new(m.alloc_uid(), EntityKind::Prop, "tavern_table", 50.5, 60.25);
        e.set_degrees(135 + 12);
        m.entities.push(e);
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!(back.decor[0].degrees(), 180);
        assert_eq!((back.decor[1].degrees(), back.decor[1].turn(), back.decor[1].angle), (330, 0, -30));
        let e = &back.entities[0];
        assert_eq!((e.degrees(), e.facing, e.angle, e.x, e.y), (147, crate::entity::Facing::Up, -33, 50.5, 60.25));
    }

    /// Corrupt files are refused with an error, never a panic (the game loads untrusted data).
    #[test]
    fn corrupt_maps_are_refused() {
        let mut m = Map::new("m", 40, 40);
        let v = m.material_value("grass").unwrap();
        m.ground.paint_circle((100.0, 100.0), 50.0, v);
        let good = encode(&m).unwrap();
        assert!(decode(&good).is_ok());
        // Truncated anywhere: an error.
        for cut in [0, 5, 9, 12, 14, 20, good.len() / 2, good.len() - 1] {
            assert!(decode(&good[..cut]).is_err(), "cut at {cut}");
        }
        // A size prefix claiming gigabytes.
        let mut huge = good.clone();
        huge[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge).unwrap_err().to_string().contains("claimed"));
        // A size the format can't hold.
        let mut bad = m.clone();
        bad.width = 0;
        assert!(decode(&encode(&bad).unwrap()).is_err());
    }

    #[test]
    fn roundtrip_max_size_map() {
        let mut m = Map::new("huge", 1024, 1024);
        let grass = m.material_value("grass").unwrap();
        let sand = m.material_value("sand").unwrap();
        m.ground.fill(grass);
        for k in 0..200 {
            let p = (k as f32 * 157.0 % 32768.0, k as f32 * 311.0 % 32768.0);
            m.ground.paint_circle(p, 40.0, sand);
        }
        let oak = m.decor_slot("oak");
        for k in 0..50_000 {
            m.decor.push(crate::decor::Decor { def: oak, x: k * 13 % 32768, y: k * 29 % 32768, flip: k % 2 == 0, state: 0, layer: crate::decor::DecorLayer::Sorted, angle: 0 });
        }
        m.set_collision(512, 512, CollisionOverride::Solid);
        m.music = "theme".into();
        m.lighting = crate::map::MapLighting { mode: crate::map::LightMode::Dark, darkness: 0.9, night_color: crate::skin::SkinColor::rgb(5, 5, 10), fixed_sun: false };
        m.fog = true;
        m.weather = crate::map::Weather::new(crate::map::WeatherKind::Snow, 0.3);
        let uid = m.alloc_uid();
        let mut chest = EntityInstance::new(uid, EntityKind::Prop, "chest", 1.5, 2.0);
        chest.container = Some(crate::defs::ContainerSpec {
            size: 6,
            items: vec![crate::inventory::ItemStack::new("key", 1)],
            locked_text: "locked".into(),
            ..Default::default()
        });
        m.entities.push(chest);
        // A placed character's own portrait lives in the map's RON part.
        let uid = m.alloc_uid();
        let mut tilda = EntityInstance::new(uid, EntityKind::Character, "merchant", 3.0, 4.0);
        tilda.portrait = Some("icons/portraits/tilda.png".into());
        m.entities.push(tilda);
        // A map without parallax layers writes nothing for them (older versions read it).
        assert!(!ron::to_string(&Meta::default()).unwrap().contains("parallax"));
        m.parallax.push(crate::map::ParallaxLayer { texture: "clouds".into(), factor: [1.0, 1.0], drift: [6.0, 2.0], above: true, alpha: 0.15, scale: 4.0, ..Default::default() });
        let bytes = encode(&m).unwrap();
        let back = decode(&bytes).unwrap();
        assert_eq!(back.parallax, m.parallax);
        assert_eq!((back.width, back.height), (1024, 1024));
        for (x, y) in [(0, 0), (1000, 999), (4095, 4095), (157 * 3 / 8, 311 * 3 / 8)] {
            assert_eq!(back.ground.get(x, y), m.ground.get(x, y));
        }
        assert_eq!(back.decor, m.decor);
        assert_eq!(back.collision_at(512, 512), CollisionOverride::Solid);
        assert_eq!(back.music, "theme");
        assert_eq!(back.lighting, m.lighting);
        assert!(back.fog);
        assert_eq!(back.weather, m.weather);
        assert_eq!(back.entities, m.entities);
        assert_eq!(back.next_uid, m.next_uid);
        // The wind and the water's ways (0.42) in the RON part; the default wind and no ways
        // aren't written (a map from before reads as the default breeze and no ways).
        assert!(!ron::to_string(&Meta::default()).unwrap().contains("wind") && !ron::to_string(&Meta::default()).unwrap().contains("water_ways"));
        assert_eq!((back.wind, back.water_ways.len()), (crate::map::Wind::default(), 0));
        m.wind = crate::map::Wind { toward: 200.0, strength: 0.8 };
        m.water_ways = vec![crate::map::WaterWay { at: (12.5, 30.0), way: crate::map::WaterFlow::Toward(180.0) }, crate::map::WaterWay { at: (3.0, 4.0), way: crate::map::WaterFlow::Still }];
        let back = decode(&encode(&m).unwrap()).unwrap();
        assert_eq!((back.wind, &back.water_ways), (m.wind, &m.water_ways));
    }

    #[test]
    fn parallax_layers_place_their_copies() {
        let l = crate::map::ParallaxLayer { factor: [0.25, 0.0], offset: [10.0, 0.0], drift: [2.0, 0.0], ..Default::default() };
        // Factor 0.25: the view moved 400 px, the layer 300 px less (it lags behind), drift 2 px/s.
        assert_eq!(l.origin([400.0, 50.0], 5.0), [400.0 * 0.75 + 10.0 + 10.0, 50.0]);
        // Repeating: from the copy left of the view to past its right edge.
        assert_eq!(crate::map::ParallaxLayer::copies(30.0, 100.0, true, 250.0, 520.0), (230.0, 3));
        assert_eq!(crate::map::ParallaxLayer::copies(30.0, 100.0, false, 250.0, 520.0), (30.0, 1));
        // A layer of an old map (only some fields) gets the defaults for the rest.
        let old: crate::map::ParallaxLayer = ron::from_str(r#"(texture: "sky")"#).unwrap();
        assert_eq!((old.alpha, old.scale, old.repeat, old.above), (1.0, 1.0, [true, true], false));
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode(b"hello world").is_err());
    }
}
