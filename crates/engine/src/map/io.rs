//! Binary map format, version 5 (R(ust)PG 0.45.0): `MAGIC | version (u32 LE) | lz4(postcard(Core))`,
//! where [`Core`] holds the painted ground (`materials`, `ground`), the decorations (`decor_defs`,
//! `decor`) and the collision in compact binary form, and everything else (entities, zones, links,
//! triggers, properties) as a RON string ([`Meta`]). RON is self-describing, so new optional fields
//! can be added to [`Meta`] without breaking existing maps. The binary part is read by position: a
//! new field changes the format's version, or goes into the `spare` bytes each decoration and each
//! chunk of the ground has for it (empty now; a version that doesn't know them says so and leaves
//! them out).
//!
//! Older versions (maps written before 0.45.0, which began with `R2DMAP`) are refused with
//! `project::MADE_BEFORE_045`.

use anyhow::{bail, Context, Result};
use ron::value::RawValue;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::Path;

use super::{EdgeLinks, Map, Zone, MAX_MAP_SIZE};
use crate::entity::EntityInstance;
use crate::events::Trigger;

const MAGIC: &[u8; 6] = b"RPGMAP";
/// What maps began with until 0.45.0 (versions 1 to 4): only to say what such a file is.
const OLD_MAGIC: &[u8; 6] = b"R2DMAP";
pub const FORMAT_VERSION: u32 = 5;

/// The binary part of a map file (postcard: fields by position).
#[derive(Serialize, Deserialize)]
struct Core<'a> {
    name: Cow<'a, str>,
    width: u32,
    height: u32,
    #[serde(borrow)]
    collision: Cow<'a, [u8]>,
    meta: Cow<'a, str>,
    materials: Cow<'a, [String]>,
    ground: Cow<'a, crate::ground::Ground>,
    /// Room for what a later version keeps of each chunk of the ground, in the ground's order
    /// (chunks beyond the list have nothing).
    ground_spare: Vec<Vec<u8>>,
    decor_defs: Cow<'a, [String]>,
    decor: Vec<FileDecor>,
}

/// A decoration as a map file holds it.
#[derive(Clone, Serialize, Deserialize)]
struct FileDecor {
    def: u16,
    x: i32,
    y: i32,
    flip: bool,
    state: u8,
    layer: crate::decor::DecorLayer,
    angle: i16,
    /// Room for what a later version keeps of a decoration.
    spare: Vec<u8>,
}

impl FileDecor {
    fn of(d: &crate::decor::Decor) -> FileDecor {
        FileDecor { def: d.def, x: d.x, y: d.y, flip: d.flip, state: d.state, layer: d.layer, angle: d.angle, spare: Vec::new() }
    }

    fn decor(&self) -> crate::decor::Decor {
        crate::decor::Decor { def: self.def, x: self.x, y: self.y, flip: self.flip, state: self.state, layer: self.layer, angle: self.angle }
    }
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
    /// The map's wind (0.42); the default breeze isn't written.
    #[serde(skip_serializing_if = "crate::map::Wind::is_default")]
    pub wind: crate::map::Wind,
    /// The ways its bodies of water flow (0.42).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub water_ways: Vec<crate::map::WaterWay>,
    /// The level the party is meant to have here (0.47); 0 = not said, not written.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub party_level: u32,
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
            wind: map.wind,
            water_ways: map.water_ways.clone(),
            party_level: map.party_level,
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
        map.party_level = self.party_level;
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
            wind: Default::default(),
            water_ways: Vec::new(),
            party_level: 0,
        }
    }
}

/// The map's objects: all of them, or (when one can't be read: a hand edit, a newer version's
/// variant) all the others, each left-out one reported through `warn`.
fn parse_meta(text: &str, warn: &mut dyn FnMut(String)) -> Result<Meta> {
    let whole = match ron::from_str::<Meta>(text) {
        Ok(m) => return Ok(m),
        Err(e) => e,
    };
    // The objects as they are written (what else the text holds is passed over): those that can't
    // be read are cut out of the text, and the rest is read as it stands.
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Written<'a> {
        #[serde(borrow)]
        entities: Vec<&'a RawValue>,
        #[serde(borrow)]
        zones: Vec<&'a RawValue>,
        #[serde(borrow)]
        triggers: Vec<&'a RawValue>,
    }
    use crate::project::field_hint;
    let w: Written = ron::from_str(text).with_context(|| format!("parsing map objects: {whole}"))?;
    let mut bad: Vec<&str> = Vec::new();
    for (i, raw) in w.entities.iter().map(|r| r.get_ron()).enumerate() {
        if let Err(e) = ron::from_str::<EntityInstance>(raw) {
            warn(format!("entity {} ({}, {}) can't be read and is left out: {e}", i + 1, field_hint(raw, "uid"), field_hint(raw, "def")));
            bad.push(raw);
        }
    }
    for (i, raw) in w.zones.iter().map(|r| r.get_ron()).enumerate() {
        if let Err(e) = ron::from_str::<Zone>(raw) {
            warn(format!("zone {} ({}) can't be read and is left out: {e}", i + 1, field_hint(raw, "name")));
            bad.push(raw);
        }
    }
    for (i, raw) in w.triggers.iter().map(|r| r.get_ron()).enumerate() {
        if let Err(e) = ron::from_str::<Trigger>(raw) {
            warn(format!("map trigger {} can't be read and is left out: {e}", i + 1));
            bad.push(raw);
        }
    }
    ron::from_str(&without(text, bad)).with_context(|| format!("parsing map objects: {whole}"))
}

