//! Writes maps of format 4 again in format 5 (once, for 0.45.0): `convert_maps FOLDER...`. Each is read back and compared
//! with what the old reader gave; a map that differs isn't written.

use rustpg_engine::map::{io, v4, Map};

fn same(a: &Map, b: &Map) -> Result<(), String> {
    // (Taken apart, so that a field added to `Map` can't be forgotten here.)
    let Map { name, width, height, materials, ground, decor_defs, decor, collision, entities, zones, edges, triggers, next_uid, background, music, battle_music, lighting, fog, weather, parallax, wind, water_ways } = a;
    let checks = [
        ("name", *name == b.name),
        ("size", (*width, *height) == (b.width, b.height)),
        ("materials", *materials == b.materials),
        ("ground", *ground == b.ground),
        ("decor_defs", *decor_defs == b.decor_defs),
        ("decor", *decor == b.decor),
        ("collision", *collision == b.collision),
        ("entities", *entities == b.entities),
        ("zones", *zones == b.zones),
        ("edges", *edges == b.edges),
        ("triggers", *triggers == b.triggers),
        ("next_uid", *next_uid == b.next_uid),
        ("background", *background == b.background),
        ("music", *music == b.music && *battle_music == b.battle_music),
        ("lighting", *lighting == b.lighting),
        ("fog", *fog == b.fog),
        ("weather", *weather == b.weather),
        ("parallax", *parallax == b.parallax),
        ("wind", *wind == b.wind),
        ("water_ways", *water_ways == b.water_ways),
    ];
    let differ: Vec<&str> = checks.iter().filter(|(_, ok)| !ok).map(|(n, _)| *n).collect();
    if differ.is_empty() { Ok(()) } else { Err(differ.join(", ")) }
}

fn main() {
    let (mut done, mut bad) = (0, 0);
    for dir in std::env::args().skip(1) {
        let mut files: Vec<_> = std::fs::read_dir(&dir).expect("a folder").map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "map")).collect();
        files.sort();
        for f in files {
            let bytes = std::fs::read(&f).unwrap();
            let mut said = Vec::new();
            let old = v4::decode_with(&bytes, &mut |w| said.push(w)).unwrap_or_else(|e| panic!("{}: {e:#}", f.display()));
            let new_bytes = io::encode(&old).unwrap();
            let new = io::decode_with(&new_bytes, &mut |w| said.push(w)).unwrap_or_else(|e| panic!("{}: {e:#}", f.display()));
            let turned = old.decor.iter().filter(|d| d.angle != 0).count();
            match same(&old, &new) {
                Ok(()) if said.is_empty() => {
                    println!("equal: {} ({} x {}, {} decorations, {turned} turned freely, {} entities, {} zones; {} -> {} bytes)", f.file_name().unwrap().to_string_lossy(), old.width, old.height, old.decor.len(), old.entities.len(), old.zones.len(), bytes.len(), new_bytes.len());
                    // (Written beside and renamed: never through a link.)
                    let tmp = f.with_extension("map.new");
                    std::fs::write(&tmp, &new_bytes).unwrap();
                    std::fs::rename(&tmp, &f).unwrap();
                    done += 1;
                }
                other => {
                    println!("DIFFERS, left as it is: {}: {other:?} {said:?}", f.display());
                    bad += 1;
                }
            }
        }
    }
    println!("{done} maps equal and written, {bad} differ");
    if bad > 0 {
        std::process::exit(1);
    }
}
