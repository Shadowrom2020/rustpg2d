//! The game's export as a job that runs on a thread of its own (the Publishing page): what it
//! needs is taken from the workspace first (a copy of the project's settings and definitions,
//! the runners, the icon), so the window goes on while the game is written. It says which step
//! it is at, and can be stopped between steps; a step that was started is finished, so nothing
//! half-written is left behind. Each step is written into a hidden folder beside the target
//! ([`Staging`]) and moved into place when it is whole: an editor quit (or a crash) during a
//! step leaves the earlier export as it was, and the next export clears what was left.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rustpg_content::release::{self, Platform};
use rustpg_engine::project::Project;

use crate::export::{game_binary, missing_runner, ExportOpts};
use crate::package;
use crate::workspace::Workspace;

/// One thing an export writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Platform(Platform),
    AppImage,
    Flatpak,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Platform(p) => p.label(),
            Step::AppImage => "AppImage",
            Step::Flatpak => "Flatpak",
        }
    }
}

/// Where a running export is: the step being written (`None` before the first and after the
/// last), how many are done of how many.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub step: Option<&'static str>,
    pub done: usize,
    pub total: usize,
}

/// An export ready to run: everything it needs, owned.
pub struct ExportJob {
    project: Project,
    name: String,
    out: PathBuf,
    opts: ExportOpts,
    /// The runner of each platform ticked, and whether it is a debug build.
    bins: Vec<(Platform, PathBuf, bool)>,
    /// The game's icon (a PNG), or why there is none.
    icon: Result<Vec<u8>, String>,
    pub steps: Vec<Step>,
}

impl Workspace {
    /// Saves everything, then gathers what an export of the game as `name` into `out` needs.
    /// Refused (with the reason) when something unsaved couldn't be saved, nothing is ticked or
    /// a runner is missing.
    pub fn export_job(&mut self, name: &str, out: &str, opts: &ExportOpts) -> Result<ExportJob, String> {
        let saved = self.save_all();
        if saved.is_err() || self.is_dirty() {
            let why = saved.err().map_or(String::new(), |e| format!(" {e}"));
            return Err(format!("Unsaved changes could not be saved; nothing was exported.{why}"));
        }
        let platforms = opts.platforms();
        if platforms.is_empty() {
            return Err("Choose at least one platform (Linux, Windows, macOS).".into());
        }
        // Every runner first, as the pre-flight checks them: nothing is written when one of them
        // would be refused half way (Linux written, then the Windows runner of another engine).
        let stops = crate::export::runner_stops(opts);
        if !stops.is_empty() {
            return Err(stops.join("\n"));
        }
        let mut bins = Vec::new();
        for p in &platforms {
            let (bin, debug) = game_binary(*p).ok_or_else(|| missing_runner(*p))?;
            bins.push((*p, bin, debug));
        }
        // (The player model's picture needs this thread's graphics: made here.)
        let icon = package::icon(&self.project, &opts.icon, &|| self.model_icon()).map_err(|e| format!("{e:#}"));
        let mut steps: Vec<Step> = platforms.iter().map(|p| Step::Platform(*p)).collect();
        if opts.linux {
            if opts.appimage {
                steps.push(Step::AppImage);
            }
            if opts.flatpak {
                steps.push(Step::Flatpak);
            }
        }
        let project = Project { root: self.project.root.clone(), config: self.project.config.clone(), db: self.project.db.clone() };
        Ok(ExportJob { project, name: name.to_string(), out: PathBuf::from(out), opts: opts.clone(), bins, icon, steps })
    }

    /// Saves everything, then exports the game as `name` into the folder `out` (the folders,
    /// then the packages asked for), here and now. Returns what was written, a line each.
    pub fn export_game(&mut self, name: &str, out: &str, opts: &ExportOpts) -> Result<String, String> {
        self.export_job(name, out, opts)?.run(&|_| {}, &AtomicBool::new(false))
    }
}

