//! Projects in one file: `<name>.rpgproject`, in the format of an exported game's `data.pack`
//! (`rustpg_engine::pack`). The editor unpacks a project file into a working copy (a folder
//! under `<data>/rustpg/work`) and everything works on that folder as on a project folder; the
//! project file is written again whenever the working copy changed (checked every two seconds,
//! on a thread; after a save; before the project is closed or the editor quits), atomically.
//!
//! The working copy remembers which state of the project file it came from and what it looked
//! like when it was last packed (`.rpgwork`). Opening a project file reuses a working copy that
//! still belongs to it (fast for big projects, and work after the last pack - a crash - is
//! recovered); a working copy of an older state of the file is set aside, not deleted. If the
//! project file changed elsewhere while it was open, the editor writes its work to a separate
//! copy instead of overwriting it.
//!
//! Save games are no part of it: play-tests save in a folder of the project's own (`playsaves.rs`).
//!
//! Project folders are converted into project files when opened, unless
//! `RUSTPG_FOLDER_PROJECTS=1` (development: the repository's example is a folder).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use anyhow::{bail, Context, Result};
use rustpg_engine::pack;

/// A project file's extension.
pub const EXT: &str = "rpgproject";
/// The working copy's record (hidden: it never goes into the pack).
const RECORD: &str = ".rpgwork";

/// Whether `path` is named like a project file ([`EXT`]).
pub fn has_project_ext(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == EXT)
}
/// Seconds between checks of the working copy.
const CHECK_EVERY: f64 = 2.0;
/// Longer than the steps a file system's clock takes (the kernel's tick, up to 10 ms on Linux and 16 ms on Windows): a
/// file written this long after another gets a later modification time.
const TIME_STEP: std::time::Duration = std::time::Duration::from_millis(20);

/// `path` made absolute with links resolved, as people write it: on Windows without the `\\?\`
/// prefix `canonicalize` adds (`C:\Games\…`, `\\server\share\…`), so it compares with paths built
/// by hand and reads well in the status bar and the recent list. Unchanged when it can't be resolved.
pub fn canonical(path: &Path) -> PathBuf {
    let Ok(c) = path.canonicalize() else { return path.to_path_buf() };
    let s = c.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match s.strip_prefix(r"\\?\") {
        // A drive path (C:\…); other verbatim paths need the prefix.
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => c,
    }
}

/// Whether project folders open as they are (`RUSTPG_FOLDER_PROJECTS=1`), not converted.
pub fn folders_allowed() -> bool {
    std::env::var("RUSTPG_FOLDER_PROJECTS").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Whether `path` is a project file.
pub fn is_project_file(path: &Path) -> bool {
    path.is_file() && pack::is_pack_file(path)
}

/// The project file a folder is converted into: `<folder>.rpgproject` beside it.
pub fn converted_name(dir: &Path) -> PathBuf {
    let name = dir.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
    dir.with_file_name(format!("{name}.{EXT}"))
}

/// Where working copies live: `$RUSTPG_PROJECT_WORK`, else `<editor config>/work` when
/// `RUSTPG_EDITOR_CONFIG` is set (tests), else `<data>/rustpg/work`.
fn work_base() -> PathBuf {
    if let Some(p) = std::env::var_os("RUSTPG_PROJECT_WORK") {
        return PathBuf::from(p);
    }
    if let Some(p) = std::env::var_os("RUSTPG_EDITOR_CONFIG") {
        return PathBuf::from(p).join("work");
    }
    rustpg_engine::paths::own_folder(&rustpg_engine::paths::data_base().unwrap_or_else(std::env::temp_dir)).join("work")
}

/// The working copy of the project file `path`: named after it, plus a hash of its full path.
fn work_dir_for(path: &Path) -> PathBuf {
    let full = if path.exists() { canonical(path) } else { std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()) };
    let hash = rustpg_engine::hash::hex(&rustpg_engine::hash::sha256(full.to_string_lossy().as_bytes())[..8]);
    let stem: String = path.file_stem().map_or("project".into(), |s| s.to_string_lossy().into_owned()).chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    work_base().join(format!("{stem}-{hash}"))
}

