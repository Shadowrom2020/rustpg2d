//! `kit_build` for agents: the figure kit's build takes minutes (Blender smooths every figure), far
//! longer than a call may keep the editor's main thread. The main thread only finds the kit and
//! builds the command ([`plan`]); the agent thread runs it with a limit of its own ([`run`],
//! `RUSTPG_KIT_TIMEOUT`), the window going on meanwhile; then the main thread takes the built files
//! and definitions into the project ([`Workspace::mcp_kit_take`]) as one step of the history.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::kitmade::{base_of, merged, Built, Table};
use crate::workspace::Workspace;

use super::exec::Reply;
use super::tools::KitBuildParams;

/// How long the kit's build may take at most (seconds; `RUSTPG_KIT_TIMEOUT` overrides): the whole
/// kit is a few hundred figures at about eight seconds each.
pub const DEFAULT_TIMEOUT: u64 = 3600;

/// A kit build ready to start.
pub struct KitPlan {
    pub cmd: std::process::Command,
    /// The scratch folder the build writes into; removed when the build is taken (or fails).
    pub out: PathBuf,
    /// The kit's folder: its `built.json` says what it built the last time.
    pub kit: PathBuf,
    pub ids: Vec<String>,
    pub timeout: Duration,
    /// Told when the build is over (the agents page shows the whole call's time).
    pub finish: Option<std::sync::Arc<super::Finish>>,
}

/// A build that ended well: what the main thread takes into the project.
pub struct KitBuilt {
    pub out: PathBuf,
    /// The kit's folder ([`KitPlan::kit`]).
    pub kit: PathBuf,
    pub ids: Vec<String>,
    /// How long the build took.
    pub took: Duration,
}

/// The scratch folder goes however a build ends (a client that disconnects drops the run half-way).
pub struct KitScratch(pub PathBuf);

impl Drop for KitScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static BUILDS: AtomicU32 = AtomicU32::new(0);

/// The build's limit: `RUSTPG_KIT_TIMEOUT` seconds, else [`DEFAULT_TIMEOUT`].
pub fn timeout() -> Duration {
    Duration::from_secs(std::env::var("RUSTPG_KIT_TIMEOUT").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(DEFAULT_TIMEOUT))
}