impl ExportJob {
    /// Writes the game, step by step, saying each step through `progress`; stops before the next
    /// step once `cancel` is set. Returns what was written, a line each. A package that couldn't be
    /// made keeps none of the other steps from being written, but the export is a failed one: the
    /// error names it first, then what was written ([`WRITTEN_BEFORE`]).
    pub fn run(self, progress: &dyn Fn(Progress), cancel: &AtomicBool) -> Result<String, String> {
        let total = self.steps.len();
        let slug = rustpg_engine::paths::slug(&self.name);
        // Nothing is written where something else of that name stands (not an earlier export).
        for step in &self.steps {
            if let Some(target) = self.target(*step, &slug) {
                if target.is_dir() && !release::is_earlier_export(&target) && !target.join("data.pack").is_file() {
                    return Err(format!("{}: {} already exists and is not an earlier export; choose another folder or name", step.label(), target.display()));
                }
            }
        }
        let mut staged: Option<Staging> = None;
        let mut lines = Vec::new();
        // (The packages asked for that couldn't be made, and why.)
        let mut unmade: Vec<String> = Vec::new();
        let mut linux_folder = None;
        let mut warnings = Vec::new();
        let mut debug = false;
        let icon = self.icon.as_ref().ok().map(Vec::as_slice);
        if let Err(e) = &self.icon {
            lines.push(format!("Exported without an icon: {e}"));
        }
        let size = |p: &std::path::Path| std::fs::metadata(p).map_or(0.0, |m| m.len() as f64 / 1_048_576.0);
        for (k, step) in self.steps.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                let left: Vec<&str> = self.steps[k..].iter().map(|s| s.label()).collect();
                lines.push(format!("Cancelled: {} not written.", left.join(", ")));
                progress(Progress { step: None, done: k, total });
                return Err(lines.join("\n"));
            }
            progress(Progress { step: Some(step.label()), done: k, total });
            // (Made with the first step: an export cancelled before it writes nothing at all.)
            if staged.is_none() {
                staged = Some(Staging::new(&self.out, &slug).map_err(|e| failed(&lines, &e))?);
            }
            let Some(staging) = staged.as_ref() else { continue };
            let out_dir = staging.dir.as_path();
            match step {
                Step::Platform(p) => {
                    let (_, bin, dbg) = self.bins.iter().find(|(q, ..)| q == p).ok_or_else(|| missing_runner(*p))?;
                    let r = release::export(&self.project, &self.name, *p, bin, out_dir, self.opts.zip, icon, self.opts.pack).map_err(|e| failed(&lines, &format!("{}: {e:#}", p.label())))?;
                    let folder = staging.place(&r.folder, &self.out).map_err(|e| failed(&lines, &format!("{}: {e}", p.label())))?;
                    lines.push(format!("{} export: {} ({}, {:.1} MB)", p.label(), folder.display(), crate::words::count_of(r.files, "file"), r.bytes as f64 / 1_048_576.0));
                    if let Some(a) = &r.archive {
                        let a = staging.place(a, &self.out).map_err(|e| failed(&lines, &format!("{}: {e}", p.label())))?;
                        lines.push(format!("Archive: {}", a.display()));
                    }
                    if *p == Platform::Linux {
                        linux_folder = Some(folder);
                    }
                    debug |= dbg;
                    warnings = r.warnings;
                }
                Step::AppImage | Step::Flatpak => {
                    let (Some(folder), Some(icon)) = (&linux_folder, icon) else {
                        unmade.push(format!("{} failed: {}", step.label(), self.icon.as_ref().err().map_or("the Linux export is missing", String::as_str)));
                        continue;
                    };
                    if *step == Step::AppImage {
                        match package::appimage(folder, &slug, self.name.trim(), icon, out_dir).map_err(|e| format!("{e:#}")).and_then(|p| staging.place(&p, &self.out)) {
                            Ok(p) => lines.push(format!("AppImage: {} ({:.1} MB)", p.display(), size(&p))),
                            Err(e) => unmade.push(format!("AppImage failed: {e}")),
                        }
                    } else {
                        match package::flatpak(folder, &slug, self.name.trim(), self.opts.app_id.trim(), &self.opts.runtime, icon, out_dir).map_err(|e| format!("{e:#}")).and_then(|p| staging.place(&p, &self.out)) {
                            Ok(p) => lines.push(format!("Flatpak: {} ({:.1} MB; install with: flatpak install --user {})", p.display(), size(&p), p.display())),
                            Err(e) => unmade.push(format!("Flatpak failed: {e}")),
                        }
                    }
                }
            }
        }
        progress(Progress { step: None, done: total, total });
        if debug {
            lines.push("Note: this used a debug build of the game. For full speed run `cargo build --release -p rustpg-game` and export again.".into());
        }
        for w in warnings {
            lines.push(format!("Warning: {w}"));
        }
        if !unmade.is_empty() {
            return Err(failed(&lines, &unmade.join("\n")));
        }
        Ok(lines.join("\n"))
    }

    /// The folder a step's export goes to in the target folder (`None`: it writes files only).
    fn target(&self, step: Step, slug: &str) -> Option<PathBuf> {
        match step {
            Step::Platform(p) => Some(self.out.join(p.folder(slug))),
            Step::AppImage | Step::Flatpak => None,
        }
    }

    /// Runs on a thread of its own; the handle says where it is and takes the result.
    pub fn spawn(self) -> Running {
        let progress = Arc::new(Mutex::new(Progress { step: None, done: 0, total: self.steps.len() }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (p, c) = (progress.clone(), cancel.clone());
        let thread = std::thread::Builder::new()
            .name("export".into())
            .spawn(move || {
                let say = |now: Progress| *p.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = now;
                self.run(&say, &c)
            })
            .expect("a thread for the export");
        Running { progress, cancel, thread: Some(thread) }
    }
}

/// The hidden folder beside the target an export writes each step into, moved into place when
/// the step is whole. Removed when the export ends, however it ends; one left by an editor that
/// quit during an export is cleared by the next export of that game into that folder.
pub struct Staging {
    pub dir: PathBuf,
}

/// The start of a staging folder's name: `.<slug>-export-<process>`.
fn staging_prefix(slug: &str) -> String {
    format!(".{slug}-export-")
}

impl Staging {
    pub fn new(out: &std::path::Path, slug: &str) -> Result<Staging, String> {
        std::fs::create_dir_all(out).map_err(|e| format!("making {}: {e}", out.display()))?;
        // What an export stopped by quitting left (not another editor's export that runs now:
        // one of this process, of a process that is gone (Linux tells), or older than an hour).
        let prefix = staging_prefix(slug);
        let ours = format!("{prefix}{}", std::process::id());
        for e in std::fs::read_dir(out).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(pid) = name.strip_prefix(&prefix) else { continue };
            let gone = cfg!(target_os = "linux") && pid.parse::<u32>().is_ok_and(|p| !std::path::Path::new(&format!("/proc/{p}")).exists());
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 3600);
            if name == ours || gone || old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        let dir = out.join(ours);
        std::fs::create_dir_all(&dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
        Ok(Staging { dir })
    }

    /// Moves `written` (a folder or file in the staging folder) to the same name in `out`,
    /// replacing an earlier one there. Returns where it is now.
    pub fn place(&self, written: &std::path::Path, out: &std::path::Path) -> Result<PathBuf, String> {
        let name = written.file_name().ok_or_else(|| format!("{} has no name", written.display()))?;
        let to = out.join(name);
        if to.is_dir() {
            if !release::is_earlier_export(&to) && !to.join("data.pack").is_file() {
                return Err(format!("{} already exists and is not an earlier export", to.display()));
            }
            std::fs::remove_dir_all(&to).map_err(|e| format!("removing the earlier export {}: {e}", to.display()))?;
        } else if to.exists() {
            std::fs::remove_file(&to).map_err(|e| format!("removing the earlier {}: {e}", to.display()))?;
        }
        std::fs::rename(written, &to).map_err(|e| format!("moving {} into place: {e}", to.display()))?;
        Ok(to)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The failure, then what was written all the same (a line each, after a line
/// [`WRITTEN_BEFORE`]: the page shows those as done).
fn failed(lines: &[String], e: &str) -> String {
    if lines.is_empty() {
        e.to_string()
    } else {
        format!("{e}\n{WRITTEN_BEFORE}\n{}", lines.join("\n"))
    }
}

/// The line of a failed export's result after which comes what was written: before the step that
/// ended it, or beside a package that couldn't be made.
pub const WRITTEN_BEFORE: &str = "What was written:";

/// An export running on its thread.
pub struct Running {
    progress: Arc<Mutex<Progress>>,
    cancel: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<String, String>>>,
}

impl Running {
    pub fn progress(&self) -> Progress {
        self.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Stops it before its next step.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The result once it is done (taken once).
    pub fn take(&mut self) -> Option<Result<String, String>> {
        if !self.thread.as_ref()?.is_finished() {
            return None;
        }
        let r = self.thread.take()?.join().unwrap_or_else(|_| Err("The export stopped with an error of the editor (see its output).".into()));
        Some(r)
    }

    /// Waits for the result (tests, quitting).
    pub fn wait(mut self) -> Result<String, String> {
        self.thread.take().map_or_else(|| Err("taken already".into()), |t| t.join().unwrap_or_else(|_| Err("The export thread panicked.".into())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for a game runner: a program's first bytes and this engine's build tag (what
    /// the export checks).
    fn runner(path: &std::path::Path, head: &[u8]) -> PathBuf {
        let mut bytes = head.to_vec();
        bytes.extend_from_slice(rustpg_engine::ENGINE_BUILD_TAG.as_bytes());
        std::fs::write(path, bytes).unwrap();
        path.to_path_buf()
    }

    /// A job for `platforms` of a new project, with stand-in runners.
    fn job(dir: &std::path::Path, platforms: &[Platform]) -> (Workspace, ExportJob) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("game")).unwrap();
        crate::files::create_project(&dir.join("game")).unwrap();
        let ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        let bins = platforms.iter().map(|p| (*p, runner(&dir.join(format!("runner-{}", p.label())), if *p == Platform::Windows { b"MZ" } else { b"\x7fELF" }), false)).collect();
        let opts = ExportOpts { linux: platforms.contains(&Platform::Linux), windows: platforms.contains(&Platform::Windows), macos: false, zip: false, ..ExportOpts::default() };
        let project = Project { root: ws.project.root.clone(), config: ws.project.config.clone(), db: ws.project.db.clone() };
        let steps = platforms.iter().map(|p| Step::Platform(*p)).collect();
        let job = ExportJob { project, name: "Thread Test".into(), out: dir.join("out"), opts, bins, icon: Err("none in a test".into()), steps };
        (ws, job)
    }

    #[test]
    fn the_export_runs_on_its_thread_and_says_its_steps() {
        let dir = std::env::temp_dir().join(format!("rustpg-exportjob-{}", std::process::id()));
        let (_ws, job) = job(&dir, &[Platform::Linux, Platform::Windows]);
        assert_eq!(job.steps, [Step::Platform(Platform::Linux), Step::Platform(Platform::Windows)]);
        let running = job.spawn();
        let r = running.wait().unwrap();
        assert!(r.contains("Linux export: ") && r.contains("Windows export: "), "{r}");
        let linux = dir.join("out/thread-test");
        assert!(linux.join("thread-test").is_file() && linux.join(rustpg_engine::pack::PACK_FILE).is_file());
        assert!(dir.join("out").join(Platform::Windows.folder("thread-test")).join("thread-test.exe").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cancelled_export_stops_between_steps_and_leaves_nothing_half_written() {
        let dir = std::env::temp_dir().join(format!("rustpg-exportjob-cancel-{}", std::process::id()));
        let (_ws, first) = job(&dir, &[Platform::Linux, Platform::Windows]);
        // Cancelled while Linux is written: Linux is finished, Windows never started.
        let cancel = AtomicBool::new(false);
        let seen = Mutex::new(Vec::new());
        let r = first.run(
            &|p| {
                seen.lock().unwrap().push(p.clone());
                if p.step == Some("Linux") {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
            &cancel,
        );
        let e = r.unwrap_err();
        assert!(e.contains("Linux export: ") && e.contains("Cancelled: Windows not written."), "{e}");
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen[0], Progress { step: Some("Linux"), done: 0, total: 2 });
        assert_eq!(seen.last(), Some(&Progress { step: None, done: 1, total: 2 }));
        // What was written is whole (the program and its data); what wasn't is not there at all.
        let linux = dir.join("out/thread-test");
        assert!(linux.join("thread-test").is_file() && linux.join(rustpg_engine::pack::PACK_FILE).is_file());
        assert!(!dir.join("out").join(Platform::Windows.folder("thread-test")).exists());
        // Cancelled before it began: nothing at all.
        let (_ws, again) = job(&dir, &[Platform::Linux]);
        let e = again.run(&|_| {}, &AtomicBool::new(true)).unwrap_err();
        assert_eq!(e, "Exported without an icon: none in a test\nCancelled: Linux not written.");
        assert!(!dir.join("out").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_export_whose_package_failed_is_a_failed_one_that_says_which() {
        let dir = std::env::temp_dir().join(format!("rustpg-exportjob-package-{}", std::process::id()));
        let (_ws, mut job) = job(&dir, &[Platform::Linux]);
        // (No icon in a test: a package can't be made without one.)
        job.steps.push(Step::AppImage);
        let e = job.run(&|_| {}, &AtomicBool::new(false)).unwrap_err();
        let lines: Vec<&str> = e.lines().collect();
        assert_eq!(lines[0], "AppImage failed: none in a test");
        assert_eq!(lines[1], WRITTEN_BEFORE);
        assert!(lines.iter().any(|l| l.starts_with("Linux export: ")), "{e}");
        assert!(dir.join("out/thread-test/thread-test").is_file(), "the folder is written all the same");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_step_is_written_beside_the_target_and_moved_in_whole() {
        let dir = std::env::temp_dir().join(format!("rustpg-exportjob-staging-{}", std::process::id()));
        let (_ws, first) = job(&dir, &[Platform::Linux]);
        first.run(&|_| {}, &AtomicBool::new(false)).unwrap();
        let out = dir.join("out");
        let linux = out.join("thread-test");
        assert!(linux.join("thread-test").is_file());
        // An editor that quit half way through an export left its hidden folder, with a
        // half-written game in it (the earlier export beside it untouched).
        let (_ws, again) = job(&dir, &[Platform::Linux]);
        let left = out.join(format!(".thread-test-export-{}", std::process::id()));
        std::fs::create_dir_all(left.join("thread-test")).unwrap();
        std::fs::write(left.join("thread-test").join("half"), "half").unwrap();
        // (And one of an editor that is gone: no process has that number.)
        #[cfg(target_os = "linux")]
        std::fs::create_dir_all(out.join(".thread-test-export-4294967").join("thread-test")).unwrap();
        // The next export clears it and replaces the earlier one.
        let said = again.run(&|_| {}, &AtomicBool::new(false)).unwrap();
        assert!(said.contains(&linux.display().to_string()), "the result names where it is now: {said}");
        let names: Vec<String> = std::fs::read_dir(&out).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(!names.iter().any(|n| n.starts_with('.')), "nothing hidden is left: {names:?}");
        assert!(linux.join("thread-test").is_file() && !linux.join("half").exists());
        // A folder of that name that isn't an earlier export: refused before anything is written.
        let (_ws, third) = job(&dir, &[Platform::Linux]);
        let _ = std::fs::remove_dir_all(&linux);
        std::fs::create_dir_all(&linux).unwrap();
        std::fs::write(linux.join("mine.txt"), "keep").unwrap();
        let e = third.run(&|_| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains("not an earlier export"), "{e}");
        assert_eq!(std::fs::read_to_string(linux.join("mine.txt")).unwrap(), "keep");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_waits_while_the_game_is_exported() {
        let dir = std::env::temp_dir().join(format!("rustpg-exportjob-save-{}", std::process::id()));
        let (mut ws, _) = job(&dir, &[]);
        ws.project.config.name = "Changed".into();
        ws.defs_dirty = true;
        ws.exporting = true;
        assert!(ws.save_all().unwrap_err().contains("being exported"));
        assert!(ws.is_dirty() && ws.status.0.contains("being exported"), "{}", ws.status.0);
        assert_ne!(Project::load(&dir.join("game")).unwrap().config.name, "Changed");
        ws.exporting = false;
        ws.save_all().unwrap();
        assert!(!ws.is_dirty());
        assert_eq!(Project::load(&dir.join("game")).unwrap().config.name, "Changed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