/// A file's size and modification time (nanoseconds since 1970); `(0, 0)` if it is missing.
fn file_meta(path: &Path) -> (u64, u64) {
    std::fs::metadata(path).map_or((0, 0), |m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64)))
}

/// A fingerprint of the working copy: its files' paths, sizes and modification times (FNV-1a,
/// stable across builds: it is stored in the record). The save games of a play-test are none of them.
fn tree_stamp(dir: &Path) -> u64 {
    stamp_of(dir, pack::project_files(dir).unwrap_or_default())
}

/// [`tree_stamp`] to be kept as what the project file holds: any file written after it makes another one. A file written
/// again with as many bytes within the same step of the file system's clock keeps its size and time, so a file only just
/// written is waited for ([`TIME_STEP`]). Files that go on changing leave 0: the project file is written again.
fn lasting_stamp(dir: &Path) -> u64 {
    for _ in 0..5 {
        let files = pack::project_files(dir).unwrap_or_default();
        let now = std::time::SystemTime::now();
        // (A time in the future is a file's from elsewhere: written again, it gets another.)
        let youngest = files.iter().filter_map(|rel| now.duration_since(std::fs::metadata(dir.join(rel)).ok()?.modified().ok()?).ok()).min();
        match youngest.and_then(|age| TIME_STEP.checked_sub(age)).filter(|d| !d.is_zero()) {
            Some(wait) => std::thread::sleep(wait),
            None => return stamp_of(dir, files),
        }
    }
    0
}

/// [`tree_stamp`] as an editor made it that packed `saves/` too, all but the log.
fn tree_stamp_with_saves(dir: &Path) -> u64 {
    let log = format!("{}/{}", pack::SAVES, rustpg_engine::say::LOG_FILE);
    stamp_of(dir, pack::dir_files(dir).unwrap_or_default().into_iter().filter(|rel| *rel != log).collect())
}

fn stamp_of(dir: &Path, files: Vec<String>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for rel in files {
        let (len, modified) = file_meta(&dir.join(&rel));
        eat(rel.as_bytes());
        eat(&len.to_le_bytes());
        eat(&modified.to_le_bytes());
    }
    h
}

/// What a working copy knows about its project file (`.rpgwork`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Record {
    /// The project file.
    file: PathBuf,
    /// Its size and modification time when it was unpacked or last written.
    file_len: u64,
    file_modified: u64,
    /// The working copy's [`tree_stamp`] at that moment.
    tree: u64,
    /// The project's id (`playsaves.rs`).
    id: String,
    /// A pack written and about to replace `file` (written before the rename, which keeps size
    /// and time): if the editor stops right after the rename, this is what the file now holds.
    pending: Option<Box<Record>>,
}

impl Record {
    fn load(work: &Path) -> Option<Record> {
        let text = std::fs::read_to_string(work.join(RECORD)).ok()?;
        ron::from_str(&text).ok()
    }

    fn save(&self, work: &Path) {
        match rustpg_engine::project::ron_text(self) {
            Ok(t) => {
                if let Err(e) = crate::files::write_file(work.join(RECORD), t) {
                    rustpg_engine::say!(Editor, "cannot write {}: {e}", work.join(RECORD).display());
                }
            }
            Err(e) => rustpg_engine::say!(Editor, "{e:#}"),
        }
    }

    /// Whether the working copy holds nothing its project file didn't get.
    fn matches_tree(&self, work: &Path) -> bool {
        tree_stamp(work) == self.tree || (work.join(pack::SAVES).is_dir() && tree_stamp_with_saves(work) == self.tree)
    }

    /// Whether the project file is still the one this record saw.
    fn matches_file(&self, path: &Path) -> bool {
        (self.file_len, self.file_modified) == file_meta(path) && self.file_len > 0
    }

    /// The record that describes the project file `path` as it is now: this one, or its pending
    /// pack when that replaced the file.
    fn for_file(self, path: &Path) -> Option<Record> {
        if self.matches_file(path) {
            return Some(Record { pending: None, ..self });
        }
        self.pending.filter(|p| p.file == path && p.matches_file(path)).map(|p| *p)
    }
}

