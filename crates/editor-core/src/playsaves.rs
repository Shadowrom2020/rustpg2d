//! Where a project file's play-tests keep their save games: `<data>/rustpg/games/<id>/saves` (the log beside them, `photos`
//! next to that folder), never in the project file or its working copy.
//!
//! The id is `ProjectConfig::id`: made when a project file is created or first opened, it lies in the file, so a file that
//! was moved or renamed finds its saves. `belongs-to.ron` in the folder names the file it was last opened as: another file
//! with the same id while that one is still there is a copy of it, which gets an id of its own and starts without
//! saves (the original keeps its own). (A project kept as a folder saves in its own `saves/` and has no id.)
//!
//! What an editor of before 2026-12-24 left in the file or its working copy (`saves/`) is taken over when the project is opened.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result};
use rustpg_engine::pack::{self, SAVES};
use rustpg_engine::project::{self, ProjectConfig};

use crate::files::said_path;
use crate::project_file::canonical;
use crate::words::count_of;

/// The file in a project's folder that names its project file.
const OWNER: &str = "belongs-to.ron";

/// The folder of all projects: `<editor config>/games` when `RUSTPG_EDITOR_CONFIG` is set (scripted runs), else
/// `<data>/rustpg/games`.
fn base() -> PathBuf {
    if let Some(p) = std::env::var_os("RUSTPG_EDITOR_CONFIG") {
        // (Whole: the game is told it, and may run in another folder.)
        let dir = PathBuf::from(p).join("games");
        return std::path::absolute(&dir).unwrap_or(dir);
    }
    rustpg_engine::paths::own_folder(&rustpg_engine::paths::data_base().unwrap_or_else(std::env::temp_dir)).join("games")
}

