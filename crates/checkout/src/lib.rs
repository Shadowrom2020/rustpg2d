//! A checkout of R(ust)PG made whole. The example project uses thousands of the starter library's models, pictures and
//! sounds, byte for byte. Git keeps them once, in `assets/starter_library/`; the example has a list of them
//! ([`LIST`]), and [`fill`] puts them in place: hard links, or copies where the file system has no links.
//!
//! The list is the example's `.gitignore`: a path a line (`/models/anvil_3d.glb`), sorted, so one file says both what is
//! filled in and what git must not take. Never on it are text files (definitions, scripts, translations): they are edited in
//! place, and an editor that writes into a linked file would change the library's too. (The game's and the editor's writers
//! put a new file in the old one's place, which leaves the library's alone.)
//!
//! What [`fill`] put there is noted in [`RECORD`] (git-ignored): a file still as it was put follows the library when that
//! changes (a `git pull`); one somebody changed is left alone and named.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

/// The example project, relative to the repository's root.
pub const EXAMPLE: &str = "example_project";
/// The starter library, relative to the repository's root.
pub const STARTER: &str = "assets/starter_library";
/// The list of the starter library's files the example uses, in the example's folder.
pub const LIST: &str = ".gitignore";
/// What was filled in (size, time and path of each file), in the repository's root.
pub const RECORD: &str = ".example_filled";

/// The list's first line, which tells it from any other `.gitignore`.
const MARK: &str = "# Filled in from assets/starter_library";
/// What the list says about itself.
const HEAD: &str = "# Filled in from assets/starter_library (`cargo xtask fill-example`; the game, the editor, the tests and the\n\
# scripts do it by themselves). The files below are the library's, byte for byte, and are not kept in git here. Written by\n\
# `cargo xtask fill-example --list`; a line taken out takes its file out of the example. (crates/checkout)\n";
/// Files that stay the example's own even when the library has the same: text, edited in place.
const TEXT: &[&str] = &["ron", "rhai", "txt", "md", "json", "toml"];

/// What [`fill`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filled {
    /// Files on the list.
    pub listed: usize,
    /// Files put in place, new or again because the library's changed.
    pub placed: usize,
    /// Files taken out: filled in before and no longer on the list.
    pub removed: usize,
    /// Files that were changed in the example since: left alone.
    pub differ: Vec<String>,
    /// Files on the list that the library doesn't have.
    pub missing: Vec<String>,
}

impl Filled {
    /// What somebody has to do something about, a sentence each.
    pub fn problems(&self) -> Vec<String> {
        let differ = self.differ.iter().map(|f| {
            format!("{EXAMPLE}/{f} is not the starter library's any more: send it there (library_send with replace), or run `cargo xtask fill-example --list` and add it to git; delete it to get the library's back")
        });
        let missing = self.missing.iter().map(|f| {
            format!("{EXAMPLE}/{LIST} lists {f}, which {STARTER} doesn't have: bring it back there, or run `cargo xtask fill-example --list`")
        });
        differ.chain(missing).collect()
    }

    /// What was done, in a sentence.
    pub fn said(&self) -> String {
        format!("{EXAMPLE}: {} files of the starter library, {} put in place, {} taken out", self.listed, self.placed, self.removed)
    }
}

/// The checkout whose example project `dir` is; None for every other project (also a copy of the example elsewhere).
pub fn of_example(dir: &Path) -> Option<PathBuf> {
    if !std::fs::read_to_string(dir.join(LIST)).ok()?.starts_with(MARK) {
        return None;
    }
    let dir = dir.canonicalize().ok()?;
    let repo = dir.parent()?;
    (dir.file_name()? == EXAMPLE && repo.join("Cargo.toml").is_file() && repo.join(STARTER).join("project.ron").is_file()).then(|| repo.to_path_buf())
}

/// For the programs that open a project folder: fills it when it is a checkout's example, and prints what was done and
/// what is wrong. Nothing happens, and nothing is said, for any other project.
pub fn fill_opened(dir: &Path, who: &str) {
    let Some(repo) = of_example(dir) else { return };
    match fill(&repo) {
        Ok(f) => {
            if f.placed + f.removed > 0 {
                println!("[{who}] {}", f.said());
            }
            for p in f.problems() {
                eprintln!("[{who}] {p}");
            }
        }
        Err(e) => eprintln!("[{who}] {EXAMPLE} was not filled from the starter library: {e}"),
    }
}