/// An open project file and its working copy.
pub struct ProjectFile {
    /// The project file.
    pub path: PathBuf,
    /// The working copy (the editor's `project.root`).
    pub work: PathBuf,
    record: Record,
    /// A pack being written on a thread: the record it leads to.
    job: Option<Receiver<Result<Record>>>,
    last_check: f64,
    /// Project files written since opening (for `status`).
    pub packs: u32,
    /// The last error writing the project file.
    pub error: Option<String>,
    /// A message for the status bar (opening, a conflict).
    pub note: Option<String>,
    /// What opening it had to say (recovered work, saves taken over): said again with *Opened …*.
    pub on_open: Option<String>,
}

impl ProjectFile {
    /// Opens the project file `path`: its working copy, reused when it belongs to the file as it
    /// is now (with work done after the last pack: recovered), else unpacked afresh.
    pub fn open(path: &Path) -> Result<ProjectFile> {
        if !is_project_file(path) {
            bail!("{} is not an R(ust)PG project file", path.display());
        }
        let path = canonical(path);
        let work = work_dir_for(&path);
        let mut note = None;
        let loaded = Record::load(&work);
        let current = loaded.clone().and_then(|r| r.for_file(&path)).filter(|_| work.join("project.ron").is_file());
        let mut record = match current {
            Some(r) => {
                if !r.matches_tree(&work) {
                    note = Some(format!("Recovered changes made after {} was last written", path.display()));
                }
                r
            }
            None => {
                let old = loaded;
                if work.exists() {
                    // Work that never reached this project file (another state of it, or
                    // unpacked changes): set aside, not deleted. (So are save games in it: the file may not have them.)
                    let unpacked = old.as_ref().is_none_or(|r| !r.matches_tree(&work)) || work.join(pack::SAVES).is_dir();
                    if unpacked {
                        let aside = work.with_file_name(format!("{}-set-aside-{}", work.file_name().unwrap_or_default().to_string_lossy(), now_secs()));
                        std::fs::rename(&work, &aside).with_context(|| format!("setting {} aside", work.display()))?;
                        note = Some(format!("The project file changed since it was last open here; the work there was set aside in {}", aside.display()));
                    } else {
                        std::fs::remove_dir_all(&work).with_context(|| format!("clearing {}", work.display()))?;
                    }
                }
                pack::unpack(&path, &work)?;
                if !work.join("project.ron").is_file() {
                    bail!("{} holds no project (project.ron is missing)", path.display());
                }
                let (file_len, file_modified) = file_meta(&path);
                let r = Record { file: path.clone(), file_len, file_modified, tree: lasting_stamp(&work), ..Default::default() };
                r.save(&work);
                r
            }
        };
        let settled = crate::playsaves::settle(&work, &path, &record.id);
        if settled.changed {
            // (The file doesn't have it yet. Said here, not left to the stamp: an id is as long as another, and a
            // `project.ron` unpacked a moment ago may keep its time.)
            record.tree = 0;
        }
        record.id = settled.id;
        record.save(&work);
        let note = [note, settled.said].into_iter().flatten().reduce(|a, b| format!("{a}. {b}"));
        // (Recovered work goes into the file at the next check.)
        Ok(ProjectFile { path, work, record, job: None, last_check: f64::NEG_INFINITY, packs: 0, error: None, note, on_open: None })
    }

    /// A new project file at `path` (must not exist yet) with an empty working copy; the caller
    /// creates the project in [`ProjectFile::work`] and then calls [`ProjectFile::sync_now`].
    pub fn create(path: &Path) -> Result<ProjectFile> {
        if path.exists() {
            bail!("{} already exists", path.display());
        }
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let path = canonical(dir).join(path.file_name().context("no file name")?);
        let work = work_dir_for(&path);
        if work.exists() {
            let aside = work.with_file_name(format!("{}-set-aside-{}", work.file_name().unwrap_or_default().to_string_lossy(), now_secs()));
            std::fs::rename(&work, &aside).with_context(|| format!("setting {} aside", work.display()))?;
        }
        std::fs::create_dir_all(&work).with_context(|| format!("creating {}", work.display()))?;
        let record = Record { file: path.clone(), ..Default::default() };
        Ok(ProjectFile { path, work, record, job: None, last_check: f64::NEG_INFINITY, packs: 0, error: None, note: None, on_open: None })
    }

