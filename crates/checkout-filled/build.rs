//! Fills `example_project` from the starter library (`rustpg_checkout::fill`). What it can't do is a warning, not a failed
//! build: the tests that miss a file say so themselves.
use std::path::Path;

fn main() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    println!("cargo:rerun-if-changed=build.rs");
    let list = repo.join(rustpg_checkout::EXAMPLE).join(rustpg_checkout::LIST);
    println!("cargo:rerun-if-changed={}", list.display());
    match rustpg_checkout::fill(&repo) {
        Ok(filled) => {
            for line in filled.problems() {
                println!("cargo:warning={line}");
            }
        }
        Err(e) => println!("cargo:warning=example_project was not filled from the starter library: {e}"),
    }
    // (A file that is missing makes cargo run this again, as one newer than the last run does.)
    for rel in rustpg_checkout::listed(&repo).unwrap_or_default() {
        println!("cargo:rerun-if-changed={}", repo.join(rustpg_checkout::EXAMPLE).join(&rel).display());
        println!("cargo:rerun-if-changed={}", repo.join(rustpg_checkout::STARTER).join(&rel).display());
    }
}