/// The paths on the example's list, as they stand there.
pub fn listed(repo: &Path) -> io::Result<Vec<String>> {
    let path = repo.join(EXAMPLE).join(LIST);
    let text = std::fs::read_to_string(&path).map_err(|e| said(&path, e))?;
    Ok(text.lines().filter_map(|l| l.trim_end().strip_prefix('/')).map(str::to_string).collect())
}

/// Puts the starter library's files on the example's list in place, where they are missing or were filled in from an older
/// library. Files somebody changed stay as they are (`Filled::differ`). A look at each file's size and time when everything
/// is there. Several programs may do it at once.
pub fn fill(repo: &Path) -> io::Result<Filled> {
    // (The names of the files being written are a program's own, not a thread's.)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (example, library) = (repo.join(EXAMPLE), repo.join(STARTER));
    let list = listed(repo)?;
    let old = read_record(repo);
    let mut record = BTreeMap::new();
    let mut out = Filled { listed: list.len(), ..Default::default() };
    for rel in &list {
        let (from, to) = (library.join(rel), example.join(rel));
        let Some(theirs) = stamp(&from) else {
            out.missing.push(rel.clone());
            continue;
        };
        // (A link has the library file's own time, a copy was given it.)
        let ours = stamp(&to);
        if ours != Some(theirs) {
            let untouched = ours.is_none() || old.get(rel) == ours.as_ref();
            if !untouched && std::fs::read(&from)? != std::fs::read(&to)? {
                out.differ.push(rel.clone());
                continue;
            }
            place(&from, &to).map_err(|e| said(&to, e))?;
            out.placed += 1;
        }
        record.insert(rel.clone(), theirs);
    }
    let on_list: BTreeSet<&String> = list.iter().collect();
    for (rel, was) in old.iter().filter(|(rel, _)| !on_list.contains(rel)) {
        let path = example.join(rel);
        if stamp(&path).as_ref() == Some(was) {
            std::fs::remove_file(&path).map_err(|e| said(&path, e))?;
            out.removed += 1;
        }
    }
    if record != old {
        write_record(repo, &record)?;
    }
    Ok(out)
}

/// What the list should be for the example as it is on the disk: its files, but text, that the library has at the same path
/// with the same bytes.
pub fn shared(repo: &Path) -> io::Result<Vec<String>> {
    let (example, library) = (repo.join(EXAMPLE), repo.join(STARTER));
    let mut found = Vec::new();
    let mut dirs = vec![(example, String::new())];
    while let Some((dir, at)) = dirs.pop() {
        for e in std::fs::read_dir(&dir).map_err(|e| said(&dir, e))? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            // (The creator's saves and backups, and hidden files, are nobody's assets.)
            if name.starts_with('.') || (at.is_empty() && (name.starts_with("saves") || name == "editor")) {
                continue;
            }
            let rel = format!("{at}{name}");
            if e.file_type()?.is_dir() {
                dirs.push((e.path(), format!("{rel}/")));
            } else if may_be_listed(&rel) && same_bytes(&e.path(), &library.join(&rel))? {
                found.push(rel);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Writes the list as [`shared`] finds it: what the example changed leaves it, what the library got joins it. Returns the
/// paths that joined and those that left. The example is filled first, so a file that is merely missing stays listed.
pub fn update_list(repo: &Path) -> io::Result<(Vec<String>, Vec<String>)> {
    fill(repo)?;
    let (before, now) = (listed(repo)?, shared(repo)?);
    let joined = now.iter().filter(|r| !before.contains(r)).cloned().collect();
    let left = before.iter().filter(|r| !now.contains(r)).cloned().collect();
    let text = HEAD.to_string() + &now.iter().map(|r| format!("/{r}\n")).collect::<String>();
    write_whole(&repo.join(EXAMPLE).join(LIST), &text)?;
    // (What left the list is the example's own now: `fill` must not take it for a leftover.)
    let mut record = read_record(repo);
    record.retain(|r, _| now.contains(r));
    write_record(repo, &record)?;
    fill(repo)?;
    Ok((joined, left))
}

/// Whether a file of the example may be on the list: no text, and no name a `.gitignore` reads as a pattern.
fn may_be_listed(rel: &str) -> bool {
    let ext = rel.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |(_, e)| e.to_lowercase());
    !TEXT.contains(&ext.as_str()) && !rel.contains(['*', '?', '[', ']', '\\']) && rel.trim_end() == rel
}

fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return Ok(false) };
    Ok(x.is_file() && y.is_file() && x.len() == y.len() && std::fs::read(a)? == std::fs::read(b)?)
}