    /// Converts the project folder `dir` into `<dir>.rpgproject` beside it (the folder stays as
    /// it is). An existing project file of that name is kept and returned.
    pub fn convert_folder(dir: &Path) -> Result<(PathBuf, bool)> {
        let dest = converted_name(dir);
        if dest.exists() {
            if !is_project_file(&dest) {
                bail!("{} exists and is not a project file", dest.display());
            }
            return Ok((dest, false));
        }
        pack::pack_dir(dir, &dest).with_context(|| format!("converting {}", dir.display()))?;
        Ok((dest, true))
    }

    /// Takes back a conversion whose project didn't open: the project file made from the folder
    /// and its working copy go, so nothing broken is left beside the folder.
    pub fn discard_conversion(file: &Path) {
        let file = canonical(file);
        let work = work_dir_for(&file);
        if Record::load(&work).is_some_and(|r| r.file == file) {
            crate::playsaves::forget(&work, &file);
            let _ = std::fs::remove_dir_all(&work);
        }
        let _ = std::fs::remove_file(&file);
    }

    /// The working copy an editor made of `path`: while saves were part of it (tests).
    #[cfg(test)]
    pub(crate) fn unpack_with_saves(path: &Path) -> PathBuf {
        let work = work_dir_for(path);
        pack::unpack(path, &work).unwrap();
        let (file_len, file_modified) = file_meta(path);
        Record { file: path.to_path_buf(), file_len, file_modified, tree: tree_stamp_with_saves(&work), ..Default::default() }.save(&work);
        work
    }

    /// Whether a pack is being written.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Whether the working copy has changes the project file doesn't have yet.
    pub fn changed(&self) -> bool {
        tree_stamp(&self.work) != self.record.tree || !self.path.exists()
    }

    /// `projectfile=` for the editor script's `status`: path, then `saved`, `writing`, `pending`
    /// or `error`, and how many times it was written.
    pub fn status(&self) -> String {
        let state = if self.error.is_some() {
            "error"
        } else if self.busy() {
            "writing"
        } else if self.changed() {
            "pending"
        } else {
            "saved"
        };
        format!("{}:{state}:{}", self.path.display(), self.packs)
    }

    /// Checks soon (after a save).
    pub fn check_soon(&mut self) {
        self.last_check = f64::NEG_INFINITY;
    }

    /// Where the work goes: the project file, or a separate copy if the file changed elsewhere
    /// since this editor last read or wrote it (from then on the editor works on that copy).
    fn target(&mut self) -> PathBuf {
        if self.record.file_len == 0 || !self.path.exists() || self.record.matches_file(&self.path) {
            return self.path.clone();
        }
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut n = 1;
        let copy = loop {
            let c = self.path.with_file_name(format!("{stem} (changed {n}).{EXT}"));
            if !c.exists() {
                break c;
            }
            n += 1;
        };
        self.note = Some(format!("{} was changed by something else while it was open: your work is saved as {}", self.path.display(), copy.display()));
        self.path = copy.clone();
        copy
    }

