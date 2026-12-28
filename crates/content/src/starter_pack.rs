//! What the starter asset library's pack is made from and checked with: the files of a library
//! folder ([`folder_files`], read by `packs::starter_from_dir`), and the release's `SHA256SUMS`
//! ([`sum_for`], the editor's download of the pack).

use std::path::Path;

use anyhow::{Context, Result};

/// Files of a library folder that are not part of it: hidden files.
fn skipped(name: &str) -> bool {
    name.starts_with('.')
}

/// The files of a library folder (paths relative to it, `/` separators, sorted), without hidden
/// files.
pub fn folder_files(dir: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    walk(dir, dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    for e in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_string();
        if skipped(&name) {
            continue;
        }
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out)?;
        } else {
            let rel = p.strip_prefix(root).unwrap_or(&p).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            out.push((rel, std::fs::read(&p).with_context(|| format!("reading {}", p.display()))?));
        }
    }
    Ok(())
}

/// The SHA-256 a `SHA256SUMS` text (`sha256sum` output) gives for `file`, as lowercase hex.
pub fn sum_for(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file).then(|| hash.trim().to_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folders_files_are_read_without_hidden_ones() {
        let dir = std::env::temp_dir().join(format!("rustpg_starter_pack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib/defs")).unwrap();
        std::fs::write(dir.join("lib/project.ron"), "(name: \"Asset library\")").unwrap();
        std::fs::write(dir.join("lib/defs/fonts.ron"), "[]").unwrap();
        std::fs::write(dir.join("lib/.hidden"), "x").unwrap();
        let files = folder_files(&dir.join("lib")).unwrap();
        assert_eq!(files.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), vec!["defs/fonts.ron", "project.ron"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sums_are_found_by_file_name() {
        let sums = "abc123  rustpg-0.24.0.flatpak\nDEF456 *rustpg-starter-library-0.24.0.rpgpack\n";
        assert_eq!(sum_for(sums, &crate::packs::starter_file_name("0.24.0")).as_deref(), Some("def456"));
        assert_eq!(sum_for(sums, "other"), None);
    }
}
