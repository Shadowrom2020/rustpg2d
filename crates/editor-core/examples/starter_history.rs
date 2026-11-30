//! Writes `assets/starter_history.ron`: the fingerprints of every version of every
//! starter asset and script function the editor ever shipped (every commit that changed the
//! starter set in the current branch's history or in a release tag's, read from git, plus the
//! working tree). Other local or remote branches are left out: their work isn't shipped, and a
//! run on one branch must not write another's unmerged versions into the file. *Update asset library* uses it to tell
//! assets the creator never touched (replaced) from those they changed (asked), and to find
//! the assets the starter set dropped. Run it after changing the starter library (the test
//! `starter_history_covers_the_starter` fails until then):
//!
//! ```sh
//! cargo run -p rustpg2d-editor-core --example starter_history
//! ```

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};
use rustpg2d_engine::library::Bundle;
use rustpg2d_engine::starter_update::{starter_bundle, StarterHistory};

const FOLDER: &str = "assets/starter_library";
/// Where the starter folder was until 0.36 (beside the 0.35 editor): older commits have it there.
const OLD_FOLDER: &str = "crates/editor/assets/starter_library";
const OUT: &str = "assets/starter_history.ron";

fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").current_dir(repo).args(args).output().context("running git")?;
    if !out.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8(out.stdout)?)
}

/// `git cat-file --batch`: blobs by `rev:path`.
struct Blobs {
    input: std::process::ChildStdin,
    output: BufReader<std::process::ChildStdout>,
}

impl Blobs {
    fn new(repo: &Path) -> Result<Blobs> {
        let mut child = Command::new("git").current_dir(repo).args(["cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        Ok(Blobs { input: child.stdin.take().unwrap(), output: BufReader::new(child.stdout.take().unwrap()) })
    }

    fn get(&mut self, spec: &str) -> Result<Option<Vec<u8>>> {
        writeln!(self.input, "{spec}")?;
        self.input.flush()?;
        let mut header = String::new();
        self.output.read_line(&mut header)?;
        if header.trim_end().ends_with("missing") {
            return Ok(None);
        }
        let size: usize = header.split_whitespace().nth(2).context("cat-file header")?.parse()?;
        let mut bytes = vec![0; size + 1];
        self.output.read_exact(&mut bytes)?;
        bytes.pop();
        Ok(Some(bytes))
    }
}

/// The starter set as it was at commit `rev`.
fn starter_at(repo: &Path, blobs: &mut Blobs, rev: &str) -> Result<Option<Bundle>> {
    for folder in [FOLDER, OLD_FOLDER] {
        let paths = git(repo, &["ls-tree", "-r", "--name-only", rev, "--", folder])?;
        if !paths.trim().is_empty() {
            let mut files: Vec<(String, Vec<u8>)> = Vec::new();
            for p in paths.lines() {
                if let Some(b) = blobs.get(&format!("{rev}:{p}"))? {
                    files.push((p.trim_start_matches(folder).trim_start_matches('/').to_string(), b));
                }
            }
            let refs: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), b.as_slice())).collect();
            return starter_bundle(&refs).map(Some);
        }
    }
    // (Before 0.11.0 the starter set was a package, `crates/editor/assets/starter.r2dpack`: tiles,
    // which this engine no longer reads. Their fingerprints are kept in the file.)
    Ok(None)
}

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
    // HEAD's ancestry (the steps toward the next release) and the release tags (what shipped).
    let mut revs: Vec<String> = git(&repo, &["log", "HEAD", "--tags=v*", "--full-history", "--format=%H", "--", FOLDER, OLD_FOLDER])?.lines().map(str::to_string).collect();
    revs.extend(git(&repo, &["tag", "--list", "v*"])?.lines().map(str::to_string));
    revs.sort();
    revs.dedup();
    let mut blobs = Blobs::new(&repo)?;
    // Versions this engine can no longer read (tile packages and 16 px art, before 0.21: their
    // converters are gone) keep the fingerprints an earlier run found: the file only grows.
    let mut history = std::fs::read_to_string(repo.join(OUT)).ok().and_then(|t| StarterHistory::parse(&t).ok()).unwrap_or_default();
    let (mut read, mut skipped) = (0, 0);
    for rev in &revs {
        match starter_at(&repo, &mut blobs, rev) {
            Ok(Some(b)) => {
                history.record(&b);
                read += 1;
            }
            Ok(None) => {}
            Err(e) => {
                eprintln!("skipped {rev}: {e:#}");
                skipped += 1;
            }
        }
    }
    history.record(&starter_now(&repo)?);
    let text = history.to_ron()?;
    std::fs::write(repo.join(OUT), format!("// Written by `cargo run -p rustpg2d-editor-core --example starter_history`: every version of every\n// starter asset ever shipped (Update asset library). Don't edit by hand.\n{text}"))?;
    let versions: usize = history.assets.values().map(|h| h.defs.len()).sum();
    println!("{OUT}: {} assets ({versions} definition versions), {} script functions, from {read} starter sets + the working tree ({skipped} skipped)", history.assets.len(), history.functions.len());
    Ok(())
}