/// Main thread: the command that builds `ids` of the kit in `kit` (its `build.py`) with `python`.
pub fn plan(python: &str, kit: &Path, ids: Vec<String>, timeout: Duration) -> KitPlan {
    let out = std::env::temp_dir().join(format!("rustpg-kit-{}-{}", std::process::id(), BUILDS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&out);
    let mut cmd = std::process::Command::new(python);
    cmd.arg(kit.join("build.py")).arg("--out").arg(&out).args(&ids);
    KitPlan { cmd, out, kit: kit.to_path_buf(), ids, timeout, finish: None }
}

/// Agent thread: runs the build, at most its limit, and says what went wrong in a sentence.
pub async fn run(plan: KitPlan) -> Result<KitBuilt, String> {
    let KitPlan { cmd, out, kit, ids, timeout, finish: _ } = plan;
    let scratch = KitScratch(out);
    let python = cmd.get_program().to_string_lossy().into_owned();
    let mut cmd = tokio::process::Command::from(cmd);
    cmd.stdin(std::process::Stdio::null()).kill_on_drop(true);
    let started = std::time::Instant::now();
    let child = cmd.output();
    let run = match tokio::time::timeout(timeout, child).await {
        Err(_) => return Err(format!("the kit's build was stopped after {} s (RUSTPG_KIT_TIMEOUT raises the limit; name only the ids you changed)", timeout.as_secs())),
        Ok(Err(e)) => return Err(format!("starting {python}: {e} (the kit needs python3 with numpy)")),
        Ok(Ok(run)) => run,
    };
    if !run.status.success() {
        let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        return Err(format!("the kit's build failed:\n{}", said.trim()));
    }
    let out = scratch.0.clone();
    std::mem::forget(scratch);
    Ok(KitBuilt { out, kit, ids, took: started.elapsed() })
}

impl Workspace {
    /// `kit_build`, on the main thread: finds the kit and plans its build (the agent thread runs it).
    pub(crate) fn mcp_kit_build(&mut self, p: KitBuildParams) -> Result<Reply, String> {
        self.mcp_writable()?;
        let kit = std::env::var_os("RUSTPG_KIT").map(PathBuf::from).or_else(|| crate::repo_mode::root().map(|r| r.join("scripts/art/kit"))).filter(|k| k.join("build.py").is_file());
        let kit = kit.ok_or("the figure kit's sources (scripts/art/kit with build.py) aren't here: start the editor in the R(ust)PG repository, or set RUSTPG_KIT to the kit's folder")?;
        let python = std::env::var("RUSTPG_PYTHON").unwrap_or_else(|_| "python3".into());
        Ok(Reply::KitPlan(Box::new(plan(&python, &kit, p.ids.unwrap_or_default(), timeout()))))
    }

    /// Takes a finished build into the project: the files under `models/`, the definitions with what was
    /// changed by hand on them laid over (`kitmade::merged`: made clips, fits, proportions, the project's
    /// own bodies a piece fits), how the items that use the kit's item models are held. Saves.
    pub(crate) fn mcp_kit_take(&mut self, built: KitBuilt) -> Result<Reply, String> {
        let _scratch = KitScratch(built.out.clone());
        self.mcp_writable()?;
        let out = &built.out;
        /// How the kit says an item model is held (`gear.json`).
        #[derive(serde::Deserialize)]
        struct Hold {
            file: String,
            grip: [f32; 3],
            axis: [f32; 3],
            front: [f32; 3],
        }
        let defs: Vec<rustpg_engine::defs::ModelDef> = serde_json::from_str(&std::fs::read_to_string(out.join("kit.json")).map_err(|e| format!("reading kit.json: {e}"))?).map_err(|e| format!("kit.json: {e}"))?;
        let holds: Vec<Hold> = match std::fs::read_to_string(out.join("gear.json")) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("gear.json: {e}"))?,
            Err(_) => Vec::new(),
        };
        if !built.ids.is_empty() && defs.is_empty() && holds.is_empty() {
            return Err(format!("the kit has no model named {}", built.ids.join(", ")));
        }
        let dir = self.project.root.join("models");
        std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        let mut files = 0;
        for f in std::fs::read_dir(out.join("models")).map_err(|e| format!("the kit's build wrote no models: {e}"))?.flatten() {
            std::fs::read(f.path()).and_then(|b| crate::files::write_file(dir.join(f.file_name()), b)).map_err(|e| format!("copying {}: {e}", f.path().display()))?;
            rustpg_engine::sys::file_changed(&dir.join(f.file_name()));
            files += 1;
        }
        let names: Vec<String> = defs.iter().map(|d| d.id.clone()).collect();
        // (What the kit built last: this editor's own last build of it, else the kit's table, else the one the editor carries.)
        let table = std::fs::read_to_string(built.kit.join("built.json")).ok().and_then(|t| match Table::read(&t) {
            Ok(t) => Some(t),
            Err(e) => {
                rustpg_engine::say!(Editor, "{e}");
                None
            }
        });
        let table = table.as_ref().unwrap_or(Table::own());
        let mut kept = Vec::new();
        for d in defs {
            let fresh = Built::of(&d);
            match self.project.db.models.iter_mut().find(|m| m.id == d.id) {
                Some(m) => {
                    let base = base_of(m, self.made.kit.get(&d.id), table.get(&d.id));
                    let new = merged(m, base, d, |f| table.get(f).is_some() || names.iter().any(|n| n == f));
                    if Built::of(&new) != fresh || new.part.as_ref().is_some_and(|p| !p.fitted.is_empty()) {
                        kept.push(new.id.clone());
                    }
                    self.made.kit.insert(new.id.clone(), fresh);
                    *m = new;
                }
                None => {
                    self.made.kit.insert(d.id.clone(), fresh);
                    self.project.db.models.push(d);
                }
            }
        }
        // The gear: every item that uses one of its model files is held as the kit says.
        let mut held = 0;
        for h in &holds {
            for it in self.project.db.items.iter_mut() {
                if let Some(m) = it.model.as_mut().filter(|m| m.file == h.file) {
                    (m.grip, m.axis, m.front) = (h.grip, h.axis, h.front);
                    held += 1;
                }
            }
        }
        self.project.db.reindex();
        self.defs_dirty = true;
        self.reload_assets();
        let shown = if names.len() > 12 { format!("{} … ({} models)", names[..12].join(", "), names.len()) } else { names.join(", ") };
        self.mcp_after_write(format!(
            "Built {files} files of the figure kit in {:.0} s and wrote their definitions: {shown}; {}{held} item(s) hold the kit's {} item model(s) as it says. Look at one with model_sheet and check it with model_check.",
            built.took.as_secs_f32(),
            if kept.is_empty() { String::new() } else { format!("what was changed by hand on {} is kept ({}{}); ", crate::words::count_of(kept.len(), "model"), kept[..kept.len().min(12)].join(", "), if kept.len() > 12 { "…" } else { "" }) },
            holds.len()
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A stand-in for the kit: a shell script in place of `build.py` that waits, then writes what
    /// the real build writes (`kit.json`, `gear.json`, `models/`), so the mechanism is tested
    /// without Python, numpy or Blender.
    fn stand_in(dir: &Path, wait: &str) -> PathBuf {
        let kit = dir.join("kit");
        std::fs::create_dir_all(&kit).unwrap();
        let script = format!(
            "out=$2\nsleep {wait}\nmkdir -p \"$out/models\"\nprintf 'glTF' > \"$out/models/stand_in.glb\"\n\
             printf '[{{\"id\":\"stand_in\",\"file\":\"models/stand_in.glb\"}}]' > \"$out/kit.json\"\n\
             printf '[{{\"file\":\"models/sword.glb\",\"grip\":[1,2,3],\"axis\":[0,0,1],\"front\":[0,1,0]}}]' > \"$out/gear.json\"\n"
        );
        std::fs::write(kit.join("build.py"), script).unwrap();
        kit
    }

    fn project(name: &str) -> (PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("rustpg-mcp-kit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir.join("game")).unwrap();
        let ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        (dir, ws)
    }

    fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    /// The build runs beside the main thread for as long as it takes (here past a second), and
    /// what it wrote then arrives in the project; its scratch folder is gone afterwards.
    #[test]
    fn a_kit_build_runs_beside_the_editor_and_is_taken_after() {
        let (dir, mut ws) = project("take");
        let kit = stand_in(&dir, "1.2");
        let plan = plan("sh", &kit, vec!["stand_in".into()], Duration::from_secs(30));
        let out = plan.out.clone();
        let built = block_on(run(plan)).expect("the stand-in builds");
        assert!(built.took >= Duration::from_secs(1), "the build ran its whole time: {:?}", built.took);
        let said = match ws.mcp_kit_take(built) {
            Ok(Reply::Text(t)) => t,
            Ok(_) => panic!("a text reply"),
            Err(e) => panic!("{e}"),
        };
        assert!(said.starts_with("Built 1 files of the figure kit"), "{said}");
        assert!(said.contains("stand_in"), "{said}");
        assert!(ws.project.db.model("stand_in").is_some(), "the definition is in the project");
        assert!(ws.project.root.join("models/stand_in.glb").is_file(), "the file is in the project");
        assert!(!out.exists(), "the scratch folder is gone");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What was changed by hand on a kit model stays when a build is taken; the kit's own changes since `built.json` arrive, also twice in a row, and also
    /// when the kit's table still says what it built before.
    #[test]
    fn a_build_keeps_what_was_changed_by_hand() {
        use rustpg_engine::defs::ModelDef;
        let (dir, mut ws) = project("byhand");
        let kit = dir.join("kit");
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::write(kit.join("built.json"), r#"{"clips": [[{"anim": "walk", "clip": "W", "fps": 12}]], "models": {"man": {"clips": 0}, "hat": {}}}"#).unwrap();
        let def = |json: &str| serde_json::from_str::<ModelDef>(json).unwrap();
        ws.project.db.models.push(def(
            r#"{"id": "man", "file": "models/man.glb", "clip_files": ["models/man_made.glb"], "clips": [{"anim": "walk", "clip": "W", "fps": 12}, {"anim": "wave", "clip": "wave", "fps": 12, "as_made": true}], "bone_scales": [{"bone": "Hips", "width": 1.2, "depth": 1}]}"#,
        ));
        ws.project.db.models.push(ModelDef { bone_scales: vec![], ..ModelDef::new("man_stout", "models/man.glb") });
        ws.project.db.models.push(def(r#"{"id": "hat", "file": "models/hat.glb", "part": {"slot": "headwear", "fits": ["man", "man_stout"], "fitted": [{"scale": 1.1}]}}"#));
        ws.project.db.reindex();
        std::fs::create_dir_all(ws.project.root.join("models")).unwrap();
        std::fs::write(ws.project.root.join("models/man_made.glb"), "made here").unwrap();
        for (k, clip) in ["W2", "W3"].into_iter().enumerate() {
            let out = dir.join(format!("out{k}"));
            std::fs::create_dir_all(out.join("models")).unwrap();
            std::fs::write(out.join("models/man.glb"), "glTF").unwrap();
            std::fs::write(out.join("kit.json"), format!(r#"[{{"id": "man", "file": "models/man.glb", "clips": [{{"anim": "walk", "clip": "{clip}", "fps": 12}}]}}, {{"id": "hat", "file": "models/hat.glb", "part": {{"slot": "headwear", "fits": ["man"]}}}}]"#)).unwrap();
            let Ok(Reply::Text(said)) = ws.mcp_kit_take(KitBuilt { out, kit: kit.clone(), ids: vec![], took: Duration::ZERO }) else { panic!("taken") };
            assert!(said.contains("what was changed by hand on 2 models is kept (man, hat); "), "{said}");
            let man = ws.project.db.model("man").unwrap();
            assert_eq!(man.clips.iter().map(|c| (c.anim.as_str(), c.clip.as_str())).collect::<Vec<_>>(), [("walk", clip), ("wave", "wave")]);
            assert!(man.clip_files == ["models/man_made.glb"] && man.bone_scales.len() == 1 && ws.project.db.model("man_stout").is_some());
            let hat = ws.project.db.model("hat").unwrap().part.as_ref().unwrap();
            assert!(hat.fits == ["man", "man_stout"] && hat.fitted.len() == 1);
            assert_eq!(std::fs::read_to_string(ws.project.root.join("models/man_made.glb")).unwrap(), "made here");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A build that takes longer than its limit is stopped, and the project is not touched.
    #[test]
    fn a_kit_build_past_its_limit_is_stopped() {
        let (dir, ws) = project("limit");
        let kit = stand_in(&dir, "20");
        let plan = plan("sh", &kit, vec![], Duration::from_secs(1));
        let out = plan.out.clone();
        let started = std::time::Instant::now();
        let err = block_on(run(plan)).err().expect("stopped");
        assert!(started.elapsed() < Duration::from_secs(10), "stopped at the limit, not at the build's end");
        assert!(err.contains("stopped after 1 s"), "{err}");
        assert!(ws.project.db.model("stand_in").is_none());
        assert!(!out.exists(), "the scratch folder is gone");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A build that fails says what it printed.
    #[test]
    fn a_failed_kit_build_says_why() {
        let (dir, _ws) = project("fail");
        let kit = dir.join("kit");
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::write(kit.join("build.py"), "echo 'no numpy here' >&2\nexit 3\n").unwrap();
        let err = block_on(run(plan("sh", &kit, vec![], Duration::from_secs(30)))).err().expect("failed");
        assert!(err.contains("the kit's build failed") && err.contains("no numpy here"), "{err}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
