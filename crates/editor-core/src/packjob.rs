//! Packs looked at, installed and updated on a thread of their own (the Library tab), as the
//! export is (`crate::exportjob`): reading a large pack (the starter library is tens of
//! megabytes) and comparing it with the library takes seconds, which the window goes on
//! through. A job works on a copy of the library taken when it starts; an install hands the
//! changed library back ([`Workspace::library_changed`]). It says which step it is at, and can
//! be stopped until it starts writing: from then on it finishes, so nothing half-written is
//! left in the library.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rustpg2d_engine::library::AssetRef;
use rustpg2d_engine::packs::Pack;
use rustpg2d_engine::project::Project;

use crate::packs::{Preview, SameId};
use crate::workspace::Workspace;

/// A download: told the bytes so far and the whole (0: not known), it fetches a pack's bytes.
pub type Download = Box<dyn FnOnce(&dyn Fn(u64, u64)) -> Result<Vec<u8>, String> + Send>;

/// What is looked at.
pub enum Input {
    /// A pack file's bytes (downloaded, dropped).
    Bytes(Vec<u8>),
    /// A file to read.
    File(PathBuf),
    /// The starter library this editor has (`crate::starter::current`).
    Starter,
    /// Fetched first (a download).
    Fetch(Download),
}

/// A pack that was looked at: the pack, its file's size (0: it was no file), what installing it
/// would do.
pub struct Looked {
    pub pack: Arc<Pack>,
    pub size: u64,
    pub preview: Preview,
}

/// What an install does: a first install with what happens to the same ids, or an update with
/// what the creator ticked (the pack's version of what they changed; what the pack dropped).
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Install(SameId),
    Update { take: Vec<AssetRef>, delete: Vec<AssetRef> },
}

/// Where a job is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// What it does now ("Reading the pack").
    pub step: String,
    /// A download: bytes so far and the whole (0: not known).
    pub bytes: (u64, u64),
    /// It writes into the library: it can't be stopped any more.
    pub writing: bool,
}

/// What the job's thread tells and asks.
pub struct Ctx {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
}

/// What a job stopped before it changed anything says.
pub const CANCELLED: &str = "Stopped: nothing was changed.";

impl Ctx {
    fn set(&self, f: impl FnOnce(&mut Progress)) {
        f(&mut self.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
    }

    /// The next step; refused when the job was stopped.
    fn step(&self, step: &str) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        self.set(|p| p.step = step.to_string());
        Ok(())
    }

    /// From here on it writes (refused when the job was stopped before).
    fn writing(&self, step: &str) -> Result<(), String> {
        self.step(step)?;
        self.set(|p| p.writing = true);
        Ok(())
    }
}

/// A job on its thread.
pub struct Job<T> {
    /// What it is about ("Forest props", "the starter library").
    pub what: String,
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<T, String>>>,
}

