//! Fingerprints the engine sources so the editor can tell whether the game binary
//! it launches was built from the same engine (and thus reads the same map data).
//!
//! What is counted: everything that can change what a game reads or writes. The engine's sources with their shaders and
//! the `.ron` files built into it (its languages, the SRD's tables), the sources of `gfx` (the pictures and models a game
//! decodes, the names of keys and colours in its files) and the versions of the crates that read and write the files.
//! (Not the fonts, the emblem and the like: a game that has older ones reads the same files.)
use std::path::{Path, PathBuf};

/// The folders whose files are counted (from this crate's folder).
const FOLDERS: [&str; 3] = ["src", "lang", "../gfx/src"];

fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, files);
        } else if p.extension().is_some_and(|x| x == "rs" || x == "wgsl" || x == "ron") {
            files.push(p);
        }
    }
}

/// The files counted, in the same order everywhere.
pub fn counted() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in FOLDERS {
        walk(Path::new(dir), &mut files);
    }
    files.sort();
    files
}

/// The versions of the crates that define the on-disk formats, the scripts' language too (from the workspace's Cargo.lock):
/// an upgrade of one of them changes the fingerprint like an engine change would.
pub fn format_crate_versions() -> String {
    let Ok(lock) = std::fs::read_to_string("../../Cargo.lock") else { return String::new() };
    let mut out = String::new();
    let mut name = "";
    for line in lock.lines() {
        if let Some(n) = line.strip_prefix("name = ") {
            name = n.trim_matches('"');
        } else if let Some(v) = line.strip_prefix("version = ") {
            if matches!(name, "ron" | "postcard" | "lz4_flex" | "serde" | "glam" | "rhai") {
                out += &format!("{name} {v}\n");
            }
        }
    }
    out
}

fn main() {
    for dir in FOLDERS {
        println!("cargo:rerun-if-changed={dir}");
    }
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    // FNV-1a over paths and contents, then the format crates' versions.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in format_crate_versions().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    for f in &counted() {
        // `/` on every platform, so a Windows build fingerprints like a Linux one.
        let bytes = f.to_string_lossy().replace('\\', "/").into_bytes();
        for b in bytes.iter().chain(std::fs::read(f).unwrap_or_default().iter()) {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=RUSTPG_ENGINE_BUILD={h:016x}");
}
