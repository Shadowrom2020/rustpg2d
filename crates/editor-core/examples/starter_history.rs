//! Writes `assets/starter_history.ron`: the fingerprints of every version of every starter
//! asset and script function the editor shipped since 0.41.0 (libraries filled by older editors
//! take the starter whole, so their versions aren't needed). *Update asset library* uses it to
//! tell assets the creator never touched (replaced) from those they changed (asked), and to find
//! the assets the starter set dropped. Run it after changing the starter library (the test
//! `starter_history_covers_the_starter` fails until then): the working tree's starter set is
//! added to the file, which only grows. `--reset` starts the file again from the working tree's
//! set alone.
//!
//! ```sh
//! cargo run -p rustpg-editor-core --example starter_history
//! ```

use std::path::{Path, PathBuf};

use anyhow::Result;
use rustpg_content::library::Bundle;
use rustpg_content::starter_update::{starter_bundle, StarterHistory};

const FOLDER: &str = "assets/starter_library";
const OUT: &str = "assets/starter_history.ron";

/// The working tree's starter folder.
fn starter_now(repo: &Path) -> Result<Bundle> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
        for e in std::fs::read_dir(dir)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out)?;
            } else {
                let rel = p.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
                out.push((rel, std::fs::read(&p)?));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(&repo.join(FOLDER), &repo.join(FOLDER), &mut files)?;
    let refs: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), b.as_slice())).collect();
    starter_bundle(&refs)
}

fn main() -> Result<()> {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let reset = std::env::args().any(|a| a == "--reset");
    let mut history = if reset { StarterHistory::default() } else { std::fs::read_to_string(repo.join(OUT)).ok().and_then(|t| StarterHistory::parse(&t).ok()).unwrap_or_default() };
    history.record(&starter_now(&repo)?);
    let text = history.to_ron()?;
    std::fs::write(repo.join(OUT), format!("// Written by `cargo run -p rustpg-editor-core --example starter_history`: every version of every\n// starter asset shipped since 0.41.0 (Update asset library). Don't edit by hand.\n{text}"))?;
    let versions: usize = history.assets.values().map(|h| h.defs.len()).sum();
    println!("{OUT}: {} assets ({versions} definition versions), {} script functions{}", history.assets.len(), history.functions.len(), if reset { " (started again from the working tree)" } else { "" });
    Ok(())
}
