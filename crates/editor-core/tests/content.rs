//! Checks of the repository's content: the starter asset library (`assets/starter_library`)
//! is whole, it has every asset of the example project, and the figure kit's models in both are what
//! `scripts/art/kit` builds. (Until 0.35 these were tests of the old editor: `library_ui.rs`,
//! `library_update.rs`.)

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rustpg_engine::library::{self, kind_label, Bundle};
use rustpg_engine::project::Project;

/// The repository's root.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The starter library of the checkout, read as the editor reads its source folder. (Not through
/// `starter::current()`, which prefers a pack installed beside the user's asset library: these
/// tests are about the repository's files.)
fn starter() -> Bundle {
    let repo = repo();
    let pack = rustpg_engine::packs::starter_from_dir(&repo.join(rustpg_editor_core::repo_mode::STARTER), &repo.join("assets/starter_history.ron"), "test").expect("the starter library (the source folder)");
    pack.assets
}

/// The starter library loads, has every id once per kind, and everything its assets refer
/// to (other assets, files, script functions) is in it.
#[test]
fn starter_library_is_consistent() {
    // (`Bundle::from_files` also fails when a file an asset names is missing.)
    let b = starter();
    let assets = library::all_assets(&b.db);
    let mut seen = BTreeSet::new();
    for a in &assets {
        assert!(seen.insert(a.clone()), "the starter library has the {} {} twice", kind_label(a.0), a.1);
    }
    for a in &assets {
        for d in library::deps(&b.db, a) {
            assert!(library::exists(&b.db, &d), "{} {} needs the {} {}, which the starter library lacks", kind_label(a.0), a.1, kind_label(d.0), d.1);
        }
        for f in library::script_roots(&b.db, a) {
            assert!(b.scripts.contains_key(&f), "{} {} runs {f}(), which scripts/library.rhai lacks", kind_label(a.0), a.1);
        }
    }
    for a in library::script_asset_refs(b.scripts.values().map(String::as_str)) {
        assert!(library::exists(&b.db, &a), "a starter script uses the {} {}, which the library lacks", kind_label(a.0), a.1);
    }
    assert!(b.db.materials.len() >= 15 && b.db.textures.len() > 15 && b.db.models.len() > 60, "{} materials, {} sheets, {} models", b.db.materials.len(), b.db.textures.len(), b.db.models.len());
    // Every character is a model (none falls back to the mannequin).
    for c in &b.db.characters {
        assert!(b.db.model(&c.appearance.model).is_some(), "character {} has no model", c.id);
    }
}