    /// Called every frame: takes a finished pack's result; every two seconds starts writing the
    /// project file on a thread when the working copy changed.
    pub fn tick(&mut self, now: f64) {
        self.collect(false);
        if self.job.is_some() || now - self.last_check < CHECK_EVERY {
            return;
        }
        self.last_check = now;
        if !self.changed() {
            return;
        }
        let (work, dest, record) = (self.work.clone(), self.target(), self.record.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(write_pack(&work, &dest, record));
        });
        self.job = Some(rx);
    }

    /// Takes the result of a pack written on the thread (`wait`: waits for it).
    fn collect(&mut self, wait: bool) {
        let Some(rx) = &self.job else { return };
        let res = if wait {
            rx.recv().unwrap_or_else(|_| Err(anyhow::anyhow!("the packing thread stopped")))
        } else {
            match rx.try_recv() {
                Ok(r) => r,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(anyhow::anyhow!("the packing thread stopped")),
            }
        };
        self.job = None;
        self.finish(res);
    }

    fn finish(&mut self, res: Result<Record>) {
        match res {
            Ok(r) => {
                self.record = r;
                self.packs += 1;
                self.error = None;
            }
            Err(e) => {
                let msg = format!("Writing the project file failed: {e:#}");
                rustpg_engine::say!(Editor, "{msg}");
                self.error = Some(msg);
            }
        }
    }

    /// Writes the project file now if the working copy changed (waits for a pack in progress
    /// first): before closing the project or quitting.
    pub fn sync_now(&mut self) -> Result<()> {
        self.collect(true);
        if self.changed() {
            let dest = self.target();
            let res = write_pack(&self.work, &dest, self.record.clone());
            let failed = res.as_ref().err().map(|e| format!("{e:#}"));
            self.finish(res);
            if let Some(e) = failed {
                bail!(e);
            }
        }
        Ok(())
    }
}