/// `text` without `parts` (pieces of it, entries of its lists), each with the comma after it.
fn without(text: &str, mut parts: Vec<&str>) -> String {
    parts.sort_by_key(|p| p.as_ptr() as usize);
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    for p in parts {
        // (Where the piece begins in what is left: both are parts of the same string.)
        let at = p.as_ptr() as usize - rest.as_ptr() as usize;
        out.push_str(&rest[..at]);
        let after = &rest[at + p.len()..];
        rest = after.trim_start().strip_prefix(',').unwrap_or(after);
    }
    out + rest
}

pub fn encode(map: &Map) -> Result<Vec<u8>> {
    let mut map = map.clone();
    map.compact();
    let core = Core {
        name: Cow::Borrowed(&map.name),
        width: map.width,
        height: map.height,
        collision: Cow::Borrowed(&map.collision),
        meta: ron::to_string(&Meta::of(&map)).context("serializing map objects")?.into(),
        materials: Cow::Borrowed(&map.materials),
        ground: Cow::Borrowed(&map.ground),
        ground_spare: Vec::new(),
        decor_defs: Cow::Borrowed(&map.decor_defs),
        decor: map.decor.iter().map(FileDecor::of).collect(),
    };
    file_of(&core)
}

/// The bytes of a map file with `core` in it.
fn file_of(core: &Core) -> Result<Vec<u8>> {
    let raw = postcard::to_stdvec(core).context("serializing map")?;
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
    decode_with(bytes, &mut |w| crate::say!(Map, "{w}"))
}

/// [`decode`], reporting every object that was left out through `warn`.
pub fn decode_with(bytes: &[u8], warn: &mut dyn FnMut(String)) -> Result<Map> {
    decode_parts(bytes, warn).map(|(map, _)| map)
}

