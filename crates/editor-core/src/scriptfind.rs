//! Finding text in scripts: in the one being written (a script tab's find bar: Ctrl+F) and in
//! all the project's scripts at once, each hit with its file, line and the line's text.

use std::path::{Path, PathBuf};

use crate::workspace::Workspace;

/// One place a text was found in a script.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptHit {
    /// The file's name (`main.rhai`) and where it is.
    pub file: String,
    pub path: PathBuf,
    /// From 1.
    pub line: usize,
    /// Where the hit starts and ends in the file's text, in chars.
    pub at: usize,
    pub end: usize,
    /// The line it is on, trimmed.
    pub text: String,
}

/// Where `query` stands in `text`: char ranges, in order, not overlapping. Upper and lower case
/// are the same unless `case`.
pub fn find_in(text: &str, query: &str, case: bool) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    // (Char by char: lower case of a whole text may change its length.)
    let fold = |c: char| if case { c } else { c.to_lowercase().next().unwrap_or(c) };
    let t: Vec<char> = text.chars().map(fold).collect();
    let q: Vec<char> = query.chars().map(fold).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= t.len() {
        if t[i..i + q.len()] == q[..] {
            out.push((i, i + q.len()));
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The hits of `query` in one script's text.
pub fn hits_in(file: &str, path: &Path, text: &str, query: &str, case: bool) -> Vec<ScriptHit> {
    let found = find_in(text, query, case);
    if found.is_empty() {
        return Vec::new();
    }
    // Where each line starts, in chars.
    let mut starts = vec![0usize];
    for (k, c) in text.chars().enumerate() {
        if c == '\n' {
            starts.push(k + 1);
        }
    }
    let lines: Vec<&str> = text.split('\n').collect();
    found
        .into_iter()
        .map(|(at, end)| {
            let line = starts.partition_point(|s| *s <= at);
            ScriptHit { file: file.to_string(), path: path.to_path_buf(), line, at, end, text: lines.get(line - 1).map_or("", |l| l.trim()).to_string() }
        })
        .collect()
}

impl Workspace {
    /// `query` in every script of the project, file by file (in their order) and line by line.
    /// `instead`: a script's text as it is being written, in place of its file's.
    pub fn find_in_scripts(&self, query: &str, case: bool, instead: Option<(&Path, &str)>) -> Vec<ScriptHit> {
        let mut out = Vec::new();
        for path in self.project.script_files() {
            let text = match instead {
                Some((p, t)) if p == path => t.to_string(),
                _ => match std::fs::read_to_string(&path) {
                    Ok(t) => t.replace("\r\n", "\n"),
                    Err(_) => continue,
                },
            };
            let file = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            out.extend(hits_in(&file, &path, &text, query, case));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_found_in_a_script_and_in_all_of_them() {
        assert_eq!(find_in("Say say SAY", "say", false), [(0, 3), (4, 7), (8, 11)]);
        assert_eq!(find_in("Say say SAY", "say", true), [(4, 7)]);
        assert_eq!(find_in("aaaa", "aa", false), [(0, 2), (2, 4)]);
        assert!(find_in("abc", "", false).is_empty());
        // (Chars, not bytes: a sign before the hit.)
        assert_eq!(find_in("é fix", "fix", false), [(2, 5)]);
        let h = hits_in("a.rhai", Path::new("a.rhai"), "fn a() {\n    say(\"x\");\n}\n", "SAY", false);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].line, h[0].at, h[0].text.as_str()), (2, 13, "say(\"x\");"));
        // The example's scripts: every hit is where it says.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let ws = Workspace::new(root, crate::Gpu::No).unwrap();
        let hits = ws.find_in_scripts("add_var(\"pest_rats\"", false, None);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].file, "visual_scripts.rhai");
        let src = std::fs::read_to_string(&hits[0].path).unwrap();
        assert_eq!(src.lines().nth(hits[0].line - 1).unwrap().trim(), hits[0].text);
        assert_eq!(src.chars().skip(hits[0].at).take(hits[0].end - hits[0].at).collect::<String>(), "add_var(\"pest_rats\"");
        // A text being written counts instead of its file.
        let path = hits[0].path.clone();
        assert!(ws.find_in_scripts("add_var(\"pest_rats\"", false, Some((&path, "nothing here"))).is_empty());
        assert!(ws.find_in_scripts("fn ", false, None).len() > 5);
    }
}