/// An id for a new project called `name`: its name, readable in the folder's, and what no other project has.
pub fn new_id(name: &str) -> String {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let seed = format!("{name}|{now}|{}|{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
    let slug: String = rustpg_engine::paths::slug(name).chars().take(40).collect();
    format!("{}-{}", slug.trim_end_matches('-'), rustpg_engine::hash::hex(&rustpg_engine::hash::sha256(seed.as_bytes())[..6]))
}

/// Whether `id` can name a folder (a project file may come from anywhere: no `..`, no `/`).
fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The project file the folder of `id` was last opened for.
fn owner(id: &str) -> Option<PathBuf> {
    ron::from_str(&std::fs::read_to_string(base().join(id).join(OWNER)).ok()?).ok()
}

/// The id in the project file at `path`.
fn id_in(path: &Path) -> Option<String> {
    let bytes = pack::Pack::open(path).ok()?.read("project.ron")?.ok()?;
    Some(ron::from_str::<ProjectConfig>(std::str::from_utf8(&bytes).ok()?).ok()?.id)
}

/// `text` (a `project.ron` read as `config`) with the id `id`, everything else as somebody wrote it; `None` when that
/// can't be done in the text.
fn with_id(text: &str, config: &ProjectConfig, id: &str) -> Option<String> {
    let new = if config.id.is_empty() {
        text.replacen('(', &format!("(\n    id: \"{id}\","), 1)
    } else {
        text.replacen(&format!("\"{}\"", config.id), &format!("\"{id}\""), 1)
    };
    let wanted = ProjectConfig { id: id.to_string(), ..config.clone() };
    ron::from_str::<ProjectConfig>(&new).is_ok_and(|c| c == wanted).then_some(new)
}

/// What [`settle`] found and did.
#[derive(Default)]
pub(crate) struct Settled {
    /// The project's id ("" when its `project.ron` can't be read: loading it says why).
    pub id: String,
    /// The working copy was changed (an id written, save games taken out): the project file is to be written again.
    pub changed: bool,
    /// What the creator is told.
    pub said: Option<String>,
}

/// Gives the project of `file`, unpacked in `work`, its folder for save games: finds or makes its id (`known`: the one
/// the working copy's record has), takes over the saves found in the working copy and tells the engine
/// (`project::set_saves_dir`).
pub(crate) fn settle(work: &Path, file: &Path, known: &str) -> Settled {
    let path = work.join("project.ron");
    let Some((text, config)) = std::fs::read_to_string(&path).ok().and_then(|t| ron::from_str::<ProjectConfig>(&t).ok().map(|c| (t, c))) else { return Settled::default() };
    if project::made_before_045(work) {
        return Settled::default();
    }
    let mut said = Vec::new();
    let had = [known, config.id.as_str()].into_iter().find(|id| valid(id)).map(str::to_string);
    let original = had.as_ref().and_then(|id| owner(id).filter(|o| canonical(o) != file && id_in(o).as_ref() == Some(id)));
    let id = had.clone().filter(|_| original.is_none()).unwrap_or_else(|| new_id(&config.name));
    let mut changed = false;
    if id != config.id {
        let written = match with_id(&text, &config, &id) {
            Some(t) => crate::files::write_file(&path, t).map_err(anyhow::Error::from),
            None => project::write_ron(&path, &ProjectConfig { id: id.clone(), ..config }),
        };
        match written {
            Ok(()) => changed = true,
            Err(e) => rustpg_engine::say!(Editor, "the project's id can't be written: {e:#}"),
        }
    }
    let dir = base().join(&id);
    let saves = dir.join(SAVES);
    if let (Some(original), Some(had)) = (&original, &had) {
        // (Said when there are saves the creator may look for.)
        if base().join(had).join(SAVES).is_dir() {
            said.push(format!("This is a copy of {}, which keeps its saved games: play-tests of the copy save in a folder of its own, {}, empty so far", said_path(original), said_path(&saves)));
        }
    }
    if owner(&id).as_deref() != Some(file) {
        if let Err(e) = project::write_ron(&dir.join(OWNER), &file.to_path_buf()) {
            rustpg_engine::say!(Editor, "{e:#}");
        }
    }
    project::set_saves_dir(work, saves.clone());
    let old = work.join(SAVES);
    if old.is_dir() {
        match take_over(&old, &saves).and_then(|t| std::fs::remove_dir_all(&old).with_context(|| format!("removing {}", old.display())).map(|_| t)) {
            Ok(t) => {
                changed = true;
                said.extend(t.said("The project file", &saves));
            }
            // (They stay in the working copy, and are tried again the next time.)
            Err(e) => said.push(format!("The saved games in the project file could not be moved to {}: {e:#}", said_path(&saves))),
        }
    }
    Settled { id, changed, said: (!said.is_empty()).then(|| said.join(". ")) }
}

/// What [`take_over`] did.
#[derive(Default)]
pub(crate) struct Taken {
    /// Save games copied (or there already, the same).
    pub saves: usize,
    /// Those whose name was taken by another: the name, the one they got.
    beside: Vec<(String, String)>,
}

impl Taken {
    /// The line for the creator: `from` ("The project file") held them, `to` has them now. None when there were none.
    pub(crate) fn said(&self, from: &str, to: &Path) -> Option<String> {
        let beside: String = self.beside.iter().map(|(old, new)| format!("; \"{old}\" was there already with other content: this one is \"{new}\"")).collect();
        (self.saves > 0).then(|| format!("{from} held {}: play-tests save in {} now, and a copy of each is there{beside}", count_of(self.saves, "saved game"), said_path(to)))
    }
}

/// Copies the save games in the folder `from` (none there: nothing) into `to`. Nothing there is overwritten: a save whose
/// name another has comes in beside it as `NAME (2)`, its picture with it. The log isn't taken: each start begins it anew.
pub(crate) fn take_over(from: &Path, to: &Path) -> Result<Taken> {
    let mut taken = Taken::default();
    if !from.is_dir() {
        return Ok(taken);
    }
    // (A save and its picture have one name.)
    let mut groups: BTreeMap<String, Vec<(String, Vec<u8>)>> = BTreeMap::new();
    for rel in pack::dir_files(from)?.into_iter().filter(|r| r != rustpg_engine::say::LOG_FILE) {
        let bytes = std::fs::read(from.join(&rel)).with_context(|| format!("reading {}", from.join(&rel).display()))?;
        let (stem, ext) = rel.rsplit_once('.').filter(|(_, e)| !e.contains('/')).map_or((rel.clone(), String::new()), |(s, e)| (s.to_string(), format!(".{e}")));
        groups.entry(stem).or_default().push((ext, bytes));
    }
    for (stem, files) in groups {
        let free = |name: &str| files.iter().all(|(ext, bytes)| std::fs::read(to.join(format!("{name}{ext}"))).map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |there| there == *bytes));
        let name = std::iter::once(stem.clone()).chain((2..1000).map(|n| format!("{stem} ({n})"))).find(|n| free(n)).with_context(|| format!("no free name for {stem} in {}", to.display()))?;
        for (ext, bytes) in &files {
            let dest = to.join(format!("{name}{ext}"));
            crate::files::write_file(&dest, bytes).with_context(|| format!("writing {}", dest.display()))?;
            // (An old save is listed by its file's time.)
            if let Ok(time) = std::fs::metadata(from.join(format!("{stem}{ext}"))).and_then(|m| m.modified()) {
                let _ = std::fs::File::options().write(true).open(&dest).and_then(|f| f.set_modified(time));
            }
        }
        if files.iter().any(|(ext, _)| ext == ".ron") {
            taken.saves += 1;
            if name != stem {
                taken.beside.push((stem, name));
            }
        }
    }
    Ok(taken)
}