/// Packs `work` into `dest` (through a temporary file that replaces it) and keeps the record in
/// `work` current at every step, so an editor stopped at any moment finds out what the file holds
/// (`current`: the record so far). Returns the new record.
fn write_pack(work: &Path, dest: &Path, current: Record) -> Result<Record> {
    use std::io::Write;
    // (Before the files are read: what is written from here on is found at the next check.)
    let tree = lasting_stamp(work);
    let bytes = pack::project_pack(work)?;
    let tmp = dest.with_file_name(format!(".{}.writing", dest.file_name().unwrap_or_default().to_string_lossy()));
    let mut f = std::fs::File::create(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    f.write_all(&bytes).and_then(|_| f.sync_all()).with_context(|| format!("writing {}", tmp.display()))?;
    drop(f);
    let (file_len, file_modified) = file_meta(&tmp);
    let done = Record { file: dest.to_path_buf(), file_len, file_modified, tree, id: current.id.clone(), pending: None };
    Record { pending: Some(Box::new(done.clone())), ..current }.save(work);
    std::fs::rename(&tmp, dest).with_context(|| format!("replacing {}", dest.display()))?;
    done.save(work);
    Ok(done)
}

/// The project file a working copy belongs to, as the creator names it (`My Game.rpgproject`):
/// from its record, else from the folder's name (`<stem>-<hash>`).
fn project_file_name(work: &Path) -> String {
    if let Some(name) = Record::load(work).and_then(|r| r.file.file_name().map(|n| n.to_string_lossy().into_owned())) {
        return name;
    }
    let dir = work.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let stem = dir.rsplit_once('-').map_or(dir.as_str(), |(s, _)| s);
    format!("{stem}.{EXT}")
}

/// A message about the project's files in the creator's words. A working copy is the editor's
/// own hidden folder: a path inside one is said as the file inside the project file the creator
/// knows ("inside My Game.rpgproject: project.ron"), and a reading position after a file
/// (`2:10:`, as RON reports it) as its line ("project.ron, line 2: Expected string").
pub fn creator_words(text: &str) -> String {
    let base = work_base();
    let mut text = text.to_string();
    // (The folder as set, and as resolved: a message may carry either.)
    let mut prefixes = vec![base.display().to_string(), canonical(&base).display().to_string()];
    prefixes.dedup();
    for prefix in prefixes.into_iter().filter(|p| !p.is_empty()) {
        text = working_copies_named(&text, &prefix, &base);
    }
    lines_in_words(&text)
}

/// [`creator_words`] for one way of writing the working copies' folder.
fn working_copies_named(text: &str, prefix: &str, base: &Path) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        // `/<copy>/<file>`: the copy's folder name is the editor's (letters, digits, - and _).
        let Some(after) = after.strip_prefix(['/', '\\']) else {
            out.push_str(prefix);
            rest = after;
            continue;
        };
        let dir_len = after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(after.len());
        let file = project_file_name(&base.join(&after[..dir_len]));
        let after = &after[dir_len..];
        match after.strip_prefix(['/', '\\']) {
            Some(inner) => {
                let end = inner.find([':', '\n']).unwrap_or(inner.len());
                out.push_str(&format!("inside {file}: {}", inner[..end].replace('\\', "/")));
                rest = &inner[end..];
            }
            None => {
                out.push_str(&format!("the project file {file}"));
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// "project.ron: 2:10: Expected string" as "project.ron, line 2: Expected string": a reading
/// position after a file's name said as its line.
fn lines_in_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(": ") {
        let head = &rest[..at];
        let tail = &rest[at + 2..];
        // `L:C:` right after a file's name (a word with a dot in it).
        // `L:C:` or a span `L:C-L:C:`.
        let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let place = |s: &str| -> Option<usize> {
            let l = digits(s);
            let c = (l > 0 && s[l..].starts_with(':')).then(|| digits(&s[l + 1..]))?;
            (c > 0).then_some(l + 1 + c)
        };
        let l = digits(tail);
        let pos = place(tail).and_then(|mut end| {
            if tail[end..].starts_with('-') {
                end += 1 + place(&tail[end + 1..])?;
            }
            tail[end..].starts_with(':').then_some(end + 1)
        });
        let file_before = head.rsplit([' ', '/', '\\']).next().is_some_and(|w| w.contains('.'));
        match pos.filter(|_| file_before) {
            Some(end) => {
                out.push_str(head);
                out.push_str(&format!(", line {}:", &tail[..l]));
                rest = &tail[end..];
            }
            None => {
                out.push_str(head);
                out.push_str(": ");
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustpg_pf_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Working copies in a temporary folder, not the user's (one for all tests: the
    /// environment is shared by the tests running at the same time). It can't be removed after the
    /// last of them, so it has a fixed name and is emptied by the first: one is left, not one a run.
    fn work_in(_base: &Path) {
        static FIRST: std::sync::Once = std::sync::Once::new();
        let work = std::env::temp_dir().join("rustpg_pf_work");
        FIRST.call_once(|| {
            let _ = std::fs::remove_dir_all(&work);
        });
        std::env::set_var("RUSTPG_PROJECT_WORK", work);
    }

    #[test]
    fn folders_convert_reopen_recover_and_never_overwrite_others_changes() {
        let base = scratch("cycle");
        work_in(&base);
        let folder = base.join("My Game");
        crate::files::create_project(&folder).unwrap();
        let (file, made) = ProjectFile::convert_folder(&folder).unwrap();
        assert!(made && file == base.join("My Game.rpgproject") && is_project_file(&file));
        assert!(folder.join("project.ron").is_file(), "the folder is left as it was");
        // Open: unpacked; the project's id is written into it once.
        let mut pf = ProjectFile::open(&file).unwrap();
        assert!(pf.work.join("maps/start.map").is_file() && pf.changed() && pf.note.is_none());
        pf.sync_now().unwrap();
        drop(pf);
        let mut pf = ProjectFile::open(&file).unwrap();
        assert!(!pf.changed() && pf.note.is_none());
        // A change in the working copy reaches the file.
        std::fs::write(pf.work.join("scripts/extra.rhai"), "fn x() {}").unwrap();
        assert!(pf.changed());
        pf.sync_now().unwrap();
        assert!(!pf.changed() && pf.packs == 1);
        let files = pack::read_all(&std::fs::read(&file).unwrap()).unwrap();
        assert!(files.iter().any(|(p, _)| p == "scripts/extra.rhai"));
        assert!(!files.iter().any(|(p, _)| p.starts_with('.')), "the record stays out");
        // Reopened: the same working copy; work after the last pack (a crash) is recovered.
        std::fs::write(pf.work.join("scripts/late.rhai"), "fn y() {}").unwrap();
        drop(pf);
        let mut pf = ProjectFile::open(&file).unwrap();
        assert!(pf.note.as_deref().is_some_and(|n| n.starts_with("Recovered")));
        assert!(pf.work.join("scripts/late.rhai").is_file() && pf.changed());
        pf.sync_now().unwrap();
        // The editor stopped right after replacing the file, before the record said so: the
        // pending entry describes the file, and the working copy is reused.
        let done = Record::load(&pf.work).unwrap();
        Record { file_len: 1, tree: 7, pending: Some(Box::new(done.clone())), ..done }.save(&pf.work);
        drop(pf);
        let mut pf = ProjectFile::open(&file).unwrap();
        assert!(pf.note.is_none() && !pf.changed() && pf.work.join("scripts/late.rhai").is_file());
        // The file changes elsewhere while open: the work goes to a copy instead.
        std::thread::sleep(std::time::Duration::from_millis(20));
        pack::pack_dir(&folder, &file).unwrap();
        std::fs::write(pf.work.join("scripts/mine.rhai"), "fn z() {}").unwrap();
        pf.sync_now().unwrap();
        // (Compared in canonical form: Windows' temp folder may come as an 8.3 short name.)
        let copy = base.join("My Game (changed 1).rpgproject");
        assert!(is_project_file(&copy) && pf.path == canonical(&copy));
        assert!(!pack::read_all(&std::fs::read(&file).unwrap()).unwrap().iter().any(|(p, _)| p == "scripts/mine.rhai"));
        // Opening the changed file again sets the old working copy aside and unpacks afresh.
        drop(pf);
        let pf = ProjectFile::open(&file).unwrap();
        assert!(!pf.work.join("scripts/extra.rhai").exists() && pf.note.is_none());
        // Converting again keeps the existing file.
        assert!(!ProjectFile::convert_folder(&folder).unwrap().1);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A file written again with as many bytes right after the stamp was taken is seen, however coarse the file system's
    /// clock (else the change would never reach the project file).
    #[test]
    fn a_change_right_after_the_stamp_is_seen() {
        let base = scratch("stamp");
        let file = base.join("scripts/a.rhai");
        for n in 0..20 {
            rustpg_engine::sys::write(&file, format!("fn a{n:02}() {{}}").as_bytes()).unwrap();
            let stamp = lasting_stamp(&base);
            let age = std::fs::metadata(&file).unwrap().modified().unwrap().elapsed().unwrap();
            assert!(age >= TIME_STEP, "{age:?}");
            rustpg_engine::sys::write(&file, format!("fn b{n:02}() {{}}").as_bytes()).unwrap();
            assert_ne!(tree_stamp(&base), stamp, "round {n}");
        }
        // A time in the future is not waited for.
        let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(ahead).unwrap();
        assert_eq!(lasting_stamp(&base), tree_stamp(&base));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A folder whose project.ron can't be read is not turned into a project file: the error
    /// names the folder's own file with its line, and nothing is left beside it (no project file,
    /// no working copy, nothing on the recent list). Mended, it opens and converts.
    #[test]
    fn a_folder_that_does_not_load_leaves_nothing_behind() {
        let base = scratch("broken");
        work_in(&base);
        crate::files::config_dir_here(Some(base.join("config")));
        let folder = base.join("broken1");
        crate::files::create_project(&folder).unwrap();
        let good = std::fs::read_to_string(folder.join("project.ron")).unwrap();
        // (As the tester broke it: a number where the name's text belongs.)
        std::fs::write(folder.join("project.ron"), good.replacen("name: \"", "name: 12, was: \"", 1)).unwrap();
        let copies = || std::fs::read_dir(work_base()).map_or(0, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("broken1-")).count());
        let e = format!("{:#}", crate::workspace::Workspace::open_path(folder.clone(), crate::Gpu::No).err().expect("refused"));
        let said = creator_words(&e);
        assert!(said.contains(&format!("{}, line ", folder.join("project.ron").display())) && said.contains("Expected string"), "{said}");
        assert!(!said.contains(&work_base().display().to_string()), "{said}");
        if !folders_allowed() {
            assert!(!converted_name(&folder).exists(), "no project file is left beside the folder");
            assert_eq!(copies(), 0, "no working copy is left");
        }
        assert!(!crate::files::recent_projects().iter().any(|p| p.to_string_lossy().contains("broken1")));
        // A broken project file an older editor left beside it: the mended folder says what to do.
        if !folders_allowed() {
            pack::pack_dir(&folder, &converted_name(&folder)).unwrap();
            std::fs::write(folder.join("project.ron"), &good).unwrap();
            let e = format!("{:#}", crate::workspace::Workspace::open_path(folder.clone(), crate::Gpu::No).err().expect("the old file can't be opened"));
            assert!(e.contains("was made from this folder before") && e.contains("move that file away"), "{e}");
            std::fs::remove_file(converted_name(&folder)).unwrap();
            let _ = std::fs::remove_dir_all(work_dir_for(&canonical(&folder).with_extension(EXT)));
        }
        // Mended: it opens (converted, unless folders are allowed here).
        std::fs::write(folder.join("project.ron"), good).unwrap();
        crate::workspace::Workspace::open_path(folder.clone(), crate::Gpu::No).unwrap();
        if !folders_allowed() {
            assert!(is_project_file(&converted_name(&folder)));
        }
        crate::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Messages that carry a working copy's path name the project file the creator knows and
    /// the file inside it, with the line instead of RON's position.
    #[test]
    fn working_copy_paths_are_said_in_the_creators_words() {
        let base = scratch("words");
        work_in(&base);
        let file = base.join("My Game.rpgproject");
        let work = work_dir_for(&file);
        std::fs::create_dir_all(&work).unwrap();
        Record { file: file.clone(), ..Default::default() }.save(&work);
        let said = creator_words(&format!("Failed to open start: loading map {}: decompressing map: expected another byte", work.join("maps/start.map").display()));
        assert_eq!(said, "Failed to open start: loading map inside My Game.rpgproject: maps/start.map: decompressing map: expected another byte");
        let said = creator_words(&format!("parsing {}: 2:10-2:11: Expected string", work.join("project.ron").display()));
        assert_eq!(said, "parsing inside My Game.rpgproject: project.ron, line 2: Expected string");
        // (Without a record: named after the copy's folder.)
        let other = work_base().join("Old_one-0123456789abcdef");
        assert_eq!(creator_words(&format!("{} is gone", other.display())), "the project file Old_one.rpgproject is gone");
        assert_eq!(creator_words("nothing: 1:2: here"), "nothing: 1:2: here", "only after a file's name");
        let _ = std::fs::remove_dir_all(&work);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn canonical_paths_have_no_verbatim_prefix() {
        let dir = std::env::temp_dir();
        let c = canonical(&dir);
        assert!(c.is_absolute() && !c.to_string_lossy().starts_with(r"\\?\"));
        // A path that doesn't exist stays as it was.
        let missing = Path::new("no/such/folder");
        assert_eq!(canonical(missing), missing);
    }

    #[test]
    fn new_project_files_start_empty() {
        let base = scratch("new");
        work_in(&base);
        let file = base.join("sub/New.rpgproject");
        let mut pf = ProjectFile::create(&file).unwrap();
        crate::files::create_project(&pf.work).unwrap();
        pf.sync_now().unwrap();
        assert!(is_project_file(&file) && !pf.changed());
        assert!(ProjectFile::create(&file).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A project file is named `.rpgproject`; a name without it gets it.
    #[test]
    fn new_project_files_get_the_extension() {
        let base = scratch("ext");
        work_in(&base);
        assert!(has_project_ext(Path::new("a.rpgproject")) && !has_project_ext(Path::new("a.r2dproject")) && !has_project_ext(Path::new("a.zip")));
        let made = crate::files::create_project_file(&base.join("Fresh")).unwrap();
        // Compared as the system spells them: on Windows the temp folder has a short name (`RUNNER~1`) the made path no longer carries.
        let spelled = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        assert_eq!(spelled(&made), spelled(&base.join("Fresh.rpgproject")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
