//! `rustpg-editor --headless PROJECT` as its binary: a project that can't be opened is said and is a failure of its own
//! (exit code 1), no server, and the process ends whole. (0.45: it ended in a segmentation fault, the graphics device's
//! pipelines still being made while the process went.) Without a graphics device the same is asked of it.

use std::path::Path;
use std::process::Command;

/// The editor without a window on `project` with every folder of its own under `scratch`: its exit code (None: a signal
/// ended it) and what it said.
fn headless(scratch: &Path, project: &Path) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rustpg-editor"))
        // (Port 0: any free one, should the server start after all.)
        .args(["--headless".as_ref(), project.as_os_str(), "--mcp".as_ref(), "0".as_ref(), "--seconds".as_ref(), "1".as_ref()])
        .current_dir(scratch)
        .env("HOME", scratch.join("home"))
        .env("RUSTPG_EDITOR_CONFIG", scratch.join("cfg"))
        .env("RUSTPG_LIBRARY", scratch.join("lib"))
        .env("RUSTPG_SETTINGS_DIR", scratch.join("settings"))
        .env("RUSTPG_REPO", "0")
        .env("RUSTPG_FOLDER_PROJECTS", "1")
        .env("RUSTPG_MUTE", "1")
        .output()
        .expect("the editor starts");
    (out.status.code(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn a_refused_project_is_a_failure_and_no_crash() {
    let scratch = std::env::temp_dir().join(format!("rustpg-headless-refused-{}", std::process::id()));
    let old = scratch.join("old");
    for dir in [&old, &scratch.join("home")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    // (No `format`: written by a version before it was.)
    std::fs::write(old.join("project.ron"), r#"(name: "Old", start_map: "a", start_spawn: "start")"#).unwrap();
    let cases = [(old, "before 0.45.0"), (scratch.join("nothing"), "is not an R(ust)PG project")];
    let ended: Vec<_> = cases.iter().map(|(project, why)| (headless(&scratch, project), *why)).collect();
    let _ = std::fs::remove_dir_all(&scratch);
    for ((code, said), why) in ended {
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains(why), "it says why ({why}): {said}");
        assert!(!said.contains("listening on"), "no server: {said}");
    }
}
