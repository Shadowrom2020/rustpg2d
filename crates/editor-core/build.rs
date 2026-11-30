//! The manual's pictures (`Documentation/images`) are built into the editor like its text: this
//! writes the list of them, each with `include_bytes!`, for `manual.rs` (`manual::picture`).

use std::path::Path;

fn main() {
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("../../Documentation/images");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".webp") || n.ends_with(".png")).collect())
        .unwrap_or_default();
    names.sort();
    let mut out = String::from("&[\n");
    for n in &names {
        let path = dir.join(n).canonicalize().expect("a picture of the manual");
        out += &format!("    ({n:?}, include_bytes!({:?})),\n", path.display().to_string());
    }
    out += "]\n";
    let dest = Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("manual_pictures.rs");
    std::fs::write(dest, out).expect("writing the list of the manual's pictures");
}