/// Lets go of the folder made for the project in `work` when `file` was opened, if nothing was saved in it.
pub(crate) fn forget(work: &Path, file: &Path) {
    let Some(config) = std::fs::read_to_string(work.join("project.ron")).ok().and_then(|t| ron::from_str::<ProjectConfig>(&t).ok()) else { return };
    let dir = base().join(&config.id);
    if valid(&config.id) && !dir.join(SAVES).exists() && owner(&config.id).as_deref() == Some(file) {
        let _ = std::fs::remove_file(dir.join(OWNER));
        // (Only when it is empty.)
        let _ = std::fs::remove_dir(dir);
    }
}

impl crate::workspace::Workspace {
    /// The folder the play-tests of a project file save in (`None` for a project kept as a folder: its own `saves/`).
    pub fn play_saves(&self) -> Option<PathBuf> {
        self.project_file.as_ref().map(|_| self.project.saves_dir())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;
    use crate::workspace::Workspace;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustpg_playsaves_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn open(file: &Path) -> Workspace {
        Workspace::open_path(file.to_path_buf(), crate::Gpu::No).unwrap()
    }

    /// A save as the game writes it, in the folder the game is given.
    fn save(ws: &Workspace, slot: &str, text: &str) {
        rustpg_engine::sys::write(&ws.project.saves_dir().join(format!("{slot}.ron")), text.as_bytes()).unwrap();
    }

    fn saved(ws: &Workspace, slot: &str) -> Option<String> {
        std::fs::read_to_string(ws.project.saves_dir().join(format!("{slot}.ron"))).ok()
    }

    fn entries(file: &Path) -> Vec<String> {
        pack::read_all(&std::fs::read(file).unwrap()).unwrap().into_iter().map(|(p, _)| p).collect()
    }

    /// A project file with a `saves/` in it, as an editor of before wrote it (no id).
    fn old_file(base: &Path, name: &str) -> PathBuf {
        let folder = base.join("old folder");
        let _ = std::fs::remove_dir_all(&folder);
        crate::files::create_project(&folder).unwrap();
        let mut files = pack::read_dir_files(&folder).unwrap();
        files.push(("saves/log.txt".into(), b"a log".to_vec()));
        files.push(("saves/quick.png".into(), b"its picture".to_vec()));
        files.push(("saves/quick.ron".into(), b"from the file".to_vec()));
        let file = base.join(name);
        std::fs::write(&file, pack::write(&files).unwrap()).unwrap();
        canonical(&file)
    }

    #[test]
    fn play_tests_save_outside_the_project_file_and_two_projects_never_share() {
        let base = scratch("two");
        let a = crate::files::create_project_file(&base.join("Glen")).unwrap();
        let b = crate::files::create_project_file(&base.join("other/Glen")).unwrap();
        let (mut one, two) = (open(&a), open(&b));
        let dir = one.play_saves().unwrap();
        assert!(dir.starts_with(super::base()) && dir.ends_with(SAVES) && !dir.starts_with(&one.project.root), "{dir:?}");
        assert_ne!(one.play_saves(), two.play_saves(), "of the same name, but two");
        assert!(!one.project_file.as_ref().unwrap().changed(), "a new file has its id from the start");
        save(&one, "quick", "one");
        assert_eq!(saved(&two, "quick"), None);
        assert!(!one.project_file.as_ref().unwrap().changed(), "a save doesn't have the file written again");
        // (Even one left in the working copy stays out of the file.)
        std::fs::create_dir_all(one.project.root.join(SAVES)).unwrap();
        std::fs::write(one.project.root.join("saves/quick.ron"), "astray").unwrap();
        std::fs::write(one.project.root.join("scripts/more.rhai"), "fn x() {}").unwrap();
        one.finish_project_file();
        let list = entries(&a);
        assert!(list.iter().any(|p| p == "scripts/more.rhai") && !list.iter().any(|p| p.starts_with("saves")), "{list:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_moved_and_renamed_file_finds_its_saves() {
        let base = scratch("moved");
        let a = crate::files::create_project_file(&base.join("Glen")).unwrap();
        let ws = open(&a);
        save(&ws, "quick", "mine");
        let dir = ws.play_saves();
        drop(ws);
        std::fs::create_dir_all(base.join("elsewhere")).unwrap();
        let moved = base.join("elsewhere/Valley.rpgproject");
        std::fs::rename(&a, &moved).unwrap();
        let ws = open(&moved);
        assert_eq!((ws.play_saves(), saved(&ws, "quick").as_deref()), (dir, Some("mine")));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A copy beside its original is a project of its own: another id and no saves; the original
    /// keeps its own.
    #[test]
    fn a_copy_starts_without_saves_and_the_original_keeps_its_own() {
        let base = scratch("copy");
        let a = crate::files::create_project_file(&base.join("Glen")).unwrap();
        let ws = open(&a);
        save(&ws, "quick", "before");
        drop(ws);
        let b = base.join("Glen 2.rpgproject");
        std::fs::copy(&a, &b).unwrap();
        let mut copy = open(&b);
        assert!(copy.status.0.contains("a copy of") && copy.status.0.contains("empty so far"), "{}", copy.status.0);
        assert!(!copy.play_saves().unwrap().exists(), "it starts empty");
        save(&copy, "quick", "the copy's");
        let (dir, id) = (copy.play_saves(), copy.project.config.id.clone());
        copy.finish_project_file();
        drop(copy);
        let ws = open(&a);
        assert_eq!(saved(&ws, "quick").as_deref(), Some("before"));
        assert_ne!((ws.play_saves(), &ws.project.config.id), (dir.clone(), &id));
        assert_eq!((id_in(&a), id_in(&b)), (Some(ws.project.config.id.clone()), Some(id)));
        // Opened again it is no copy any more.
        let again = open(&b);
        assert_eq!((again.play_saves(), saved(&again, "quick").as_deref()), (dir, Some("the copy's")));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The copy's id reaches its file also when `project.ron` keeps its size and time with the new id in it (written in the
    /// same step of the file system's clock as it was unpacked: seen on CI).
    #[test]
    fn a_copys_id_reaches_its_file_whatever_the_clock_says() {
        let base = scratch("clock");
        let a = crate::files::create_project_file(&base.join("Glen")).unwrap();
        drop(ProjectFile::open(&a).unwrap());
        let b = canonical(&base).join("Glen 2.rpgproject");
        std::fs::copy(&a, &b).unwrap();
        let ron = ProjectFile::unpack_with_saves(&b).join("project.ron");
        let before = std::fs::metadata(&ron).unwrap();
        let mut pf = ProjectFile::open(&b).unwrap();
        std::fs::File::options().write(true).open(&ron).unwrap().set_modified(before.modified().unwrap()).unwrap();
        assert_eq!(std::fs::metadata(&ron).unwrap().len(), before.len(), "one id is as long as another");
        assert!(pf.changed());
        pf.sync_now().unwrap();
        let id = id_in(&b).unwrap();
        assert!(valid(&id) && Some(&id) != id_in(&a).as_ref(), "{id}");
        assert!(std::fs::read_to_string(&ron).unwrap().contains(&format!("\"{id}\"")) && !pf.changed());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_saves_in_an_old_file_are_taken_over_once() {
        let base = scratch("old");
        let file = old_file(&base, "Old.rpgproject");
        let mut ws = open(&file);
        assert!(ws.status.0.starts_with("The project file held 1 saved game: play-tests save in "), "{}", ws.status.0);
        assert_eq!(saved(&ws, "quick").as_deref(), Some("from the file"));
        let dir = ws.play_saves().unwrap();
        assert!(dir.join("quick.png").is_file() && !dir.join("log.txt").exists());
        assert!(!ws.project.root.join(SAVES).exists(), "gone from the working copy");
        ws.finish_project_file();
        assert!(!entries(&file).iter().any(|p| p.starts_with("saves")), "and from the file");
        // Played on; the next time nothing is taken over or said.
        save(&ws, "quick", "later");
        drop(ws);
        let ws = open(&file);
        assert_eq!((ws.play_saves(), saved(&ws, "quick").as_deref()), (Some(dir.clone()), Some("later")));
        assert!(!ws.status.0.contains("saved game"), "{}", ws.status.0);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The working copy an older editor left, with a save made after it last wrote the file.
    #[test]
    fn the_saves_in_an_old_working_copy_are_taken_over() {
        let base = scratch("oldwork");
        let file = old_file(&base, "Old.rpgproject");
        // (As the older editor left it: unpacked, its record of all files.)
        let work = ProjectFile::unpack_with_saves(&file);
        let ws = open(&file);
        assert!(!ws.status.0.contains("Recovered"), "nothing was changed: {}", ws.status.0);
        assert_eq!((ws.project.root.clone(), saved(&ws, "quick").as_deref()), (work, Some("from the file")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn nothing_there_is_overwritten() {
        let base = scratch("names");
        let (from, to) = (base.join("from"), base.join("to"));
        for (dir, name, text) in [(&from, "quick.ron", "new"), (&from, "quick.png", "new picture"), (&from, "same.ron", "same"), (&to, "quick.ron", "there"), (&to, "same.ron", "same")] {
            rustpg_engine::sys::write(&dir.join(name), text.as_bytes()).unwrap();
        }
        for _ in 0..2 {
            // (Twice: what is there already isn't copied again.)
            let t = take_over(&from, &to).unwrap();
            assert_eq!((t.saves, t.beside.clone()), (2, vec![("quick".to_string(), "quick (2)".to_string())]));
            assert!(t.said("The folder", &to).unwrap().ends_with("\"quick\" was there already with other content: this one is \"quick (2)\""));
        }
        let read = |n: &str| std::fs::read_to_string(to.join(n)).unwrap();
        assert_eq!((read("quick.ron"), read("quick (2).ron"), read("quick (2).png")), ("there".into(), "new".into(), "new picture".into()));
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 4);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A folder turned into a project file: its saves come along, the folder stays as it is.
    #[test]
    fn a_converted_folder_brings_its_saves() {
        if crate::project_file::folders_allowed() {
            return;
        }
        let base = scratch("folder");
        let folder = base.join("Glen");
        crate::files::create_project(&folder).unwrap();
        rustpg_engine::sys::write(&folder.join("saves/quick.ron"), b"the folder's").unwrap();
        let ws = open(&folder);
        assert!(ws.status.0.contains("held 1 saved game"), "{}", ws.status.0);
        assert_eq!(saved(&ws, "quick").as_deref(), Some("the folder's"));
        assert!(folder.join("saves/quick.ron").is_file());
        assert!(!entries(&crate::project_file::converted_name(&folder)).iter().any(|p| p.starts_with("saves")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_id_is_put_into_the_text_and_never_leads_out() {
        let config = ProjectConfig::new("Glen");
        let text = format!("// (mine)\n{}", project::ron_text(&config).unwrap());
        // (A bracket in a comment before it: written anew instead.)
        assert_eq!(with_id(&text, &config, "glen-1"), None);
        let text = project::ron_text(&config).unwrap();
        let one = with_id(&text, &config, "glen-1").unwrap();
        assert!(one.contains("id: \"glen-1\"") && one.len() > text.len());
        let config = ProjectConfig { id: "glen-1".into(), ..config };
        assert!(with_id(&one, &config, "glen-2").unwrap().contains("id: \"glen-2\""));
        assert!(valid(&new_id("Ünïcode -- Quest!")) && valid(&new_id("")) && valid(&new_id(&"long ".repeat(50))));
        assert_ne!(new_id("a"), new_id("a"));
        assert!(!valid("") && !valid("../x") && !valid("a/b") && !valid("a b") && !valid("C:"));
    }
}