/// The map, and its objects and settings as the file writes them ([`Meta`] in RON).
fn decode_parts(bytes: &[u8], warn: &mut dyn FnMut(String)) -> Result<(Map, String)> {
    if bytes.starts_with(OLD_MAGIC) {
        bail!(crate::project::MADE_BEFORE_045);
    }
    if bytes.len() < 14 || &bytes[..6] != MAGIC {
        bail!("not an R(ust)PG map file");
    }
    let version = u32::from_le_bytes(bytes[6..10].try_into().unwrap());
    match version {
        FORMAT_VERSION => {}
        v if v < FORMAT_VERSION => bail!(crate::project::MADE_BEFORE_045),
        v => bail!("unsupported map format version {v} (newest supported: {FORMAT_VERSION})"),
    }
    let claimed = u32::from_le_bytes(bytes[10..14].try_into().unwrap());
    if claimed > MAX_RAW {
        bail!("corrupt map: {claimed} bytes of tile data claimed");
    }
    let raw = lz4_flex::decompress_size_prepended(&bytes[10..]).context("decompressing map")?;
    let c: Core = postcard::from_bytes(&raw).context("deserializing map")?;
    let meta = parse_meta(&c.meta, warn)?;
    let newer = c.decor.iter().filter(|d| !d.spare.is_empty()).count() + c.ground_spare.iter().filter(|s| !s.is_empty()).count();
    if newer > 0 {
        warn(format!("{newer} decorations or pieces of ground hold something of a newer version of R(ust)PG, which is left out"));
    }
    let map = Map {
        name: c.name.into_owned(),
        width: c.width,
        height: c.height,
        materials: c.materials.into_owned(),
        ground: c.ground.into_owned(),
        decor_defs: c.decor_defs.into_owned(),
        decor: c.decor.iter().map(FileDecor::decor).collect(),
        collision: c.collision.into_owned(),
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
        party_level: meta.party_level,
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
    Ok((map, c.meta.into_owned()))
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

    /// Maps of before 0.45.0 (they began with `R2DMAP`), and a lower number under the present name,
    /// are refused with the one message; a newer one says so.
    #[test]
    fn maps_of_before_0_45_are_refused() {
        let good = encode(&Map::new("m", 8, 8)).unwrap();
        assert_eq!((&good[..6], u32::from_le_bytes(good[6..10].try_into().unwrap())), (MAGIC.as_slice(), FORMAT_VERSION));
        for v in [1u32, 2, 3, 4] {
            for magic in [OLD_MAGIC, MAGIC] {
                let mut old = good.clone();
                old[..6].copy_from_slice(magic);
                old[6..10].copy_from_slice(&v.to_le_bytes());
                assert_eq!(decode(&old).unwrap_err().to_string(), crate::project::MADE_BEFORE_045);
            }
        }
        let mut newer = good.clone();
        newer[6..10].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
        assert!(decode(&newer).unwrap_err().to_string().contains("newest supported"));
    }

    /// What a later version keeps in the spare bytes of a decoration or a chunk is left out with a
    /// word; the map loads.
    #[test]
    fn spare_bytes_are_passed_over_and_said() {
        let mut m = Map::new("m", 8, 8);
        let oak = m.decor_slot("oak");
        let d = crate::decor::Decor { def: oak, x: 100, y: 120, flip: false, state: 0, layer: Default::default(), angle: 12 };
        m.decor.push(d);
        let raw = lz4_flex::decompress_size_prepended(&encode(&m).unwrap()[10..]).unwrap();
        let mut core: Core = postcard::from_bytes(&raw).unwrap();
        core.decor[0].spare = vec![1, 2, 3];
        core.ground_spare = vec![vec![], vec![9]];
        let mut said = Vec::new();
        let back = decode_with(&file_of(&core).unwrap(), &mut |w| said.push(w)).unwrap();
        assert_eq!(back.decor, [d]);
        assert!(said.len() == 1 && said[0].starts_with("2 decorations or pieces of ground"), "{said:?}");
        decode_with(&encode(&m).unwrap(), &mut |w| panic!("{w}")).unwrap();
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
        m.fog = true;
        let text = ron::to_string(&Meta::of(&m)).unwrap();
        let broken = text.replace("kind:Character", "kind:Dragon");
        assert_ne!(broken, text);
        let mut warnings = Vec::new();
        let meta = parse_meta(&broken, &mut |w| warnings.push(w)).unwrap();
        assert_eq!(meta.entities.iter().map(|e| e.def.as_str()).collect::<Vec<_>>(), ["chest"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("entity 2 (uid 2, def \"guard\") can't be read"), "{}", warnings[0]);
        assert_eq!((meta.next_uid, meta.fog), (m.next_uid, true), "the settings are read whole");
        // Healthy objects parse in one go.
        parse_meta(&text, &mut |_| panic!("healthy")).unwrap();
        // The first, a middle one and the last of a list, and one of each list, written over several lines.
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Item, "apple", 1.0, 2.0));
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "den (north)".into(), x: 2, y: 3, w: 4, h: 3, kind: crate::map::ZoneKind::Trigger, triggers: vec![], loot: None, shape: Default::default() });
        let text = crate::project::ron_text(&Meta::of(&m)).unwrap();
        for (gone, left) in [("Prop", ["guard", "apple"]), ("Character", ["chest", "apple"]), ("Item", ["chest", "guard"])] {
            let mut said = Vec::new();
            let got = parse_meta(&text.replace(&format!("kind: {gone}"), "kind: Dragon").replace("kind: Trigger", "kind: Dragon"), &mut |w| said.push(w)).unwrap();
            assert_eq!(got.entities.iter().map(|e| e.def.as_str()).collect::<Vec<_>>(), left, "{gone}");
            assert!(got.zones.is_empty() && got.fog && said.len() == 2 && said[1].contains("name \"den (north"), "{said:?}");
        }
    }

    /// The painted ground round trips.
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
        let raw = lz4_flex::decompress_size_prepended(&encode(&m).unwrap()[10..]).unwrap();
        let mut core: Core = postcard::from_bytes(&raw).unwrap();
        core.decor[0].def = 9;
        assert!(decode(&file_of(&core).unwrap()).unwrap_err().to_string().contains("a decoration without its prop"));
    }

    /// Angles beyond quarter turns (props placed freely, 0.42) survive the file: a decoration's in
    /// its record, a placed thing's on its own entry; quarter turns read back as they were.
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
        // (The party's level, 0.47: not written when not said.)
        assert!(!ron::to_string(&Meta::default()).unwrap().contains("party_level") && back.party_level == 0);
        m.party_level = 3;
        assert_eq!(decode(&encode(&m).unwrap()).unwrap().party_level, 3);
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