/// Opening the starter library's folder as a project and saving it (repository mode, *Library-only
/// assets* in CLAUDE.md) writes the same bytes again: its `project.ron` and definitions are in the
/// shape this editor writes, so a save changes only what was changed.
#[test]
fn the_starter_folder_saved_again_is_the_same() {
    let root = repo().join(rustpg_editor_core::repo_mode::STARTER);
    let mut project = Project::load(&root).expect("the starter library as a project");
    let out = std::env::temp_dir().join(format!("rustpg-starter-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(out.join("defs")).unwrap();
    project.root = out.clone();
    project.save_config().unwrap();
    project.save_defs().unwrap();
    let mut differ = Vec::new();
    for e in std::fs::read_dir(out.join("defs")).unwrap().flatten() {
        let name = format!("defs/{}", e.file_name().to_string_lossy());
        if std::fs::read(root.join(&name)).ok() != Some(std::fs::read(e.path()).unwrap()) {
            differ.push(name);
        }
    }
    if std::fs::read(root.join("project.ron")).unwrap() != std::fs::read(out.join("project.ron")).unwrap() {
        differ.push("project.ron".into());
    }
    let _ = std::fs::remove_dir_all(&out);
    assert!(differ.is_empty(), "saving the starter folder rewrites {differ:?}: bring them up to date (open assets/starter_library as a project and save)");
}

/// Everything the example project has (but its quests, achievements and story scripts) is in
/// the starter library, identical: send changed example assets with the agent server's
/// `library_send` (replace), the library being `assets/starter_library` (repository mode).
/// A definition matches with its scripted triggers (library features such as the fisher's
/// restock, whose functions travel along) or without them (`drop_script_triggers`: triggers
/// that run the example's story scripts stay with the example).
#[test]
fn starter_library_has_every_example_asset() {
    let root = repo().join(rustpg_editor_core::repo_mode::EXAMPLE);
    let example = Project::load(&root).unwrap();
    let full = Bundle::collect(&example.db, &root, rustpg_engine::project::TILE_SIZE, "", &library::all_assets(&example.db)).unwrap();
    let mut ex = full.clone();
    ex.drop_script_triggers();
    let st = starter();
    let mut wrong = Vec::new();
    for a in library::all_assets(&ex.db) {
        if !library::exists(&st.db, &a) {
            wrong.push(format!("{} {} is missing", kind_label(a.0), a.1));
        } else if !library::same_def(&ex.db, &st.db, &a) && !library::same_def(&full.db, &st.db, &a) {
            wrong.push(format!("{} {} differs", kind_label(a.0), a.1));
        }
    }
    for (rel, bytes) in &ex.files {
        if st.files.get(rel) != Some(bytes) {
            wrong.push(format!("file {rel} differs or is missing"));
        }
    }
    assert!(wrong.is_empty(), "the starter library is out of date with the example project:\n{}", wrong.join("\n"));
}

/// Buildings light their windows by themselves at night (`BuildingShape::lit_windows`): no map
/// of the example and no structure of the example or the starter library has the hand-placed
/// glow `window_glow` any more (it would glow twice, beside the window). The prop itself stays in
/// the library for older projects that place it.
#[test]
fn no_window_glow_is_placed_by_hand() {
    const GLOW: &str = "window_glow";
    let root = repo().join(rustpg_editor_core::repo_mode::EXAMPLE);
    let example = Project::load(&root).unwrap();
    let mut found = Vec::new();
    for name in example.list_maps() {
        let map = example.load_map(&name).unwrap();
        let n = map.decor.iter().filter(|d| map.decor_defs.get(d.def as usize).is_some_and(|id| id == GLOW)).count();
        let m = map.entities.iter().filter(|e| e.def == GLOW).count();
        if n + m > 0 {
            found.push(format!("map {name}: {}", n + m));
        }
    }
    for (place, db) in [("example", &example.db), ("starter library", &starter().db)] {
        for s in &db.structures {
            if s.decor_defs.iter().any(|id| id == GLOW) || s.entities.iter().any(|e| e.def == GLOW) {
                found.push(format!("structure {} of the {place}", s.id));
            }
        }
    }
    assert!(found.is_empty(), "hand-placed window glows left:\n{}", found.join("\n"));
    assert!(starter().db.prop(GLOW).is_some(), "the prop window_glow stays in the starter library");
}

/// The figure kit's models in the starter library and the example are what its sources
/// build: `scripts/art/kit/manifest.json` (written by `build.py`, `stored` by `apply.py`) names the sources' hash and
/// every output's. No Python here: the hashes say whether someone rebuilt and applied.
#[test]
fn the_figure_kit_is_built_and_applied() {
    let repo = repo();
    let kit = repo.join("scripts/art/kit");
    let hex = |b: &[u8]| rustpg_engine::hash::sha256(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(kit.join("manifest.json")).expect("scripts/art/kit/manifest.json")).unwrap();
    let mut all = Vec::new();
    for f in manifest["source_files"].as_array().unwrap() {
        let f = f.as_str().unwrap();
        all.extend_from_slice(f.as_bytes());
        all.push(0);
        all.extend(std::fs::read(kit.join(f)).unwrap_or_else(|e| panic!("kit source {f}: {e}")));
    }
    assert_eq!(hex(&all), manifest["sources"].as_str().unwrap(), "the kit's sources changed: run `python3 scripts/art/kit/build.py --out DIR` and `apply.py` (scripts/art/kit/README.md)");
    for (file, facts) in manifest["files"].as_object().unwrap() {
        for root in [rustpg_editor_core::repo_mode::STARTER, rustpg_editor_core::repo_mode::EXAMPLE] {
            let path = repo.join(root).join(file);
            // (The example carries only the creatures its characters use and the item models its
            // items use: apply.py --used-creatures --used-items.)
            let carried_if_used = facts["creature"].as_bool() == Some(true) || facts["gear"].as_bool() == Some(true);
            if root == rustpg_editor_core::repo_mode::EXAMPLE && carried_if_used && !path.exists() {
                continue;
            }
            let got = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e} (apply the kit: scripts/art/kit/apply.py)", path.display()));
            // (What apply.py's `compact_models` stored tightly is `stored`: the build's bytes with their clips thinned and
            // their texture shared.)
            let want = facts["stored"].as_str().or(facts["sha256"].as_str()).unwrap();
            assert_eq!(hex(&got), want, "{} isn't what the kit builds: run build.py and apply.py", path.display());
        }
    }
}

/// No two different things share an icon (since 0.36.1): items with the same picture (the same
/// pixels) are versions of one thing, drawn from the same 3D model (a +1 dagger and a dagger).
/// Render a new item's icon from its model (`scripts/art/kit/icons.py`, the editor's
/// `assets.render_icons`), or draw it one of its own.
#[test]
fn different_things_have_different_icons() {
    for root in [rustpg_editor_core::repo_mode::STARTER, rustpg_editor_core::repo_mode::EXAMPLE] {
        let p = Project::load(&repo().join(root)).unwrap();
        // (Icons are files of their own: the same picture is the same pixels, whatever the file.)
        let mut by_icon: std::collections::BTreeMap<Vec<u8>, Vec<&rustpg_engine::defs::ItemDef>> = Default::default();
        for d in p.db.items.iter().filter(|d| !d.icon.is_empty()) {
            let Ok(img) = std::fs::read(p.path(&d.icon)).map_err(|e| e.to_string()).and_then(|b| rustpg_engine::imageio::Rgba::decode(&b).map_err(|e| e.to_string())) else { continue };
            let mut key = img.px;
            key.extend(img.w.to_le_bytes());
            by_icon.entry(key).or_default().push(d);
        }
        let mut wrong = Vec::new();
        for items in by_icon.values() {
            let models: BTreeSet<Option<&str>> = items.iter().map(|d| d.model.as_ref().map(|m| m.file.as_str())).collect();
            if items.len() > 1 && (models.len() > 1 || models.contains(&None)) {
                wrong.push(format!("{}: {}", items[0].icon, items.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
        assert!(wrong.is_empty(), "{root}: different things share an icon:\n{}", wrong.join("\n"));
    }
}

/// The workspace map sessions read (`Documentation/dev/workspace-map.md`, which CLAUDE.md points
/// to) names source files that are there: every Rust file it mentions (alone, or with folders
/// before it) is a file of some crate. A module renamed or removed fails here until the map says so.
#[test]
fn the_workspace_map_names_real_files() {
    let repo = repo();
    let map = std::fs::read_to_string(repo.join("Documentation/dev/workspace-map.md")).expect("the workspace map");
    let mut files = Vec::new();
    let mut dirs = vec![repo.join("crates")];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() && e.file_name() != "target" {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                files.push(p.strip_prefix(&repo).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let named = map.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '.' | '-'))).map(|w| w.trim_end_matches('.')).filter(|w| w.ends_with(".rs") && w.len() > 3);
    let missing: BTreeSet<&str> = named.filter(|w| !files.iter().any(|f| f == w || f.ends_with(&format!("/{}", w.trim_start_matches('/'))))).collect();
    assert!(missing.is_empty(), "Documentation/dev/workspace-map.md names files no crate has: {missing:?}");
}

/// Hair colours reach every piece of hair (2026-12-09: the Meshy heads' hair, beards and hats had
/// lost their colour features): each model piece of the example and the starter library in the
/// slot `hair` or `beard`, and each `headwear` piece whose model shows a colour of the hair's,
/// has a `hair` colour feature whose shades are colours of its model as the game loads it (its
/// texture, or its materials' colours), so the creator's hair colour and a character's recolour it.
#[test]
fn every_piece_of_hair_takes_the_hair_colour() {
    for root in [rustpg_editor_core::repo_mode::STARTER, rustpg_editor_core::repo_mode::EXAMPLE] {
        let dir = repo().join(root);
        let p = Project::load(&dir).unwrap();
        let colours_of = |file: &str| -> Option<std::collections::HashSet<[u8; 3]>> {
            let glb = std::fs::read(dir.join(file)).ok()?;
            let model = rustpg_engine::model::Model::load(&glb).ok()?;
            Some(model.texture.map_or_else(Default::default, |t| t.bytes.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect()))
        };
        let slot_of = |m: &rustpg_engine::defs::ModelDef| m.part.as_ref().map_or("", |p| p.slot.as_str()).to_string();
        let hair_feature = |m: &rustpg_engine::defs::ModelDef| m.features.iter().find(|f| f.name == "hair").cloned();
        // The hair's own shades (what a hat shows of the hair under it has these).
        let hair_shades: BTreeSet<[u8; 3]> = p.db.models.iter().filter(|m| matches!(slot_of(m).as_str(), "hair" | "beard")).filter_map(hair_feature).flat_map(|f| f.shades).collect();
        let mut wrong = Vec::new();
        let mut checked = 0;
        for m in &p.db.models {
            let slot = slot_of(m);
            if !matches!(slot.as_str(), "hair" | "beard" | "headwear") {
                continue;
            }
            let Some(colours) = colours_of(&m.file) else {
                wrong.push(format!("{} ({slot}): {} doesn't load", m.id, m.file));
                continue;
            };
            let shows_hair = slot != "headwear" || colours.iter().any(|c| hair_shades.contains(c));
            if !shows_hair {
                continue;
            }
            checked += 1;
            match hair_feature(m) {
                None => wrong.push(format!("{} ({slot}): no hair colour feature", m.id)),
                // (a masked feature tints its painted texels; shades may be empty then: `ColorFeature::mask`)
                Some(f) if !f.mask.is_empty() => {
                    if !dir.join(&f.mask).is_file() {
                        wrong.push(format!("{} ({slot}): its hair mask {} is missing", m.id, f.mask));
                    }
                }
                Some(f) if f.shades.is_empty() => wrong.push(format!("{} ({slot}): its hair feature has no shades", m.id)),
                Some(f) => {
                    for s in f.shades.iter().filter(|s| !colours.contains(*s)) {
                        wrong.push(format!("{} ({slot}): the hair shade #{:02x}{:02x}{:02x} is no colour of {}", m.id, s[0], s[1], s[2], m.file));
                    }
                }
            }
        }
        assert!(checked > 0 || root == rustpg_editor_core::repo_mode::EXAMPLE && p.db.models.iter().all(|m| !matches!(slot_of(m).as_str(), "hair" | "beard")), "{root}: no piece of hair checked");
        assert!(wrong.is_empty(), "{root}: {} of {checked} pieces of hair take no hair colour:\n{}", wrong.len(), wrong.join("\n"));
        eprintln!("{root}: {checked} pieces of hair take the hair colour");
    }
}

/// Everyone's day in the example can be walked: every schedule stop is reached, the furniture and
/// the things worked at are there, and nobody works at thin air (`schedulecheck`, the lines
/// Problems shows a creator for a project of their own).
#[test]
fn the_examples_schedules_can_be_walked() {
    let p = Project::load(&repo().join("example_project")).expect("the example loads");
    let maps: std::collections::BTreeMap<String, rustpg_engine::map::Map> = p.list_maps().into_iter().filter_map(|n| Some((n.clone(), p.load_map(&n).ok()?))).collect();
    assert!(maps.len() > 20, "the example's maps are read");
    let issues = rustpg_editor_core::schedulecheck::check(&p.db, &maps);
    let lines: Vec<String> = issues.iter().map(|i| format!("{} on {} (#{}): {}", i.who, i.map, i.uid, i.text)).collect();
    assert!(lines.is_empty(), "{} stops to mend:\n{}", lines.len(), lines.join("\n"));
}

/// A creature fitted to a rig template lies on the ground when it has fallen: the last frame of
/// every template's `Die` clip (the pose a corpse holds) comes down to the ground, and nothing of
/// it reaches under it. The ground is the model's origin, or its feet's lowest point where they
/// stand lower (a hovering flyer's rest pose is off the ground). (The *four legs* template's lifted
/// the hips instead until 0.42: rats' and wolves' corpses floated; the *dragon*'s lower wing, the
/// *floating* body's arm and the *flyer*'s head reached under the ground.)
#[test]
fn the_rig_templates_die_onto_the_ground() {
    let dir = repo().join("assets/starter_library/models");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.starts_with("rig_") || !name.ends_with(".glb") {
            continue;
        }
        let model = rustpg_engine::model::Model::load(&std::fs::read(&path).unwrap()).unwrap();
        let Some(die) = model.clip("Die") else { continue };
        let mut points = Vec::new();
        model.skin(&model.pose(None, 0.0), &mut points);
        let (ground, top) = points.iter().fold((0.0f32, f32::MIN), |(lo, hi), (p, _)| (lo.min(p.y), hi.max(p.y)));
        model.skin(&model.pose(Some(die), die.duration - 1e-3), &mut points);
        let lowest = points.iter().fold(f32::MAX, |lo, (p, _)| lo.min(p.y));
        let off = (lowest - ground) / (top - ground);
        println!("{name}: dead, its lowest point {off:.3} of its height above the ground");
        assert!(off < 0.1, "{name}: a fallen body floats {off:.3} of its height above the ground");
        assert!(off > -0.03, "{name}: a fallen body reaches {:.3} of its height under the ground", -off);
        seen += 1;
    }
    assert!(seen >= 5, "the rig templates: {seen}");
}

/// The starter's species are the nine of the SRD 5.2.1, playable, without ability increases or
/// languages of their own (the background gives the points, everyone speaks Common and chooses
/// two), and every trait the game can play acts: by its effects, by a choice of the same id (a
/// lineage, a size, a human's skill and feat), by the race's darkvision, hit points or the
/// resistance its ancestry grants. The rest is text only, and exactly the list below (the
/// manual's *Races* section names the same).
#[test]
fn every_species_trait_acts_or_is_known_as_text() {
    const TEXT_ONLY: &[&str] = &[
        "abyssal-3", "drow-3", "fires-burn", "forest-gnome", "frosts-chill", "high-elf", "hills-tumble", "large-form", "naturally-stealthy",
        "otherworldly-presence", "powerful-build", "rock-gnome", "stones-endurance", "storms-thunder",
    ];
    let b = starter();
    let playable: BTreeSet<&str> = b.db.races.iter().filter(|r| r.playable).map(|r| r.id.as_str()).collect();
    assert_eq!(playable, BTreeSet::from(["dragonborn", "dwarf", "elf", "gnome", "goliath", "halfling", "human", "orc", "tiefling"]));
    let mut text = BTreeSet::new();
    for r in b.db.races.iter().filter(|r| r.playable) {
        assert!(r.ability_bonuses.is_empty() && r.languages.is_empty(), "{}: the SRD 5.2.1 species gives no ability increase and no language", r.id);
        for t in &r.traits {
            let by_choice = r.choices.iter().any(|c| c.id == t.id);
            let by_field = match t.id.as_str() {
                "darkvision" => r.darkvision_ft > 0,
                "dwarven-toughness" => r.hp_per_level > 0,
                "damage-resistance" => r.choices.iter().any(|c| !c.grants.is_empty()),
                _ => false,
            };
            if t.effects.is_empty() && !by_choice && !by_field {
                text.insert(t.id.as_str());
            }
        }
    }
    assert_eq!(text, TEXT_ONLY.iter().copied().collect::<BTreeSet<_>>(), "the traits that are text only");
    // A human chooses a skill and an Origin feat, and gains heroic inspiration on a long rest.
    let human = b.db.race("human").unwrap();
    let kinds: Vec<_> = human.choices.iter().map(|c| c.kind).collect();
    use rustpg_engine::races::ChoiceKind;
    assert!(kinds.contains(&ChoiceKind::Skill) && kinds.contains(&ChoiceKind::Feat) && kinds.contains(&ChoiceKind::Size), "{kinds:?}");
    assert!(human.traits.iter().any(|t| t.effects.iter().any(|e| matches!(e, rustpg_engine::classes::FeatureEffect::InspirationOnLongRest))));
}

/// The SRD 5.2.1's class tables, level by level (the *Class Features* column without "Subclass
/// feature" and the raised uses of a feature: Action Surge's and Indomitable's second and third
/// uses are the class's numbers), and each subclass's features by level.
/// A class's or subclass's features by level: (level, feature names).
type Levels = &'static [(u32, &'static [&'static str])];

const CLASS_TABLES: &[(&str, Levels)] = &[
    ("barbarian", &[(1, &["Rage", "Unarmored Defense", "Weapon Mastery"]), (2, &["Danger Sense", "Reckless Attack"]), (3, &["Barbarian Subclass", "Primal Knowledge"]), (4, &["Ability Score Improvement"]), (5, &["Extra Attack", "Fast Movement"]), (7, &["Feral Instinct", "Instinctive Pounce"]), (8, &["Ability Score Improvement"]), (9, &["Brutal Strike"]), (11, &["Relentless Rage"]), (12, &["Ability Score Improvement"]), (13, &["Improved Brutal Strike"]), (15, &["Persistent Rage"]), (16, &["Ability Score Improvement"]), (17, &["Improved Brutal Strike"]), (18, &["Indomitable Might"]), (19, &["Epic Boon"]), (20, &["Primal Champion"])]),
    ("bard", &[(1, &["Bardic Inspiration", "Spellcasting"]), (2, &["Expertise", "Jack of All Trades"]), (3, &["Bard Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Font of Inspiration"]), (7, &["Countercharm"]), (8, &["Ability Score Improvement"]), (9, &["Expertise"]), (10, &["Magical Secrets"]), (12, &["Ability Score Improvement"]), (16, &["Ability Score Improvement"]), (18, &["Superior Inspiration"]), (19, &["Epic Boon"]), (20, &["Words of Creation"])]),
    ("cleric", &[(1, &["Spellcasting", "Divine Order"]), (2, &["Channel Divinity"]), (3, &["Cleric Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Sear Undead"]), (7, &["Blessed Strikes"]), (8, &["Ability Score Improvement"]), (10, &["Divine Intervention"]), (12, &["Ability Score Improvement"]), (14, &["Improved Blessed Strikes"]), (16, &["Ability Score Improvement"]), (19, &["Epic Boon"]), (20, &["Greater Divine Intervention"])]),
    ("druid", &[(1, &["Spellcasting", "Druidic", "Primal Order"]), (2, &["Wild Shape", "Wild Companion"]), (3, &["Druid Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Wild Resurgence"]), (7, &["Elemental Fury"]), (8, &["Ability Score Improvement"]), (12, &["Ability Score Improvement"]), (15, &["Improved Elemental Fury"]), (16, &["Ability Score Improvement"]), (18, &["Beast Spells"]), (19, &["Epic Boon"]), (20, &["Archdruid"])]),
    ("fighter", &[(1, &["Fighting Style", "Second Wind", "Weapon Mastery"]), (2, &["Action Surge", "Tactical Mind"]), (3, &["Fighter Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Extra Attack", "Tactical Shift"]), (6, &["Ability Score Improvement"]), (8, &["Ability Score Improvement"]), (9, &["Indomitable", "Tactical Master"]), (11, &["Two Extra Attacks"]), (12, &["Ability Score Improvement"]), (13, &["Studied Attacks"]), (14, &["Ability Score Improvement"]), (16, &["Ability Score Improvement"]), (19, &["Epic Boon"]), (20, &["Three Extra Attacks"])]),
    ("monk", &[(1, &["Martial Arts", "Unarmored Defense"]), (2, &["Monk's Focus", "Unarmored Movement", "Uncanny Metabolism"]), (3, &["Deflect Attacks", "Monk Subclass"]), (4, &["Ability Score Improvement", "Slow Fall"]), (5, &["Extra Attack", "Stunning Strike"]), (6, &["Empowered Strikes"]), (7, &["Evasion"]), (8, &["Ability Score Improvement"]), (9, &["Acrobatic Movement"]), (10, &["Heightened Focus", "Self-Restoration"]), (12, &["Ability Score Improvement"]), (13, &["Deflect Energy"]), (14, &["Disciplined Survivor"]), (15, &["Perfect Focus"]), (16, &["Ability Score Improvement"]), (18, &["Superior Defense"]), (19, &["Epic Boon"]), (20, &["Body and Mind"])]),
    ("paladin", &[(1, &["Lay On Hands", "Spellcasting", "Weapon Mastery"]), (2, &["Fighting Style", "Paladin's Smite"]), (3, &["Channel Divinity", "Paladin Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Extra Attack", "Faithful Steed"]), (6, &["Aura of Protection"]), (8, &["Ability Score Improvement"]), (9, &["Abjure Foes"]), (10, &["Aura of Courage"]), (11, &["Radiant Strikes"]), (12, &["Ability Score Improvement"]), (14, &["Restoring Touch"]), (16, &["Ability Score Improvement"]), (18, &["Aura Expansion"]), (19, &["Epic Boon"])]),
    ("ranger", &[(1, &["Spellcasting", "Favored Enemy", "Weapon Mastery"]), (2, &["Deft Explorer", "Fighting Style"]), (3, &["Ranger Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Extra Attack"]), (6, &["Roving"]), (8, &["Ability Score Improvement"]), (9, &["Expertise"]), (10, &["Tireless"]), (12, &["Ability Score Improvement"]), (13, &["Relentless Hunter"]), (14, &["Nature's Veil"]), (16, &["Ability Score Improvement"]), (17, &["Precise Hunter"]), (18, &["Feral Senses"]), (19, &["Epic Boon"]), (20, &["Foe Slayer"])]),
    ("rogue", &[(1, &["Expertise", "Sneak Attack", "Thieves' Cant", "Weapon Mastery"]), (2, &["Cunning Action"]), (3, &["Rogue Subclass", "Steady Aim"]), (4, &["Ability Score Improvement"]), (5, &["Cunning Strike", "Uncanny Dodge"]), (6, &["Expertise"]), (7, &["Evasion", "Reliable Talent"]), (8, &["Ability Score Improvement"]), (10, &["Ability Score Improvement"]), (11, &["Improved Cunning Strike"]), (12, &["Ability Score Improvement"]), (14, &["Devious Strikes"]), (15, &["Slippery Mind"]), (16, &["Ability Score Improvement"]), (18, &["Elusive"]), (19, &["Epic Boon"]), (20, &["Stroke of Luck"])]),
    ("sorcerer", &[(1, &["Spellcasting", "Innate Sorcery"]), (2, &["Font of Magic", "Metamagic"]), (3, &["Sorcerer Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Sorcerous Restoration"]), (7, &["Sorcery Incarnate"]), (8, &["Ability Score Improvement"]), (10, &["Metamagic"]), (12, &["Ability Score Improvement"]), (16, &["Ability Score Improvement"]), (17, &["Metamagic"]), (19, &["Epic Boon"]), (20, &["Arcane Apotheosis"])]),
    ("warlock", &[(1, &["Eldritch Invocations", "Pact Magic"]), (2, &["Magical Cunning"]), (3, &["Warlock Subclass"]), (4, &["Ability Score Improvement"]), (8, &["Ability Score Improvement"]), (9, &["Contact Patron"]), (11, &["Mystic Arcanum (level 6 spell)"]), (12, &["Ability Score Improvement"]), (13, &["Mystic Arcanum (level 7 spell)"]), (15, &["Mystic Arcanum (level 8 spell)"]), (16, &["Ability Score Improvement"]), (17, &["Mystic Arcanum (level 9 spell)"]), (19, &["Epic Boon"]), (20, &["Eldritch Master"])]),
    ("wizard", &[(1, &["Spellcasting", "Ritual Adept", "Arcane Recovery"]), (2, &["Scholar"]), (3, &["Wizard Subclass"]), (4, &["Ability Score Improvement"]), (5, &["Memorize Spell"]), (8, &["Ability Score Improvement"]), (12, &["Ability Score Improvement"]), (16, &["Ability Score Improvement"]), (18, &["Spell Mastery"]), (19, &["Epic Boon"]), (20, &["Signature Spells"])]),
];

const SUBCLASS_TABLES: &[(&str, &str, Levels)] = &[
    ("barbarian", "berserker", &[(3, &["Frenzy"]), (6, &["Mindless Rage"]), (10, &["Retaliation"]), (14, &["Intimidating Presence"])]),
    ("bard", "lore", &[(3, &["Bonus Proficiencies", "Cutting Words"]), (6, &["Magical Discoveries"]), (14, &["Peerless Skill"])]),
    ("cleric", "life", &[(3, &["Disciple of Life", "Life Domain Spells", "Preserve Life"]), (6, &["Blessed Healer"]), (17, &["Supreme Healing"])]),
    ("druid", "land", &[(3, &["Circle of the Land Spells", "Land's Aid"]), (6, &["Natural Recovery"]), (10, &["Nature's Ward"]), (14, &["Nature's Sanctuary"])]),
    ("fighter", "champion", &[(3, &["Improved Critical", "Remarkable Athlete"]), (7, &["Additional Fighting Style"]), (10, &["Heroic Warrior"]), (15, &["Superior Critical"]), (18, &["Survivor"])]),
    ("monk", "open-hand", &[(3, &["Open Hand Technique"]), (6, &["Wholeness of Body"]), (11, &["Fleet Step"]), (17, &["Quivering Palm"])]),
    ("paladin", "devotion", &[(3, &["Oath of Devotion Spells", "Sacred Weapon"]), (7, &["Aura of Devotion"]), (15, &["Smite of Protection"]), (20, &["Holy Nimbus"])]),
    ("ranger", "hunter", &[(3, &["Hunter's Lore", "Hunter's Prey"]), (7, &["Defensive Tactics"]), (11, &["Superior Hunter's Prey"]), (15, &["Superior Hunter's Defense"])]),
    ("rogue", "thief", &[(3, &["Fast Hands", "Second-Story Work"]), (9, &["Supreme Sneak"]), (13, &["Use Magic Device"]), (17, &["Thief's Reflexes"])]),
    ("sorcerer", "draconic", &[(3, &["Draconic Resilience", "Draconic Spells"]), (6, &["Elemental Affinity"]), (14, &["Dragon Wings"]), (18, &["Dragon Companion"])]),
    ("warlock", "fiend", &[(3, &["Dark One's Blessing", "Fiend Spells"]), (6, &["Dark One's Own Luck"]), (10, &["Fiendish Resilience"]), (14, &["Hurl Through Hell"])]),
    ("wizard", "evocation", &[(3, &["Evocation Savant", "Potent Cantrip"]), (6, &["Sculpt Spells"]), (10, &["Empowered Evocation"]), (14, &["Overchannel"])]),
];

/// Every class of the starter library has the SRD 5.2.1's features at the document's levels
/// (CLASS_TABLES, SUBCLASS_TABLES), its subclass at level 3, and the same classes as the example.
#[test]
fn classes_follow_the_srd_tables() {
    let b = starter();
    let example = Project::load(&repo().join("example_project")).expect("the example loads");
    assert_eq!(b.db.classes, example.db.classes, "classes.ron is the same in the example and the starter library");
    assert_eq!(b.db.classes.len(), CLASS_TABLES.len());
    for (id, table) in CLASS_TABLES {
        let c = b.db.class(id).unwrap_or_else(|| panic!("no class {id}"));
        assert_eq!(c.subclass_level, 3, "{id}: every class takes its subclass at level 3");
        for level in 1..=20u32 {
            let want: BTreeSet<&str> = table.iter().find(|(l, _)| *l == level).map_or(&[][..], |(_, n)| *n).iter().copied().collect();
            // (More invocations at the levels the warlock's table raises their number.)
            let have: BTreeSet<&str> = c.levels[level as usize - 1].features.iter().filter_map(|f| c.feature(f)).filter(|f| !(level > 1 && f.name == "Eldritch Invocations")).map(|f| f.name.as_str()).collect();
            assert_eq!(have, want, "{id} level {level}");
            for f in &c.levels[level as usize - 1].features {
                assert_eq!(c.feature(f).unwrap().level, level, "{id}: {f}'s level");
            }
        }
    }
    for (class, sub, table) in SUBCLASS_TABLES {
        let c = b.db.class(class).unwrap();
        assert_eq!(c.subclasses.len(), 1, "{class}: the SRD's one subclass");
        let s = c.subclass(sub).unwrap_or_else(|| panic!("no subclass {sub}"));
        let have: Vec<(u32, Vec<&str>)> = s.levels.iter().map(|(l, fs)| (*l, fs.iter().map(|f| c.feature(f).unwrap().name.as_str()).collect())).collect();
        let want: Vec<(u32, Vec<&str>)> = table.iter().map(|(l, n)| (*l, n.to_vec())).collect();
        assert_eq!(have, want, "{class}: {sub}");
    }
}

/// Every class feature acts (an effect, a choice, or the class's spellcasting and subclass), or it
/// is text only and on the list below (ROADMAP, SRD 5.2.1 part 4: the features that can't be played
/// yet; the manual's *Classes* names them too).
#[test]
fn every_class_feature_acts_or_is_known_as_text() {
    const TEXT_ONLY: &[&str] = &[
        // barbarian
        "instinctive-pounce", "brutal-strike", "improved-brutal-strike-13", "improved-brutal-strike-17", "indomitable-might",
        // bard
        "countercharm", "magical-secrets", "superior-inspiration", "words-of-creation", "cutting-words", "peerless-skill",
        // cleric
        "divine-order-thaumaturge", "sear-undead", "blessed-strikes-potent-spellcasting", "divine-intervention", "improved-blessed-strikes", "greater-divine-intervention", "disciple-of-life", "blessed-healer", "supreme-healing",
        // druid
        "druidic", "primal-order-magician", "wild-companion", "wild-resurgence", "elemental-fury-potent-spellcasting", "improved-elemental-fury", "beast-spells", "archdruid", "natures-sanctuary",
        // fighter
        "tactical-mind", "tactical-shift", "studied-attacks", "heroic-warrior",
        // monk
        "uncanny-metabolism", "slow-fall", "empowered-strikes", "acrobatic-movement", "heightened-focus", "self-restoration", "deflect-energy", "perfect-focus", "superior-defense", "fleet-step",
        // paladin
        "faithful-steed", "restoring-touch", "smite-of-protection", "holy-nimbus",
        // ranger
        "relentless-hunter", "natures-veil", "precise-hunter", "foe-slayer", "hunters-lore", "hunters-prey-horde-breaker", "defensive-tactics-multiattack-defense", "superior-hunters-prey",
        // rogue
        "thieves-cant", "steady-aim", "cunning-strike", "improved-cunning-strike", "devious-strikes", "elusive", "stroke-of-luck", "fast-hands", "second-story-work", "supreme-sneak", "use-magic-device", "thiefs-reflexes",
        // sorcerer
        "innate-sorcery", "sorcerous-restoration", "sorcery-incarnate", "arcane-apotheosis", "dragon-wings", "dragon-companion", "metamagic-careful-spell", "metamagic-distant-spell", "metamagic-empowered-spell",
        "metamagic-extended-spell", "metamagic-heightened-spell", "metamagic-seeking-spell", "metamagic-subtle-spell", "metamagic-transmuted-spell", "metamagic-twinned-spell",
        // warlock
        "magical-cunning", "contact-patron", "mystic-arcanum-6", "mystic-arcanum-7", "mystic-arcanum-8", "mystic-arcanum-9", "eldritch-master", "dark-ones-own-luck", "fiendish-resilience", "hurl-through-hell",
        "invocation-ascendant-step", "invocation-eldritch-mind", "invocation-eldritch-spear", "invocation-gaze-of-two-minds", "invocation-gift-of-the-depths", "invocation-lessons-of-the-first-ones",
        "invocation-mask-of-many-faces", "invocation-master-of-myriad-forms", "invocation-misty-visions", "invocation-one-with-shadows", "invocation-pact-of-the-tome", "invocation-repelling-blast",
        "invocation-eldritch-smite", "invocation-investment-of-the-chain-master", "invocation-devouring-blade", "invocation-visions-of-distant-realms", "invocation-whispers-of-the-grave",
        // wizard
        "memorize-spell", "spell-mastery", "signature-spells", "evocation-savant", "overchannel",
    ];
    let b = starter();
    let mut text = BTreeSet::new();
    for c in &b.db.classes {
        for f in &c.features {
            let by_field = f.id == format!("{}-subclass", c.id) || f.id.starts_with("spellcasting-") || f.id == "pact-magic" || (f.id == "ritual-adept" && c.spellcasting.as_ref().is_some_and(|s| s.ritual));
            if f.effects.is_empty() && f.choice.is_none() && !by_field {
                text.insert(f.id.as_str());
            }
        }
    }
    assert_eq!(text, TEXT_ONLY.iter().copied().collect::<BTreeSet<_>>(), "the class features that are text only");
}

/// A row of the SRD's weapons table: kind, category, damage dice, damage type, properties, versatile
/// dice, mastery, weight in pounds, price in copper.
type WeaponRow = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, f32, u32);

/// The SRD 5.2.1 weapons table (*Equipment*, *Weapons*).
const SRD_WEAPONS: &[WeaponRow] = &[
    ("club", "Simple", "1d4", "Bludgeoning", "Light", "", "Slow", 2.0, 10),
    ("dagger", "Simple", "1d4", "Piercing", "Finesse,Light,Thrown", "", "Nick", 1.0, 200),
    ("greatclub", "Simple", "1d8", "Bludgeoning", "TwoHanded", "", "Push", 10.0, 20),
    ("handaxe", "Simple", "1d6", "Slashing", "Light,Thrown", "", "Vex", 2.0, 500),
    ("javelin", "Simple", "1d6", "Piercing", "Thrown", "", "Slow", 2.0, 50),
    ("light-hammer", "Simple", "1d4", "Bludgeoning", "Light,Thrown", "", "Nick", 2.0, 200),
    ("mace", "Simple", "1d6", "Bludgeoning", "", "", "Sap", 4.0, 500),
    ("quarterstaff", "Simple", "1d6", "Bludgeoning", "Versatile", "1d8", "Topple", 4.0, 20),
    ("sickle", "Simple", "1d4", "Slashing", "Light", "", "Nick", 2.0, 100),
    ("spear", "Simple", "1d6", "Piercing", "Thrown,Versatile", "1d8", "Sap", 3.0, 100),
    ("dart", "Simple", "1d4", "Piercing", "Finesse,Thrown", "", "Vex", 0.25, 5),
    ("crossbow-light", "Simple", "1d8", "Piercing", "Ammunition,Loading,TwoHanded", "", "Slow", 5.0, 2500),
    ("shortbow", "Simple", "1d6", "Piercing", "Ammunition,TwoHanded", "", "Vex", 2.0, 2500),
    ("sling", "Simple", "1d4", "Bludgeoning", "Ammunition", "", "Slow", 0.0, 10),
    ("battleaxe", "Martial", "1d8", "Slashing", "Versatile", "1d10", "Topple", 4.0, 1000),
    ("flail", "Martial", "1d8", "Bludgeoning", "", "", "Sap", 2.0, 1000),
    ("glaive", "Martial", "1d10", "Slashing", "Heavy,Reach,TwoHanded", "", "Graze", 6.0, 2000),
    ("greataxe", "Martial", "1d12", "Slashing", "Heavy,TwoHanded", "", "Cleave", 7.0, 3000),
    ("greatsword", "Martial", "2d6", "Slashing", "Heavy,TwoHanded", "", "Graze", 6.0, 5000),
    ("halberd", "Martial", "1d10", "Slashing", "Heavy,Reach,TwoHanded", "", "Cleave", 6.0, 2000),
    ("lance", "Martial", "1d10", "Piercing", "Heavy,Reach,TwoHanded", "", "Topple", 6.0, 1000),
    ("longsword", "Martial", "1d8", "Slashing", "Versatile", "1d10", "Sap", 3.0, 1500),
    ("maul", "Martial", "2d6", "Bludgeoning", "Heavy,TwoHanded", "", "Topple", 10.0, 1000),
    ("morningstar", "Martial", "1d8", "Piercing", "", "", "Sap", 4.0, 1500),
    ("pike", "Martial", "1d10", "Piercing", "Heavy,Reach,TwoHanded", "", "Push", 18.0, 500),
    ("rapier", "Martial", "1d8", "Piercing", "Finesse", "", "Vex", 2.0, 2500),
    ("scimitar", "Martial", "1d6", "Slashing", "Finesse,Light", "", "Nick", 3.0, 2500),
    ("shortsword", "Martial", "1d6", "Piercing", "Finesse,Light", "", "Vex", 2.0, 1000),
    ("trident", "Martial", "1d8", "Piercing", "Thrown,Versatile", "1d10", "Topple", 4.0, 500),
    ("warhammer", "Martial", "1d8", "Bludgeoning", "Versatile", "1d10", "Push", 5.0, 1500),
    ("war-pick", "Martial", "1d8", "Piercing", "Versatile", "1d10", "Sap", 2.0, 500),
    ("whip", "Martial", "1d4", "Slashing", "Finesse,Reach", "", "Slow", 3.0, 200),
    ("blowgun", "Martial", "1", "Piercing", "Ammunition,Loading", "", "Vex", 1.0, 1000),
    ("crossbow-hand", "Martial", "1d6", "Piercing", "Ammunition,Light,Loading", "", "Vex", 3.0, 7500),
    ("crossbow-heavy", "Martial", "1d10", "Piercing", "Ammunition,Heavy,Loading,TwoHanded", "", "Push", 18.0, 5000),
    ("longbow", "Martial", "1d8", "Piercing", "Ammunition,Heavy,TwoHanded", "", "Slow", 2.0, 5000),
    ("musket", "Martial", "1d12", "Piercing", "Ammunition,Loading,TwoHanded", "", "Slow", 10.0, 50000),
    ("pistol", "Martial", "1d10", "Piercing", "Ammunition,Loading", "", "Vex", 3.0, 25000),
];

/// Every weapon of the starter library with a category (simple or martial) is a kind of the SRD
/// 5.2.1 weapons table, and its mastery, damage, properties and versatile dice are the table's; a
/// plain one (no magic item) also weighs and costs what the table says. Every kind of the table is
/// in the library.
#[test]
fn weapons_follow_the_srd_table() {
    let b = starter();
    let mut seen = BTreeSet::new();
    for d in &b.db.items {
        let Some(w) = &d.weapon else { continue };
        let Some(cat) = w.category else { continue };
        let kind = if d.srd.is_empty() { d.id.as_str() } else { d.srd.as_str() };
        // (Adventuring gear thrown as an improvised weapon: no weapon of the table.)
        if ["acid-vial", "alchemists-fire-flask"].contains(&kind) {
            continue;
        }
        let row = SRD_WEAPONS.iter().find(|r| r.0 == kind).unwrap_or_else(|| panic!("the weapon {} is of the kind {kind}, which the SRD's table lacks", d.id));
        seen.insert(kind);
        let props: Vec<String> = w.properties.iter().map(|p| format!("{p:?}")).collect();
        let mut want: Vec<&str> = row.4.split(',').filter(|p| !p.is_empty()).collect();
        let mut have: Vec<&str> = props.iter().map(String::as_str).collect();
        want.sort_unstable();
        have.sort_unstable();
        assert_eq!(format!("{cat:?}"), row.1, "{}: category", d.id);
        assert_eq!(w.dice, row.2, "{}: damage", d.id);
        assert_eq!(w.damage_type.map(|t| format!("{t:?}")).unwrap_or_default(), row.3, "{}: damage type", d.id);
        assert_eq!(have, want, "{}: properties", d.id);
        assert_eq!(w.versatile, row.5, "{}: versatile", d.id);
        assert_eq!(w.mastery.map(|m| format!("{m:?}")).unwrap_or_default(), row.6, "{}: mastery", d.id);
        if d.magic.is_none() {
            assert!((d.weight - row.7).abs() < 0.001, "{}: weighs {} lb, the SRD says {}", d.id, d.weight, row.7);
            assert_eq!(d.cost_cp, row.8, "{}: price", d.id);
        }
    }
    let missing: Vec<&str> = SRD_WEAPONS.iter().map(|r| r.0).filter(|k| !seen.contains(k)).collect();
    assert!(missing.is_empty(), "kinds of weapons the starter library lacks: {missing:?}");
}

/// The SRD 5.2.1's spells as the document gives them, for every spell of the starter library (ROADMAP,
/// SRD 5.2.1 part 6): id, name, level, school, casting time (`AfterHit`: the bonus action taken right
/// after a melee hit), concentration, ritual, the classes whose lists have it, and every die the
/// document's text names.
#[allow(clippy::type_complexity)]
const SPELL_TABLE: &[(&str, &str, u32, &str, &str, bool, bool, &[&str], &[&str])] = &[
    ("acid-splash", "Acid Splash", 0, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d6", "2d6", "3d6", "4d6"]),
    ("chill-touch", "Chill Touch", 0, "necromancy", "Action", false, false, &["sorcerer", "warlock", "wizard"], &["1d10", "2d10", "3d10", "4d10"]),
    ("dancing-lights", "Dancing Lights", 0, "illusion", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("eldritch-blast", "Eldritch Blast", 0, "evocation", "Action", false, false, &["warlock"], &["1d10"]),
    ("fire-bolt", "Fire Bolt", 0, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d10", "2d10", "3d10", "4d10"]),
    ("guidance", "Guidance", 0, "divination", "Action", true, false, &["cleric", "druid"], &["1d4"]),
    ("light", "Light", 0, "evocation", "Action", false, false, &["bard", "cleric", "sorcerer", "wizard"], &[]),
    ("poison-spray", "Poison Spray", 0, "necromancy", "Action", false, false, &["druid", "sorcerer", "warlock", "wizard"], &["1d12", "2d12", "3d12", "4d12"]),
    ("produce-flame", "Produce Flame", 0, "conjuration", "Bonus", false, false, &["druid"], &["1d8", "2d8", "3d8", "4d8"]),
    ("ray-of-frost", "Ray of Frost", 0, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d8", "2d8", "3d8", "4d8"]),
    ("resistance", "Resistance", 0, "abjuration", "Action", true, false, &["cleric", "druid"], &["1d4"]),
    ("sacred-flame", "Sacred Flame", 0, "evocation", "Action", false, false, &["cleric"], &["1d8", "2d8", "3d8", "4d8"]),
    ("shillelagh", "Shillelagh", 0, "transmutation", "Bonus", false, false, &["druid"], &["2d6"]),
    ("shocking-grasp", "Shocking Grasp", 0, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d8", "2d8", "3d8", "4d8"]),
    ("spare-the-dying", "Spare the Dying", 0, "necromancy", "Action", false, false, &["cleric", "druid"], &[]),
    ("true-strike", "True Strike", 0, "divination", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &["1d6", "2d6", "3d6"]),
    ("vicious-mockery", "Vicious Mockery", 0, "enchantment", "Action", false, false, &["bard"], &["1d6", "2d6", "3d6", "4d6"]),
    ("bane", "Bane", 1, "enchantment", "Action", true, false, &["bard", "cleric", "warlock"], &["1d4"]),
    ("bless", "Bless", 1, "enchantment", "Action", true, false, &["cleric", "paladin"], &["1d4"]),
    ("burning-hands", "Burning Hands", 1, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d6", "3d6"]),
    ("charm-person", "Charm Person", 1, "enchantment", "Action", false, false, &["bard", "druid", "sorcerer", "warlock", "wizard"], &[]),
    ("color-spray", "Color Spray", 1, "illusion", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("command", "Command", 1, "enchantment", "Action", false, false, &["bard", "cleric", "paladin"], &[]),
    ("cure-wounds", "Cure Wounds", 1, "abjuration", "Action", false, false, &["bard", "cleric", "druid", "paladin", "ranger"], &["2d8"]),
    ("detect-magic", "Detect Magic", 1, "divination", "Action", true, true, &["bard", "cleric", "druid", "paladin", "ranger", "sorcerer", "warlock", "wizard"], &[]),
    ("divine-favor", "Divine Favor", 1, "transmutation", "Bonus", false, false, &["paladin"], &["1d4"]),
    ("entangle", "Entangle", 1, "conjuration", "Action", true, false, &["druid", "ranger"], &[]),
    ("false-life", "False Life", 1, "necromancy", "Action", false, false, &["sorcerer", "wizard"], &["2d4"]),
    ("feather-fall", "Feather Fall", 1, "transmutation", "Reaction", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("find-familiar", "Find Familiar", 1, "conjuration", "Minutes(60)", false, true, &["wizard"], &[]),
    ("fog-cloud", "Fog Cloud", 1, "conjuration", "Action", true, false, &["druid", "ranger", "sorcerer", "wizard"], &[]),
    ("grease", "Grease", 1, "conjuration", "Action", false, false, &["sorcerer", "wizard"], &[]),
    ("guiding-bolt", "Guiding Bolt", 1, "evocation", "Action", false, false, &["cleric"], &["1d6", "4d6"]),
    ("healing-word", "Healing Word", 1, "abjuration", "Bonus", false, false, &["bard", "cleric", "druid"], &["2d4"]),
    ("hellish-rebuke", "Hellish Rebuke", 1, "evocation", "Reaction", false, false, &["warlock"], &["1d10", "2d10"]),
    ("heroism", "Heroism", 1, "enchantment", "Action", true, false, &["bard", "paladin"], &[]),
    ("hideous-laughter", "Hideous Laughter", 1, "enchantment", "Action", true, false, &["bard", "warlock", "wizard"], &[]),
    ("hunters-mark", "Hunter's Mark", 1, "divination", "Bonus", true, false, &["ranger"], &["1d6"]),
    ("inflict-wounds", "Inflict Wounds", 1, "necromancy", "Action", false, false, &["cleric"], &["1d10", "2d10"]),
    ("jump", "Jump", 1, "transmutation", "Bonus", false, false, &["druid", "ranger", "sorcerer", "wizard"], &[]),
    ("longstrider", "Longstrider", 1, "transmutation", "Action", false, false, &["bard", "druid", "ranger", "wizard"], &[]),
    ("mage-armor", "Mage Armor", 1, "abjuration", "Action", false, false, &["sorcerer", "wizard"], &[]),
    ("magic-missile", "Magic Missile", 1, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d4"]),
    ("protection-from-evil-and-good", "Protection from Evil and Good", 1, "abjuration", "Action", true, false, &["cleric", "druid", "paladin", "warlock", "wizard"], &[]),
    ("sanctuary", "Sanctuary", 1, "abjuration", "Bonus", false, false, &["cleric"], &[]),
    ("shield", "Shield", 1, "abjuration", "Reaction", false, false, &["sorcerer", "wizard"], &[]),
    ("shield-of-faith", "Shield of Faith", 1, "abjuration", "Bonus", true, false, &["cleric", "paladin"], &[]),
    ("sleep", "Sleep", 1, "enchantment", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("thunderwave", "Thunderwave", 1, "evocation", "Action", false, false, &["bard", "druid", "sorcerer", "wizard"], &["1d8", "2d8"]),
    ("acid-arrow", "Acid Arrow", 2, "evocation", "Action", false, false, &["wizard"], &["1d4", "2d4", "4d4"]),
    ("aid", "Aid", 2, "abjuration", "Action", false, false, &["bard", "cleric", "druid", "paladin", "ranger"], &[]),
    ("barkskin", "Barkskin", 2, "transmutation", "Bonus", false, false, &["druid", "ranger"], &[]),
    ("blindness-deafness", "Blindness/Deafness", 2, "transmutation", "Action", false, false, &["bard", "cleric", "sorcerer", "wizard"], &[]),
    ("blur", "Blur", 2, "illusion", "Action", true, false, &["sorcerer", "wizard"], &[]),
    ("continual-flame", "Continual Flame", 2, "evocation", "Action", false, false, &["cleric", "druid", "wizard"], &[]),
    ("darkness", "Darkness", 2, "evocation", "Action", true, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("darkvision", "Darkvision", 2, "transmutation", "Action", false, false, &["druid", "ranger", "sorcerer", "wizard"], &[]),
    ("enhance-ability", "Enhance Ability", 2, "transmutation", "Action", true, false, &["bard", "cleric", "druid", "ranger", "sorcerer", "wizard"], &[]),
    ("find-traps", "Find Traps", 2, "divination", "Action", false, false, &["cleric", "druid", "ranger"], &[]),
    ("flaming-sphere", "Flaming Sphere", 2, "conjuration", "Action", true, false, &["druid", "sorcerer", "wizard"], &["1d6", "2d6"]),
    ("heat-metal", "Heat Metal", 2, "transmutation", "Action", true, false, &["bard", "druid"], &["1d8", "2d8"]),
    ("hold-person", "Hold Person", 2, "enchantment", "Action", true, false, &["bard", "cleric", "druid", "sorcerer", "warlock", "wizard"], &[]),
    ("invisibility", "Invisibility", 2, "illusion", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("knock", "Knock", 2, "transmutation", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("lesser-restoration", "Lesser Restoration", 2, "abjuration", "Bonus", false, false, &["bard", "cleric", "druid", "paladin", "ranger"], &[]),
    ("magic-weapon", "Magic Weapon", 2, "transmutation", "Bonus", false, false, &["paladin", "ranger", "sorcerer", "wizard"], &[]),
    ("mirror-image", "Mirror Image", 2, "illusion", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("misty-step", "Misty Step", 2, "conjuration", "Bonus", false, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("moonbeam", "Moonbeam", 2, "evocation", "Action", true, false, &["druid"], &["1d10", "2d10"]),
    ("pass-without-trace", "Pass without Trace", 2, "abjuration", "Action", true, false, &["druid", "ranger"], &[]),
    ("prayer-of-healing", "Prayer of Healing", 2, "abjuration", "Minutes(10)", false, false, &["cleric", "paladin"], &["1d8", "2d8"]),
    ("protection-from-poison", "Protection from Poison", 2, "abjuration", "Action", false, false, &["cleric", "druid", "paladin", "ranger"], &[]),
    ("ray-of-enfeeblement", "Ray of Enfeeblement", 2, "necromancy", "Action", true, false, &["warlock", "wizard"], &["1d8"]),
    ("scorching-ray", "Scorching Ray", 2, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["2d6"]),
    ("see-invisibility", "See Invisibility", 2, "divination", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("shatter", "Shatter", 2, "evocation", "Action", false, false, &["bard", "sorcerer", "wizard"], &["1d8", "3d8"]),
    ("shining-smite", "Shining Smite", 2, "transmutation", "AfterHit", true, false, &["paladin"], &["1d6", "2d6"]),
    ("silence", "Silence", 2, "illusion", "Action", true, true, &["bard", "cleric", "ranger"], &[]),
    ("spider-climb", "Spider Climb", 2, "transmutation", "Action", true, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("spike-growth", "Spike Growth", 2, "transmutation", "Action", true, false, &["druid", "ranger"], &["2d4"]),
    ("spiritual-weapon", "Spiritual Weapon", 2, "evocation", "Bonus", true, false, &["cleric"], &["1d8"]),
    ("suggestion", "Suggestion", 2, "enchantment", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("warding-bond", "Warding Bond", 2, "abjuration", "Action", false, false, &["cleric", "paladin"], &[]),
    ("web", "Web", 2, "conjuration", "Action", true, false, &["sorcerer", "wizard"], &["2d4"]),
    ("beacon-of-hope", "Beacon of Hope", 3, "abjuration", "Action", true, false, &["cleric"], &[]),
    ("call-lightning", "Call Lightning", 3, "conjuration", "Action", true, false, &["druid"], &["1d10", "3d10"]),
    ("conjure-animals", "Conjure Animals", 3, "conjuration", "Action", true, false, &["druid", "ranger"], &["1d10", "3d10"]),
    ("counterspell", "Counterspell", 3, "abjuration", "Reaction", false, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("daylight", "Daylight", 3, "evocation", "Action", false, false, &["cleric", "druid", "paladin", "ranger", "sorcerer"], &[]),
    ("dispel-magic", "Dispel Magic", 3, "abjuration", "Action", false, false, &["bard", "cleric", "druid", "paladin", "ranger", "sorcerer", "warlock", "wizard"], &[]),
    ("fear", "Fear", 3, "illusion", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("fireball", "Fireball", 3, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d6", "8d6"]),
    ("fly", "Fly", 3, "transmutation", "Action", true, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("haste", "Haste", 3, "transmutation", "Action", true, false, &["sorcerer", "wizard"], &[]),
    ("hypnotic-pattern", "Hypnotic Pattern", 3, "illusion", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("lightning-bolt", "Lightning Bolt", 3, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["1d6", "8d6"]),
    ("mass-healing-word", "Mass Healing Word", 3, "abjuration", "Bonus", false, false, &["bard", "cleric"], &["1d4", "2d4"]),
    ("protection-from-energy", "Protection from Energy", 3, "abjuration", "Action", true, false, &["cleric", "druid", "ranger", "sorcerer", "wizard"], &[]),
    ("revivify", "Revivify", 3, "necromancy", "Action", false, false, &["cleric", "druid", "paladin", "ranger"], &[]),
    ("remove-curse", "Remove Curse", 3, "abjuration", "Action", false, false, &["cleric", "paladin", "warlock", "wizard"], &[]),
    ("sleet-storm", "Sleet Storm", 3, "conjuration", "Action", true, false, &["druid", "sorcerer", "wizard"], &[]),
    ("slow", "Slow", 3, "transmutation", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("spirit-guardians", "Spirit Guardians", 3, "conjuration", "Action", true, false, &["cleric"], &["1d8", "3d8"]),
    ("stinking-cloud", "Stinking Cloud", 3, "conjuration", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("vampiric-touch", "Vampiric Touch", 3, "necromancy", "Action", true, false, &["sorcerer", "warlock", "wizard"], &["1d6", "3d6"]),
    ("wind-wall", "Wind Wall", 3, "evocation", "Action", true, false, &["druid", "ranger"], &["4d8"]),
    ("banishment", "Banishment", 4, "abjuration", "Action", true, false, &["cleric", "paladin", "sorcerer", "warlock", "wizard"], &[]),
    ("black-tentacles", "Black Tentacles", 4, "conjuration", "Action", true, false, &["wizard"], &["3d6"]),
    ("blight", "Blight", 4, "necromancy", "Action", false, false, &["druid", "sorcerer", "warlock", "wizard"], &["1d8", "8d8"]),
    ("confusion", "Confusion", 4, "enchantment", "Action", true, false, &["bard", "druid", "sorcerer", "wizard"], &["1d10", "1d4"]),
    ("death-ward", "Death Ward", 4, "abjuration", "Action", false, false, &["cleric", "paladin"], &[]),
    ("dimension-door", "Dimension Door", 4, "conjuration", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &["4d6"]),
    ("dominate-beast", "Dominate Beast", 4, "enchantment", "Action", true, false, &["druid", "ranger", "sorcerer"], &[]),
    ("faithful-hound", "Faithful Hound", 4, "conjuration", "Action", false, false, &["wizard"], &["4d8"]),
    ("freedom-of-movement", "Freedom of Movement", 4, "abjuration", "Action", false, false, &["bard", "cleric", "druid", "ranger"], &[]),
    ("greater-invisibility", "Greater Invisibility", 4, "illusion", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("guardian-of-faith", "Guardian of Faith", 4, "conjuration", "Action", false, false, &["cleric"], &[]),
    ("ice-storm", "Ice Storm", 4, "evocation", "Action", false, false, &["druid", "sorcerer", "wizard"], &["1d10", "2d10", "4d6"]),
    ("phantasmal-killer", "Phantasmal Killer", 4, "illusion", "Action", true, false, &["bard", "wizard"], &["1d10", "4d10"]),
    ("polymorph", "Polymorph", 4, "transmutation", "Action", true, false, &["bard", "druid", "sorcerer", "wizard"], &[]),
    ("stoneskin", "Stoneskin", 4, "transmutation", "Action", true, false, &["druid", "ranger", "sorcerer", "wizard"], &[]),
    ("wall-of-fire", "Wall of Fire", 4, "evocation", "Action", true, false, &["druid", "sorcerer", "wizard"], &["1d8", "5d8"]),
    ("cloudkill", "Cloudkill", 5, "conjuration", "Action", true, false, &["sorcerer", "wizard"], &["1d8", "5d8"]),
    ("cone-of-cold", "Cone of Cold", 5, "evocation", "Action", false, false, &["druid", "sorcerer", "wizard"], &["1d8", "8d8"]),
    ("contagion", "Contagion", 5, "necromancy", "Action", false, false, &["cleric", "druid"], &["11d8"]),
    ("dominate-person", "Dominate Person", 5, "enchantment", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("flame-strike", "Flame Strike", 5, "evocation", "Action", false, false, &["cleric"], &["1d6", "5d6"]),
    ("greater-restoration", "Greater Restoration", 5, "abjuration", "Action", false, false, &["bard", "cleric", "druid", "paladin", "ranger"], &[]),
    ("hold-monster", "Hold Monster", 5, "enchantment", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("insect-plague", "Insect Plague", 5, "conjuration", "Action", true, false, &["cleric", "druid", "sorcerer"], &["1d10", "4d10"]),
    ("mass-cure-wounds", "Mass Cure Wounds", 5, "abjuration", "Action", false, false, &["bard", "cleric", "druid"], &["1d8", "5d8"]),
    ("raise-dead", "Raise Dead", 5, "necromancy", "Minutes(60)", false, false, &["bard", "cleric", "paladin"], &[]),
    ("wall-of-force", "Wall of Force", 5, "evocation", "Action", true, false, &["wizard"], &[]),
    ("wall-of-stone", "Wall of Stone", 5, "evocation", "Action", true, false, &["druid", "sorcerer", "wizard"], &[]),
    ("blade-barrier", "Blade Barrier", 6, "evocation", "Action", true, false, &["cleric"], &["6d10"]),
    ("chain-lightning", "Chain Lightning", 6, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["10d8"]),
    ("circle-of-death", "Circle of Death", 6, "necromancy", "Action", false, false, &["sorcerer", "warlock", "wizard"], &["2d8", "8d8"]),
    ("disintegrate", "Disintegrate", 6, "transmutation", "Action", false, false, &["sorcerer", "wizard"], &["10d6", "3d6"]),
    ("freezing-sphere", "Freezing Sphere", 6, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["10d6", "1d6"]),
    ("harm", "Harm", 6, "necromancy", "Action", false, false, &["cleric"], &["14d6"]),
    ("heal", "Heal", 6, "abjuration", "Action", false, false, &["cleric", "druid"], &[]),
    ("sunbeam", "Sunbeam", 6, "evocation", "Action", true, false, &["cleric", "druid", "sorcerer", "wizard"], &["6d8"]),
    ("true-seeing", "True Seeing", 6, "divination", "Action", false, false, &["bard", "cleric", "sorcerer", "warlock", "wizard"], &[]),
    ("wall-of-ice", "Wall of Ice", 6, "evocation", "Action", true, false, &["wizard"], &["10d6", "1d6", "2d6", "5d6"]),
    ("wall-of-thorns", "Wall of Thorns", 6, "conjuration", "Action", true, false, &["druid"], &["1d8", "7d8"]),
    ("arcane-sword", "Arcane Sword", 7, "evocation", "Action", true, false, &["bard", "wizard"], &["4d12"]),
    ("delayed-blast-fireball", "Delayed Blast Fireball", 7, "evocation", "Action", true, false, &["sorcerer", "wizard"], &["12d6", "1d6"]),
    ("finger-of-death", "Finger of Death", 7, "necromancy", "Action", false, false, &["sorcerer", "warlock", "wizard"], &["7d8"]),
    ("fire-storm", "Fire Storm", 7, "evocation", "Action", false, false, &["cleric", "druid", "sorcerer"], &["7d10"]),
    ("prismatic-spray", "Prismatic Spray", 7, "evocation", "Action", false, false, &["bard", "sorcerer", "wizard"], &["12d6", "1d8"]),
    ("regenerate", "Regenerate", 7, "transmutation", "Minutes(1)", false, false, &["bard", "cleric", "druid"], &["4d8"]),
    ("resurrection", "Resurrection", 7, "necromancy", "Minutes(60)", false, false, &["bard", "cleric"], &[]),
    ("befuddlement", "Befuddlement", 8, "enchantment", "Action", false, false, &["bard", "druid", "warlock", "wizard"], &["10d12"]),
    ("incendiary-cloud", "Incendiary Cloud", 8, "conjuration", "Action", true, false, &["druid", "sorcerer", "wizard"], &["10d8"]),
    ("mind-blank", "Mind Blank", 8, "abjuration", "Action", false, false, &["bard", "wizard"], &[]),
    ("power-word-stun", "Power Word Stun", 8, "enchantment", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("sunburst", "Sunburst", 8, "evocation", "Action", false, false, &["cleric", "druid", "sorcerer", "wizard"], &["12d6"]),
    ("mass-heal", "Mass Heal", 9, "abjuration", "Action", false, false, &["cleric"], &[]),
    ("meteor-swarm", "Meteor Swarm", 9, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["20d6"]),
    ("storm-of-vengeance", "Storm of Vengeance", 9, "conjuration", "Action", true, false, &["druid"], &["10d6", "1d6", "2d6", "4d6"]),
];

/// Every spell of the starter library follows the SRD 5.2.1 (SPELL_TABLE): its name, level, school,
/// casting time, concentration, ritual and class lists, and the dice it rolls at its own level are
/// among the document's; the example's spells are the library's.
#[test]
fn spells_follow_the_srd() {
    let b = starter();
    assert_eq!(b.db.spells.len(), SPELL_TABLE.len(), "every spell of the library is in the table");
    for (id, name, level, school, casting, concentration, ritual, classes, dice) in SPELL_TABLE {
        let s = b.db.spell(id).unwrap_or_else(|| panic!("no spell {id}"));
        assert_eq!(s.name, *name, "{id}");
        assert_eq!(s.level, *level, "{id}: level");
        assert_eq!(s.school, *school, "{id}: school");
        assert_eq!(format!("{:?}", s.casting), *casting, "{id}: casting time");
        assert_eq!(s.concentration, *concentration, "{id}: concentration");
        assert_eq!(s.ritual, *ritual, "{id}: ritual");
        let mut have = s.classes.clone();
        have.sort();
        assert_eq!(have, classes.to_vec(), "{id}: classes");
        for part in &s.parts {
            use rustpg_engine::skills::SpellPart as P;
            let by = match part {
                P::Damage { by_level, .. } | P::Heal { by_level } | P::TempHp { by_level } | P::HpPool { by_level, .. } => by_level,
                _ => continue,
            };
            let first = &by.first().unwrap_or_else(|| panic!("{id}: an empty table of dice")).1;
            for d in first.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.contains('d') && w.starts_with(|c: char| c.is_ascii_digit())) {
                assert!(dice.contains(&d), "{id}: {d} is not among the document's dice {dice:?}");
            }
        }
    }
    let example = Project::load(&repo().join("example_project")).expect("the example loads");
    for s in &example.db.spells {
        assert_eq!(Some(s), b.db.spell(&s.id), "the example's {} is the library's", s.id);
    }
}

/// The SRD 5.2.1's poisons (*Poisons* and the equipment's *Poison, Basic*), written from the
/// document: item id, name, kind, the Constitution save's DC (0 = none), damage dice, price in GP.
const SRD_POISONS: [(&str, &str, rustpg_engine::srd::poisons::PoisonKind, i32, &str, u32); 15] = {
    use rustpg_engine::srd::poisons::PoisonKind::*;
    [
        ("poison-basic-vial", "Basic Poison", Injury, 0, "1d4", 100),
        ("assassins-blood", "Assassin's Blood", Ingested, 10, "1d12", 150),
        ("burnt-othur-fumes", "Burnt Othur Fumes", Inhaled, 13, "3d6", 500),
        ("crawler-mucus", "Crawler Mucus", Contact, 13, "", 200),
        ("essence-of-ether", "Essence of Ether", Inhaled, 15, "", 300),
        ("malice", "Malice", Inhaled, 15, "", 250),
        ("midnight-tears", "Midnight Tears", Ingested, 17, "9d6", 1500),
        ("oil-of-taggit", "Oil of Taggit", Contact, 13, "", 400),
        ("pale-tincture", "Pale Tincture", Ingested, 16, "1d6", 250),
        ("purple-worm-poison", "Purple Worm Poison", Injury, 21, "10d6", 2000),
        ("serpent-venom", "Serpent Venom", Injury, 11, "3d6", 200),
        ("spiders-sting", "Spider's Sting", Injury, 13, "", 200),
        ("torpor", "Torpor", Ingested, 15, "", 600),
        ("truth-serum", "Truth Serum", Ingested, 11, "", 150),
        ("wyvern-poison", "Wyvern Poison", Injury, 14, "7d6", 1200),
    ]
};

/// The SRD 5.2.1's magical contagions (*Contagions*), written from the document: id, name, the
/// Constitution save's DC, onset dice in days ("" = at once), its exhaustion, its course, saves at
/// dawn, days of immunity; and the game's own Rat-Bite Fever.
#[allow(clippy::type_complexity)]
const SRD_CONTAGIONS: [(&str, &str, i32, &str, u8, rustpg_engine::diseases::Course, bool, u32); 4] = {
    use rustpg_engine::diseases::Course::*;
    [
        ("cackle_fever", "Cackle Fever", 13, "1d4", 1, Successes { count: 3 }, false, 365),
        ("sewer_plague", "Sewer Plague", 11, "1d4", 1, Exhaustion, true, 0),
        ("sight_rot", "Sight Rot", 15, "", 0, None, false, 0),
        ("rat_bite_fever", "Rat-Bite Fever", 10, "", 0, Successes { count: 3 }, false, 0),
    ]
};

/// Every poison and magical contagion of the starter library is the SRD 5.2.1's (SRD 5.2.1 part
/// 8), the presets agree with the items, and the example's are the library's.
#[test]
fn poisons_and_contagions_follow_the_srd() {
    use rustpg_engine::srd::conditions::Condition;
    use rustpg_engine::srd::poisons::PoisonDef;
    let b = starter();
    let poisons: BTreeSet<&str> = b.db.items.iter().filter(|i| i.poison.is_some() && i.id != "potion-of-poison").map(|i| i.id.as_str()).collect();
    assert_eq!(poisons, SRD_POISONS.iter().map(|p| p.0).collect(), "the library's poisons are the document's fifteen");
    for (id, name, kind, dc, damage, gp) in SRD_POISONS {
        let item = b.db.item(id).unwrap_or_else(|| panic!("no poison {id}"));
        let p = item.poison.as_ref().unwrap();
        assert_eq!((item.name.as_str(), p.kind, p.dc, p.damage.as_str(), item.cost_cp), (name, kind, dc, damage, gp * 100), "{id}");
        assert_eq!(Some(p), PoisonDef::preset(id).as_ref(), "{id}: the item is its preset");
        assert!(!item.description.contains("Drow") && !item.description.contains("SRD 5.1"), "{id}: {}", item.description);
    }
    // What the document says beyond the table.
    let p = |id: &str| b.db.item(id).unwrap().poison.clone().unwrap();
    assert_eq!((p("poison-basic-vial").ammunition, p("poison-basic-vial").minutes), (3, 1.0), "a vial coats three pieces of ammunition, for a minute");
    assert!(p("spiders-sting").worse.iter().any(|c| c.condition == Some(Condition::Unconscious)), "Spider's Sting: unconscious when failed by 5 or more");
    assert!(p("torpor").effects.iter().any(|c| c.buff.is_some()), "Torpor slows");
    let potion = p("potion-of-poison");
    assert_eq!((potion.dc, potion.damage.as_str(), potion.always), (13, "4d6", true), "the Potion of Poison");
    for item in b.db.items.iter().filter(|i| i.poison.is_some()) {
        assert!(item.description.contains("Poison") || item.description.contains("poison"), "{}", item.id);
    }
    // The contagions.
    assert_eq!(b.db.diseases.len(), SRD_CONTAGIONS.len());
    for (id, name, dc, onset, exhaustion, course, at_dawn, immunity) in SRD_CONTAGIONS {
        let d = b.db.disease(id).unwrap_or_else(|| panic!("no contagion {id}"));
        assert_eq!((d.name.as_str(), d.dc, d.onset.as_str(), d.onset_days || onset.is_empty(), d.exhaustion, &d.course, d.at_dawn, d.immunity_days), (name, dc, onset, true, exhaustion, &course, at_dawn, immunity), "{id}");
        assert!(d.description.starts_with("Magical contagion"), "{id}: {}", d.description);
    }
    let fever = b.db.disease("cackle_fever").unwrap().when_hurt.clone().expect("Cackle Fever's laughter");
    assert!(fever.exhausted && fever.damage == "1d10" && fever.condition == Some(Condition::Incapacitated), "{fever:?}");
    let rot = b.db.disease("sight_rot").unwrap();
    assert!(rot.condition == Some(Condition::Blinded) && rot.ends_with_condition, "Sight Rot: blinded until magic ends it");
    let plague = b.db.disease("sewer_plague").unwrap();
    assert!(plague.half_hit_dice && plague.no_rest_healing, "Sewer Plague's weakness and restlessness");
    // The example's are the library's.
    let example = Project::load(&repo().join("example_project")).expect("the example loads");
    for d in &example.db.diseases {
        assert_eq!(Some(d), b.db.disease(&d.id), "the example's {} is the library's", d.id);
    }
    for i in example.db.items.iter().filter(|i| i.poison.is_some()) {
        assert_eq!(Some(i), b.db.item(&i.id), "the example's {} is the library's", i.id);
    }
    // The cursed magic items (SRD 5.2.1: their text says *Curse*), and the spells that end curses.
    let cursed: BTreeSet<&str> = b.db.items.iter().filter(|i| i.magic.as_ref().is_some_and(|m| m.cursed)).map(|i| i.id.as_str()).collect();
    assert_eq!(cursed, ["armor-of-vulnerability", "berserker-axe", "demon-armor", "shield-of-missile-attraction"].into_iter().collect());
    for id in ["remove-curse", "greater-restoration"] {
        let s = b.db.spell(id).unwrap_or_else(|| panic!("no spell {id}"));
        assert!(s.parts.iter().any(|p| matches!(p, rustpg_engine::skills::SpellPart::Cure { curse: true, .. })), "{id} ends curses");
    }
}