impl<T: Send + 'static> Job<T> {
    fn spawn(what: String, work: impl FnOnce(&Ctx) -> Result<T, String> + Send + 'static) -> Job<T> {
        let progress = Arc::new(Mutex::new(Progress::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let ctx = Ctx { progress: progress.clone(), cancel: cancel.clone() };
        let thread = std::thread::Builder::new().name("packs".into()).spawn(move || work(&ctx)).expect("a thread for the pack");
        Job { what, progress, cancel, thread: Some(thread) }
    }
}

impl<T> Job<T> {
    pub fn progress(&self) -> Progress {
        self.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Asks it to stop before its next step (a job that writes already finishes).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The outcome once it is over (taken once).
    pub fn take(&mut self) -> Option<Result<T, String>> {
        if !self.thread.as_ref()?.is_finished() {
            return None;
        }
        Some(self.thread.take()?.join().unwrap_or_else(|_| Err("The pack's job stopped with an error of the editor (see its output).".into())))
    }

    /// Waits for it (scripts and tests).
    pub fn wait(mut self) -> Result<T, String> {
        self.thread.take().map_or_else(|| Err("taken already".into()), |t| t.join().unwrap_or_else(|_| Err("The pack's job panicked.".into())))
    }
}

/// Looks at a pack on a thread: read (fetched first, for a download), then compared with `lib`
/// (a copy of the library: [`Workspace::library_copy`]). Nothing is changed.
pub fn look(lib: Project, input: Input, what: &str) -> Job<Looked> {
    Job::spawn(what.to_string(), move |ctx| {
        let (pack, size) = match input {
            Input::Starter => {
                ctx.step("Reading the starter library")?;
                let s = crate::starter::current().ok_or("no starter library was found")?;
                (s.pack.clone(), 0)
            }
            input => {
                let bytes = match input {
                    Input::Bytes(b) => b,
                    Input::File(f) => {
                        ctx.step("Reading the file")?;
                        std::fs::read(&f).map_err(|e| format!("reading {}: {e}", f.display()))?
                    }
                    Input::Fetch(fetch) => {
                        ctx.step("Downloading")?;
                        fetch(&|got, of| ctx.set(|p| p.bytes = (got, of)))?
                    }
                    Input::Starter => unreachable!("taken above"),
                };
                ctx.step("Reading the pack")?;
                let pack = Pack::from_bytes(&bytes).map_err(|e| format!("{e:#}"))?;
                (Arc::new(pack), bytes.len() as u64)
            }
        };
        ctx.step("Comparing it with the library")?;
        let preview = crate::packs::preview_of(&lib, &pack);
        ctx.step("Done")?;
        Ok(Looked { pack, size, preview })
    })
}

/// Installs or updates `pack` into `lib` (a copy of the library) on a thread. Returns the library
/// as it is afterwards with what was done ([`Workspace::library_changed`] takes both).
pub fn install(mut lib: Project, pack: Arc<Pack>, choice: Choice, source: String) -> Job<(Project, String)> {
    let what = format!("{} {}", pack.manifest.title, pack.manifest.version);
    Job::spawn(what, move |ctx| {
        ctx.step("Comparing it with the library")?;
        let writing = |step: &str| ctx.writing(step);
        let said = match &choice {
            Choice::Install(same) => crate::packs::install_into(&mut lib, &pack, *same, &source, &writing)?,
            Choice::Update { take, delete } => crate::packs::update_in(&mut lib, &pack, take, delete, &source, &writing)?,
        };
        Ok((lib, said))
    })
}

impl Workspace {
    /// [`look`] at a pack beside the window, with a copy of the library as it is now.
    pub fn look_at_pack(&mut self, input: Input, what: &str) -> Result<Job<Looked>, String> {
        Ok(look(self.library_copy()?, input, what))
    }

    /// [`install`] a pack that was looked at, beside the window.
    pub fn install_pack_job(&mut self, pack: Arc<Pack>, choice: Choice, source: &str) -> Result<Job<(Project, String)>, String> {
        Ok(install(self.library_copy()?, pack, choice, source.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::packs::PackManifest;
    use rustpg2d_engine::refactor::RefKind;

    /// A project's chest as a pack, and an empty library of its own.
    fn setup(tag: &str) -> (Workspace, PathBuf, Vec<u8>) {
        let dir = std::env::temp_dir().join(format!("rustpg2d-packjob-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.make_def(RefKind::Prop, "Chest", None).unwrap();
        ws.lib.lib = Some(Project::load(&dir.join("library")).unwrap());
        let manifest = PackManifest { author: "Anna".into(), ..PackManifest::new("Chests") };
        let pack = ws.make_pack(&manifest, &[(RefKind::Prop, "chest".into())], &[], Vec::new()).unwrap();
        (ws, dir, pack.to_bytes().unwrap())
    }

    #[test]
    fn a_pack_is_looked_at_and_installed_beside_the_window() {
        let (mut ws, dir, bytes) = setup("run");
        let file = dir.join("chests.r2dpack");
        std::fs::write(&file, &bytes).unwrap();
        // Looked at from its file: read and compared on the thread; the library isn't touched.
        let job = ws.look_at_pack(Input::File(file), "Chests").unwrap();
        let looked = job.wait().unwrap();
        assert_eq!((looked.size, looked.preview.manifest.title.as_str()), (bytes.len() as u64, "Chests"));
        assert!(looked.preview.new.contains(&(RefKind::Prop, "chest".to_string())) && looked.preview.update.is_none());
        assert!(ws.lib.lib.as_ref().unwrap().db.prop("chest").is_none());
        // Installed on the thread: the library it hands back has the chest; the workspace takes it.
        let mut job = ws.install_pack_job(looked.pack.clone(), Choice::Install(SameId::Keep), "").unwrap();
        let (lib, said) = loop {
            if let Some(r) = job.take() {
                break r.unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(job.progress().writing, "it wrote");
        assert!(said.starts_with("Installed Chests 1.0"), "{said}");
        ws.library_changed(lib, &said);
        assert!(ws.lib.lib.as_ref().unwrap().db.prop("chest").is_some() && ws.status.0 == said);
        assert_eq!(ws.installed_packs()[0].manifest.id, "chests");
        // Looked at again: installed already, nothing to do.
        let again = ws.look_at_pack(Input::Bytes(bytes), "Chests").unwrap().wait().unwrap();
        assert!(again.preview.installed.is_some() && again.preview.update.as_ref().is_some_and(|u| u.is_empty()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_job_stopped_before_it_writes_changes_nothing() {
        let (mut ws, dir, bytes) = setup("stop");
        // A download that waits until the job is stopped: what comes after it isn't done.
        let gate = Arc::new(AtomicBool::new(false));
        let g = gate.clone();
        let job = ws.look_at_pack(Input::Fetch(Box::new(move |_| {
            while !g.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Ok(bytes)
        })), "Chests").unwrap();
        while job.progress().step != "Downloading" {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        job.cancel();
        gate.store(true, Ordering::Relaxed);
        assert_eq!(job.wait().err().as_deref(), Some(CANCELLED));
        // An install stopped before it starts writing leaves the library as it was.
        let pack = Arc::new(Pack::from_bytes(&ws.make_pack(&PackManifest::new("Chests"), &[(RefKind::Prop, "chest".into())], &[], Vec::new()).unwrap().to_bytes().unwrap()).unwrap());
        let lib = ws.library_copy().unwrap();
        let job = Job::spawn("Chests".into(), move |ctx| {
            ctx.cancel.store(true, Ordering::Relaxed);
            let mut lib = lib;
            crate::packs::install_into(&mut lib, &pack, SameId::Keep, "", &|s| ctx.writing(s)).map(|said| (lib, said))
        });
        assert_eq!(job.wait().err().as_deref(), Some(CANCELLED));
        assert!(Project::load(&dir.join("library")).unwrap().db.prop("chest").is_none(), "nothing was written");
        assert!(!dir.join("library").join(crate::packs::RECORD).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