/// A file's size and time (nanoseconds since 1970); None when there is no such file.
fn stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some((m.len(), m.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())))
}

/// `to` made the same file as `from`: a hard link, else a copy with its time. A file that is there is replaced, never written
/// into (it may be a link itself).
fn place(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let beside = to.with_file_name(format!(".{name}.filling-{}", std::process::id()));
    let _ = std::fs::remove_file(&beside);
    let made = std::fs::hard_link(from, &beside).or_else(|_| copy(from, &beside)).and_then(|_| std::fs::rename(&beside, to));
    // (Also after a rename that went well: one of two links to the same file does nothing and leaves both.)
    let _ = std::fs::remove_file(&beside);
    made
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::copy(from, to)?;
    let time = std::fs::metadata(from)?.modified()?;
    std::fs::File::options().write(true).open(to)?.set_modified(time)
}

/// The record: `SIZE TIME PATH` a line.
fn read_record(repo: &Path) -> BTreeMap<String, (u64, u128)> {
    let line = |l: &str| {
        let mut p = l.splitn(3, ' ');
        let (size, time) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        Some((p.next()?.to_string(), (size, time)))
    };
    std::fs::read_to_string(repo.join(RECORD)).unwrap_or_default().lines().filter_map(line).collect()
}

fn write_record(repo: &Path, record: &BTreeMap<String, (u64, u128)>) -> io::Result<()> {
    write_whole(&repo.join(RECORD), &record.iter().map(|(rel, (size, time))| format!("{size} {time} {rel}\n")).collect::<String>())
}

fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let beside = path.with_file_name(format!("{}.writing-{}", path.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    std::fs::write(&beside, text).and_then(|_| std::fs::rename(&beside, path)).map_err(|e| said(path, e))
}

fn said(path: &Path, e: io::Error) -> io::Error {
    io::Error::new(e.kind(), format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small checkout: two models and a picture in the library, the models on the example's list.
    fn checkout(name: &str) -> PathBuf {
        // (Named as `rustpg_engine::paths::test_scratch` names them, which this crate can't ask: what a
        // stopped run leaves is swept by the next test binary that knows the engine.)
        let repo = std::env::temp_dir().join(format!("rustpg-under-test-{}/scratch/checkout-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        for d in ["models", "defs"] {
            std::fs::create_dir_all(repo.join(STARTER).join(d)).unwrap();
        }
        std::fs::create_dir_all(repo.join(EXAMPLE)).unwrap();
        for (rel, text) in [("models/a.glb", "a one"), ("models/b.glb", "b one"), ("models/c.png", "c one"), ("defs/x.ron", "[]"), ("project.ron", "()")] {
            std::fs::write(repo.join(STARTER).join(rel), text).unwrap();
        }
        std::fs::write(repo.join("Cargo.toml"), "").unwrap();
        std::fs::write(repo.join(EXAMPLE).join("project.ron"), "()").unwrap();
        std::fs::write(repo.join(EXAMPLE).join(LIST), format!("{HEAD}/models/a.glb\n/models/b.glb\n")).unwrap();
        repo
    }

    fn read(repo: &Path, rel: &str) -> String {
        std::fs::read_to_string(repo.join(rel)).unwrap_or_else(|_| "none".into())
    }

    /// A new file in the old one's place, as git and the editor write.
    fn replace(path: &Path, text: &str) {
        let beside = path.with_extension("new");
        std::fs::write(&beside, text).unwrap();
        std::fs::File::options().write(true).open(&beside).unwrap().set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000)).unwrap();
        std::fs::rename(&beside, path).unwrap();
    }

    #[test]
    fn missing_files_are_filled_and_follow_the_library() {
        let repo = checkout("fill");
        assert_eq!(fill(&repo).unwrap(), Filled { listed: 2, placed: 2, ..Default::default() });
        assert_eq!((read(&repo, "example_project/models/a.glb"), read(&repo, "example_project/models/c.png")), ("a one".into(), "none".into()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let ino = |rel: &str| std::fs::metadata(repo.join(rel)).unwrap().ino();
            assert_eq!(ino("example_project/models/a.glb"), ino("assets/starter_library/models/a.glb"), "a link, no second file");
        }
        assert_eq!(fill(&repo).unwrap(), Filled { listed: 2, ..Default::default() }, "nothing left to do");
        // The library's file is another one after a pull: the example follows.
        replace(&repo.join(STARTER).join("models/a.glb"), "a two");
        assert_eq!(fill(&repo).unwrap().placed, 1);
        assert_eq!(read(&repo, "example_project/models/a.glb"), "a two");
        // Off the list: out of the example.
        std::fs::write(repo.join(EXAMPLE).join(LIST), format!("{HEAD}/models/b.glb\n")).unwrap();
        assert_eq!(fill(&repo).unwrap(), Filled { listed: 1, removed: 1, ..Default::default() });
        assert_eq!((read(&repo, "example_project/models/a.glb"), read(&repo, "assets/starter_library/models/a.glb")), ("none".into(), "a two".into()));
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_changed_file_is_left_alone_and_named() {
        let repo = checkout("own");
        fill(&repo).unwrap();
        replace(&repo.join(EXAMPLE).join("models/a.glb"), "my own");
        let f = fill(&repo).unwrap();
        assert_eq!((f.placed, f.differ.as_slice()), (0, &["models/a.glb".to_string()][..]));
        assert_eq!(f.problems().len(), 1);
        assert_eq!((read(&repo, "example_project/models/a.glb"), read(&repo, "assets/starter_library/models/a.glb")), ("my own".into(), "a one".into()));
        // Sent to the library: the same again, one file again.
        replace(&repo.join(STARTER).join("models/a.glb"), "my own");
        assert!(fill(&repo).unwrap().differ.is_empty());
        // A listed file the library lost is named too.
        std::fs::remove_file(repo.join(STARTER).join("models/b.glb")).unwrap();
        assert_eq!(fill(&repo).unwrap().missing, ["models/b.glb"]);
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn the_list_is_written_from_what_both_have() {
        let repo = checkout("list");
        fill(&repo).unwrap();
        replace(&repo.join(EXAMPLE).join("models/a.glb"), "my own");
        std::fs::write(repo.join(EXAMPLE).join("models/c.png"), "c one").unwrap();
        std::fs::create_dir_all(repo.join(EXAMPLE).join("defs")).unwrap();
        std::fs::write(repo.join(EXAMPLE).join("defs/x.ron"), "[]").unwrap();
        assert_eq!(update_list(&repo).unwrap(), (vec!["models/c.png".to_string()], vec!["models/a.glb".to_string()]));
        assert_eq!(listed(&repo).unwrap(), ["models/b.glb", "models/c.png"], "text stays the example's own");
        assert_eq!(read(&repo, "example_project/models/a.glb"), "my own");
        assert_eq!(fill(&repo).unwrap(), Filled { listed: 2, ..Default::default() });
        assert_eq!(read(&repo, "example_project/models/a.glb"), "my own", "no leftover to take out");
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn only_a_checkouts_example_is_filled() {
        let repo = checkout("which");
        assert!(of_example(&repo.join(EXAMPLE)).is_some());
        assert_eq!(of_example(&repo.join(STARTER)), None);
        // A copy of the example elsewhere, with its list.
        let copy = repo.join("elsewhere").join(EXAMPLE);
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(repo.join(EXAMPLE).join(LIST), copy.join(LIST)).unwrap();
        assert_eq!(of_example(&copy), None);
        std::fs::remove_dir_all(&repo).unwrap();
    }
}
