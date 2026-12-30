//! Checks of the repository's content: the starter asset library (`assets/starter_library`)
//! is whole, it has every asset of the example project, and the figure kit's models in both are what
//! `scripts/art/kit` builds. (Until 0.35 these were tests of the old editor: `library_ui.rs`,
//! `library_update.rs`.)

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rustpg_content::library::{self, kind_label, Bundle};
use rustpg_engine::project::Project;

/// The id prefix of the example's ready-made party members, which the starter library doesn't get.
const EXAMPLE_PARTY: &str = "party_";

/// The repository's root.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The starter library of the checkout, read as the editor reads its source folder. (Not through
/// `starter::current()`, which prefers a pack installed beside the user's asset library: these
/// tests are about the repository's files.)
fn starter() -> Bundle {
    let repo = repo();
    let pack = rustpg_content::packs::starter_from_dir(&repo.join(rustpg_editor_core::repo_mode::STARTER), &repo.join("assets/starter_history.ron"), "test").expect("the starter library (the source folder)");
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
    let out = rustpg_engine::paths::test_scratch("starter-saved");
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
        // The example's ready-made party members (`party_*`) show how a party is composed and stay with the example
        // (the maintainer's word, 2026-12-21): the starter library must not have them.
        if a.0 == rustpg_engine::refactor::RefKind::Character && a.1.starts_with(EXAMPLE_PARTY) {
            if library::exists(&st.db, &a) {
                wrong.push(format!("{} {} belongs to the example alone", kind_label(a.0), a.1));
            }
            continue;
        }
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

/// The files of the example that are the starter library's are kept in git once, in the library, and are on the example's
/// list (`example_project/.gitignore`, `rustpg_checkout`), which fills them in: every listed file is in the library and the
/// same in the example, every file both have (but text) is on the list, and git has no listed file in the example.
#[test]
fn the_example_lists_what_it_has_from_the_starter_library() {
    const MEND: &str = "`cargo xtask fill-example --list` writes the list again";
    let repo = repo();
    let filled = rustpg_checkout::fill(&repo).unwrap();
    assert!(filled.problems().is_empty(), "{}", filled.problems().join("\n"));
    let list = rustpg_checkout::listed(&repo).unwrap();
    assert!(list.len() > 1000, "only {} files on the list", list.len());
    assert!(list.windows(2).all(|w| w[0] < w[1]), "the list is not sorted, or has a file twice: {MEND}");
    let shared = rustpg_checkout::shared(&repo).unwrap();
    let missing: Vec<_> = shared.iter().filter(|f| list.binary_search(f).is_err()).collect();
    assert!(missing.is_empty(), "the starter library has these files of the example too, and they are not on its list: {MEND} (then `git rm --cached` what git has)\n{missing:?}");
    let more: Vec<_> = list.iter().filter(|f| shared.binary_search(f).is_err()).collect();
    assert!(more.is_empty(), "these listed files may not be on the list: {MEND}\n{more:?}");
    // (Outside a git checkout, a source archive, there is nothing to ask.)
    let Ok(git) = std::process::Command::new("git").arg("-C").arg(&repo).args(["ls-files", "-z", "--", rustpg_checkout::EXAMPLE]).output() else { return };
    let tracked = String::from_utf8_lossy(&git.stdout).into_owned();
    let twice: Vec<_> = tracked.split('\0').filter_map(|f| f.strip_prefix("example_project/")).filter(|f| list.iter().any(|l| l == f)).collect();
    assert!(twice.is_empty(), "git has these files in the example too, and they are the starter library's: `git rm --cached` them\n{twice:?}");
}

/// A file of the example that is a hard link to the starter library's: what the editor and the game write there (a picture
/// or model, a definitions file, a map) takes the link's place and leaves the library's file alone.
#[test]
fn writing_a_linked_file_leaves_the_librarys_alone() {
    type Writer = fn(&Path, &[u8]) -> std::io::Result<()>;
    let writers: [(&str, Writer); 3] =
        [("files::write_file", |p, b| rustpg_editor_core::files::write_file(p, b)), ("sys::write", rustpg_engine::sys::write), ("sys::write_synced", rustpg_engine::sys::write_synced)];
    let dir = rustpg_engine::paths::test_scratch("linked");
    for (name, write) in writers {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (library, example) = (dir.join("library.glb"), dir.join("example.glb"));
        std::fs::write(&library, "the library's").unwrap();
        std::fs::hard_link(&library, &example).unwrap();
        write(&example, b"the example's own").unwrap();
        assert_eq!(std::fs::read_to_string(&example).unwrap(), "the example's own", "{name}");
        assert_eq!(std::fs::read_to_string(&library).unwrap(), "the library's", "{name} wrote through the link");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every character of the starter library and the example has a stat block with hit points (the hero's come from its class
/// and the creator), and every person can fight or flee: only the children and the beasts of the yard keep out of fights.
#[test]
fn everyone_has_a_stat_block_and_can_fight_or_flee() {
    const OUT_OF_FIGHTS: [&str; 8] = ["child_boy", "child_girl", "chicken", "dog", "cat", "cat_ginger", "sheep", "cow"];
    let example = Project::load(&repo().join(rustpg_editor_core::repo_mode::EXAMPLE)).unwrap().db;
    let mut wrong = Vec::new();
    for (whose, db) in [("the starter library", starter().db), ("the example", example)] {
        for c in db.characters.iter().filter(|c| c.id != "hero") {
            if c.stats.as_ref().is_none_or(|s| s.hp <= 0) {
                wrong.push(format!("{} of {whose} has no stat block or no hit points", c.id));
            }
            if c.combatant == OUT_OF_FIGHTS.contains(&c.id.as_str()) {
                wrong.push(format!("{} of {whose}: takes part in fights: {}", c.id, c.combatant));
            }
        }
        // A commoner runs, a guard stands.
        let nerve = |id: &str| db.characters.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id} of {whose}")).nerve;
        use rustpg_engine::defs::Nerve;
        assert_eq!((nerve("villager"), nerve("blacksmith"), nerve("guard")), (Nerve::Flees, Nerve::FleesWhenHurt, Nerve::Fights), "{whose}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A house draws its own door: a door that can be locked, put on that doorway, looks like it (*Arched front door*), or the
/// house shows two (Halvar's did, 2026-12-26).
#[test]
fn no_house_shows_two_doors() {
    let example = Project::load(&repo().join(rustpg_editor_core::repo_mode::EXAMPLE)).expect("the example loads");
    let (mut wrong, mut covered) = (Vec::new(), 0);
    for name in example.list_maps() {
        let map = example.load_map(&name).unwrap();
        for (house, _) in rustpg_engine::building::map_buildings(&map, &example.db, |_| true) {
            for door in house.doors() {
                for e in map.entities.iter().filter(|e| example.db.prop(&e.def).is_some_and(|p| p.door) && (e.x - door.at.x).abs() < 16.0 && (e.y - door.at.y).abs() < 16.0) {
                    covered += 1;
                    if !e.def.starts_with("house_door_") {
                        wrong.push(format!("{name}: {} (e{}) stands in the doorway of a house that draws its own door", e.def, e.uid));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(covered > 0, "Halvar's house has its locked door");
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

/// `scripts/art/kit/built.json`, which says what the figure kit built last (so what was changed by hand is known: `kitmade.rs`), is
/// of the build the manifest names and has the kit's models: each is in the starter library on the file it says, with the clip files the
/// kit gave it. (Its clips and proportions may differ: those were changed by hand, which is what the table is for.)
#[test]
fn the_kits_table_is_of_its_last_build() {
    use rustpg_editor_core::kitmade::Table;
    let read = |f: &str| std::fs::read_to_string(repo().join("scripts/art/kit").join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
    let (table, manifest): (serde_json::Value, serde_json::Value) = (serde_json::from_str(&read("built.json")).unwrap(), serde_json::from_str(&read("manifest.json")).unwrap());
    assert_eq!(table["sources"], manifest["sources"], "the kit was built again: run `python3 scripts/art/kit/byhand.py DIR` when the build in DIR is in the example and the starter library (sync.py --yes does it)");
    let table = Table::read(&read("built.json")).unwrap();
    let files = manifest["files"].as_object().unwrap();
    let drawn: BTreeSet<&str> = table.iter().map(|(_, b)| b.file.as_str()).collect();
    assert!(drawn.iter().all(|f| files.contains_key(*f)), "a file the kit doesn't build");
    for root in [rustpg_editor_core::repo_mode::STARTER, rustpg_editor_core::repo_mode::EXAMPLE] {
        let db = Project::load(&repo().join(root)).unwrap().db;
        for (id, b) in table.iter() {
            let Some(d) = db.model(id) else {
                assert_eq!(root, rustpg_editor_core::repo_mode::EXAMPLE, "{id} isn't in the starter library");
                continue;
            };
            assert_eq!(d.file, b.file, "{id} of {root}");
            assert!(b.clip_files.iter().all(|f| d.clip_files.contains(f)), "{id} of {root}: its clip files");
        }
    }
}

/// The kit's scripts keep what was changed by hand in the editor: their own test (`byhand_test.py`, the standard library only).
#[test]
fn the_kits_scripts_keep_what_was_made_by_hand() {
    let test = repo().join("scripts/art/kit/byhand_test.py");
    match std::process::Command::new(if cfg!(windows) { "python" } else { "python3" }).arg("-B").arg(&test).output() {
        Ok(o) => assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        Err(e) => eprintln!("skipped: no python3 ({e})"),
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

/// Nothing in the example project and the starter library has a field the game doesn't know (`unknownfields.rs`): a mistyped
/// one there would be ignored in silence, and a field said to be unknown that isn't would be a false alarm for every project.
#[test]
fn the_example_and_the_starter_have_no_unknown_fields() {
    use rustpg_editor_core::unknownfields::{in_definitions, in_map, in_settings, ron_value};
    use rustpg_engine::refactor::RefKind;
    let repo = repo();
    for dir in [repo.join("example_project"), repo.join(rustpg_editor_core::repo_mode::STARTER)] {
        let settings = std::fs::read_to_string(dir.join("project.ron")).unwrap();
        assert!(ron_value(&settings).is_some(), "{}: project.ron isn't read", dir.display());
        let mut found = in_settings(&settings);
        let mut read = 0;
        for kind in RefKind::DEFS {
            let Ok(text) = std::fs::read_to_string(dir.join(format!("defs/{}.ron", kind.file().unwrap()))) else { continue };
            assert!(ron_value(&text).is_some(), "{}: the {} aren't read", dir.display(), kind.name());
            found.extend(in_definitions(kind, &text));
            read += 1;
        }
        assert!(read > 10, "{}: {read} files of definitions", dir.display());
        for f in std::fs::read_dir(dir.join("maps")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_file()) {
            let (map, meta) = rustpg_engine::map::io::load_with_meta(&f, &mut |w| panic!("{}: {w}", f.display())).unwrap();
            assert!(ron_value(&meta).is_some(), "{}: its objects aren't read", f.display());
            found.extend(in_map(&map.name, &meta));
        }
        assert!(found.is_empty(), "{}:\n{}", dir.display(), found.iter().map(|f| format!("{}: {}", f.place, f.unknown.said())).collect::<Vec<_>>().join("\n"));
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

/// The architecture document and the measurements name real things: a path in backticks that starts at a folder of the
/// repository is there; a file's name is a file of the repository, or one the code writes and so names itself; of a type, a
/// function, a constant or a variable (`Type::function`, `snake_case`, `CamelCase`, `RUSTPG_…`) every part is a word of the
/// sources (the crates' and the scripts'). Plain words (`lib`, `cargo test`) are not judged. What fails here is renamed or gone: mend the document.
#[test]
fn the_architecture_names_real_things() {
    /// Names the sources can't have, each with its reason.
    const ELSEWHERE: [&str; 1] = [
        // The repository on GitHub, no folder.
        "Shadowrom2020/rustpg2d",
    ];
    let repo = repo();
    let (mut files, mut source) = (Vec::new(), String::new());
    let mut dirs = ["crates", "scripts", "Documentation", "assets", "example_project", ".github"].map(|d| repo.join(d)).to_vec();
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if e.file_name() != "target" && e.file_name() != "saves" {
                    dirs.push(p);
                }
                continue;
            }
            let name = p.strip_prefix(&repo).unwrap().to_string_lossy().replace('\\', "/");
            let code = name.starts_with("crates/") && (name.ends_with(".rs") || name.ends_with(".wgsl")) || name.starts_with("scripts/") && (name.ends_with(".sh") || name.ends_with(".py"));
            if code {
                source.push_str(&std::fs::read_to_string(&p).unwrap());
                source.push('\n');
            }
            files.push(name);
        }
    }
    files.extend(std::fs::read_dir(&repo).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()));
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let words: std::collections::HashSet<&str> = source.split(|c| !word(c)).collect();
    let names: std::collections::HashSet<&str> = files.iter().map(|f| f.rsplit('/').next().unwrap()).collect();
    let there = |path: &str| repo.join(path).exists() || files.iter().any(|f| f.ends_with(&format!("/{path}")) || f.contains(&format!("/{}/", path.trim_end_matches('/'))));
    let mut missing = Vec::new();
    for doc in ["Documentation/architecture.md", "Documentation/dev/measurements.md"] {
        let text = std::fs::read_to_string(repo.join(doc)).unwrap();
        let mut line = 1;
        for (k, part) in text.split('`').enumerate() {
            let here = line;
            line += part.matches('\n').count();
            // (Every second part stands in backticks.)
            if k % 2 == 0 || ELSEWHERE.contains(&part) {
                continue;
            }
            // A call's arguments and a value given are no names: `begin(label)`, `RUSTPG_PERF=1`.
            let name = part.split(['(', '=']).next().unwrap();
            let is_file = [".rs", ".wgsl", ".py", ".sh", ".md", ".ron", ".toml", ".yml", ".png", ".txt"].iter().any(|x| name.ends_with(x));
            let bad = if name.is_empty() || !name.chars().all(|c| word(c) || matches!(c, ':' | '.' | '/' | '-')) || name.starts_with('.') {
                None
            } else if name.contains('/') {
                // (A folder or a file of a creator's project, `editor/meta.ron`, the code names itself.)
                (!there(name) && !source.contains(name.trim_end_matches('/'))).then_some(name)
            } else if is_file {
                (!names.contains(name) && !source.contains(name)).then_some(name)
            } else {
                let coded = |w: &str| w.contains('_') || w.contains("::") || (w.starts_with(|c: char| c.is_ascii_uppercase()) && w.chars().any(|c| c.is_ascii_lowercase()));
                (coded(name) && !name.contains('-')).then(|| name.split(|c| !word(c)).find(|w| !w.is_empty() && !words.contains(w))).flatten()
            };
            if let Some(bad) = bad {
                missing.push(format!("{doc}:{here}: `{part}`{}", if bad == part { String::new() } else { format!(" ({bad})") }));
            }
        }
    }
    assert!(missing.is_empty(), "named, but not in the repository:\n{}", missing.join("\n"));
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
        "abyssal-3", "drow-3", "fires-burn", "frosts-chill", "hills-tumble", "large-form", "naturally-stealthy",
        "powerful-build", "stones-endurance", "storms-thunder",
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
    // (Marked so: the player's windows say that the game doesn't play them out.)
    let marked: BTreeSet<&str> = b.db.races.iter().flat_map(|r| &r.traits).filter(|t| t.text_only).map(|t| t.id.as_str()).collect();
    assert_eq!(marked, text, "the traits marked *Text only*");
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
        "countercharm", "magical-secrets", "superior-inspiration", "cutting-words", "peerless-skill",
        // cleric
        "divine-order-thaumaturge", "sear-undead", "blessed-strikes-potent-spellcasting", "divine-intervention", "improved-blessed-strikes", "greater-divine-intervention", "disciple-of-life", "blessed-healer", "supreme-healing",
        // druid
        "primal-order-magician", "wild-companion", "wild-resurgence", "elemental-fury-potent-spellcasting", "improved-elemental-fury", "beast-spells", "archdruid", "natures-sanctuary",
        // fighter
        "tactical-mind", "tactical-shift", "studied-attacks", "heroic-warrior",
        // monk
        "uncanny-metabolism", "slow-fall", "empowered-strikes", "acrobatic-movement", "heightened-focus", "self-restoration", "deflect-energy", "perfect-focus", "superior-defense", "fleet-step",
        // paladin
        "restoring-touch", "smite-of-protection", "holy-nimbus",
        // ranger
        "relentless-hunter", "natures-veil", "precise-hunter", "foe-slayer", "hunters-lore", "hunters-prey-horde-breaker", "defensive-tactics-multiattack-defense", "superior-hunters-prey",
        // rogue
        "thieves-cant", "cunning-strike", "improved-cunning-strike", "devious-strikes", "elusive", "stroke-of-luck", "supreme-sneak", "use-magic-device", "thiefs-reflexes",
        // sorcerer
        "innate-sorcery", "sorcerous-restoration", "sorcery-incarnate", "arcane-apotheosis", "dragon-wings", "dragon-companion", "metamagic-careful-spell", "metamagic-distant-spell", "metamagic-empowered-spell",
        "metamagic-extended-spell", "metamagic-heightened-spell", "metamagic-seeking-spell", "metamagic-subtle-spell", "metamagic-transmuted-spell", "metamagic-twinned-spell",
        // warlock
        "magical-cunning", "mystic-arcanum-6", "mystic-arcanum-7", "mystic-arcanum-8", "mystic-arcanum-9", "eldritch-master", "dark-ones-own-luck", "fiendish-resilience", "hurl-through-hell",
        "invocation-eldritch-mind", "invocation-eldritch-spear", "invocation-gaze-of-two-minds", "invocation-gift-of-the-depths", "invocation-lessons-of-the-first-ones",
        "invocation-one-with-shadows", "invocation-pact-of-the-tome", "invocation-repelling-blast",
        "invocation-eldritch-smite", "invocation-investment-of-the-chain-master", "invocation-devouring-blade",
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
    // Marked so (the player's windows say that the game doesn't play them out), but for two that say what of them another
    // feature's dice play; no text says it by itself any more.
    let in_part = ["improved-blessed-strikes", "improved-elemental-fury"];
    let marked: BTreeSet<&str> = b.db.classes.iter().flat_map(|c| &c.features).filter(|f| f.text_only).map(|f| f.id.as_str()).chain(in_part).collect();
    assert_eq!(marked, text, "the class features marked *Text only*");
    for f in b.db.classes.iter().flat_map(|c| &c.features) {
        assert!(!f.text.to_lowercase().contains("(text") && !f.text.contains("is text"), "{}: {}", f.id, f.text);
    }
    assert!(!b.db.feats.iter().any(|f| f.text_only), "every feat of the library is played out");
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
        if ["acid-vial", "alchemists-fire-flask", "holy-water-flask"].contains(&kind) {
            continue;
        }
        let row = SRD_WEAPONS.iter().find(|r| r.0 == kind).unwrap_or_else(|| panic!("the weapon {} is of the kind {kind}, which the SRD's table lacks", d.id));
        seen.insert(kind);
        let props: Vec<String> = w.properties.iter().map(|p| format!("{p:?}")).collect();
        // (The Energy Bow makes its own arrows of force: no Ammunition, Force damage.)
        let energy = d.id == "energy-bow";
        let mut want: Vec<&str> = row.4.split(',').filter(|p| !p.is_empty() && !(energy && *p == "Ammunition")).collect();
        let mut have: Vec<&str> = props.iter().map(String::as_str).collect();
        want.sort_unstable();
        have.sort_unstable();
        assert_eq!(format!("{cat:?}"), row.1, "{}: category", d.id);
        assert_eq!(w.dice, row.2, "{}: damage", d.id);
        assert_eq!(w.damage_type.map(|t| format!("{t:?}")).unwrap_or_default(), if energy { "Force" } else { row.3 }, "{}: damage type", d.id);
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
    ("sorcerous-burst", "Sorcerous Burst", 0, "evocation", "Action", false, false, &["sorcerer"], &["1d8", "2d8", "3d8", "4d8"]),
    ("starry-wisp", "Starry Wisp", 0, "evocation", "Action", false, false, &["bard", "druid"], &["1d8", "2d8", "3d8", "4d8"]),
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
    ("chromatic-orb", "Chromatic Orb", 1, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["3d8", "1d8"]),
    ("dissonant-whispers", "Dissonant Whispers", 1, "enchantment", "Action", false, false, &["bard"], &["3d6", "1d6"]),
    ("divine-smite", "Divine Smite", 1, "evocation", "AfterHit", false, false, &["paladin"], &["2d8", "1d8"]),
    ("ensnaring-strike", "Ensnaring Strike", 1, "conjuration", "AfterHit", true, false, &["ranger"], &["1d6"]),
    ("hex", "Hex", 1, "enchantment", "Bonus", true, false, &["warlock"], &["1d6"]),
    ("ray-of-sickness", "Ray of Sickness", 1, "necromancy", "Action", false, false, &["sorcerer", "wizard"], &["2d8", "1d8"]),
    ("faerie-fire", "Faerie Fire", 1, "evocation", "Action", true, false, &["bard", "druid"], &[]),
    ("expeditious-retreat", "Expeditious Retreat", 1, "transmutation", "Bonus", true, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("comprehend-languages", "Comprehend Languages", 1, "divination", "Action", false, true, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("goodberry", "Goodberry", 1, "conjuration", "Action", false, false, &["druid", "ranger"], &[]),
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
    ("calm-emotions", "Calm Emotions", 2, "enchantment", "Action", true, false, &["bard", "cleric"], &[]),
    ("dragons-breath", "Dragon's Breath", 2, "transmutation", "Bonus", true, false, &["sorcerer", "wizard"], &["3d6", "1d6"]),
    ("flame-blade", "Flame Blade", 2, "evocation", "Bonus", true, false, &["druid", "sorcerer"], &["3d6", "1d6"]),
    ("mind-spike", "Mind Spike", 2, "divination", "Action", true, false, &["sorcerer", "warlock", "wizard"], &["3d8", "1d8"]),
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
    ("bestow-curse", "Bestow Curse", 3, "necromancy", "Action", true, false, &["bard", "cleric", "wizard"], &["1d8"]),
    ("tongues", "Tongues", 3, "divination", "Action", false, false, &["bard", "cleric", "sorcerer", "warlock", "wizard"], &[]),
    ("animate-dead", "Animate Dead", 3, "necromancy", "Minutes(1)", false, false, &["cleric", "wizard"], &[]),
    ("create-food-and-water", "Create Food and Water", 3, "conjuration", "Action", false, false, &["cleric", "paladin"], &[]),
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
    ("charm-monster", "Charm Monster", 4, "enchantment", "Action", false, false, &["bard", "druid", "sorcerer", "warlock", "wizard"], &[]),
    ("conjure-woodland-beings", "Conjure Woodland Beings", 4, "conjuration", "Action", true, false, &["druid", "ranger"], &["5d8", "1d8"]),
    ("vitriolic-sphere", "Vitriolic Sphere", 4, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["10d4", "5d4", "2d4"]),
    ("aura-of-life", "Aura of Life", 4, "abjuration", "Action", true, false, &["cleric", "paladin"], &[]),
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
    ("arcane-hand", "Arcane Hand", 5, "evocation", "Action", true, false, &["sorcerer", "wizard"], &["5d8", "4d6", "2d8", "2d6"]),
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
    ("mass-suggestion", "Mass Suggestion", 6, "enchantment", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("create-undead", "Create Undead", 6, "necromancy", "Minutes(1)", false, false, &["cleric", "warlock", "wizard"], &[]),
    ("flesh-to-stone", "Flesh to Stone", 6, "transmutation", "Action", true, false, &["druid", "sorcerer", "wizard"], &[]),
    ("heroes-feast", "Heroes' Feast", 6, "conjuration", "Minutes(10)", false, false, &["bard", "cleric", "druid"], &["2d10"]),
    ("arcane-sword", "Arcane Sword", 7, "evocation", "Action", true, false, &["bard", "wizard"], &["4d12"]),
    ("delayed-blast-fireball", "Delayed Blast Fireball", 7, "evocation", "Action", true, false, &["sorcerer", "wizard"], &["12d6", "1d6"]),
    ("finger-of-death", "Finger of Death", 7, "necromancy", "Action", false, false, &["sorcerer", "warlock", "wizard"], &["7d8"]),
    ("fire-storm", "Fire Storm", 7, "evocation", "Action", false, false, &["cleric", "druid", "sorcerer"], &["7d10"]),
    ("prismatic-spray", "Prismatic Spray", 7, "evocation", "Action", false, false, &["bard", "sorcerer", "wizard"], &["12d6", "1d8"]),
    ("regenerate", "Regenerate", 7, "transmutation", "Minutes(1)", false, false, &["bard", "cleric", "druid"], &["4d8"]),
    ("resurrection", "Resurrection", 7, "necromancy", "Minutes(60)", false, false, &["bard", "cleric"], &[]),
    ("conjure-celestial", "Conjure Celestial", 7, "conjuration", "Action", true, false, &["cleric"], &["4d12", "6d12", "1d12"]),
    ("befuddlement", "Befuddlement", 8, "enchantment", "Action", false, false, &["bard", "druid", "warlock", "wizard"], &["10d12"]),
    ("incendiary-cloud", "Incendiary Cloud", 8, "conjuration", "Action", true, false, &["druid", "sorcerer", "wizard"], &["10d8"]),
    ("mind-blank", "Mind Blank", 8, "abjuration", "Action", false, false, &["bard", "wizard"], &[]),
    ("power-word-stun", "Power Word Stun", 8, "enchantment", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("sunburst", "Sunburst", 8, "evocation", "Action", false, false, &["cleric", "druid", "sorcerer", "wizard"], &["12d6"]),
    ("dominate-monster", "Dominate Monster", 8, "enchantment", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("earthquake", "Earthquake", 8, "transmutation", "Action", true, false, &["cleric", "druid", "sorcerer"], &["1d6", "1d10", "12d6"]),
    ("animal-shapes", "Animal Shapes", 8, "transmutation", "Action", false, false, &["druid"], &[]),
    ("mass-heal", "Mass Heal", 9, "abjuration", "Action", false, false, &["cleric"], &[]),
    ("meteor-swarm", "Meteor Swarm", 9, "evocation", "Action", false, false, &["sorcerer", "wizard"], &["20d6"]),
    ("storm-of-vengeance", "Storm of Vengeance", 9, "conjuration", "Action", true, false, &["druid"], &["10d6", "1d6", "2d6", "4d6"]),
    ("power-word-heal", "Power Word Heal", 9, "enchantment", "Action", false, false, &["bard", "cleric"], &[]),
    ("weird", "Weird", 9, "illusion", "Action", true, false, &["warlock", "wizard"], &["10d10", "5d10"]),
    ("true-resurrection", "True Resurrection", 9, "necromancy", "Minutes(60)", false, false, &["cleric", "druid"], &[]),    ("gust-of-wind", "Gust of Wind", 2, "evocation", "Action", true, false, &["druid", "ranger", "sorcerer", "wizard"], &[]),
    ("compulsion", "Compulsion", 4, "enchantment", "Action", true, false, &["bard"], &[]),
    ("irresistible-dance", "Irresistible Dance", 6, "enchantment", "Action", true, false, &["bard", "wizard"], &[]),
    ("telekinesis", "Telekinesis", 5, "transmutation", "Action", true, false, &["sorcerer", "wizard"], &[]),
    ("enlarge-reduce", "Enlarge/Reduce", 2, "transmutation", "Action", true, false, &["bard", "druid", "sorcerer", "wizard"], &["1d4"]),
    ("eyebite", "Eyebite", 6, "necromancy", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("conjure-minor-elementals", "Conjure Minor Elementals", 4, "conjuration", "Action", true, false, &["druid", "wizard"], &["2d8", "1d8"]),
    ("animal-friendship", "Animal Friendship", 1, "enchantment", "Action", false, false, &["bard", "druid", "ranger"], &[]),
    ("dispel-evil-and-good", "Dispel Evil and Good", 5, "abjuration", "Action", true, false, &["cleric", "paladin"], &[]),
    ("power-word-kill", "Power Word Kill", 9, "enchantment", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &["12d12"]),
    ("divine-word", "Divine Word", 7, "evocation", "Bonus", false, false, &["cleric"], &[]),
    ("detect-evil-and-good", "Detect Evil and Good", 1, "divination", "Action", true, false, &["cleric", "paladin"], &[]),
    ("detect-poison-and-disease", "Detect Poison and Disease", 1, "divination", "Action", true, true, &["cleric", "druid", "paladin", "ranger"], &[]),
    ("searing-smite", "Searing Smite", 1, "evocation", "AfterHit", false, false, &["paladin"], &["1d6"]),
    ("fire-shield", "Fire Shield", 4, "evocation", "Action", false, false, &["druid", "sorcerer", "wizard"], &["2d8"]),
    ("teleport", "Teleport", 7, "conjuration", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("teleportation-circle", "Teleportation Circle", 5, "conjuration", "Minutes(1)", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("word-of-recall", "Word of Recall", 6, "conjuration", "Action", false, false, &["cleric"], &[]),
    ("transport-via-plants", "Transport via Plants", 6, "conjuration", "Action", false, false, &["druid"], &[]),
    ("tree-stride", "Tree Stride", 5, "conjuration", "Action", true, false, &["druid", "ranger"], &[]),
    ("find-steed", "Find Steed", 2, "conjuration", "Action", false, false, &["paladin"], &[]),
    ("giant-insect", "Giant Insect", 4, "conjuration", "Action", true, false, &["druid"], &[]),
    ("summon-dragon", "Summon Dragon", 5, "conjuration", "Action", true, false, &["wizard"], &[]),
    ("animate-objects", "Animate Objects", 5, "transmutation", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("conjure-elemental", "Conjure Elemental", 5, "conjuration", "Action", true, false, &["druid", "wizard"], &["8d8", "4d8", "1d8"]),
    ("conjure-fey", "Conjure Fey", 6, "conjuration", "Action", true, false, &["druid"], &["3d12", "1d12"]),
    ("holy-aura", "Holy Aura", 8, "abjuration", "Action", true, false, &["cleric"], &[]),
    ("globe-of-invulnerability", "Globe of Invulnerability", 6, "abjuration", "Action", true, false, &["sorcerer", "wizard"], &[]),
    ("antimagic-field", "Antimagic Field", 8, "abjuration", "Action", true, false, &["cleric", "wizard"], &[]),
    ("antilife-shell", "Antilife Shell", 5, "abjuration", "Action", true, false, &["druid"], &[]),
    ("foresight", "Foresight", 9, "divination", "Minutes(1)", false, false, &["bard", "druid", "warlock", "wizard"], &[]),
    ("ice-knife", "Ice Knife", 1, "conjuration", "Action", false, false, &["druid", "sorcerer", "wizard"], &["1d10", "2d6"]),
    ("levitate", "Levitate", 2, "transmutation", "Action", true, false, &["sorcerer", "wizard"], &[]),
    ("magic-circle", "Magic Circle", 3, "abjuration", "Minutes(1)", false, false, &["cleric", "paladin", "warlock", "wizard"], &[]),
    ("forcecage", "Forcecage", 7, "evocation", "Action", true, false, &["bard", "warlock", "wizard"], &[]),
    ("prismatic-wall", "Prismatic Wall", 9, "abjuration", "Action", false, false, &["bard", "wizard"], &["12d6"]),
    ("reverse-gravity", "Reverse Gravity", 7, "transmutation", "Action", true, false, &["druid", "sorcerer", "wizard"], &[]),
    ("time-stop", "Time Stop", 9, "transmutation", "Action", false, false, &["sorcerer", "wizard"], &[]),
    ("tsunami", "Tsunami", 8, "conjuration", "Minutes(1)", true, false, &["druid"], &["6d10"]),
    ("druidcraft", "Druidcraft", 0, "transmutation", "Action", false, false, &["druid"], &[]),
    ("elementalism", "Elementalism", 0, "transmutation", "Action", false, false, &["druid", "sorcerer", "wizard"], &[]),
    ("mage-hand", "Mage Hand", 0, "conjuration", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("mending", "Mending", 0, "transmutation", "Minutes(1)", false, false, &["bard", "cleric", "druid", "sorcerer", "wizard"], &[]),
    ("minor-illusion", "Minor Illusion", 0, "illusion", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("prestidigitation", "Prestidigitation", 0, "transmutation", "Action", false, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("thaumaturgy", "Thaumaturgy", 0, "transmutation", "Action", false, false, &["cleric"], &[]),
    ("create-or-destroy-water", "Create or Destroy Water", 1, "transmutation", "Action", false, false, &["cleric", "druid"], &[]),
    ("disguise-self", "Disguise Self", 1, "illusion", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("floating-disk", "Floating Disk", 1, "conjuration", "Action", false, true, &["wizard"], &[]),
    ("silent-image", "Silent Image", 1, "illusion", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("speak-with-animals", "Speak with Animals", 1, "divination", "Action", false, true, &["bard", "druid", "ranger", "warlock"], &[]),
    ("unseen-servant", "Unseen Servant", 1, "conjuration", "Action", false, true, &["bard", "warlock", "wizard"], &[]),
    ("alter-self", "Alter Self", 2, "transmutation", "Action", true, false, &["sorcerer", "wizard"], &["1d6"]),
    ("arcane-lock", "Arcane Lock", 2, "abjuration", "Action", false, false, &["wizard"], &[]),
    ("augury", "Augury", 2, "divination", "Minutes(1)", false, true, &["cleric", "druid", "wizard"], &[]),
    ("detect-thoughts", "Detect Thoughts", 2, "divination", "Action", true, false, &["bard", "sorcerer", "wizard"], &[]),
    ("enthrall", "Enthrall", 2, "enchantment", "Action", true, false, &["bard", "warlock"], &[]),
    ("locate-animals-or-plants", "Locate Animals or Plants", 2, "divination", "Action", false, true, &["bard", "druid", "ranger"], &[]),
    ("locate-object", "Locate Object", 2, "divination", "Action", true, false, &["bard", "cleric", "druid", "paladin", "ranger", "wizard"], &[]),
    ("phantasmal-force", "Phantasmal Force", 2, "illusion", "Action", true, false, &["bard", "sorcerer", "wizard"], &["2d8"]),
    ("rope-trick", "Rope Trick", 2, "transmutation", "Action", false, false, &["wizard"], &[]),
    ("zone-of-truth", "Zone of Truth", 2, "enchantment", "Action", false, false, &["bard", "cleric", "paladin"], &[]),
    ("blink", "Blink", 3, "transmutation", "Action", false, false, &["sorcerer", "wizard"], &["1d6"]),
    ("clairvoyance", "Clairvoyance", 3, "divination", "Minutes(10)", true, false, &["bard", "cleric", "sorcerer", "wizard"], &[]),
    ("gaseous-form", "Gaseous Form", 3, "transmutation", "Action", true, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("major-image", "Major Image", 3, "illusion", "Action", true, false, &["bard", "sorcerer", "warlock", "wizard"], &[]),
    ("plant-growth", "Plant Growth", 3, "transmutation", "Action", false, false, &["bard", "druid", "ranger"], &[]),
    ("sending", "Sending", 3, "divination", "Action", false, false, &["bard", "cleric", "wizard"], &[]),
    ("speak-with-dead", "Speak with Dead", 3, "necromancy", "Action", false, false, &["bard", "cleric", "wizard"], &[]),
    ("speak-with-plants", "Speak with Plants", 3, "transmutation", "Action", false, false, &["bard", "druid", "ranger"], &[]),
    ("tiny-hut", "Tiny Hut", 3, "evocation", "Minutes(1)", false, true, &["bard", "wizard"], &[]),
    ("arcane-eye", "Arcane Eye", 4, "divination", "Action", true, false, &["wizard"], &[]),
    ("divination", "Divination", 4, "divination", "Action", false, true, &["cleric", "druid", "wizard"], &[]),
    ("fabricate", "Fabricate", 4, "transmutation", "Minutes(10)", false, false, &["wizard"], &[]),
    ("locate-creature", "Locate Creature", 4, "divination", "Action", true, false, &["bard", "cleric", "druid", "paladin", "ranger", "wizard"], &[]),
    ("resilient-sphere", "Resilient Sphere", 4, "abjuration", "Action", true, false, &["wizard"], &[]),
    ("commune", "Commune", 5, "divination", "Minutes(1)", false, true, &["cleric"], &[]),
    ("commune-with-nature", "Commune with Nature", 5, "divination", "Minutes(1)", false, true, &["druid", "ranger"], &[]),
    ("contact-other-plane", "Contact Other Plane", 5, "divination", "Minutes(1)", false, true, &["warlock", "wizard"], &["6d6"]),
    ("geas", "Geas", 5, "enchantment", "Minutes(1)", false, false, &["bard", "cleric", "druid", "paladin", "wizard"], &["5d10"]),
    ("mislead", "Mislead", 5, "illusion", "Action", true, false, &["bard", "warlock", "wizard"], &[]),
    ("modify-memory", "Modify Memory", 5, "enchantment", "Action", true, false, &["bard", "wizard"], &[]),
    ("scrying", "Scrying", 5, "divination", "Minutes(10)", true, false, &["bard", "cleric", "druid", "warlock", "wizard"], &[]),
    ("seeming", "Seeming", 5, "illusion", "Action", false, false, &["bard", "sorcerer", "wizard"], &[]),
    ("wind-walk", "Wind Walk", 6, "transmutation", "Minutes(1)", false, false, &["druid"], &[]),
    ("etherealness", "Etherealness", 7, "conjuration", "Action", false, false, &["bard", "cleric", "sorcerer", "warlock", "wizard"], &[]),
    ("magnificent-mansion", "Magnificent Mansion", 7, "conjuration", "Minutes(1)", false, false, &["bard", "wizard"], &[]),
    ("control-weather", "Control Weather", 8, "transmutation", "Minutes(10)", true, false, &["cleric", "druid", "wizard"], &["1d4"]),
    ("glibness", "Glibness", 8, "enchantment", "Action", false, false, &["bard", "warlock"], &[]),
    ("maze", "Maze", 8, "conjuration", "Action", true, false, &["wizard"], &[]),
    ("shapechange", "Shapechange", 9, "transmutation", "Action", true, false, &["druid", "wizard"], &[]),
    ("true-polymorph", "True Polymorph", 9, "transmutation", "Action", true, false, &["bard", "warlock", "wizard"], &[]),
    ("wish", "Wish", 9, "conjuration", "Action", false, false, &["sorcerer", "wizard"], &["1d10", "2d4"]),
    ("message", "Message", 0, "transmutation", "Action", false, false, &["bard", "druid", "sorcerer", "wizard"], &[]),
    ("animal-messenger", "Animal Messenger", 2, "enchantment", "Action", false, true, &["bard", "druid", "ranger"], &[]),
    ("hallucinatory-terrain", "Hallucinatory Terrain", 4, "illusion", "Minutes(10)", false, false, &["bard", "druid", "warlock", "wizard"], &[]),
    ("creation", "Creation", 5, "illusion", "Minutes(1)", false, false, &["sorcerer", "wizard"], &[]),
    ("dream", "Dream", 5, "illusion", "Minutes(1)", false, false, &["bard", "warlock", "wizard"], &["3d6"]),
    ("legend-lore", "Legend Lore", 5, "divination", "Minutes(10)", false, false, &["bard", "cleric", "wizard"], &[]),
    ("reincarnate", "Reincarnate", 5, "necromancy", "Minutes(60)", false, false, &["druid"], &[]),
    ("project-image", "Project Image", 7, "illusion", "Action", true, false, &["bard", "wizard"], &[]),
    ("phantom-steed", "Phantom Steed", 3, "illusion", "Minutes(1)", false, true, &["wizard"], &[]),
    ("meld-into-stone", "Meld into Stone", 3, "transmutation", "Action", false, true, &["cleric", "druid", "ranger"], &[]),
    ("gentle-repose", "Gentle Repose", 2, "necromancy", "Action", false, true, &["cleric", "paladin", "wizard"], &[]),
    ("imprisonment", "Imprisonment", 9, "abjuration", "Minutes(1)", false, false, &["warlock", "wizard"], &[]),
    ("secret-chest", "Secret Chest", 4, "conjuration", "Action", false, false, &["wizard"], &[]),
    ("demiplane", "Demiplane", 8, "conjuration", "Action", false, false, &["sorcerer", "warlock", "wizard"], &[]),
    ("instant-summons", "Instant Summons", 6, "conjuration", "Minutes(1)", false, true, &["wizard"], &[]),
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
                P::Damage { by_level, .. } | P::Heal { by_level, .. } | P::TempHp { by_level } | P::HpPool { by_level, .. } | P::Burst { by_level, .. } => by_level,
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

/// The SRD 5.2.1's monsters as its stat blocks write them (written from the document): id, name, size, type, armor
/// class, hit dice, speeds (walk, fly, swim, climb, burrow, in feet), the six scores and the challenge rating. (The
/// swarm of insects' "Climb or Fly 20 ft. (GM's choice)": it flies.)
#[allow(clippy::type_complexity)]
const MONSTER_TABLE: &[(&str, &str, &str, &str, i32, &str, [u32; 5], [i32; 6], &str)] = &[
    ("aboleth", "Aboleth", "Large", "aberration", 17, "20d10+40", [10, 0, 40, 0, 0], [21, 9, 15, 18, 15, 18], "10"),
    ("adult-black-dragon", "Adult Black Dragon", "Huge", "dragon (chromatic)", 19, "17d12+85", [40, 80, 40, 0, 0], [23, 14, 21, 14, 13, 19], "14"),
    ("adult-blue-dragon", "Adult Blue Dragon", "Huge", "dragon (chromatic)", 19, "17d12+102", [40, 80, 0, 0, 30], [25, 10, 23, 16, 15, 20], "16"),
    ("adult-brass-dragon", "Adult Brass Dragon", "Huge", "dragon (metallic)", 18, "15d12+75", [40, 80, 0, 0, 30], [23, 10, 21, 14, 13, 17], "13"),
    ("adult-bronze-dragon", "Adult Bronze Dragon", "Huge", "dragon (metallic)", 18, "17d12+102", [40, 80, 40, 0, 0], [25, 10, 23, 16, 15, 20], "15"),
    ("adult-copper-dragon", "Adult Copper Dragon", "Huge", "dragon (metallic)", 18, "16d12+80", [40, 80, 0, 40, 0], [23, 12, 21, 18, 15, 18], "14"),
    ("adult-gold-dragon", "Adult Gold Dragon", "Huge", "dragon (metallic)", 19, "18d12+126", [40, 80, 40, 0, 0], [27, 14, 25, 16, 15, 24], "17"),
    ("adult-green-dragon", "Adult Green Dragon", "Huge", "dragon (chromatic)", 19, "18d12+90", [40, 80, 40, 0, 0], [23, 12, 21, 18, 15, 18], "15"),
    ("adult-red-dragon", "Adult Red Dragon", "Huge", "dragon (chromatic)", 19, "19d12+133", [40, 80, 0, 40, 0], [27, 10, 25, 16, 13, 23], "17"),
    ("adult-silver-dragon", "Adult Silver Dragon", "Huge", "dragon (metallic)", 19, "16d12+112", [40, 80, 0, 0, 0], [27, 10, 25, 16, 13, 22], "16"),
    ("adult-white-dragon", "Adult White Dragon", "Huge", "dragon (chromatic)", 18, "16d12+96", [40, 80, 40, 0, 30], [22, 10, 22, 8, 12, 12], "13"),
    ("air-elemental", "Air Elemental", "Large", "elemental", 15, "12d10+24", [10, 90, 0, 0, 0], [14, 20, 14, 6, 10, 6], "5"),
    ("allosaurus", "Allosaurus", "Large", "beast (dinosaur)", 13, "6d10+18", [60, 0, 0, 0, 0], [19, 13, 17, 2, 12, 5], "2"),
    ("ancient-black-dragon", "Ancient Black Dragon", "Gargantuan", "dragon (chromatic)", 22, "21d20+147", [40, 80, 40, 0, 0], [27, 14, 25, 16, 15, 22], "21"),
    ("ancient-blue-dragon", "Ancient Blue Dragon", "Gargantuan", "dragon (chromatic)", 22, "26d20+208", [40, 80, 0, 0, 40], [29, 10, 27, 18, 17, 25], "23"),
    ("ancient-brass-dragon", "Ancient Brass Dragon", "Gargantuan", "dragon (metallic)", 20, "19d20+133", [40, 80, 0, 0, 40], [27, 10, 25, 16, 15, 22], "20"),
    ("ancient-bronze-dragon", "Ancient Bronze Dragon", "Gargantuan", "dragon (metallic)", 22, "24d20+192", [40, 80, 40, 0, 0], [29, 10, 27, 18, 17, 25], "22"),
    ("ancient-copper-dragon", "Ancient Copper Dragon", "Gargantuan", "dragon (metallic)", 21, "21d20+147", [40, 80, 0, 40, 0], [27, 12, 25, 20, 17, 22], "21"),
    ("ancient-gold-dragon", "Ancient Gold Dragon", "Gargantuan", "dragon (metallic)", 22, "28d20+252", [40, 80, 40, 0, 0], [30, 14, 29, 18, 17, 28], "24"),
    ("ancient-green-dragon", "Ancient Green Dragon", "Gargantuan", "dragon (chromatic)", 21, "23d20+161", [40, 80, 40, 0, 0], [27, 12, 25, 20, 17, 22], "22"),
    ("ancient-red-dragon", "Ancient Red Dragon", "Gargantuan", "dragon (chromatic)", 22, "26d20+234", [40, 80, 0, 40, 0], [30, 10, 29, 18, 15, 27], "24"),
    ("ancient-silver-dragon", "Ancient Silver Dragon", "Gargantuan", "dragon (metallic)", 22, "24d20+216", [40, 80, 0, 0, 0], [30, 10, 29, 18, 15, 26], "23"),
    ("ancient-white-dragon", "Ancient White Dragon", "Gargantuan", "dragon (chromatic)", 20, "18d20+144", [40, 80, 40, 0, 40], [26, 10, 26, 10, 13, 18], "20"),
    ("animated-armor", "Animated Armor", "Medium", "construct", 18, "6d8+6", [25, 0, 0, 0, 0], [14, 11, 13, 1, 3, 1], "1"),
    ("animated-flying-sword", "Animated Flying Sword", "Small", "construct", 17, "4d6", [5, 50, 0, 0, 0], [12, 15, 11, 1, 5, 1], "1/4"),
    ("animated-rug-of-smothering", "Animated Rug of Smothering", "Large", "construct", 12, "5d10", [10, 0, 0, 0, 0], [17, 14, 10, 1, 3, 1], "2"),
    ("ankheg", "Ankheg", "Large", "monstrosity", 14, "6d10+12", [30, 0, 0, 0, 10], [17, 11, 14, 1, 13, 6], "2"),
    ("ankylosaurus", "Ankylosaurus", "Huge", "beast (dinosaur)", 15, "8d12+16", [30, 0, 0, 0, 0], [19, 11, 15, 2, 12, 5], "3"),
    ("ape", "Ape", "Medium", "beast", 12, "3d8+6", [30, 0, 0, 30, 0], [16, 14, 14, 6, 12, 7], "1/2"),
    ("archelon", "Archelon", "Huge", "beast (dinosaur)", 17, "12d12+12", [20, 0, 80, 0, 0], [18, 16, 13, 4, 14, 6], "4"),
    ("archmage", "Archmage", "Medium", "humanoid (wizard)", 17, "31d8+31", [30, 0, 0, 0, 0], [10, 14, 12, 20, 15, 16], "12"),
    ("assassin", "Assassin", "Medium", "humanoid", 16, "15d8+30", [30, 0, 0, 0, 0], [11, 18, 14, 16, 11, 10], "8"),
    ("awakened-shrub", "Awakened Shrub", "Small", "plant", 9, "3d6", [20, 0, 0, 0, 0], [3, 8, 11, 10, 10, 6], "0"),
    ("awakened-tree", "Awakened Tree", "Huge", "plant", 13, "7d12+14", [20, 0, 0, 0, 0], [19, 6, 15, 10, 10, 7], "2"),
    ("axe-beak", "Axe Beak", "Large", "monstrosity", 11, "3d10+3", [50, 0, 0, 0, 0], [14, 12, 12, 2, 10, 5], "1/4"),
    ("azer-sentinel", "Azer Sentinel", "Medium", "elemental", 17, "6d8+12", [30, 0, 0, 0, 0], [17, 12, 15, 12, 13, 10], "2"),
    ("baboon", "Baboon", "Small", "beast", 12, "1d6", [30, 0, 0, 30, 0], [8, 14, 11, 4, 12, 6], "0"),
    ("badger", "Badger", "Tiny", "beast", 11, "1d4+3", [20, 0, 0, 0, 5], [10, 11, 16, 2, 12, 5], "0"),
    ("balor", "Balor", "Huge", "fiend (demon)", 19, "23d12+138", [40, 80, 0, 0, 0], [26, 15, 22, 20, 16, 22], "19"),
    ("bandit", "Bandit", "Medium", "humanoid", 12, "2d8+2", [30, 0, 0, 0, 0], [11, 12, 12, 10, 10, 10], "1/8"),
    ("bandit-captain", "Bandit Captain", "Medium", "humanoid", 15, "8d8+16", [30, 0, 0, 0, 0], [15, 16, 14, 14, 11, 14], "2"),
    ("barbed-devil", "Barbed Devil", "Medium", "fiend (devil)", 15, "13d8+52", [30, 0, 0, 30, 0], [16, 17, 18, 12, 14, 14], "5"),
    ("basilisk", "Basilisk", "Medium", "monstrosity", 15, "8d8+16", [20, 0, 0, 0, 0], [16, 8, 15, 2, 8, 7], "3"),
    ("bat", "Bat", "Tiny", "beast", 12, "1d4-1", [5, 30, 0, 0, 0], [2, 15, 8, 2, 12, 4], "0"),
    ("bearded-devil", "Bearded Devil", "Medium", "fiend (devil)", 13, "9d8+18", [30, 0, 0, 0, 0], [16, 15, 15, 9, 11, 14], "3"),
    ("behir", "Behir", "Huge", "monstrosity", 17, "16d12+64", [50, 0, 0, 50, 0], [23, 16, 18, 7, 14, 12], "11"),
    ("berserker", "Berserker", "Medium", "humanoid", 13, "9d8+27", [30, 0, 0, 0, 0], [16, 12, 17, 9, 11, 9], "2"),
    ("black-bear", "Black Bear", "Medium", "beast", 11, "3d8+6", [30, 0, 30, 30, 0], [15, 12, 14, 2, 12, 7], "1/2"),
    ("black-dragon-wyrmling", "Black Dragon Wyrmling", "Medium", "dragon (chromatic)", 17, "6d8+6", [30, 60, 30, 0, 0], [15, 14, 13, 10, 11, 13], "2"),
    ("black-pudding", "Black Pudding", "Large", "ooze", 7, "8d10+24", [20, 0, 0, 20, 0], [16, 5, 16, 1, 6, 1], "4"),
    ("blink-dog", "Blink Dog", "Medium", "fey", 13, "4d8+4", [40, 0, 0, 0, 0], [12, 17, 12, 10, 13, 11], "1/4"),
    ("blood-hawk", "Blood Hawk", "Small", "beast", 12, "2d6", [10, 60, 0, 0, 0], [6, 14, 10, 3, 14, 5], "1/8"),
    ("blue-dragon-wyrmling", "Blue Dragon Wyrmling", "Medium", "dragon (chromatic)", 17, "10d8+20", [30, 60, 0, 0, 15], [17, 10, 15, 12, 11, 15], "3"),
    ("boar", "Boar", "Medium", "beast", 11, "2d8+4", [40, 0, 0, 0, 0], [13, 11, 14, 2, 9, 5], "1/4"),
    ("bone-devil", "Bone Devil", "Large", "fiend (devil)", 16, "17d10+68", [40, 40, 0, 0, 0], [18, 16, 18, 13, 14, 16], "9"),
    ("brass-dragon-wyrmling", "Brass Dragon Wyrmling", "Medium", "dragon (metallic)", 15, "4d8+4", [30, 60, 0, 0, 15], [15, 10, 13, 10, 11, 13], "1"),
    ("bronze-dragon-wyrmling", "Bronze Dragon Wyrmling", "Medium", "dragon (metallic)", 15, "6d8+12", [30, 60, 30, 0, 0], [17, 10, 15, 12, 11, 15], "2"),
    ("brown-bear", "Brown Bear", "Large", "beast", 11, "3d10+6", [40, 0, 0, 30, 0], [17, 12, 15, 2, 13, 7], "1"),
    ("bugbear-stalker", "Bugbear Stalker", "Medium", "fey (goblinoid)", 15, "10d8+20", [30, 0, 0, 0, 0], [17, 14, 14, 11, 12, 11], "3"),
    ("bugbear-warrior", "Bugbear Warrior", "Medium", "fey (goblinoid)", 14, "6d8+6", [30, 0, 0, 0, 0], [15, 14, 13, 8, 11, 9], "1"),
    ("bulette", "Bulette", "Large", "monstrosity", 17, "9d10+45", [40, 0, 0, 0, 40], [19, 11, 21, 2, 10, 5], "5"),
    ("camel", "Camel", "Large", "beast", 10, "2d10+6", [50, 0, 0, 0, 0], [15, 8, 17, 2, 11, 5], "1/8"),
    ("cat", "Cat", "Tiny", "beast", 12, "1d4", [40, 0, 0, 40, 0], [3, 15, 10, 3, 12, 7], "0"),
    ("centaur-trooper", "Centaur Trooper", "Large", "fey", 16, "6d10+12", [50, 0, 0, 0, 0], [18, 14, 14, 9, 13, 11], "2"),
    ("chain-devil", "Chain Devil", "Medium", "fiend (devil)", 15, "10d8+40", [30, 0, 0, 0, 0], [18, 15, 18, 11, 12, 14], "8"),
    ("chimera", "Chimera", "Large", "monstrosity", 14, "12d10+48", [30, 60, 0, 0, 0], [19, 11, 19, 3, 14, 10], "6"),
    ("chuul", "Chuul", "Large", "aberration", 16, "9d10+27", [30, 0, 30, 0, 0], [19, 10, 16, 5, 11, 5], "4"),
    ("clay-golem", "Clay Golem", "Large", "construct", 14, "13d10+52", [30, 0, 0, 0, 0], [20, 9, 18, 3, 8, 1], "9"),
    ("cloaker", "Cloaker", "Large", "aberration", 14, "14d10+14", [10, 40, 0, 0, 0], [17, 15, 12, 13, 14, 7], "8"),
    ("cloud-giant", "Cloud Giant", "Huge", "giant", 14, "16d12+96", [40, 20, 0, 0, 0], [27, 10, 22, 12, 16, 16], "9"),
    ("cockatrice", "Cockatrice", "Small", "monstrosity", 11, "5d6+5", [20, 40, 0, 0, 0], [6, 12, 12, 2, 13, 5], "1/2"),
    ("commoner", "Commoner", "Medium", "humanoid", 10, "1d8", [30, 0, 0, 0, 0], [10, 10, 10, 10, 10, 10], "0"),
    ("constrictor-snake", "Constrictor Snake", "Large", "beast", 13, "2d10+2", [30, 0, 30, 0, 0], [15, 14, 12, 1, 10, 3], "1/4"),
    ("copper-dragon-wyrmling", "Copper Dragon Wyrmling", "Medium", "dragon (metallic)", 16, "4d8+4", [30, 60, 0, 30, 0], [15, 12, 13, 14, 11, 13], "1"),
    ("couatl", "Couatl", "Medium", "celestial", 19, "8d8+24", [30, 90, 0, 0, 0], [16, 20, 17, 18, 20, 18], "4"),
    ("crab", "Crab", "Tiny", "beast", 11, "1d4+1", [20, 0, 20, 0, 0], [6, 11, 12, 1, 8, 2], "0"),
    ("crocodile", "Crocodile", "Large", "beast", 12, "2d10+2", [20, 0, 30, 0, 0], [15, 10, 13, 2, 10, 5], "1/2"),
    ("cultist", "Cultist", "Medium", "humanoid", 12, "2d8", [30, 0, 0, 0, 0], [11, 12, 10, 10, 11, 10], "1/8"),
    ("cultist-fanatic", "Cultist Fanatic", "Medium", "humanoid", 13, "8d8+8", [30, 0, 0, 0, 0], [11, 14, 12, 10, 14, 13], "2"),
    ("darkmantle", "Darkmantle", "Small", "aberration", 11, "5d6+5", [10, 30, 0, 0, 0], [16, 12, 13, 2, 10, 5], "1/2"),
    ("death-dog", "Death Dog", "Medium", "monstrosity", 12, "6d8+12", [40, 0, 0, 0, 0], [15, 14, 14, 3, 13, 6], "1"),
    ("deer", "Deer", "Medium", "beast", 13, "1d8", [50, 0, 0, 0, 0], [11, 16, 11, 2, 14, 5], "0"),
    ("deva", "Deva", "Medium", "celestial (angel)", 17, "27d8+108", [30, 90, 0, 0, 0], [18, 18, 18, 17, 20, 20], "10"),
    ("dire-wolf", "Dire Wolf", "Large", "beast", 14, "3d10+6", [50, 0, 0, 0, 0], [17, 15, 15, 3, 12, 7], "1"),
    ("djinni", "Djinni", "Large", "elemental (genie)", 17, "19d10+114", [30, 90, 0, 0, 0], [21, 15, 22, 15, 16, 20], "11"),
    ("doppelganger", "Doppelganger", "Medium", "monstrosity", 14, "8d8+16", [30, 0, 0, 0, 0], [11, 18, 14, 11, 12, 14], "3"),
    ("draft-horse", "Draft Horse", "Large", "beast", 10, "2d10+4", [40, 0, 0, 0, 0], [18, 10, 15, 2, 11, 7], "1/4"),
    ("dragon-turtle", "Dragon Turtle", "Gargantuan", "dragon", 20, "23d20+115", [20, 0, 50, 0, 0], [25, 10, 20, 10, 12, 12], "17"),
    ("dretch", "Dretch", "Small", "fiend (demon)", 11, "4d6+4", [20, 0, 0, 0, 0], [12, 11, 12, 5, 8, 3], "1/4"),
    ("drider", "Drider", "Large", "monstrosity", 19, "13d10+52", [30, 0, 0, 30, 0], [16, 19, 18, 13, 16, 12], "6"),
    ("druid", "Druid", "Medium", "humanoid (druid)", 13, "8d8+8", [30, 0, 0, 0, 0], [10, 12, 13, 12, 16, 11], "2"),
    ("dryad", "Dryad", "Medium", "fey", 16, "5d8", [30, 0, 0, 0, 0], [10, 12, 11, 14, 15, 18], "1"),
    ("dust-mephit", "Dust Mephit", "Small", "elemental", 12, "5d6", [30, 30, 0, 0, 0], [5, 14, 10, 9, 11, 10], "1/2"),
    ("eagle", "Eagle", "Small", "beast", 12, "1d6+1", [10, 60, 0, 0, 0], [6, 15, 12, 2, 14, 7], "0"),
    ("earth-elemental", "Earth Elemental", "Large", "elemental", 17, "14d10+70", [30, 0, 0, 0, 30], [20, 8, 20, 5, 10, 5], "5"),
    ("efreeti", "Efreeti", "Large", "elemental (genie)", 17, "17d10+119", [40, 60, 0, 0, 0], [22, 12, 24, 16, 15, 19], "11"),
    ("elephant", "Elephant", "Huge", "beast", 12, "8d12+24", [40, 0, 0, 0, 0], [22, 9, 17, 3, 11, 6], "4"),
    ("elk", "Elk", "Large", "beast", 10, "2d10", [50, 0, 0, 0, 0], [16, 10, 11, 2, 10, 6], "1/4"),
    ("erinyes", "Erinyes", "Medium", "fiend (devil)", 18, "21d8+84", [30, 60, 0, 0, 0], [18, 16, 18, 14, 14, 18], "12"),
    ("ettercap", "Ettercap", "Medium", "monstrosity", 13, "8d8+8", [30, 0, 0, 30, 0], [14, 15, 13, 7, 12, 8], "2"),
    ("ettin", "Ettin", "Large", "giant", 12, "10d10+30", [40, 0, 0, 0, 0], [21, 8, 17, 6, 10, 8], "4"),
    ("fire-elemental", "Fire Elemental", "Large", "elemental", 13, "11d10+33", [50, 0, 0, 0, 0], [10, 17, 16, 6, 10, 7], "5"),
    ("fire-giant", "Fire Giant", "Huge", "giant", 18, "13d12+78", [30, 0, 0, 0, 0], [25, 9, 23, 10, 14, 13], "9"),
    ("flesh-golem", "Flesh Golem", "Medium", "construct", 9, "15d8+60", [30, 0, 0, 0, 0], [19, 9, 18, 6, 10, 5], "5"),
    ("flying-snake", "Flying Snake", "Tiny", "monstrosity", 14, "2d4", [30, 60, 30, 0, 0], [4, 15, 11, 2, 12, 5], "1/8"),
    ("frog", "Frog", "Tiny", "beast", 11, "1d4-1", [20, 0, 20, 0, 0], [1, 13, 8, 1, 8, 3], "0"),
    ("frost-giant", "Frost Giant", "Huge", "giant", 15, "13d12+65", [40, 0, 0, 0, 0], [23, 9, 21, 9, 10, 12], "8"),
    ("gargoyle", "Gargoyle", "Medium", "elemental", 15, "9d8+27", [30, 60, 0, 0, 0], [15, 11, 16, 6, 11, 7], "2"),
    ("gelatinous-cube", "Gelatinous Cube", "Large", "ooze", 6, "6d10+30", [15, 0, 0, 0, 0], [14, 3, 20, 1, 6, 1], "2"),
    ("ghast", "Ghast", "Medium", "undead", 13, "8d8", [30, 0, 0, 0, 0], [16, 17, 10, 11, 10, 8], "2"),
    ("ghost", "Ghost", "Medium", "undead", 11, "10d8", [5, 40, 0, 0, 0], [7, 13, 10, 10, 12, 17], "4"),
    ("ghoul", "Ghoul", "Medium", "undead", 12, "5d8", [30, 0, 0, 0, 0], [13, 15, 10, 7, 10, 6], "1"),
    ("giant-ape", "Giant Ape", "Huge", "beast", 12, "16d12+64", [40, 0, 0, 40, 0], [23, 14, 18, 5, 12, 7], "7"),
    ("giant-badger", "Giant Badger", "Medium", "beast", 13, "2d8+6", [30, 0, 0, 0, 10], [13, 10, 17, 2, 12, 5], "1/4"),
    ("giant-bat", "Giant Bat", "Large", "beast", 13, "4d10", [10, 60, 0, 0, 0], [15, 16, 11, 2, 12, 6], "1/4"),
    ("giant-boar", "Giant Boar", "Large", "beast", 13, "5d10+15", [40, 0, 0, 0, 0], [17, 10, 16, 2, 7, 5], "2"),
    ("giant-centipede", "Giant Centipede", "Small", "beast", 14, "2d6+2", [30, 0, 0, 30, 0], [5, 14, 12, 1, 7, 3], "1/4"),
    ("giant-constrictor-snake", "Giant Constrictor Snake", "Huge", "beast", 12, "8d12+8", [30, 0, 30, 0, 0], [19, 14, 12, 1, 10, 3], "2"),
    ("giant-crab", "Giant Crab", "Medium", "beast", 15, "3d8", [30, 0, 30, 0, 0], [13, 13, 11, 1, 9, 3], "1/8"),
    ("giant-crocodile", "Giant Crocodile", "Huge", "beast", 14, "9d12+27", [30, 0, 50, 0, 0], [21, 9, 17, 2, 10, 7], "5"),
    ("giant-eagle", "Giant Eagle", "Large", "celestial", 13, "4d10+4", [10, 80, 0, 0, 0], [16, 17, 13, 8, 14, 10], "1"),
    ("giant-elk", "Giant Elk", "Huge", "celestial", 14, "5d12+10", [60, 0, 0, 0, 0], [19, 18, 14, 7, 14, 10], "2"),
    ("giant-fire-beetle", "Giant Fire Beetle", "Small", "beast", 13, "1d6+1", [30, 0, 0, 30, 0], [8, 10, 12, 1, 7, 3], "0"),
    ("giant-frog", "Giant Frog", "Medium", "beast", 11, "4d8", [30, 0, 30, 0, 0], [12, 13, 11, 2, 10, 3], "1/4"),
    ("giant-goat", "Giant Goat", "Large", "beast", 11, "3d10+3", [40, 0, 0, 30, 0], [17, 13, 12, 3, 12, 6], "1/2"),
    ("giant-hyena", "Giant Hyena", "Large", "beast", 12, "6d10+12", [50, 0, 0, 0, 0], [16, 14, 14, 2, 12, 7], "1"),
    ("giant-lizard", "Giant Lizard", "Large", "beast", 12, "3d10+3", [40, 0, 0, 40, 0], [15, 12, 13, 2, 10, 5], "1/4"),
    ("giant-octopus", "Giant Octopus", "Large", "beast", 11, "7d10+7", [10, 0, 60, 0, 0], [17, 13, 13, 5, 10, 4], "1"),
    ("giant-owl", "Giant Owl", "Large", "celestial", 12, "3d10+3", [5, 60, 0, 0, 0], [13, 15, 12, 10, 14, 10], "1/4"),
    ("giant-rat", "Giant Rat", "Small", "beast", 13, "2d6", [30, 0, 0, 30, 0], [7, 16, 11, 2, 10, 4], "1/8"),
    ("giant-scorpion", "Giant Scorpion", "Large", "beast", 15, "7d10+14", [40, 0, 0, 0, 0], [16, 13, 15, 1, 9, 3], "3"),
    ("giant-seahorse", "Giant Seahorse", "Large", "beast", 14, "3d10", [5, 0, 40, 0, 0], [15, 12, 11, 2, 12, 5], "1/2"),
    ("giant-shark", "Giant Shark", "Huge", "beast", 13, "8d12+40", [5, 0, 60, 0, 0], [23, 11, 21, 1, 10, 5], "5"),
    ("giant-spider", "Giant Spider", "Large", "beast", 14, "4d10+4", [30, 0, 0, 30, 0], [14, 16, 12, 2, 11, 4], "1"),
    ("giant-toad", "Giant Toad", "Large", "beast", 11, "6d10+6", [30, 0, 30, 0, 0], [15, 13, 13, 2, 10, 3], "1"),
    ("giant-venomous-snake", "Giant Venomous Snake", "Medium", "beast", 14, "2d8+2", [40, 0, 40, 0, 0], [10, 18, 13, 2, 10, 3], "1/4"),
    ("giant-vulture", "Giant Vulture", "Large", "monstrosity", 10, "3d10+9", [10, 60, 0, 0, 0], [15, 10, 16, 6, 12, 7], "1"),
    ("giant-wasp", "Giant Wasp", "Medium", "beast", 13, "5d8", [10, 50, 0, 0, 0], [10, 14, 10, 1, 10, 3], "1/2"),
    ("giant-weasel", "Giant Weasel", "Medium", "beast", 13, "2d8", [40, 0, 0, 30, 0], [11, 17, 10, 4, 12, 5], "1/8"),
    ("giant-wolf-spider", "Giant Wolf Spider", "Medium", "beast", 13, "2d8+2", [40, 0, 0, 40, 0], [12, 16, 13, 3, 12, 4], "1/4"),
    ("gibbering-mouther", "Gibbering Mouther", "Medium", "aberration", 9, "7d8+21", [20, 0, 20, 0, 0], [10, 8, 16, 3, 10, 6], "2"),
    ("glabrezu", "Glabrezu", "Large", "fiend (demon)", 17, "18d10+90", [40, 0, 0, 0, 0], [20, 15, 21, 19, 17, 16], "9"),
    ("gladiator", "Gladiator", "Medium", "humanoid", 16, "15d8+45", [30, 0, 0, 0, 0], [18, 15, 16, 10, 12, 15], "5"),
    ("gnoll-warrior", "Gnoll Warrior", "Medium", "fiend", 15, "6d8", [30, 0, 0, 0, 0], [14, 12, 11, 6, 10, 7], "1/2"),
    ("goat", "Goat", "Medium", "beast", 10, "1d8", [40, 0, 0, 30, 0], [11, 10, 11, 2, 10, 5], "0"),
    ("goblin-boss", "Goblin Boss", "Small", "fey (goblinoid)", 17, "6d6", [30, 0, 0, 0, 0], [10, 15, 10, 10, 8, 10], "1"),
    ("goblin-minion", "Goblin Minion", "Small", "fey (goblinoid)", 12, "2d6", [30, 0, 0, 0, 0], [8, 15, 10, 10, 8, 8], "1/8"),
    ("goblin-warrior", "Goblin Warrior", "Small", "fey (goblinoid)", 15, "3d6", [30, 0, 0, 0, 0], [8, 15, 10, 10, 8, 8], "1/4"),
    ("gold-dragon-wyrmling", "Gold Dragon Wyrmling", "Medium", "dragon (metallic)", 17, "8d8+24", [30, 60, 30, 0, 0], [19, 14, 17, 14, 11, 16], "3"),
    ("gorgon", "Gorgon", "Large", "construct", 19, "12d10+48", [40, 0, 0, 0, 0], [20, 11, 18, 2, 12, 7], "5"),
    ("gray-ooze", "Gray Ooze", "Medium", "ooze", 9, "3d8+9", [10, 0, 0, 10, 0], [12, 6, 16, 1, 6, 2], "1/2"),
    ("green-dragon-wyrmling", "Green Dragon Wyrmling", "Medium", "dragon (chromatic)", 17, "7d8+7", [30, 60, 30, 0, 0], [15, 12, 13, 14, 11, 13], "2"),
    ("green-hag", "Green Hag", "Medium", "fey", 17, "11d8+33", [30, 0, 30, 0, 0], [18, 12, 16, 13, 14, 14], "3"),
    ("grick", "Grick", "Medium", "aberration", 14, "12d8", [30, 0, 0, 30, 0], [14, 14, 11, 3, 14, 5], "2"),
    ("griffon", "Griffon", "Large", "monstrosity", 12, "7d10+21", [30, 80, 0, 0, 0], [18, 15, 16, 2, 13, 8], "2"),
    ("grimlock", "Grimlock", "Medium", "aberration", 11, "2d8+2", [30, 0, 0, 30, 0], [16, 12, 12, 9, 8, 6], "1/4"),
    ("guard", "Guard", "Medium", "humanoid", 16, "2d8+2", [30, 0, 0, 0, 0], [13, 12, 12, 10, 11, 10], "1/8"),
    ("guard-captain", "Guard Captain", "Medium", "humanoid", 18, "10d8+30", [30, 0, 0, 0, 0], [18, 14, 16, 12, 14, 13], "4"),
    ("guardian-naga", "Guardian Naga", "Large", "celestial", 18, "16d10+48", [40, 0, 40, 40, 0], [19, 18, 16, 16, 19, 18], "10"),
    ("half-dragon", "Half-Dragon", "Medium", "dragon", 18, "14d8+42", [40, 0, 0, 0, 0], [19, 14, 16, 10, 15, 14], "5"),
    ("harpy", "Harpy", "Medium", "monstrosity", 11, "7d8+7", [20, 40, 0, 0, 0], [12, 13, 12, 7, 10, 13], "1"),
    ("hawk", "Hawk", "Tiny", "beast", 13, "1d4-1", [10, 60, 0, 0, 0], [5, 16, 8, 2, 14, 6], "0"),
    ("hell-hound", "Hell Hound", "Medium", "fiend", 15, "9d8+18", [50, 0, 0, 0, 0], [17, 12, 14, 6, 13, 6], "3"),
    ("hezrou", "Hezrou", "Large", "fiend (demon)", 18, "15d10+75", [30, 0, 0, 0, 0], [19, 17, 20, 5, 12, 13], "8"),
    ("hill-giant", "Hill Giant", "Huge", "giant", 13, "10d12+40", [40, 0, 0, 0, 0], [21, 8, 19, 5, 9, 6], "5"),
    ("hippogriff", "Hippogriff", "Large", "monstrosity", 11, "4d10+4", [40, 60, 0, 0, 0], [17, 13, 13, 2, 12, 8], "1"),
    ("hippopotamus", "Hippopotamus", "Large", "beast", 14, "11d10+22", [30, 0, 30, 0, 0], [21, 7, 15, 2, 12, 4], "4"),
    ("hobgoblin-captain", "Hobgoblin Captain", "Medium", "fey (goblinoid)", 17, "9d8+18", [30, 0, 0, 0, 0], [15, 14, 14, 12, 10, 13], "3"),
    ("hobgoblin-warrior", "Hobgoblin Warrior", "Medium", "fey (goblinoid)", 18, "2d8+2", [30, 0, 0, 0, 0], [13, 12, 12, 10, 10, 9], "1/2"),
    ("homunculus", "Homunculus", "Tiny", "construct", 13, "1d4+2", [20, 40, 0, 0, 0], [4, 15, 14, 10, 10, 7], "0"),
    ("horned-devil", "Horned Devil", "Large", "fiend (devil)", 18, "19d10+95", [30, 60, 0, 0, 0], [22, 17, 21, 12, 16, 18], "11"),
    ("hunter-shark", "Hunter Shark", "Large", "beast", 12, "6d10+12", [5, 0, 40, 0, 0], [18, 14, 15, 1, 10, 4], "2"),
    ("hydra", "Hydra", "Huge", "monstrosity", 15, "16d12+80", [40, 0, 40, 0, 0], [20, 12, 20, 2, 10, 7], "8"),
    ("hyena", "Hyena", "Medium", "beast", 11, "1d8+1", [50, 0, 0, 0, 0], [11, 13, 12, 2, 12, 5], "0"),
    ("ice-devil", "Ice Devil", "Large", "fiend (devil)", 18, "24d10+96", [40, 0, 0, 0, 0], [21, 14, 18, 18, 15, 18], "14"),
    ("ice-mephit", "Ice Mephit", "Small", "elemental", 11, "6d6", [30, 30, 0, 0, 0], [7, 13, 10, 9, 11, 12], "1/2"),
    ("imp", "Imp", "Tiny", "fiend (devil)", 13, "6d4+6", [20, 40, 0, 0, 0], [6, 17, 13, 11, 12, 14], "1"),
    ("incubus", "Incubus", "Medium", "fiend", 15, "12d8+12", [30, 60, 0, 0, 0], [8, 17, 13, 15, 12, 20], "4"),
    ("invisible-stalker", "Invisible Stalker", "Large", "elemental", 14, "13d10+26", [50, 50, 0, 0, 0], [16, 19, 14, 10, 15, 11], "6"),
    ("iron-golem", "Iron Golem", "Large", "construct", 20, "24d10+120", [30, 0, 0, 0, 0], [24, 9, 20, 3, 11, 1], "16"),
    ("jackal", "Jackal", "Small", "beast", 12, "1d6", [40, 0, 0, 0, 0], [8, 15, 11, 3, 12, 6], "0"),
    ("killer-whale", "Killer Whale", "Huge", "beast", 12, "12d12+12", [5, 0, 60, 0, 0], [19, 14, 13, 3, 12, 7], "3"),
    ("knight", "Knight", "Medium", "humanoid", 18, "8d8+16", [30, 0, 0, 0, 0], [16, 11, 14, 11, 11, 15], "3"),
    ("kobold-warrior", "Kobold Warrior", "Small", "dragon", 14, "3d6-3", [30, 0, 0, 0, 0], [7, 15, 9, 8, 7, 8], "1/8"),
    ("kraken", "Kraken", "Gargantuan", "monstrosity (titan)", 18, "26d20+208", [30, 0, 120, 0, 0], [30, 11, 26, 22, 18, 20], "23"),
    ("lamia", "Lamia", "Large", "fiend", 13, "13d10+26", [40, 0, 0, 0, 0], [16, 13, 15, 14, 15, 16], "4"),
    ("lemure", "Lemure", "Medium", "fiend (devil)", 9, "2d8", [20, 0, 0, 0, 0], [10, 5, 11, 1, 11, 3], "0"),
    ("lich", "Lich", "Medium", "undead (wizard)", 20, "42d8+126", [30, 0, 0, 0, 0], [11, 16, 16, 21, 14, 16], "21"),
    ("lion", "Lion", "Large", "beast", 12, "4d10", [50, 0, 0, 0, 0], [17, 15, 11, 3, 12, 8], "1"),
    ("lizard", "Lizard", "Tiny", "beast", 10, "1d4", [20, 0, 0, 20, 0], [2, 11, 10, 1, 8, 3], "0"),
    ("mage", "Mage", "Medium", "humanoid (wizard)", 15, "18d8", [30, 0, 0, 0, 0], [9, 14, 11, 17, 12, 11], "6"),
    ("magma-mephit", "Magma Mephit", "Small", "elemental", 11, "4d6+4", [30, 30, 0, 0, 0], [8, 12, 12, 7, 10, 10], "1/2"),
    ("magmin", "Magmin", "Small", "elemental", 14, "3d6+3", [30, 0, 0, 0, 0], [7, 15, 12, 8, 11, 10], "1/2"),
    ("mammoth", "Mammoth", "Huge", "beast", 13, "11d12+55", [50, 0, 0, 0, 0], [24, 9, 21, 3, 11, 6], "6"),
    ("manticore", "Manticore", "Large", "monstrosity", 14, "8d10+24", [30, 50, 0, 0, 0], [17, 16, 17, 7, 12, 8], "3"),
    ("marilith", "Marilith", "Large", "fiend (demon)", 16, "21d10+105", [40, 0, 0, 40, 0], [18, 20, 20, 18, 16, 20], "16"),
    ("mastiff", "Mastiff", "Medium", "beast", 12, "1d8+1", [40, 0, 0, 0, 0], [13, 14, 12, 3, 12, 7], "1/8"),
    ("medusa", "Medusa", "Medium", "monstrosity", 15, "17d8+51", [30, 0, 0, 0, 0], [10, 17, 16, 12, 13, 15], "6"),
    ("merfolk-skirmisher", "Merfolk Skirmisher", "Medium", "elemental", 11, "2d8+2", [10, 0, 40, 0, 0], [10, 13, 12, 11, 14, 12], "1/8"),
    ("merrow", "Merrow", "Large", "monstrosity", 13, "6d10+12", [10, 0, 40, 0, 0], [18, 15, 15, 8, 10, 9], "2"),
    ("mimic", "Mimic", "Medium", "monstrosity", 12, "9d8+18", [20, 0, 0, 0, 0], [17, 12, 15, 5, 13, 8], "2"),
    ("minotaur-of-baphomet", "Minotaur of Baphomet", "Large", "monstrosity", 14, "10d10+30", [40, 0, 0, 0, 0], [18, 11, 16, 6, 16, 9], "3"),
    ("minotaur-skeleton", "Minotaur Skeleton", "Large", "undead", 12, "6d10+12", [40, 0, 0, 0, 0], [18, 11, 15, 6, 8, 5], "2"),
    ("mule", "Mule", "Medium", "beast", 10, "2d8+2", [40, 0, 0, 0, 0], [14, 10, 13, 2, 10, 5], "1/8"),
    ("mummy", "Mummy", "Medium", "undead", 11, "9d8+18", [20, 0, 0, 0, 0], [16, 8, 15, 6, 12, 12], "3"),
    ("mummy-lord", "Mummy Lord", "Medium", "undead (cleric)", 17, "25d8+75", [30, 0, 0, 0, 0], [18, 10, 17, 11, 19, 16], "15"),
    ("nalfeshnee", "Nalfeshnee", "Large", "fiend (demon)", 18, "16d10+96", [20, 30, 0, 0, 0], [21, 10, 22, 19, 12, 15], "13"),
    ("night-hag", "Night Hag", "Medium", "fiend", 17, "15d8+45", [30, 0, 0, 0, 0], [18, 15, 16, 16, 14, 16], "5"),
    ("nightmare", "Nightmare", "Large", "fiend", 13, "8d10+24", [60, 90, 0, 0, 0], [18, 15, 16, 10, 13, 15], "3"),
    ("noble", "Noble", "Medium", "humanoid", 15, "2d8", [30, 0, 0, 0, 0], [11, 12, 11, 12, 14, 16], "1/8"),
    ("ochre-jelly", "Ochre Jelly", "Large", "ooze", 8, "7d10+14", [20, 0, 0, 20, 0], [15, 6, 14, 2, 6, 1], "2"),
    ("octopus", "Octopus", "Small", "beast", 12, "1d6", [5, 0, 30, 0, 0], [4, 15, 11, 3, 10, 4], "0"),
    ("ogre", "Ogre", "Large", "giant", 11, "8d10+24", [40, 0, 0, 0, 0], [19, 8, 16, 5, 7, 7], "2"),
    ("ogre-zombie", "Ogre Zombie", "Large", "undead", 8, "9d10+36", [30, 0, 0, 0, 0], [19, 6, 18, 3, 6, 5], "2"),
    ("oni", "Oni", "Large", "fiend", 17, "14d10+42", [30, 30, 0, 0, 0], [19, 11, 16, 14, 12, 15], "7"),
    ("otyugh", "Otyugh", "Large", "aberration", 14, "11d10+44", [30, 0, 0, 0, 0], [16, 11, 19, 6, 13, 6], "5"),
    ("owl", "Owl", "Tiny", "beast", 11, "1d4-1", [5, 60, 0, 0, 0], [3, 13, 8, 2, 12, 7], "0"),
    ("owlbear", "Owlbear", "Large", "monstrosity", 13, "7d10+21", [40, 0, 0, 40, 0], [20, 12, 17, 3, 12, 7], "3"),
    ("panther", "Panther", "Medium", "beast", 13, "3d8", [50, 0, 0, 40, 0], [14, 16, 10, 3, 14, 7], "1/4"),
    ("pegasus", "Pegasus", "Large", "celestial", 12, "7d10+21", [60, 90, 0, 0, 0], [18, 15, 16, 10, 15, 13], "2"),
    ("phase-spider", "Phase Spider", "Large", "monstrosity", 14, "7d10+7", [30, 0, 0, 30, 0], [15, 16, 12, 6, 10, 6], "3"),
    ("piranha", "Piranha", "Tiny", "beast", 13, "1d4-1", [5, 0, 40, 0, 0], [2, 16, 9, 1, 7, 2], "0"),
    ("pirate", "Pirate", "Medium", "humanoid", 14, "6d8+6", [30, 0, 0, 0, 0], [10, 16, 12, 8, 12, 14], "1"),
    ("pirate-captain", "Pirate Captain", "Medium", "humanoid", 17, "13d8+26", [30, 0, 0, 0, 0], [10, 18, 14, 10, 14, 17], "6"),
    ("pit-fiend", "Pit Fiend", "Large", "fiend (devil)", 21, "27d10+189", [30, 60, 0, 0, 0], [26, 14, 24, 22, 18, 24], "20"),
    ("planetar", "Planetar", "Large", "celestial (angel)", 19, "21d10+147", [40, 120, 0, 0, 0], [24, 20, 24, 19, 22, 25], "16"),
    ("plesiosaurus", "Plesiosaurus", "Large", "beast (dinosaur)", 13, "8d10+24", [20, 0, 40, 0, 0], [18, 15, 16, 2, 12, 5], "2"),
    ("polar-bear", "Polar Bear", "Large", "beast", 12, "5d10+15", [40, 0, 40, 0, 0], [20, 14, 16, 2, 13, 7], "2"),
    ("pony", "Pony", "Medium", "beast", 10, "2d8+2", [40, 0, 0, 0, 0], [15, 10, 13, 2, 11, 7], "1/8"),
    ("priest", "Priest", "Medium", "humanoid (cleric)", 13, "7d8+7", [30, 0, 0, 0, 0], [16, 10, 12, 13, 16, 13], "2"),
    ("priest-acolyte", "Priest Acolyte", "Medium", "humanoid (cleric)", 13, "2d8+2", [30, 0, 0, 0, 0], [14, 10, 12, 10, 14, 11], "1/4"),
    ("pseudodragon", "Pseudodragon", "Tiny", "dragon", 14, "3d4+3", [15, 60, 0, 0, 0], [6, 15, 13, 10, 12, 10], "1/4"),
    ("pteranodon", "Pteranodon", "Medium", "beast (dinosaur)", 13, "3d8", [10, 60, 0, 0, 0], [12, 15, 10, 2, 9, 5], "1/4"),
    ("purple-worm", "Purple Worm", "Gargantuan", "monstrosity", 18, "15d20+90", [50, 0, 0, 0, 50], [28, 7, 22, 1, 8, 4], "15"),
    ("quasit", "Quasit", "Tiny", "fiend (demon)", 13, "10d4", [40, 0, 0, 0, 0], [5, 17, 10, 7, 10, 10], "1"),
    ("rakshasa", "Rakshasa", "Medium", "fiend", 17, "26d8+104", [40, 0, 0, 0, 0], [14, 17, 18, 13, 16, 20], "13"),
    ("rat", "Rat", "Tiny", "beast", 10, "1d4-1", [20, 0, 0, 20, 0], [2, 11, 9, 2, 10, 4], "0"),
    ("raven", "Raven", "Tiny", "beast", 12, "1d4", [10, 50, 0, 0, 0], [2, 14, 10, 5, 13, 6], "0"),
    ("red-dragon-wyrmling", "Red Dragon Wyrmling", "Medium", "dragon (chromatic)", 17, "10d8+30", [30, 60, 0, 30, 0], [19, 10, 17, 12, 11, 15], "4"),
    ("reef-shark", "Reef Shark", "Medium", "beast", 12, "4d8+4", [5, 0, 30, 0, 0], [14, 15, 13, 1, 10, 4], "1/2"),
    ("remorhaz", "Remorhaz", "Huge", "monstrosity", 17, "17d12+85", [40, 0, 0, 0, 30], [24, 13, 21, 4, 10, 5], "11"),
    ("rhinoceros", "Rhinoceros", "Large", "beast", 13, "6d10+12", [40, 0, 0, 0, 0], [21, 8, 15, 2, 12, 6], "2"),
    ("riding-horse", "Riding Horse", "Large", "beast", 11, "2d10+2", [60, 0, 0, 0, 0], [16, 13, 12, 2, 11, 7], "1/4"),
    ("roc", "Roc", "Gargantuan", "monstrosity", 15, "16d20+80", [20, 120, 0, 0, 0], [28, 10, 20, 3, 10, 9], "11"),
    ("roper", "Roper", "Large", "aberration", 20, "11d10+33", [10, 0, 0, 20, 0], [18, 8, 17, 7, 16, 6], "5"),
    ("rust-monster", "Rust Monster", "Medium", "monstrosity", 14, "6d8+6", [40, 0, 0, 0, 0], [13, 12, 13, 2, 13, 6], "1/2"),
    ("saber-toothed-tiger", "Saber-Toothed Tiger", "Large", "beast", 13, "7d10+14", [40, 0, 0, 0, 0], [18, 17, 15, 3, 12, 8], "2"),
    ("sahuagin-warrior", "Sahuagin Warrior", "Medium", "fiend", 12, "4d8+4", [30, 0, 40, 0, 0], [13, 11, 12, 12, 13, 9], "1/2"),
    ("salamander", "Salamander", "Large", "elemental", 15, "12d10+24", [30, 0, 0, 30, 0], [18, 14, 15, 11, 10, 12], "5"),
    ("satyr", "Satyr", "Medium", "fey", 13, "7d8", [40, 0, 0, 0, 0], [12, 16, 11, 12, 10, 14], "1/2"),
    ("scorpion", "Scorpion", "Tiny", "beast", 11, "1d4-1", [10, 0, 0, 0, 0], [2, 11, 8, 1, 8, 2], "0"),
    ("scout", "Scout", "Medium", "humanoid", 13, "3d8+3", [30, 0, 0, 0, 0], [11, 14, 12, 11, 13, 11], "1/2"),
    ("sea-hag", "Sea Hag", "Medium", "fey", 14, "7d8+21", [30, 0, 40, 0, 0], [16, 13, 16, 12, 12, 13], "2"),
    ("seahorse", "Seahorse", "Tiny", "beast", 12, "1d4-1", [5, 0, 20, 0, 0], [1, 12, 8, 1, 10, 2], "0"),
    ("shadow", "Shadow", "Medium", "undead", 12, "5d8+5", [40, 0, 0, 0, 0], [6, 14, 13, 6, 10, 8], "1/2"),
    ("shambling-mound", "Shambling Mound", "Large", "plant", 15, "13d10+39", [30, 0, 20, 0, 0], [18, 8, 16, 5, 10, 5], "5"),
    ("shield-guardian", "Shield Guardian", "Large", "construct", 17, "15d10+60", [30, 0, 0, 0, 0], [18, 8, 18, 7, 10, 3], "7"),
    ("shrieker-fungus", "Shrieker Fungus", "Medium", "plant", 5, "3d8", [5, 0, 0, 0, 0], [1, 1, 10, 1, 3, 1], "0"),
    ("silver-dragon-wyrmling", "Silver Dragon Wyrmling", "Medium", "dragon (metallic)", 17, "6d8+18", [30, 60, 0, 0, 0], [19, 10, 17, 12, 11, 15], "2"),
    ("skeleton", "Skeleton", "Medium", "undead", 14, "2d8+4", [30, 0, 0, 0, 0], [10, 16, 15, 6, 8, 5], "1/4"),
    ("solar", "Solar", "Large", "celestial (angel)", 21, "22d10+176", [50, 150, 0, 0, 0], [26, 22, 26, 25, 25, 30], "21"),
    ("specter", "Specter", "Medium", "undead", 12, "5d8", [30, 50, 0, 0, 0], [1, 14, 11, 10, 10, 11], "1"),
    ("sphinx-of-lore", "Sphinx of Lore", "Large", "celestial", 17, "20d10+60", [40, 60, 0, 0, 0], [18, 15, 16, 18, 18, 18], "11"),
    ("sphinx-of-valor", "Sphinx of Valor", "Large", "celestial", 17, "19d10+95", [40, 60, 0, 0, 0], [22, 10, 20, 16, 23, 18], "17"),
    ("sphinx-of-wonder", "Sphinx of Wonder", "Tiny", "celestial", 13, "7d4+7", [20, 40, 0, 0, 0], [6, 17, 13, 15, 12, 11], "1"),
    ("spider", "Spider", "Tiny", "beast", 12, "1d4-1", [20, 0, 0, 20, 0], [2, 14, 8, 1, 10, 2], "0"),
    ("spirit-naga", "Spirit Naga", "Large", "fiend", 17, "18d10+36", [40, 0, 0, 0, 0], [18, 17, 14, 16, 15, 16], "8"),
    ("sprite", "Sprite", "Tiny", "fey", 15, "4d4", [10, 40, 0, 0, 0], [3, 18, 10, 14, 13, 11], "1/4"),
    ("spy", "Spy", "Medium", "humanoid", 12, "6d8", [30, 0, 0, 30, 0], [10, 15, 10, 12, 14, 16], "1"),
    ("steam-mephit", "Steam Mephit", "Small", "elemental", 10, "5d6", [30, 30, 0, 0, 0], [5, 11, 10, 11, 10, 12], "1/4"),
    ("stirge", "Stirge", "Tiny", "monstrosity", 13, "2d4", [10, 40, 0, 0, 0], [4, 16, 11, 2, 8, 6], "1/8"),
    ("stone-giant", "Stone Giant", "Huge", "giant", 17, "11d12+55", [40, 0, 0, 0, 0], [23, 15, 20, 10, 12, 9], "7"),
    ("stone-golem", "Stone Golem", "Large", "construct", 18, "21d10+105", [30, 0, 0, 0, 0], [22, 9, 20, 3, 11, 1], "10"),
    ("storm-giant", "Storm Giant", "Huge", "giant", 16, "20d12+100", [50, 25, 50, 0, 0], [29, 14, 20, 16, 20, 18], "13"),
    ("succubus", "Succubus", "Medium", "fiend", 15, "13d8+13", [30, 60, 0, 0, 0], [8, 17, 13, 15, 12, 20], "4"),
    ("swarm-of-bats", "Swarm of Bats", "Large", "swarm of tiny beasts", 12, "2d10", [5, 30, 0, 0, 0], [5, 15, 10, 2, 12, 4], "1/4"),
    ("swarm-of-crawling-claws", "Swarm of Crawling Claws", "Medium", "swarm of tiny undead", 12, "11d8", [30, 0, 0, 30, 0], [14, 14, 11, 5, 10, 4], "3"),
    ("swarm-of-insects", "Swarm of Insects", "Medium", "swarm of tiny beasts", 11, "3d8+6", [20, 20, 0, 0, 0], [3, 13, 14, 1, 7, 1], "1/2"),
    ("swarm-of-piranhas", "Swarm of Piranhas", "Medium", "swarm of tiny beasts", 13, "8d8-8", [5, 0, 40, 0, 0], [13, 16, 9, 1, 7, 2], "1"),
    ("swarm-of-rats", "Swarm of Rats", "Medium", "swarm of tiny beasts", 10, "4d8-4", [30, 0, 0, 30, 0], [9, 11, 9, 2, 10, 3], "1/4"),
    ("swarm-of-ravens", "Swarm of Ravens", "Medium", "swarm of tiny beasts", 12, "2d8+2", [10, 50, 0, 0, 0], [6, 14, 12, 5, 12, 6], "1/4"),
    ("swarm-of-venomous-snakes", "Swarm of Venomous Snakes", "Medium", "swarm of tiny beasts", 14, "8d8", [30, 0, 30, 0, 0], [8, 18, 11, 1, 10, 3], "2"),
    ("tarrasque", "Tarrasque", "Gargantuan", "monstrosity (titan)", 25, "34d20+340", [60, 0, 0, 60, 40], [30, 11, 30, 3, 11, 11], "30"),
    ("tiger", "Tiger", "Large", "beast", 13, "4d10+8", [40, 0, 0, 0, 0], [17, 16, 14, 3, 12, 8], "1"),
    ("tough", "Tough", "Medium", "humanoid", 12, "5d8+10", [30, 0, 0, 0, 0], [15, 12, 14, 10, 10, 11], "1/2"),
    ("tough-boss", "Tough Boss", "Medium", "humanoid", 16, "11d8+33", [30, 0, 0, 0, 0], [17, 14, 16, 11, 10, 11], "4"),
    ("treant", "Treant", "Huge", "plant", 16, "12d12+60", [30, 0, 0, 0, 0], [23, 8, 21, 12, 16, 12], "9"),
    ("triceratops", "Triceratops", "Huge", "beast (dinosaur)", 14, "12d12+36", [50, 0, 0, 0, 0], [22, 9, 17, 2, 11, 5], "5"),
    ("troll", "Troll", "Large", "giant", 15, "9d10+45", [30, 0, 0, 0, 0], [18, 13, 20, 7, 9, 7], "5"),
    ("troll-limb", "Troll Limb", "Small", "giant", 13, "4d6", [20, 0, 0, 0, 0], [18, 12, 10, 1, 9, 1], "1/2"),
    ("tyrannosaurus-rex", "Tyrannosaurus Rex", "Huge", "beast (dinosaur)", 13, "13d12+52", [50, 0, 0, 0, 0], [25, 10, 19, 2, 12, 9], "8"),
    ("unicorn", "Unicorn", "Large", "celestial", 12, "13d10+26", [50, 0, 0, 0, 0], [18, 14, 15, 11, 17, 16], "5"),
    ("vampire", "Vampire", "Medium", "undead", 16, "23d8+92", [40, 0, 0, 40, 0], [18, 18, 18, 17, 15, 18], "13"),
    ("vampire-familiar", "Vampire Familiar", "Medium", "humanoid", 15, "10d8+20", [30, 0, 0, 30, 0], [17, 16, 15, 10, 10, 14], "3"),
    ("vampire-spawn", "Vampire Spawn", "Medium", "undead", 16, "12d8+36", [30, 0, 0, 0, 0], [16, 16, 16, 11, 10, 12], "5"),
    ("venomous-snake", "Venomous Snake", "Tiny", "beast", 12, "2d4", [30, 0, 30, 0, 0], [2, 15, 11, 1, 10, 3], "1/8"),
    ("violet-fungus", "Violet Fungus", "Medium", "plant", 5, "4d8", [5, 0, 0, 0, 0], [3, 1, 10, 1, 3, 1], "1/4"),
    ("vrock", "Vrock", "Large", "fiend (demon)", 15, "16d10+64", [40, 60, 0, 0, 0], [17, 15, 18, 8, 13, 8], "6"),
    ("vulture", "Vulture", "Medium", "beast", 10, "1d8+1", [10, 50, 0, 0, 0], [7, 10, 13, 2, 12, 4], "0"),
    ("warhorse", "Warhorse", "Large", "beast", 11, "3d10+3", [60, 0, 0, 0, 0], [18, 12, 13, 2, 12, 7], "1/2"),
    ("warhorse-skeleton", "Warhorse Skeleton", "Large", "undead", 13, "3d10+6", [60, 0, 0, 0, 0], [18, 12, 15, 2, 8, 5], "1/2"),
    ("warrior-infantry", "Warrior Infantry", "Medium", "humanoid", 13, "2d8", [30, 0, 0, 0, 0], [13, 11, 11, 8, 11, 8], "1/8"),
    ("warrior-veteran", "Warrior Veteran", "Medium", "humanoid", 17, "10d8+20", [30, 0, 0, 0, 0], [16, 13, 14, 10, 11, 10], "3"),
    ("water-elemental", "Water Elemental", "Large", "elemental", 14, "12d10+48", [30, 0, 90, 0, 0], [18, 14, 18, 5, 10, 8], "5"),
    ("weasel", "Weasel", "Tiny", "beast", 13, "1d4-1", [30, 0, 0, 30, 0], [3, 16, 8, 2, 12, 3], "0"),
    ("werebear", "Werebear", "Medium", "monstrosity (lycanthrope)", 15, "18d8+54", [30, 0, 0, 0, 0], [19, 10, 17, 11, 12, 12], "5"),
    ("wereboar", "Wereboar", "Medium", "monstrosity (lycanthrope)", 15, "15d8+30", [30, 0, 0, 0, 0], [17, 10, 15, 10, 11, 8], "4"),
    ("wererat", "Wererat", "Medium", "monstrosity (lycanthrope)", 13, "11d8+11", [30, 0, 0, 30, 0], [10, 16, 12, 11, 10, 8], "2"),
    ("weretiger", "Weretiger", "Medium", "monstrosity (lycanthrope)", 12, "16d8+48", [30, 0, 0, 0, 0], [17, 15, 16, 10, 13, 11], "4"),
    ("werewolf", "Werewolf", "Medium", "monstrosity (lycanthrope)", 15, "11d8+22", [30, 0, 0, 0, 0], [16, 14, 14, 10, 11, 10], "3"),
    ("white-dragon-wyrmling", "White Dragon Wyrmling", "Medium", "dragon (chromatic)", 16, "5d8+10", [30, 60, 30, 0, 15], [14, 10, 14, 5, 10, 11], "2"),
    ("wight", "Wight", "Medium", "undead", 14, "11d8+33", [30, 0, 0, 0, 0], [15, 14, 16, 10, 13, 15], "3"),
    ("will-o-wisp", "Will-o'-Wisp", "Tiny", "undead", 19, "11d4", [5, 50, 0, 0, 0], [1, 28, 10, 13, 14, 11], "2"),
    ("winter-wolf", "Winter Wolf", "Large", "monstrosity", 13, "10d10+20", [50, 0, 0, 0, 0], [18, 13, 14, 7, 12, 8], "3"),
    ("wolf", "Wolf", "Medium", "beast", 12, "2d8+2", [40, 0, 0, 0, 0], [14, 15, 12, 3, 12, 6], "1/4"),
    ("worg", "Worg", "Large", "fey", 13, "4d10+4", [50, 0, 0, 0, 0], [16, 13, 13, 7, 11, 8], "1/2"),
    ("wraith", "Wraith", "Medium", "undead", 13, "9d8+27", [5, 60, 0, 0, 0], [6, 16, 16, 12, 14, 15], "5"),
    ("wyvern", "Wyvern", "Large", "dragon", 14, "15d10+45", [30, 80, 0, 0, 0], [19, 10, 16, 5, 12, 6], "6"),
    ("xorn", "Xorn", "Medium", "elemental", 19, "8d8+48", [20, 0, 0, 0, 20], [17, 10, 22, 11, 10, 11], "5"),
    ("young-black-dragon", "Young Black Dragon", "Large", "dragon (chromatic)", 18, "15d10+45", [40, 80, 40, 0, 0], [19, 14, 17, 12, 11, 15], "7"),
    ("young-blue-dragon", "Young Blue Dragon", "Large", "dragon (chromatic)", 18, "16d10+64", [40, 80, 0, 0, 20], [21, 10, 19, 14, 13, 17], "9"),
    ("young-brass-dragon", "Young Brass Dragon", "Large", "dragon (metallic)", 17, "13d10+39", [40, 80, 0, 0, 20], [19, 10, 17, 12, 11, 15], "6"),
    ("young-bronze-dragon", "Young Bronze Dragon", "Large", "dragon (metallic)", 17, "15d10+60", [40, 80, 40, 0, 0], [21, 10, 19, 14, 13, 17], "8"),
    ("young-copper-dragon", "Young Copper Dragon", "Large", "dragon (metallic)", 17, "14d10+42", [40, 80, 0, 40, 0], [19, 12, 17, 16, 13, 15], "7"),
    ("young-gold-dragon", "Young Gold Dragon", "Large", "dragon (metallic)", 18, "17d10+85", [40, 80, 40, 0, 0], [23, 14, 21, 16, 13, 20], "10"),
    ("young-green-dragon", "Young Green Dragon", "Large", "dragon (chromatic)", 18, "16d10+48", [40, 80, 40, 0, 0], [19, 12, 17, 16, 13, 15], "8"),
    ("young-red-dragon", "Young Red Dragon", "Large", "dragon (chromatic)", 18, "17d10+85", [40, 80, 0, 40, 0], [23, 10, 21, 14, 11, 19], "10"),
    ("young-silver-dragon", "Young Silver Dragon", "Large", "dragon (metallic)", 18, "16d10+80", [40, 80, 0, 0, 0], [23, 10, 21, 14, 11, 19], "9"),
    ("young-white-dragon", "Young White Dragon", "Large", "dragon (chromatic)", 17, "13d10+52", [40, 80, 40, 0, 20], [18, 10, 18, 6, 11, 12], "6"),
    ("zombie", "Zombie", "Medium", "undead", 8, "2d8+6", [20, 0, 0, 0, 0], [13, 6, 16, 3, 6, 5], "1/4"),
];

/// The SRD 5.1 monsters the SRD 5.2.1 renamed: old id, new id.
const MONSTERS_RENAMED: &[(&str, &str)] = &[
    ("acolyte", "priest-acolyte"),
    ("androsphinx", "sphinx-of-valor"),
    ("azer", "azer-sentinel"),
    ("bugbear", "bugbear-warrior"),
    ("centaur", "centaur-trooper"),
    ("cult-fanatic", "cultist-fanatic"),
    ("flying-sword", "animated-flying-sword"),
    ("giant-poisonous-snake", "giant-venomous-snake"),
    ("gnoll", "gnoll-warrior"),
    ("gynosphinx", "sphinx-of-lore"),
    ("half-red-dragon-veteran", "half-dragon"),
    ("hobgoblin", "hobgoblin-warrior"),
    ("kobold", "kobold-warrior"),
    ("merfolk", "merfolk-skirmisher"),
    ("minotaur", "minotaur-of-baphomet"),
    ("poisonous-snake", "venomous-snake"),
    ("quipper", "piranha"),
    ("rug-of-smothering", "animated-rug-of-smothering"),
    ("sahuagin", "sahuagin-warrior"),
    ("shrieker", "shrieker-fungus"),
    ("swarm-of-poisonous-snakes", "swarm-of-venomous-snakes"),
    ("swarm-of-quippers", "swarm-of-piranhas"),
    ("thug", "tough"),
    ("tribal-warrior", "warrior-infantry"),
    ("veteran", "warrior-veteran"),
    ("giant-sea-horse", "giant-seahorse"),
    ("sea-horse", "seahorse"),
    ("werewolf-human", "werewolf"),
    ("werebear-human", "werebear"),
    ("wereboar-human", "wereboar"),
    ("wererat-human", "wererat"),
    ("weretiger-human", "weretiger"),
    ("vampire-vampire", "vampire"),
    ("succubus-incubus", "succubus"),
];

/// The areas an SRD text names by a size: "a 60-foot-long, 5-foot-wide Line" (its PDF runs the words together: "5-footwide"), "a
/// 30-foot Cone", "a 20-foot-radius, 40-foot-high Cylinder", "a 10-foot Emanation" (a sphere around its maker): the shape, its
/// size and a line's width in feet, and whether it is an Emanation.
fn areas_named(text: &str) -> Vec<(rustpg_engine::skills::Shape, u32, u32, bool)> {
    use rustpg_engine::skills::Shape::*;
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let shape = match w.trim_matches(|c: char| !c.is_alphanumeric()) {
            "Line" => Line,
            "Cone" => Cone,
            "Cube" | "square" => Cube,
            "Sphere" | "Emanation" => Sphere,
            "Cylinder" => Cylinder,
            _ => continue,
        };
        // (The sizes stand right before it.)
        let sizes: Vec<(u32, bool)> = words[..i].iter().rev().take_while(|w| w.contains("-foot")).filter_map(|w| Some((w.split("-foot").next()?.parse().ok()?, w.contains("wide")))).collect();
        let wide = sizes.iter().find(|x| x.1).map_or(0, |x| x.0);
        // (A sphere's radius, a cylinder's before its height, a line's length wherever its width stands.)
        let radius = words[..i].iter().rev().take_while(|w| w.contains("-foot")).find(|w| w.contains("radius")).and_then(|w| w.split("-foot").next()?.parse().ok());
        if let Some(feet) = radius.or(sizes.iter().rfind(|x| !x.1).map(|x| x.0)) {
            out.push((shape, feet, wide, w.starts_with("Emanation")));
        }
    }
    out
}

/// Features whose text names an area and that no action, aura, attack or spell of the block does (what the engine has no field for).
/// One that is built is taken out here.
const AREAS_NOT_BUILT: &[&str] = &["rust-monster Destroy Metal"];

/// Every monster's action whose text names a Line, a Cone, a Sphere, a Cube, a Cylinder or an Emanation of a size has that area
/// in its data, and one with an area has it in its text; the built-in templates too. The dragons' line breaths hit one creature
/// beside them until 2026-12-26.
#[test]
fn an_action_covers_the_area_its_text_names() {
    use rustpg_engine::skills::Shape::*;
    use rustpg_engine::srd::statblock::npc_templates;
    let b = starter();
    let (mut wrong, mut missing, mut lines) = (Vec::new(), Vec::new(), 0);
    let blocks = b.db.characters.iter().filter_map(|c| Some((c.id.as_str(), c.stats.as_ref()?))).chain(npc_templates().iter().map(|t| (t.template.as_str(), t)));
    for (id, s) in blocks {
        for f in &s.features {
            let name = f.name.split(" (").next().unwrap();
            let named = areas_named(&f.text);
            let Some(&(shape, feet, wide, around)) = named.first() else { continue };
            let Some(a) = s.actions.iter().chain(s.auras.iter().map(|a| &a.does)).find(|a| a.name == name) else {
                missing.push(format!("{id} {name}"));
                continue;
            };
            let has = a.area.map(|x| (x.shape, x.feet, if x.shape == Line { x.width.max(5) } else { 0 }));
            if has != Some((shape, feet, wide)) || a.around != around || (matches!(shape, Line | Cone) && a.range_ft != feet) {
                wrong.push(format!("{id} {name}: {named:?}, the data {:?} around {} range {}", a.area, a.around, a.range_ft));
            }
            lines += (shape == Line) as u32;
        }
        for a in s.actions.iter().chain(s.auras.iter().map(|a| &a.does)).filter(|a| a.area.is_some()) {
            let t = s.features.iter().find(|f| f.name.split(" (").next() == Some(&a.name)).map_or("", |f| &f.text);
            if areas_named(t).is_empty() && !t.contains("each creature Grappled by it") && !t.contains("feet") {
                wrong.push(format!("{id} {}: an area {:?} its text doesn't name", a.name, a.area));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(missing, AREAS_NOT_BUILT);
    assert_eq!(lines, 24, "the lines");
}

/// Every monster with a death burst, an aura or a stench has it as its text says: when it acts, how far, its save and DC, its damage,
/// whom it takes, and what ends it; no other block has one. (The list is the whole of the SRD 5.2.1's in the starter library.)
#[test]
fn what_happens_around_a_creature_is_as_its_text_says() {
    use rustpg_engine::srd::statblock::npc_templates;
    use rustpg_engine::srd::AuraWhen::*;
    const THERE: &[&str] = &[
        "aboleth Mucus Cloud",
        "azer-sentinel Fire Aura",
        "balor Death Throes",
        "balor Fire Aura",
        "chain-devil Unnerving Gaze",
        "dust-mephit Death Burst",
        "fire-elemental Fire Aura",
        "ghast Stench",
        "gibbering-mouther Aberrant Ground",
        "gibbering-mouther Gibbering",
        "hezrou Stench",
        "hobgoblin-captain Aura of Authority",
        "ice-mephit Death Burst",
        "magma-mephit Death Burst",
        "magmin Death Burst",
        "pit-fiend Fear Aura",
        "remorhaz Heat Aura",
        "salamander Fire Aura",
        "sea-hag Vile Appearance",
        "steam-mephit Death Burst",
    ];
    let b = starter();
    let (mut said, mut has, mut wrong) = (Vec::new(), Vec::new(), Vec::new());
    let blocks = b.db.characters.iter().filter_map(|c| Some((c.id.as_str(), c.stats.as_ref()?))).chain(npc_templates().iter().map(|t| (t.template.as_str(), t)));
    for (id, s) in blocks {
        has.extend(s.auras.iter().map(|a| format!("{id} {}", a.does.name)));
        for f in &s.features {
            let t = &f.text;
            let when = if t.contains("explodes when it dies") {
                vec![Dies]
            } else if t.starts_with("At the end of each of the ") || t.contains(" at the end of the ") && t.contains("Emanation originating") && !t.contains("Failure or Success") && t.starts_with("While ") {
                vec![OwnTurnEnd]
            } else if ["starts its turn in a ", "starts its turn within ", "starts its turn in the aura"].iter().any(|m| t.contains(m)) {
                vec![TurnStart]
            } else if t.starts_with("The ground in a ") || t.starts_with("While in a ") {
                vec![]
            } else {
                continue;
            };
            let key = format!("{id} {}", f.name);
            said.push(key.clone());
            let Some(a) = s.auras.iter().find(|a| a.does.name == f.name) else { continue };
            let d = &a.does;
            let dc = number_after(t, "Saving Throw: DC ").unwrap_or(0) as i32;
            let save = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"].iter().position(|x| t.contains(&format!("{x} Saving Throw")));
            // (The damage in the text, "31 (9d6) Fire damage plus 31 (9d6) Force damage"; not what an aboleth's curse does later.)
            let dice: Vec<&str> = t.split("The target is cursed").next().unwrap().split('(').skip(1).filter_map(|x| x.split_once(") ").filter(|x| x.1.split_whitespace().nth(1).is_some_and(|w| w.starts_with("damage")))).map(|x| x.0).collect();
            let deals: Vec<&str> = Some(d.dice.as_str()).filter(|x| !x.is_empty()).into_iter().chain(d.extra.iter().map(|x| x.dice.as_str())).collect();
            let feet = number_after(t, "in a ").or(number_after(t, "within ")).unwrap_or(0);
            let of = [
                (a.when != when, "when it acts"),
                (d.area.map(|x| x.feet) != Some(feet) || !d.around, "how far it goes"),
                (save.is_none() != (d.no_save || when.is_empty()) || save.is_some_and(|x| x != d.save as usize || dc != d.dc), "its save"),
                (dice != deals, "its damage"),
                (t.contains("Success: Half damage") != d.half, "half on a save"),
                ((t.contains(" choice in a ") || t.contains("any enemy")) != d.foes_only, "whom it takes"),
                (t.contains("The target is immune to this") != d.immune_saved, "immune after a save"),
                (t.contains("Incapacitated condition") != a.while_able, "while it can act"),
                (t.starts_with("Trigger:") != a.reaction, "its Reaction"),
                (t.contains("underwater") != d.in_water, "in water"),
                (t.contains("Difficult Terrain") != a.difficult || t.contains("have Advantage on attack rolls and saving throws") != a.rallies, "the ground, the heart it gives"),
            ];
            wrong.extend(of.iter().filter(|x| x.0).map(|x| format!("{key}: {}", x.1)));
        }
    }
    said.sort();
    has.sort();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(said, THERE, "what the texts say");
    assert_eq!(has, THERE, "what the data has");
}

/// The number right before `mark` in `text` ("pushed up to 30 feet": 30 before " feet").
fn number_after(text: &str, mark: &str) -> Option<u32> {
    text.split(mark).nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// The kinds of creatures an action's text takes or leaves out: "one Humanoid", "each Humanoid and Giant", "each creature that isn't
/// an Undead", "(demons succeed automatically)", as (only these, none of these).
fn types_named(text: &str) -> (Vec<String>, Vec<String>) {
    let types = ["Aberration", "Beast", "Celestial", "Construct", "Dragon", "Elemental", "Fey", "Fiend", "Giant", "Humanoid", "Monstrosity", "Ooze", "Plant", "Undead"];
    let whom = text.split("Failure:").next().unwrap();
    let after = |marks: &[&str]| -> Vec<String> { types.iter().filter(|t| marks.iter().any(|m| whom.contains(&format!("{m}{t}")))).map(|t| t.to_lowercase()).collect() };
    let mut only = after(&["one ", "each "]);
    // ("each Humanoid and Giant": the second of the two.)
    if !only.is_empty() {
        only.extend(after(&[" and ", " or "]));
    }
    let mut none = after(&["isn't a ", "isn't an "]);
    if whom.contains("demons succeed automatically") {
        none.push("demon".into());
    }
    (only, none)
}

/// What the text of every monster's save action says of whom it takes and what it does to them is in its data, and nothing else is:
/// "each enemy" (never its allies), the kinds of creatures, "pushed up to 30 feet", "If the target is a Large or smaller creature, it
/// has", the dice of the first failure, and "The target is immune to this ... for 24 hours". The built-in templates too.
#[test]
fn an_action_takes_whom_its_text_names() {
    use rustpg_engine::srd::statblock::npc_templates;
    use rustpg_engine::srd::Size;
    let b = starter();
    let (mut wrong, mut found, mut clauses) = (Vec::new(), [0; 6], 0);
    let blocks = b.db.characters.iter().filter_map(|c| Some((c.id.as_str(), c.stats.as_ref()?))).chain(npc_templates().iter().map(|t| (t.template.as_str(), t)));
    for (id, s) in blocks {
        for f in &s.features {
            let Some(a) = s.actions.iter().find(|a| a.name == f.name.split(" (").next().unwrap()) else { continue };
            // (One with an attack of its own is no save action.)
            if !f.text.contains("Saving Throw: DC") || f.text.contains("Attack Roll:") {
                continue;
            }
            let failed = f.text.split("Failure:").nth(1).unwrap_or_default().split("Success").next().unwrap();
            let size = [("Medium", Size::Medium), ("Large", Size::Large), ("Huge", Size::Huge)].iter().find(|x| failed.contains(&format!("If the target is a {} or smaller creature, it has", x.0)) || failed.contains(&format!("If the target is {} or smaller, it is swallowed", x.0))).map(|x| x.1);
            // Its damage stands right after "Failure:" ("7 (2d6) Fire damage plus 3 (1d6) Cold damage"), or after an "otherwise" (a solar's bow);
            // what comes later in the text ("takes 9 (2d8) ... at the start of each of its turns") is no part of it.
            let first = failed.split("therwise").last().unwrap().trim_start_matches([',', ' ']).trim_start_matches("the target ").trim_start_matches("takes ");
            let first = if first.starts_with(|c: char| c.is_ascii_digit()) { first.split(" damage, ").next().unwrap().split(". ").next().unwrap() } else { "" };
            let mut dice: Vec<String> = first.split('(').skip(1).map(|x| x.split(')').next().unwrap().replace(' ', "")).filter(|x| x.starts_with(|c: char| c.is_ascii_digit())).collect();
            // (A summoned spirit's: the dice alone, "2d6 damage".)
            if dice.is_empty() && !first.is_empty() {
                dice.push(first.split(' ').next().unwrap().into());
            }
            let has: Vec<String> = Some(a.dice.clone()).filter(|d| !d.is_empty()).into_iter().chain(a.extra.iter().map(|x| x.dice.clone())).collect();
            let types = types_named(&f.text);
            // "Success: Half damage, and the target is pushed 5 feet": a bulette's; "If the target is Large or smaller, the devil moves
            // the target": a chain devil's; "has 100 Hit Points or fewer, it dies": a solar's.
            let pushed = f.text.split("Success:").nth(1).and_then(|t| number_after(t, "the target is pushed "));
            let moved = [("Medium", Size::Medium), ("Large", Size::Large), ("Huge", Size::Huge)].iter().find(|x| failed.contains(&format!("If the target is {} or smaller, the ", x.0))).map(|x| x.1);
            let killed = ["Hit Points or fewer, it dies", "Hit Points or fewer, it drops to 0 Hit Points"].iter().find_map(|m| failed.split(m).next().filter(|_| failed.contains(m))?.split_whitespace().next_back()?.parse::<u32>().ok());
            clauses += [pushed.is_some(), moved.is_some(), killed.is_some()].iter().filter(|x| **x).count();
            for (i, said) in [f.text.contains("each enemy"), types != Default::default(), failed.contains("pushed up to"), size.is_some(), !dice.is_empty(), f.text.contains("The target is immune to this")].iter().enumerate() {
                found[i] += *said as u32;
            }
            let of = [
                (f.text.contains("each enemy") != a.foes_only, "each enemy"),
                (types != (a.only_types.clone(), a.not_types.clone()), "the kinds of creatures"),
                (number_after(failed, "pushed up to ").or(pushed).unwrap_or(0) != a.push_ft || pushed.is_some() != a.push_on_save, "the push"),
                (moved != a.push_size, "the size it pulls"),
                (killed.map_or((0, false), |k| (k, failed.contains("it drops to 0 Hit Points"))) != (a.kill_hp, a.kill_falls), "whom it kills"),
                (size != a.effect_size, "the size its condition takes"),
                (dice != has, "the damage of a failure"),
                (f.text.contains("The target is immune to this") != a.immune_saved, "immune after a save"),
            ];
            wrong.extend(of.iter().filter(|x| x.0).map(|x| format!("{id} {}: {}", a.name, x.1)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(found, [6, 5, 7, 5, 115, 6], "each enemy, kinds, pushes, sizes, damage, immune");
    assert_eq!(clauses, 4, "pushed on a save, pulled up to a size, killed");
}

/// What a spell's text says of its save, its area and its slots is in its parts, and no other spell has it: a kind of creature that fails
/// or makes the save with (Dis)Advantage, the Strength (Athletics) check that breaks free, "ends its turn" in what stays, an opaque
/// wall, a radius and a damage that grow with the slot, a higher Hit Point maximum.
#[test]
fn a_spells_save_and_slots_are_as_its_text_says() {
    use rustpg_engine::skills::SpellPart::*;
    let b = starter();
    let has = |f: &dyn Fn(&rustpg_engine::skills::SpellPart) -> bool| -> Vec<&str> { b.db.spells.iter().filter(|d| d.parts.iter().any(f)).map(|d| d.id.as_str()).collect() };
    let says = |marks: &[&str], not: &[&str]| -> Vec<&str> { b.db.spells.iter().filter(|d| marks.iter().any(|m| d.description.contains(m)) && !not.contains(&d.id.as_str())).map(|d| d.id.as_str()).collect() };
    assert_eq!(has(&|p| matches!(p, SaveOf { .. })), says(&["creature automatically fails the save", "Construct has Disadvantage on the save", "larger creature has Advantage on this save"], &[]));
    // (Freezing Sphere's frozen water, Tsunami's swimmers and Earthquake's rubble are not played.)
    assert_eq!(has(&|p| matches!(p, Escape)), says(&["Strength (Athletics) check", "escape DC equal to your spell save DC"], &["freezing-sphere", "tsunami", "earthquake"]));
    // ("ends it turn there" is the SRD's own slip in Black Tentacles.)
    assert_eq!(has(&|p| matches!(p, Lasting { effect } if effect.turn_end)), says(&["ends its turn there", "ends it turn there", "ends its turn in the", "ends its turn within 5 feet of the sphere"], &[]));
    assert_eq!(
        has(&|p| matches!(p, Lasting { effect } if effect.opaque)),
        // (An illusion's picture: nobody sees through it.)
        [says(&["vertical opaque wall", "The wall is opaque", "blocks line of sight"], &[]), vec!["minor-illusion", "silent-image", "major-image", "hallucinatory-terrain"]].concat()
    );
    assert_eq!(has(&|p| matches!(p, AreaGrows { .. })), says(&["radius increases by"], &[]));
    assert_eq!(has(&|p| matches!(p, RaiseMaxHp { .. })), says(&["Hit Point maximum and current Hit Points increase", "Hit Point maximum also increases"], &[]));
    let (mut wrong, mut grown) = (Vec::new(), 0);
    for d in &b.db.spells {
        // "The damage increases by 1d8 for each spell slot level above 4."
        let Some(rest) = d.description.split("The damage increases by ").nth(1) else { continue };
        let Some((n, sides)) = rest.split_whitespace().next().and_then(|x| x.split_once('d')) else { continue };
        let Some(from) = number_after(rest, "for each spell slot level above ") else { continue };
        let n: u32 = n.parse().unwrap();
        let dice = |at: u32, l: &[(u32, String)]| rustpg_engine::skills::dice_at(l, at).and_then(|x| Some((x.split('d').next()?.parse::<u32>().ok()?, x.split('d').nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.to_string())));
        let grows = |l: &[(u32, String)]| (from..9).all(|k| matches!((dice(k, l), dice(k + 1, l)), (Some(a), Some(b)) if b.0 == a.0 + n && b.1 == sides));
        grown += 1;
        // (Conjure Minor Elementals': a boon on the caster's attacks.)
        if !d.parts.iter().any(|p| matches!(p, Damage { by_level, .. } | Repeat { by_level, .. } | Buff { by_slot: by_level, .. } if grows(by_level))) {
            wrong.push(d.id.as_str());
        }
    }
    assert!(wrong.is_empty(), "their damage doesn't grow: {wrong:?}");
    assert_eq!(grown, 36);
}

/// Every spell's "Using a Higher-Level Spell Slot" is in its data: more targets, dice, hit points, feet, creatures or a longer
/// duration; and no spell lasts longer, or gives more, from a higher slot whose text doesn't say so.
#[test]
fn a_higher_slot_does_what_the_spells_text_says() {
    use rustpg_engine::skills::SpellPart::*;
    let b = starter();
    // The dice or numbers of a part that grow: by_level lists, and those of boons.
    let lists = |d: &rustpg_engine::skills::SpellDef| -> Vec<Vec<(u32, String)>> {
        let mut out = Vec::new();
        for p in &d.parts {
            match p {
                Damage { by_level, .. } | Heal { by_level, .. } | TempHp { by_level } | RaiseMaxHp { by_level } | Repeat { by_level, .. } | Burst { by_level, .. } | Buff { by_slot: by_level, .. } => out.push(by_level.clone()),
                _ => {}
            }
        }
        out
    };
    // The first dice of an expression, or its flat number: ("8", "d6"), ("70", "").
    let split = |x: &str| -> Option<(u32, String)> {
        let first = x.split(['+', '-']).next()?.trim();
        match first.split_once('d') {
            Some((n, s)) => Some((n.parse().ok()?, format!("d{s}"))),
            None => Some((first.parse().ok()?, String::new())),
        }
    };
    // (Temporary hit points: "2d4+4", the number after the dice grows.)
    let flat = |x: &str| x.split('+').next_back().and_then(|n| n.trim().parse::<u32>().ok());
    let feet = |d: &rustpg_engine::skills::SpellDef, k: u32| d.clone().at_slot(k).area.map_or(0, |a| a.feet);
    let rounds = |n: u32, unit: &str| n * if unit.starts_with("minute") { 10 } else if unit.starts_with("hour") { 600 } else { 14400 };
    // What of a text isn't played: Wall of Ice's sheet of frigid air, Arcane Hand's grip; the rain of Create or Destroy Water grows in its
    // script.
    let not_played = [("wall-of-ice", "1d6"), ("arcane-hand", "2d6"), ("create-or-destroy-water", "5")];
    let (mut wrong, mut texts, mut longer, mut boons) = (Vec::new(), 0, Vec::new(), Vec::new());
    for d in &b.db.spells {
        if d.parts.iter().any(|p| matches!(p, Lasts { .. })) {
            longer.push(d.id.as_str());
        }
        if d.parts.iter().any(|p| matches!(p, Buff { by_slot, .. } if !by_slot.is_empty())) {
            boons.push(d.id.as_str());
        }
        let Some(text) = d.description.split("Using a Higher-Level Spell Slot.").nth(1) else { continue };
        texts += 1;
        let from = d.level;
        let scale = d.parts.iter().find_map(|p| if let Summon { scale, .. } = p { scale.clone() } else { None });
        let mut known = false;
        let mut must = |what: &str, ok: bool| {
            known = true;
            if !ok {
                wrong.push(format!("{}: {what}", d.id));
            }
        };
        if ["one additional creature", "one additional Beast", "one additional Humanoid", "one additional ray", "One additional bolt", "one more dart"].iter().any(|m| text.contains(m)) {
            must("one target more", d.parts.iter().any(|p| matches!(p, Targets { per_slot: 1, .. })));
        }
        // "by 1d8", "by 10", "5 additional": each of them for every slot level above the spell's.
        for w in text.split(" increase").skip(1) {
            let Some(x) = w.split("by ").nth(1).and_then(|x| x.split([' ', ',']).next()) else { continue };
            let Some((n, dice)) = split(x) else { continue };
            if w.contains("radius") || text.contains("radius increases") {
                must("a larger area", feet(d, from + 1) == feet(d, from) + n);
            } else if w.contains(" hour for each") {
                must("an hour more", (from..=9).all(|k| d.clone().at_slot(k).duration_rounds == d.duration_rounds + 600 * n * (k - from)));
            } else if let Some(sc) = &scale {
                must("its creature's dice", sc.dice == x);
            } else if !not_played.contains(&(d.id.as_str(), x)) {
                let grows = lists(d).iter().any(|l| (from..9).all(|k| {
                    let at = |k: u32| rustpg_engine::skills::dice_at(l, k).map(str::to_string);
                    matches!((at(k).and_then(|x| split(&x)), at(k + 1).and_then(|x| split(&x))), (Some(a), Some(b)) if b.0 == a.0 + n && a.1 == dice && b.1 == dice)
                }));
                must(x, grows);
            }
        }
        if let Some(n) = text.split("You gain ").nth(1).and_then(|x| x.split(' ').next()?.parse::<u32>().ok()) {
            must("more temporary hit points", lists(d).iter().any(|l| (from..9).all(|k| matches!((rustpg_engine::skills::dice_at(l, k).and_then(flat), rustpg_engine::skills::dice_at(l, k + 1).and_then(flat)), (Some(a), Some(b)) if b == a + n))));
        }
        if text.contains("Use the spell slot\'s level") || text.contains("Use the spell slot's level") {
            must("its creature grows", scale.as_ref().is_some_and(|s| s.hp > 0));
        }
        if text.contains("ast longer") || text.contains("duration is longer") {
            // "level 5 (up to 10 minutes), 6 (up to 1 hour), or 7+ (up to 8 hours)".
            let mut said: Vec<(u32, u32)> = Vec::new();
            for k in text.match_indices('(').map(|m| m.0) {
                let Some(slot) = text[..k].split_whitespace().rev().find_map(|w| w.chars().next()?.to_digit(10)) else { continue };
                let mut w = text[k + 1..].trim_start_matches("up to ").split([' ', ')']);
                let (Some(n), Some(unit)) = (w.next().and_then(|n| n.parse().ok()), w.next()) else { continue };
                said.push((slot, rounds(n, unit)));
            }
            must("no durations read", !said.is_empty());
            let want = |k: u32| said.iter().rev().find(|x| x.0 <= k).map_or(d.duration_rounds, |x| x.1);
            must("how long it lasts", (from..=9).all(|k| d.clone().at_slot(k).duration_rounds == want(k) && d.clone().at_slot(k).concentration == d.concentration));
        }
        // Those that say it in their own words.
        match d.id.as_str() {
            "bestow-curse" => {
                let at: Vec<(u32, bool)> = (3..=9).map(|k| d.clone().at_slot(k)).map(|x| (x.duration_rounds, x.concentration)).collect();
                // (Until dispelled: a hundred years.)
                must("its durations", at == [(10, true), (100, true), (4800, false), (4800, false), (14400, false), (14400, false), (525_600_000, false)]);
            }
            "magic-weapon" => {
                let bonus = |k: u32| -> Vec<String> { d.clone().at_slot(k).parts.iter().filter_map(|p| if let Buff { buff: rustpg_engine::srd::conditions::Buff::AttackDie { dice, .. } | rustpg_engine::srd::conditions::Buff::HitDamage { dice, .. }, .. } = p { Some(dice.clone()) } else { None }).collect() };
                must("its bonus", (2..=9).all(|k| bonus(k) == vec![["1", "2", "3"][usize::from(k >= 3) + usize::from(k >= 6)]; 2]));
            }
            "major-image" => must("until dispelled, without concentration", (3..=9).all(|k| (d.clone().at_slot(k).duration_rounds > 5_000_000, d.clone().at_slot(k).concentration) == (k > 3, k == 3))),
            // (365 days; from a slot of level 9 until a Remove Curse.)
            "geas" => must("its durations", (5..=9).all(|k| d.clone().at_slot(k).duration_rounds == [14400 * 30, 14400 * 30, 14400 * 365, 14400 * 365, 525_600_000][k as usize - 5])),
            // (The caster and two more a slot level.)
            "etherealness" => must("two more", d.parts.iter().any(|p| matches!(p, Targets { count: 1, per_slot: 2 }))),
            "create-or-destroy-water" => must("its script knows the slot", d.parts.iter().filter(|p| matches!(p, Script { .. })).count() == 2),
            "animate-dead" => must("two creatures more", scale.as_ref().is_some_and(|s| s.count == 2)),
            "create-undead" => must("a ghoul more", scale.as_ref().is_some_and(|s| s.count == 1)),
            "dispel-magic" => must("the slot's level", d.parts.contains(&Dispel)),
            "globe-of-invulnerability" => must("a level higher", d.parts.iter().any(|p| matches!(p, Lasting { effect } if effect.ward == 5))),
            _ => {}
        }
        if !known {
            wrong.push(format!("{}: a text this test can't read: {text}", d.id));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(texts, 103);
    longer.sort();
    boons.sort();
    assert_eq!(longer, ["bestow-curse", "dominate-beast", "dominate-monster", "dominate-person", "geas", "hex", "hunters-mark", "magic-circle", "major-image", "mass-suggestion"]);
    assert_eq!(boons, ["conjure-minor-elementals", "magic-weapon"]);
}

/// Whom a spell can't take is in its parts as its text says it: "a creature you can see", "other than you", and whether those who
/// come into what stays of it do so in any way ("enters") or on their own feet ("moves into").
#[test]
fn a_spell_leaves_out_whom_its_text_does() {
    use rustpg_engine::skills::{Enters, SpellPart};
    let b = starter();
    let has = |p: SpellPart| -> Vec<&str> { b.db.spells.iter().filter(|d| d.parts.contains(&p)).map(|d| d.id.as_str()).collect() };
    let whom = ["creature", "creatures", "Humanoid", "Beast", "target", "object", "of your choice", "within 60 feet of you", "metal armor,"];
    let sees = |t: &str| whom.iter().any(|w| ["you can see", "that you can see"].iter().any(|s| t.match_indices(&format!("{w} {s}")).any(|m| !t[m.0..].starts_with(&format!("{w} {s} or hear")))));
    // (Knock's object is a door or a chest.)
    // (Nor do these take a creature with their parts: where a disk or its caster appears, whose thoughts a script reads, a wish.)
    let elsewhere = ["knock", "floating-disk", "blink", "detect-thoughts", "wish"];
    let said: Vec<&str> = b.db.spells.iter().filter(|d| sees(&d.description) && !elsewhere.contains(&d.id.as_str())).map(|d| d.id.as_str()).collect();
    // (And a teleport "to an unoccupied space you can see": Misty Step; Dimension Door asks for no sight.)
    let steps = |d: &&rustpg_engine::skills::SpellDef| d.hops_in_sight();
    let seen: Vec<&str> = b.db.spells.iter().filter(|d| d.parts.contains(&SpellPart::Teleport) && d.description.contains("space you can see")).map(|d| d.id.as_str()).collect();
    assert_eq!((b.db.spells.iter().filter(steps).map(|d| d.id.as_str()).collect::<Vec<_>>(), &seen), (vec!["misty-step"], &vec!["misty-step"]));
    assert_eq!(has(SpellPart::InSight).into_iter().filter(|id| !seen.contains(id)).collect::<Vec<_>>(), said);
    assert_eq!(said.len(), 60);
    // The place it is aimed at: "a point you can see", "ground that you can see", "an unoccupied space that you can see". (Not Arcane Sword,
    // moved on later turns "to a spot you can see", nor Blink's way back, nor what a teleport of the summoned asks.)
    let places = ["point you can see", "points you can see", "within range that you can see above", "ground that you can see", "point on the ground that you can see", "space that you can see", "space you can see within range", "space of your choice that you can see within range", "spot that you can see"];
    let seen_place: Vec<&str> = b.db.spells.iter().filter(|d| places.iter().any(|w| d.description.contains(w))).map(|d| d.id.as_str()).collect();
    let asks: Vec<&str> = b.db.spells.iter().filter(|d| d.parts.iter().any(|p| matches!(p, SpellPart::PlaceInSight { .. }))).map(|d| d.id.as_str()).collect();
    assert_eq!(asks, seen_place);
    assert_eq!(asks.len(), 15);
    // (The hand is moved on later turns without a word of sight.)
    assert_eq!(b.db.spells.iter().filter(|d| d.parts.contains(&SpellPart::PlaceInSight { cast_only: true })).map(|d| d.id.as_str()).collect::<Vec<_>>(), ["arcane-hand"]);
    let others: Vec<&str> = b.db.spells.iter().filter(|d| d.description.contains("creature (other than you)") || d.description.contains("another creature that is willing")).map(|d| d.id.as_str()).collect();
    // (Enthrall: those around the caster, who is no listener of its own.)
    assert_eq!(has(SpellPart::NotCaster), [others.as_slice(), &["enthrall"]].concat());
    assert_eq!(others.len(), 2);
    let mut found = Vec::new();
    for d in &b.db.spells {
        for p in &d.parts {
            let SpellPart::Lasting { effect } = p else { continue };
            let t = &d.description;
            let want = if ["moves into or within the area", "moves to a space within", "moves within 20 feet of it"].iter().any(|w| t.contains(w)) {
                Enters::OwnMove
            } else if t.contains("enters") || !effect.repeat {
                Enters::AnyWay
            } else {
                Enters::Never
            };
            assert_eq!(effect.enters, want, "{}: {t}", d.id);
            if want != Enters::AnyWay {
                found.push(d.id.as_str());
            }
        }
    }
    found.sort();
    assert_eq!(found, ["earthquake", "guardian-of-faith", "prismatic-wall", "spike-growth", "stinking-cloud"]);
}

/// Spells whose text names an area that isn't what they strike or keep: what is played otherwise,
/// auras that are cast on those they would hold, a feast's table, what a script does around its place, the size of a phantasm and the
/// hut that keeps the party's rest.
const SPELL_AREAS_ELSEWHERE: &[&str] = &["pass-without-trace", "aura-of-life", "heroes-feast", "holy-aura", "elementalism", "create-or-destroy-water", "phantasmal-force", "speak-with-plants", "tiny-hut"];

/// The same of the library's spells: what the text's first area is, the spell's area or the one it keeps (`Lasting`) is.
#[test]
fn a_spell_covers_the_area_its_text_names() {
    use rustpg_engine::skills::{Shape, SpellPart};
    let b = starter();
    let mut wrong = Vec::new();
    for d in &b.db.spells {
        let named = areas_named(&d.description);
        let Some(&(shape, feet, wide, _)) = named.first() else { continue };
        // (On the ground a sphere and a cylinder are the same circle.)
        let round = |s: Shape| if s == Shape::Cylinder { Shape::Sphere } else { s };
        let area = d.area.is_some_and(|a| round(a.shape) == round(shape) && a.feet == feet && a.width.max(5) == wide.max(5));
        let keeps = d.parts.iter().any(|p| matches!(p, SpellPart::Lasting { effect } if effect.feet == feet));
        let light = d.parts.iter().any(|p| matches!(p, SpellPart::Light { .. }));
        if !area && !keeps && !light {
            wrong.push(d.id.clone());
        }
    }
    assert_eq!(wrong, SPELL_AREAS_ELSEWHERE);
}

/// Every spell whose text takes only creatures of a type ("Choose a Humanoid", "One Beast", "Each Humanoid in") has that limit
/// for all of it, and no other has one the text doesn't name.
#[test]
fn a_spell_for_one_creature_type_takes_no_other() {
    let b = starter();
    let types = ["Aberration", "Beast", "Celestial", "Construct", "Dragon", "Elemental", "Fey", "Fiend", "Giant", "Humanoid", "Monstrosity", "Ooze", "Plant", "Undead"];
    let mut found = Vec::new();
    for d in &b.db.spells {
        let said: Vec<&str> = types.iter().filter(|t| ["Choose a", "Choose an", "One", "Each", "Target a", "Target an", "one", "each"].iter().any(|w| d.description.contains(&format!("{w} {t} ")))).copied().collect();
        let all = types.iter().filter(|t| d.allows_type(&t.to_lowercase())).count();
        if said.is_empty() {
            assert!(all == types.len() || ["antilife-shell", "magic-circle"].contains(&d.id.as_str()), "{}: limited to some types, its text isn't", d.id);
            continue;
        }
        assert!(all == said.len() && said.iter().all(|t| d.allows_type(&t.to_lowercase())), "{}: its text takes only {said:?}", d.id);
        found.push(d.id.as_str());
    }
    found.sort();
    assert_eq!(found, ["animal-friendship", "calm-emotions", "charm-person", "dominate-beast", "dominate-person", "hold-person"]);
}

/// Every spell whose text takes several creatures ("up to three creatures", "each creature of your choice") takes so many.
#[test]
fn a_spell_takes_as_many_creatures_as_its_text_says() {
    use rustpg_engine::skills::SpellPart;
    let b = starter();
    let numbers = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    // (Teleports and the wind take the party along; Create Undead raises corpses, Animate Dead commands what it raised; Etherealness
    // takes more only from a higher slot, a Wish as many as each of its ways says.)
    let elsewhere = ["teleport", "word-of-recall", "wind-walk", "animate-dead", "create-undead", "etherealness", "wish"];
    let (mut wrong, mut found) = (Vec::new(), Vec::new());
    for d in b.db.spells.iter().filter(|d| !elsewhere.contains(&d.id.as_str())) {
        let words: Vec<String> = d.description.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect();
        let several = words.windows(4).find_map(|w| {
            let n = numbers.iter().position(|x| *x == w[2])? as u32 + 1;
            (w[0] == "up" && w[1] == "to" && n > 1 && (w[3].starts_with("creature") || ["willing", "falling"].contains(&w[3].as_str()))).then_some(n)
        });
        let text = d.description.to_lowercase();
        let any = ["any number of", "each creature of your choice", "willing creatures of your choice", "each creature you choose", "creatures of your choice have"].iter().any(|x| text.contains(x));
        let want = several.or(any.then_some(0));
        let has = d.parts.iter().find_map(|p| if let SpellPart::Targets { count, .. } = p { Some(*count) } else { None });
        if let Some(n) = want {
            found.push(format!("{} {n}", d.id));
            if has != Some(n) {
                wrong.push(format!("{}: {n} in the text, {has:?}", d.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(found.len(), 19, "{found:?}");
    let part = |id: &str| b.db.spell(id).unwrap().parts.clone();
    assert!(part("mass-heal").iter().any(|p| matches!(p, SpellPart::Heal { divided: true, .. })));
}

/// The SRD 5.1 monsters the SRD 5.2.1 no longer has, and what took their place in the library's and the example's uses.
const MONSTERS_REMOVED: &[(&str, &str)] = &[
    ("drow", "priest-acolyte"),
    ("duergar", "spy"),
    ("lizardfolk", "scout"),
    ("deep-gnome-svirfneblin", "scout"),
    ("swarm-of-beetles", "swarm-of-insects"),
    ("swarm-of-centipedes", "swarm-of-insects"),
    ("swarm-of-spiders", "swarm-of-insects"),
    ("swarm-of-wasps", "swarm-of-insects"),
    ("giant-rat-diseased", "giant-rat"),
];

/// Every SRD 5.2.1 monster is a character of the starter library, and every character with one of their stat blocks
/// (`template`) has its numbers (MONSTER_TABLE): name, size, type, armor class, hit dice, speeds, scores and challenge;
/// the lycanthropes' and the vampire's other forms keep the form's size and speeds, and the example's orc chief its
/// own hit dice and challenge (a Tough made a little stronger). The example's characters are the library's (checked by
/// `starter_library_has_every_example_asset`). No character of either has an id the SRD 5.2.1 renamed or removed, and
/// nothing names one: definitions, the example's maps (placed characters, encounter zones, spawners) and scripts.
/// What it is like inside a creature that swallows is what the text of its *Swallow* says: for how many it has room, the damage and
/// when it comes, how much makes it throw them up and its save against that, the conditions, and the Bite it can't make.
#[test]
fn a_swallow_is_as_its_text_says() {
    use rustpg_engine::srd::{conditions::Condition::*, SwallowHurts};
    let b = starter();
    let mut found = Vec::new();
    for c in &b.db.characters {
        let Some(s) = &c.stats else { continue };
        for f in s.features.iter().filter(|f| f.name.split(" (").next() == Some("Swallow")) {
            let t = &f.text;
            let a = s.actions.iter().find(|a| a.name == "Swallow").unwrap_or_else(|| panic!("{}: no Swallow", c.id));
            let w = a.swallow.as_ref().unwrap_or_else(|| panic!("{}: swallows nobody", c.id));
            let holds = ["one", "two", "three", "four", "five", "six"].iter().position(|n| t.contains(&format!("up to {n} creatures swallowed"))).map_or(1, |k| k as u32 + 1);
            let when = if t.contains("at the start of each of its turns") {
                SwallowHurts::TargetStart
            } else if t.contains("At the end of the frog's next turn") || t.contains("at the end of each of the") {
                SwallowHurts::OwnEnd
            } else {
                SwallowHurts::OwnStart
            };
            let takes = t.split("takes ").skip(1).find(|x| x.starts_with(|c: char| c.is_ascii_digit()) && x.contains(") Acid")).unwrap_or_else(|| panic!("{}: {t}", c.id));
            let takes = takes.split(" damage at ").next().unwrap().split(" damage. ").next().unwrap();
            let dice: Vec<String> = takes.split('(').skip(1).map(|x| x.split(')').next().unwrap().replace(' ', "")).collect();
            assert_eq!(w.damage.iter().map(|d| d.dice.clone()).collect::<Vec<_>>(), dice, "{}: {t}", c.id);
            assert!(w.damage.iter().all(|d| takes.contains(&format!("{:?}", d.damage_type.unwrap()))), "{}: {t}", c.id);
            let up = (number_after(t, "If the behir takes ").or(number_after(t, &format!("If the {} takes ", c.id.trim_start_matches("purple-")))).unwrap_or(0), number_after(t, "must succeed on a DC ").unwrap_or(0));
            assert_eq!((w.holds, w.hurts, (w.throws_up_at, w.save_dc as u32)), (holds, when, up), "{}: {t}", c.id);
            assert_eq!((w.once, w.no_attacks.join(",")), (t.contains("disgorges it"), if t.contains("can't use Bite") { "Bite".into() } else { String::new() }), "{}: {t}", c.id);
            assert_eq!((a.condition, a.after.also.clone()), (Some(Restrained), if t.contains("Blinded and Restrained") { vec![Blinded] } else { vec![] }), "{}: {t}", c.id);
            found.push(c.id.as_str());
        }
        // (Whoever swallows has that text.)
        assert!(s.actions.iter().all(|a| a.swallow.is_none()) || found.last() == Some(&c.id.as_str()), "{}", c.id);
    }
    found.sort();
    assert_eq!(found, ["behir", "giant-frog", "giant-toad", "kraken", "purple-worm", "remorhaz", "tarrasque"]);
}

/// A save action's condition without a time ("until it ends") has something that ends it, and those of the SRD's texts are
/// what the text says: the breaths with a second stage, the coils and webs to escape from.
#[test]
fn a_monsters_condition_without_a_time_has_an_end() {
    use rustpg_engine::srd::{conditions::LastsWhile, Condition::*, StatAction};
    let b = starter();
    let mut found: BTreeMap<String, StatAction> = BTreeMap::new();
    for c in &b.db.characters {
        for a in c.stats.iter().flat_map(|s| &s.actions) {
            let ends = matches!(a.condition, None | Some(Prone | Petrified | Exhaustion)) || a.rounds > 0 || a.escape_dc > 0 || a.concentration || a.after.repeat || a.after.repeat_hurt || a.after.hurt_ends || a.after.lasts_while != LastsWhile::Always || a.swallow.is_some();
            assert!(ends, "{} {}: nothing ends {:?}", c.id, a.name, a.condition);
            found.insert(format!("{} {}", c.id, a.name), a.clone());
        }
    }
    let of = |name: &str| found.get(name).unwrap_or_else(|| panic!("no {name}"));
    for (name, dc, also) in [("behir Constrict", 16, vec![Restrained]), ("constrictor-snake Constrict", 12, vec![]), ("giant-constrictor-snake Constrict", 14, vec![]), ("giant-spider Web", 10, vec![])] {
        assert_eq!((of(name).escape_dc, &of(name).after.also), (dc, &also), "{name}");
    }
    for (kind, then, breath) in [("brass", Unconscious, "Sleep Breath"), ("silver", Paralyzed, "Paralyzing Breath")] {
        for name in [format!("adult-{kind}-dragon {breath}"), format!("ancient-{kind}-dragon {breath}")] {
            let a = of(&name);
            assert!(a.condition == Some(Incapacitated) && a.after.repeat && a.after.then == Some(then) && a.after.hurt_ends == (kind == "brass"), "{name}: {a:?}");
        }
    }
    assert!(of("aboleth Dominate Mind").after.repeat_hurt && of("harpy Luring Song").concentration && of("gorgon Petrifying Breath").after.then == Some(Petrified));
}

/// A hit's condition without a time ("until it ends") has something that ends it too: a grapple or a hold to escape from, a
/// save that is repeated or made after a long rest, its owner's end. What a hit or an action does "if the target is a Large or
/// smaller creature", or to a creature the monster grapples, says so.
#[test]
fn a_hits_condition_without_a_time_has_an_end_and_its_size() {
    use rustpg_engine::srd::{conditions::LastsWhile, Condition::*, HitRider, TargetState};
    let b = starter();
    let size = size_before(" or smaller");
    // ("… moved 20+ feet straight toward it immediately before the hit".)
    let run = |t: &str| t.split_once("+ feet straight toward").and_then(|(before, _)| before.rsplit(' ').next()).map_or(0, |n| n.parse::<u32>().unwrap());
    let mut charges = 0;
    let mut found: BTreeMap<String, HitRider> = BTreeMap::new();
    for c in &b.db.characters {
        let Some(s) = &c.stats else { continue };
        let text = |name: &str| s.features.iter().find(|f| f.name.split(" (").next() == Some(name)).map(|f| f.text.clone()).unwrap_or_default();
        for a in &s.attacks {
            for r in &a.on_hit {
                let ends = matches!(r.condition, None | Some(Prone | Petrified)) || r.rounds > 0 || r.escape_dc > 0 || r.after.repeat || r.after.repeat_hurt || r.after.hurt_ends || r.after.rest_dc > 0 || r.after.lasts_while != LastsWhile::Always;
                assert!(ends, "{} {}: nothing ends {:?}", c.id, a.name, r.condition);
                if r.condition.is_some_and(|x| text(&a.name).split_once("If the target is").is_some_and(|(_, t)| t.contains(&format!("{x:?} condition")))) {
                    assert_eq!(r.max_size.map(|m| format!("{m:?}")), size(&text(&a.name)), "{} {}: {}", c.id, a.name, text(&a.name));
                }
                assert_eq!(r.moved_ft, run(&text(&a.name)), "{} {}: {}", c.id, a.name, text(&a.name));
                assert!(r.then_attack.is_empty() || s.attacks.iter().any(|x| x.name == r.then_attack), "{} {}: {}", c.id, a.name, r.then_attack);
                found.insert(format!("{} {}", c.id, a.name), r.clone());
            }
        }
        // (What a charge adds: its damage and its knock-down, only after the run, only to the size.)
        for a in &s.attacks {
            let t = text(&a.name);
            let ran: Vec<_> = a.extra.iter().filter(|x| x.moved_ft > 0).collect();
            charges += (run(&t) > 0) as usize;
            assert!(ran.iter().all(|x| x.moved_ft == run(&t) && x.max_size.map(|m| format!("{m:?}")) == size(&t)), "{} {}: {t}", c.id, a.name);
            assert_eq!(!ran.is_empty(), run(&t) > 0 && (t.contains("takes an extra") || ["goat", "sheep"].contains(&c.id.as_str())), "{} {}: {t}", c.id, a.name);
            assert_eq!(a.on_hit.iter().any(|r| r.moved_ft > 0), run(&t) > 0 && t.contains("Prone"), "{} {}: {t}", c.id, a.name);
        }
        for a in &s.actions {
            let t = text(&a.name);
            if ["ne Large or", "ne Medium or", "ne Huge or", "ne Small or"].iter().any(|x| t.contains(x)) && !t.contains("grapple one") {
                assert_eq!(a.max_size.map(|m| format!("{m:?}")).or(a.only_on.contains(&TargetState::GrappledByIt).then(|| size(&t)).flatten()), size(&t), "{} {}: {t}", c.id, a.name);
            }
            assert_eq!(a.only_on.contains(&TargetState::GrappledByIt), (t.contains("reature Grappled by the ") || t.contains("reature Grappled by it") || t.contains("each creature Grappled by it") || t.contains("target it is grappling")) && !t.contains("only one creature Grappled"), "{} {}: {t}", c.id, a.name);
        }
    }
    let of = |name: &str| found.get(name).unwrap_or_else(|| panic!("no {name}"));
    // (The starter's sheep rams as the goat whose block it has.)
    assert_eq!((charges, of("allosaurus Claws").then_attack.as_str()), (18, "Bite"));
    assert!(of("cloaker Attach").after.shares_damage && of("otyugh Bite").after.rest_max_hp == "1d10" && of("death-dog Bite").after.rest_max_hp == "1d10");
    assert_eq!((of("cloaker Attach").escape_dc, of("darkmantle Crush").escape_dc, of("otyugh Bite").after.rest_dc, of("death-dog Bite").after.rest_dc), (14, 13, 15, 12));
    assert!(of("darkmantle Crush").with_advantage && of("cloaker Attach").after.shaken);
    for name in ["phase-spider Bite", "vampire-familiar Umbral Dagger"] {
        assert!(of(name).when_dropped && of(name).rounds == 600 && of(name).after.also == [Paralyzed], "{name}");
    }
}

/// Every text of a monster, a spell or a contagion that lowers a hit point maximum has the field that does it: an attack's or an
/// action's *Off the target's maximum HP* by the damage the text names, a curse or a poison that goes on taking it; those that
/// give it back or keep it do too. (The night hag's works through the Dream spell, which the library doesn't have.)
#[test]
fn what_lowers_a_hit_point_maximum_does() {
    use rustpg_engine::skills::SpellPart;
    use rustpg_engine::srd::conditions::Buff;
    use rustpg_engine::srd::{DamageType, MaxHpLoss};
    let b = starter();
    let says = |t: &str| t.contains("Hit Point maximum") && ["decreases", "reduc"].iter().any(|w| t.contains(w));
    let mut found = Vec::new();
    for c in &b.db.characters {
        let Some(s) = &c.stats else { continue };
        for f in s.features.iter().filter(|f| says(&f.text)) {
            let (who, name) = (format!("{} {}", c.id, f.name), f.name.split(" (").next().unwrap());
            if who == "night-hag Nightmare Haunting (1/Day; Requires Soul Bag)" {
                continue;
            }
            let attack = s.attacks.iter().find(|a| a.name == name);
            let action = s.actions.iter().find(|a| a.name == name);
            // (On a hit, a failed save, or whether it is made or not.)
            let losses: Vec<&MaxHpLoss> = attack.iter().flat_map(|a| a.on_hit.iter().map(|r| &r.max_hp)).chain(action.iter().map(|a| &a.max_hp)).filter(|l| !l.is_none()).collect();
            if f.text.contains("decreases by an amount equal to the") {
                let kind = f.text.split("decreases by an amount equal to the ").nth(1).and_then(|t| t.split(' ').next()).and_then(DamageType::parse);
                assert!(losses.len() == 1 && losses[0].by_damage && losses[0].damage_type == kind, "{who}: {losses:?}, {}", f.text);
                assert_eq!(losses[0].on_save, f.text.contains("Failure or Success: The target's Hit Point maximum"), "{who}");
                let dealt: Vec<_> = attack.map(|a| (a.damage_type, &a.extra)).or(action.map(|a| (a.damage_type, &a.extra))).into_iter().flat_map(|(t, x)| x.iter().map(|x| x.damage_type).chain([t])).collect();
                assert!(kind.is_none() || dealt.contains(&kind), "{who} deals {dealt:?}");
            } else {
                let dice = f.text.split("maximum decreases by ").nth(1).and_then(|t| t.split_once('(')).and_then(|(_, t)| t.split(')').next()).unwrap_or_else(|| panic!("{who}: {}", f.text));
                let after: Vec<_> = attack.iter().flat_map(|a| a.on_hit.iter().map(|r| &r.after)).collect();
                let curse = after.iter().find_map(|a| if let Some(Buff::Curse { does, .. }) = &a.buff { Some(does) } else { None });
                assert_eq!(f.text.contains("it is cursed"), curse.is_some(), "{who}");
                match curse {
                    Some(d) => assert!(d.max_hp_dice == dice && d.no_healing && d.keeps_max_hp != d.no_rest && d.no_rest == f.text.contains("no benefit from finishing a Long Rest"), "{who}: {d:?}"),
                    None => assert!(after.iter().any(|a| a.rest_max_hp == dice), "{who}: {dice}"),
                }
            }
            found.push(who);
        }
    }
    found.sort();
    let all = ["clay-golem Slam", "death-dog Bite", "mummy Rotting Fist", "mummy-lord Rotting Fist", "otyugh Bite", "specter Life Drain", "succubus Draining Kiss"];
    let more = ["vampire Bite (Bat or Vampire Form Only)", "vampire-bat Bite (Bat or Vampire Form Only)", "vampire-spawn Bite", "wight Life Drain", "wraith Life Drain"];
    assert_eq!(found, all.iter().chain(&more).copied().collect::<Vec<_>>());
    let mut spells: Vec<&str> = b.db.spells.iter().filter(|d| says(&d.description)).map(|d| d.id.as_str()).collect();
    spells.sort_unstable();
    assert_eq!(spells, ["aura-of-life", "greater-restoration", "harm"]);
    let has = |id: &str, f: fn(&SpellPart) -> bool| b.db.spell(id).unwrap().parts.iter().any(f);
    assert!(has("harm", |p| matches!(p, SpellPart::LowerMaxHp { loss } if loss.by_damage && loss.least == 1 && !loss.on_save)));
    assert!(has("greater-restoration", |p| matches!(p, SpellPart::Cure { max_hp: true, .. })) && has("aura-of-life", |p| matches!(p, SpellPart::Buff { buff: Buff::MaxHpKept, .. })));
}

/// What a save action's text asks of its target ("one creature … that is willing or that has the Grappled, Incapacitated, or
/// Restrained condition", "one creature Charmed by the succubus") its field *Only on a target that is* asks too, and who "regains
/// Hit Points equal to that amount" does. A succubus can charm whom she kisses.
#[test]
fn a_bite_and_a_kiss_ask_what_their_texts_do() {
    use rustpg_engine::srd::{DamageType, TargetState};
    let b = starter();
    let mut found = Vec::new();
    for c in &b.db.characters {
        let Some(s) = &c.stats else { continue };
        for f in &s.features {
            let name = f.name.split(" (").next().unwrap();
            let t = &f.text;
            // (What the action asks, before what it does; a vampire's Charm makes its target willing.)
            let asks = t.split("Failure:").next().unwrap();
            let mut want = Vec::new();
            if asks.contains("that is willing or that has the ") {
                want.push(TargetState::Willing);
                let list = asks.split("that has the ").nth(1).unwrap();
                want.extend([("Grappled", TargetState::Grappled), ("Incapacitated", TargetState::Incapacitated), ("Restrained", TargetState::Restrained)].iter().filter(|x| list.contains(x.0)).map(|x| x.1));
                if s.features.iter().any(|x| x.text.contains("The Charmed target is a willing recipient of the vampire's Bite")) {
                    want.push(TargetState::CharmedByIt);
                }
            }
            if asks.contains("creature Charmed by the ") {
                want.push(TargetState::CharmedByIt);
            }
            if asks.contains("that isn't currently affected by this") {
                want.push(TargetState::Unaffected);
            }
            if asks.contains("each creature in a 60-foot Cone that can see the ") {
                want.push(TargetState::SeesIt);
            }
            if asks.contains("one Frightened creature") {
                want.push(TargetState::Frightened);
            }
            let action = s.actions.iter().find(|a| a.name == name);
            let has: Vec<TargetState> = action.map(|a| a.only_on.iter().copied().filter(|x| *x != TargetState::GrappledByIt).collect()).unwrap_or_default();
            let who = format!("{} {name}", c.id);
            assert!(want.len() == has.len() && want.iter().all(|x| has.contains(x)), "{who}: {has:?}, {t}");
            // (`the Necrotic damage taken, and the vampire regains Hit Points equal to that amount`.)
            let back = t.contains("regains Hit Points equal to that amount").then(|| t.split("equal to the ").nth(1).and_then(|x| x.split(' ').next()).and_then(DamageType::parse).unwrap());
            assert_eq!(action.map(|a| a.drains.clone()).unwrap_or_default(), back.into_iter().collect::<Vec<_>>(), "{who}: {t}");
            if want.iter().any(|x| !matches!(x, TargetState::Unaffected | TargetState::SeesIt)) {
                found.push(who);
            }
        }
    }
    found.sort();
    assert_eq!(found, ["sea-hag Death Glare", "succubus Draining Kiss", "vampire Bite", "vampire-bat Bite", "vampire-spawn Bite"]);
    let she = b.db.character("succubus").unwrap().stats.as_ref().unwrap().spellcasting.as_ref().unwrap();
    let charm = she.spells.iter().find(|x| x.spell == "dominate-person").expect("her Charm");
    assert_eq!((charm.level, charm.innate, charm.per_day, she.dc), (8, true, 0, 15));
}

/// What a Multiattack's text names, its fields hold (SRD 5.2.1, *Multiattack*): as many attacks as the text says, every attack, save
/// action and spell it names in a part and nothing else, a spell at the level it says; without parts the text says no more than
/// how many attacks, of any of the block's. The built-in templates too.
#[test]
fn a_multiattacks_text_and_its_parts_agree() {
    use rustpg_engine::srd::statblock::{multi_attacks_left, npc_templates};
    use rustpg_engine::srd::StatBlock;
    // (Named in the text, but nothing the game has: told in the manual's chapter on the rules.)
    const NOT_BUILT: &[(&str, &[&str])] = &[];
    let b = starter();
    let number = |w: &str| ["one", "two", "three", "four", "five", "six"].iter().position(|x| *x == w).map(|k| k as u32 + 1);
    // The attacks the text counts, of the way with the most ("… or it makes three Poison Ray attacks").
    let counted = |t: &str| -> u32 {
        // (A roper's two Tentacles, its Reel between, and two Bites.)
        let first = t.split(" It can replace ").next().unwrap().replace(", uses Reel, and makes", " and");
        first.split(", or it makes ").map(|way| {
            let words: Vec<&str> = way.split(" uses ").next().unwrap().split([' ', ',', '.']).filter(|w| !w.is_empty()).collect();
            words.iter().filter_map(|w| number(w)).sum()
        }).max().unwrap_or(0)
    };
    let mut wrong: Vec<String> = Vec::new();
    let mut unbuilt: Vec<(String, Vec<String>)> = Vec::new();
    let mut with_actions = 0;
    let mut check = |id: &str, s: &StatBlock| {
        let Some(f) = s.features.iter().find(|f| f.name.starts_with("Multiattack")) else { return };
        // (As many as half the slot's level: `SummonScale`; as many as heads, and a hydra has five.)
        let t = f.text.replace("as many Bite attacks as it has heads", "five Bite attacks").replace(", or it makes three Slam attacks if it used Hasten this turn", "");
        let scaled = t.contains("spell's level");
        let mut say = |what: String| wrong.push(format!("{id}: {what} | {t}"));
        let parts = &s.multiattack_of;
        // (The names a text can mean, in capitals: "Bite", "Paralyzing Breath", a spell's own.)
        let names = |n: &str| t.match_indices(n).any(|(i, _)| !t[..i].ends_with(|c: char| c.is_alphanumeric()) && !t[i + n.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-'));
        let spells: Vec<&str> = s.spellcasting.iter().flat_map(|c| &c.spells).map(|x| x.spell.as_str()).collect();
        let spell_name = |id: &str| b.db.spell(id).map(|d| d.name.clone()).unwrap_or_default();
        if !scaled && counted(&t) != s.multiattack.max(1) {
            say(format!("{} attacks, the text {}", s.multiattack, counted(&t)));
        }
        if !parts.is_empty() && multi_attacks_left(parts) != s.multiattack.max(1) {
            say(format!("{} attacks, its parts {}", s.multiattack, multi_attacks_left(parts)));
        }
        for p in parts {
            for a in &p.attacks {
                if !names(a) || !s.attacks.iter().any(|x| x.name == *a) {
                    say(format!("the attack {a}"));
                }
            }
            for a in &p.actions {
                // (A sphinx's three Roars are its Roar.)
                let said = names(a) || (a.ends_with(" Roar") && names("uses Roar"));
                if !said || !s.actions.iter().any(|x| x.name == *a && !x.legendary_only && !x.bonus) {
                    say(format!("the action {a}"));
                }
            }
            for x in &p.spells {
                // (*Spellcasting* without a name: any of them; a succubus's Charm is Dominate Person.)
                let said = names(&spell_name(x)) || (names("Spellcasting") && !t.contains("Spellcasting to cast")) || (x == "dominate-person" && names("Charm"));
                if !said || !spells.contains(&x.as_str()) {
                    say(format!("the spell {x}"));
                }
            }
        }
        // Everything named is in a part (or, without parts, any attack counts).
        let in_parts = |n: &str| parts.iter().any(|p| p.attacks.iter().chain(&p.actions).any(|x| x == n));
        for a in &s.attacks {
            if if parts.is_empty() { !scaled && !names(&a.name) } else { names(&a.name) != in_parts(&a.name) } {
                say(format!("{} named {}, in a part {}", a.name, names(&a.name), in_parts(&a.name)));
            }
        }
        for a in s.actions.iter().filter(|a| !a.legendary_only && !a.bonus) {
            if names(&a.name) != in_parts(&a.name) && !(a.name.ends_with(" Roar") && names("uses Roar")) {
                say(format!("{} named {}, in a part {}", a.name, names(&a.name), in_parts(&a.name)));
            }
            // (With an action of its own to keep apart from its attacks: parts.)
            if parts.is_empty() {
                say(format!("no parts, but the action {}", a.name));
            }
        }
        if t.contains("Spellcasting") && !parts.iter().any(|p| !p.spells.is_empty()) {
            say("no spell".into());
        }
        for x in s.spellcasting.iter().flat_map(|c| &c.spells) {
            if let Some(l) = t.split_once(&format!("{} (level ", spell_name(&x.spell))).and_then(|(_, r)| r.chars().next()?.to_digit(10)) {
                if l != x.level {
                    say(format!("{} at level {}", x.spell, x.level));
                }
            }
        }
        // What the text names and the block hasn't: the capitalised words before "attack" and after "use of" / "uses".
        let own: Vec<String> = s.attacks.iter().map(|a| a.name.clone()).chain(s.actions.iter().map(|a| a.name.clone())).chain(spells.iter().map(|x| spell_name(x))).collect();
        let mut rest = t.clone();
        let mut known: Vec<&String> = own.iter().collect();
        known.sort_by_key(|n| std::cmp::Reverse(n.len()));
        for n in known {
            rest = rest.replace(n.as_str(), "");
        }
        let words: Vec<String> = rest.split(|c: char| !c.is_alphanumeric() && c != ' ' && c != '-').flat_map(|piece| {
            let mut out: Vec<String> = Vec::new();
            for w in piece.split(' ') {
                match (w.starts_with(|c: char| c.is_uppercase()), out.last_mut()) {
                    (true, Some(l)) if !l.is_empty() => l.push_str(&format!(" {w}")),
                    (true, _) => out.push(w.to_string()),
                    (false, _) => out.push(String::new()),
                }
            }
            out.into_iter().filter(|x| !x.is_empty())
        }).filter(|w| !["The", "It", "A", "B", "Spellcasting", "Roar", "Charm"].contains(&w.as_str())).collect();
        if !words.is_empty() {
            unbuilt.push((id.to_string(), words));
        }
        with_actions += parts.iter().any(|p| !p.actions.is_empty() || !p.spells.is_empty()) as u32;
    };
    for c in b.db.characters.iter().filter(|c| !["werebear", "werebear-bear", "wereboar", "wereboar-boar", "wererat", "wererat-rat", "weretiger", "weretiger-tiger", "werewolf", "werewolf-wolf"].contains(&c.id.as_str())) {
        if let Some(s) = &c.stats {
            check(&c.id, s);
        }
    }
    for t in npc_templates() {
        check(&format!("template {}", t.template), t);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    unbuilt.sort();
    assert_eq!(unbuilt, NOT_BUILT.iter().map(|(id, w)| (id.to_string(), w.iter().map(|x| x.to_string()).collect())).collect::<Vec<_>>());
    assert_eq!(with_actions, 60, "monsters and templates whose Multiattack names an action or a spell");
    // (A lycanthrope's text names both its forms' attacks: each form's parts name its own.)
    let parts = |id: &str| b.db.character(id).unwrap().stats.as_ref().unwrap().multiattack_of.clone();
    for (id, once) in [("werebear-bear", "Bite"), ("wereboar-boar", "Gore"), ("wererat-rat", "Bite"), ("weretiger-tiger", "Bite"), ("werewolf-wolf", "Bite")] {
        assert_eq!(parts(id).iter().filter(|p| p.attacks.iter().any(|a| a == once)).map(|p| p.times).sum::<u32>(), 1, "{id}");
    }
}

/// A *Spellcasting* text and its data agree: every spell it names with a level (`Fireball (level 4 version)`) is in the block at
/// that level, as is every one the block has by the same text without one at its own level. The built-in templates too.
#[test]
fn spellcasting_texts_and_levels_agree() {
    use rustpg_engine::srd::statblock::npc_templates;
    let b = starter();
    let (mut wrong, mut found) = (Vec::new(), 0);
    let blocks = b.db.characters.iter().filter_map(|c| Some((c.id.as_str(), c.stats.as_ref()?))).chain(npc_templates().iter().map(|t| (t.template.as_str(), t)));
    for (id, s) in blocks {
        let Some(cast) = &s.spellcasting else { continue };
        for f in s.features.iter().filter(|f| f.name.starts_with("Spellcasting")) {
            for x in &cast.spells {
                let Some(d) = b.db.spell(&x.spell) else { continue };
                // (A name is whole: Fear is not in Fearful, a list's name ends with a comma, a bracket or a next word in capitals.)
                let Some((_, rest)) = f.text.split_once(&format!(" {}", d.name)) else { continue };
                let told = rest.strip_prefix(" (level ").and_then(|r| r.chars().next()?.to_digit(10));
                found += told.is_some() as u32;
                if x.level != told.unwrap_or(d.level) {
                    wrong.push(format!("{id}: {} at level {}, the text {told:?}", x.spell, x.level));
                }
            }
            // Every one with a level is there, when the game has the spell at all.
            for (i, _) in f.text.match_indices(" (level ") {
                let before = &f.text[..i];
                let d = b.db.spells.iter().filter(|d| before.ends_with(&d.name)).max_by_key(|d| d.name.len());
                if let Some(d) = d.filter(|d| !cast.spells.iter().any(|x| x.spell == d.id)) {
                    wrong.push(format!("{id}: no {}", d.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // (The two wizards of the starter have the mage's block, one spell each at a level of its own.)
    assert_eq!(found, 40, "spells with a level of their own");
}

/// "The dragon can't take this action again until the start of its next turn" is a legendary action's *once*; "from one of two
/// pincers" how many an attack's grapple can hold.
#[test]
fn legendary_actions_and_holds_agree_with_their_texts() {
    let b = starter();
    let (mut once, mut holds) = (0, Vec::new());
    for c in &b.db.characters {
        let Some(s) = &c.stats else { continue };
        for l in &s.legendary {
            let Some(f) = s.features.iter().find(|f| matches!(f.kind, rustpg_engine::srd::statblock::FeatureKind::Legendary) && f.name == l.name) else { continue };
            assert_eq!(f.text.contains("can't take this action again until the start of its next turn"), l.once, "{} {}", c.id, l.name);
            once += l.once as u32;
        }
        for a in &s.attacks {
            let Some(f) = s.features.iter().find(|f| f.name.split(" (").next() == Some(a.name.as_str())) else { continue };
            let n = f.text.split_once("from one of ").and_then(|(_, r)| [("two ", 2), ("four ", 4), ("six ", 6), ("ten ", 10)].iter().find(|x| r.starts_with(x.0)).map(|x| x.1)).unwrap_or(0);
            assert!(a.on_hit.iter().all(|r| r.holds == n || r.condition.is_none()) && (n == 0 || a.on_hit.iter().any(|r| r.holds == n)), "{} {}: {n}", c.id, a.name);
            if n > 0 {
                holds.push(format!("{} {n}", c.id));
            }
        }
    }
    holds.sort();
    assert_eq!(once, 41, "legendary actions taken once a round");
    assert_eq!(holds, ["aboleth 4", "chain-devil 2", "chuul 2", "giant-crab 2", "giant-scorpion 2", "glabrezu 2", "kraken 10", "otyugh 2", "roper 6", "vampire 2", "vampire-spawn 2"]);
}

/// "The dragon uses Spellcasting to cast Mind Spike (level 4 version)": a legendary action of that name casts that spell at that level;
/// "Divine Aid (2/Day). The deva casts Cure Wounds, Lesser Restoration, or Remove Curse": those are the spells marked so, with these uses.
#[test]
fn legendary_spells_and_divine_aid_are_what_their_texts_cast() {
    use rustpg_engine::srd::statblock::{npc_templates, FeatureKind};
    let b = starter();
    let (mut legendary, mut aids) = (0, 0);
    let blocks = b.db.characters.iter().filter_map(|c| Some((c.id.as_str(), c.stats.as_ref()?))).chain(npc_templates().iter().map(|t| (t.template.as_str(), t)));
    for (id, s) in blocks {
        for f in &s.features {
            // (A vampire in mist form takes no action.)
            if f.kind == FeatureKind::Legendary && f.text.contains(" cast") && id != "vampire-mist" {
                let a = s.actions.iter().find(|a| a.name == f.name).unwrap_or_else(|| panic!("{id}: no {}", f.name));
                let d = b.db.spell(&a.spell).unwrap_or_else(|| panic!("{id} {}: no spell", f.name));
                let told = f.text.split_once(&d.name).unwrap_or_else(|| panic!("{id} {}: {}", f.name, f.text)).1;
                let level = told.strip_prefix(" (level ").and_then(|r| r.chars().next()?.to_digit(10)).unwrap_or(d.level);
                assert_eq!((a.spell_level.max(d.level), a.legendary_only, a.on_itself), (level, true, told.starts_with(" on itself")), "{id} {}", f.name);
                assert!(s.legendary_points > 0 && s.legendary.iter().any(|l| l.action == f.name), "{id} {}", f.name);
                let dc = f.text.split_once("spell save DC ").and_then(|(_, r)| r.split(')').next()?.parse().ok()).or(s.spellcasting.as_ref().map(|c| c.dc));
                assert_eq!(Some(a.dc), dc, "{id} {}", f.name);
                legendary += 1;
            }
            if let Some(n) = f.name.strip_prefix("Divine Aid (").and_then(|r| r.chars().next()?.to_digit(10)) {
                let have: Vec<_> = s.spellcasting.iter().flat_map(|c| &c.spells).filter(|x| x.aid).collect();
                let names = f.text.split_once(" casts ").unwrap().1.split(", using").next().unwrap().split(", requiring").next().unwrap();
                let mut told: Vec<&str> = names.split(", ").map(|x| x.trim_start_matches("or ").split(" (").next().unwrap()).collect();
                let mut is: Vec<&str> = have.iter().map(|x| b.db.spell(&x.spell).unwrap().name.as_str()).collect();
                told.sort_unstable();
                is.sort_unstable();
                assert_eq!((is, have.iter().all(|x| x.per_day == n && x.innate)), (told, true), "{id}");
                aids += 1;
            }
        }
    }
    assert_eq!((legendary, aids), (28, 9), "legendary spells, Divine Aids");
}

/// *Using a Higher-Level Spell Slot*: "you can target one additional creature for each spell slot level above …" is a spell's
/// *Targets*, one more a slot level.
#[test]
fn spells_that_take_more_creatures_say_so() {
    use rustpg_engine::skills::SpellPart;
    let b = starter();
    let mut found = Vec::new();
    for d in &b.db.spells {
        let text = d.description.split("Higher-Level Spell Slot").nth(1).unwrap_or("");
        let says = text.contains("one additional creature") || text.contains("one additional Humanoid") || text.contains("one additional Beast");
        let more = d.parts.iter().any(|p| matches!(p, SpellPart::Targets { per_slot, .. } if *per_slot > 0));
        assert!(!says || more, "{}: {text}", d.id);
        if says {
            found.push(d.id.as_str());
        }
    }
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "animal-friendship", "bane", "banishment", "bless", "blindness-deafness", "charm-monster", "charm-person", "command", "enhance-ability", "fly",
            "freedom-of-movement", "gaseous-form", "heroism", "hideous-laughter", "hold-monster", "hold-person", "invisibility", "jump", "longstrider", "spider-climb",
        ]
    );
}

/// A vampire's Charm, in vampire and in bat form, and the spells that charm and dominate, as their texts say.
#[test]
fn charms_end_and_ask_as_their_texts_say() {
    use rustpg_engine::skills::SpellPart;
    let b = starter();
    for id in ["vampire", "vampire-bat"] {
        let s = b.db.character(id).unwrap().stats.as_ref().unwrap();
        let (charm, bite) = (s.actions.iter().find(|a| a.name == "Charm").unwrap(), s.actions.iter().find(|a| a.name == "Bite").unwrap());
        assert_eq!((charm.spell.as_str(), charm.dc, charm.recharge, charm.bonus, charm.rounds, charm.range_ft), ("charm-person", 17, 5, true, 14_400, 30), "{id}");
        assert!(bite.spares_charm, "{id}");
    }
    let mist = b.db.character("vampire-mist").unwrap().stats.as_ref().unwrap();
    assert!(mist.actions.is_empty() && mist.attacks.is_empty(), "mist can't take any actions");
    let mut found = Vec::new();
    for d in &b.db.spells {
        let has = |f: fn(&SpellPart) -> bool| d.parts.iter().any(f);
        let t = &d.description;
        if t.contains("Advantage if you or your allies are fighting it") || t.contains("Advantage on the save if you or your allies are fighting it") {
            assert!(has(|p| matches!(p, SpellPart::Save { fought: true, .. })), "{}: advantage", d.id);
            assert_eq!(has(|p| matches!(p, SpellPart::Ends { hurt: true, by_caster: true, .. })), t.contains("until you or your allies damage it"), "{}: ends", d.id);
            assert_eq!(has(|p| matches!(p, SpellPart::Repeat { hurt: true, no_turns: true, .. })), t.contains("Whenever the target takes damage, it repeats the save"), "{}: saves again", d.id);
            let kind = if t.contains("One Humanoid") { Some("humanoid") } else if t.contains("One Beast") { Some("beast") } else { None };
            assert!(d.allows_type("humanoid") == (kind != Some("beast")) && d.allows_type("beast") == (kind != Some("humanoid")), "{}: whom", d.id);
            found.push(d.id.as_str());
        }
    }
    found.sort_unstable();
    assert_eq!(found, ["charm-monster", "charm-person", "dominate-beast", "dominate-monster", "dominate-person"]);
}

/// The size before `mark` in a text ("a Large or smaller creature": `Large`).
fn size_before(mark: &'static str) -> impl Fn(&str) -> Option<String> {
    move |t| t.split_once(mark).and_then(|(before, _)| before.rsplit(' ').next()).map(str::to_string)
}

#[test]
fn monsters_follow_the_srd() {
    const FORMS: &[&str] = &["vampire-bat", "vampire-mist", "werebear-bear", "wereboar-boar", "wererat-rat", "weretiger-tiger", "werewolf-wolf"];
    const OWN_NUMBERS: &[&str] = &["orc_chief"];
    // The beasts that live only in water are left out of the library for now (the maintainer, 2026-12-17: nothing swims
    // in this engine yet); their stat blocks stay in the rules. When swimming comes, this list empties again.
    const WATER_ONLY: &[&str] = &["octopus", "giant-octopus", "piranha", "swarm-of-piranhas", "seahorse", "giant-seahorse", "reef-shark", "hunter-shark", "giant-shark", "killer-whale"];
    let b = starter();
    let mut wrong = Vec::new();
    for (id, name, size, kind, ac, hit_dice, speeds, scores, cr) in MONSTER_TABLE {
        let with: Vec<&rustpg_engine::defs::CharacterDef> = b.db.characters.iter().filter(|c| c.stats.as_ref().is_some_and(|s| s.template == *id)).collect();
        if WATER_ONLY.contains(id) {
            if !with.is_empty() {
                wrong.push(format!("{id}: a beast that lives only in water is in the library again (take it off WATER_ONLY)"));
            }
            continue;
        }
        if with.is_empty() {
            wrong.push(format!("{id}: no character of the library has its stat block"));
        }
        for c in with {
            let s = c.stats.as_ref().unwrap();
            let mut check = |what: &str, ok: bool| {
                if !ok {
                    wrong.push(format!("{} ({id}): {what}", c.id));
                }
            };
            check("name", s.name == *name);
            check("type", s.creature_type == *kind);
            check("armor class", s.ac == *ac);
            check("scores", s.abilities.0 == *scores);
            if !FORMS.contains(&c.id.as_str()) {
                check("size", format!("{:?}", s.size) == *size);
                check("speeds", [s.speed_ft, s.speeds.fly, s.speeds.swim, s.speeds.climb, s.speeds.burrow] == *speeds);
            }
            if !OWN_NUMBERS.contains(&c.id.as_str()) {
                check("hit dice", s.hit_dice == *hit_dice);
                check("challenge", s.cr == *cr);
            }
        }
    }
    for (_, new) in MONSTERS_RENAMED.iter().chain(MONSTERS_REMOVED).filter(|(_, new)| !WATER_ONLY.contains(new)) {
        assert!(b.db.character(new).is_some(), "{new}, a new id or a replacement, is a character of the library");
    }
    let root = repo().join(rustpg_editor_core::repo_mode::EXAMPLE);
    let example = Project::load(&root).expect("the example loads");
    let gone: Vec<&str> = MONSTERS_RENAMED.iter().chain(MONSTERS_REMOVED).map(|(old, _)| *old).collect();
    let mut example_scripts = Vec::new();
    for f in std::fs::read_dir(root.join("scripts")).unwrap().flatten() {
        example_scripts.push(std::fs::read_to_string(f.path()).unwrap_or_default());
    }
    let places = [("starter library", &b.db, rustpg_engine::project::ProjectConfig::new("starter"), b.scripts.values().cloned().collect::<Vec<_>>()), ("example", &example.db, example.config.clone(), example_scripts)];
    for (place, db, config, scripts) in places {
        for old in &gone {
            if db.character(old).is_some() {
                wrong.push(format!("the {place} still has the character {old}"));
            }
            let (mut db, mut config) = (db.clone(), config.clone());
            let named = rustpg_engine::refactor::rename_in_db(&mut db, &mut config, rustpg_engine::refactor::RefKind::Character, old, "-");
            if named > 0 {
                wrong.push(format!("the {place}'s definitions name {old} {named} time(s)"));
            }
            if scripts.iter().any(|s| s.contains(&format!("\"{old}\""))) {
                wrong.push(format!("a script of the {place} names {old}"));
            }
        }
    }
    for name in example.list_maps() {
        let map = example.load_map(&name).unwrap();
        for old in &gone {
            let named = rustpg_engine::refactor::rename_in_map(&mut map.clone(), rustpg_engine::refactor::RefKind::Character, old, "-");
            if named > 0 {
                wrong.push(format!("the example's map {name} names {old} {named} time(s)"));
            }
        }
    }
    assert!(wrong.is_empty(), "the monsters don't follow the SRD 5.2.1:\n{}", wrong.join("\n"));
}
