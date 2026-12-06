//! Translating a game: the languages it is offered in with how far each is done, and a
//! language's table: every text players read, its translation beside it, written as
//! `lang/<code>.ron` (the engine's `lang.rs` reads it; an empty translation shows the original).

use std::collections::BTreeMap;
use std::path::PathBuf;

use rustpg2d_engine::lang::{self, LangFile};
use rustpg2d_engine::library;

use crate::workspace::Workspace;

/// A language the game is translated into.
#[derive(Clone, Debug, PartialEq)]
pub struct Language {
    pub code: String,
    /// Its own name ("Deutsch").
    pub name: String,
    /// Texts with a translation, and texts the game has.
    pub done: usize,
    pub total: usize,
    /// The menus, the HUD and the windows of the game itself are translated already (the
    /// engine has that language built in).
    pub builtin_ui: bool,
}

/// A language's translations, being worked on.
#[derive(Clone, Debug, PartialEq)]
pub struct LangTable {
    pub code: String,
    pub file: LangFile,
    /// The texts the game has, in the order they are listed.
    pub texts: Vec<String>,
    /// Translations of texts the game no longer has (kept until they are taken out).
    pub unused: Vec<String>,
    /// Something was typed that isn't in the file yet.
    pub dirty: bool,
}

impl LangTable {
    pub fn translation(&self, text: &str) -> &str {
        self.file.texts.get(text).map_or("", String::as_str)
    }

    pub fn set(&mut self, text: &str, translation: &str) {
        if self.translation(text) != translation {
            self.file.texts.insert(text.to_string(), translation.to_string());
            self.dirty = true;
        }
    }

    /// Texts that have no translation yet.
    pub fn missing(&self) -> usize {
        self.texts.iter().filter(|t| self.translation(t).is_empty()).count()
    }

    /// The texts that fit what is searched (in the original or the translation), those without
    /// a translation alone when `missing_only`.
    pub fn shown(&self, search: &str, missing_only: bool) -> Vec<&str> {
        let f = search.trim().to_lowercase();
        self.texts
            .iter()
            .map(String::as_str)
            .filter(|t| !missing_only || self.translation(t).is_empty())
            .filter(|t| f.is_empty() || t.to_lowercase().contains(&f) || self.translation(t).to_lowercase().contains(&f))
            .collect()
    }

    /// Takes out the translations of texts the game no longer has. Returns how many.
    pub fn drop_unused(&mut self) -> usize {
        let n = self.unused.len();
        for k in std::mem::take(&mut self.unused) {
            self.file.texts.remove(&k);
        }
        self.dirty |= n > 0;
        n
    }

    /// `de:missing=3/120:changed` for scripts.
    pub fn status(&self) -> String {
        format!("{}:missing={}/{}:{}", self.code, self.missing(), self.texts.len(), if self.dirty { "changed" } else { "saved" })
    }
}

/// Whether `code` can be a language's code (`de`, `pt-br`).
pub fn valid_code(code: &str) -> bool {
    code.len() >= 2 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Workspace {
    fn lang_path(&self, code: &str) -> PathBuf {
        self.project.root.join("lang").join(format!("{code}.ron"))
    }

    /// The languages the game is translated into, each with how far it is. (The texts are
    /// those of the project as it is saved: maps are read from their files.)
    pub fn languages(&self) -> Vec<Language> {
        let texts = lang::content_texts(&self.project);
        self.project
            .config
            .languages
            .iter()
            .filter(|c| **c != self.project.config.language)
            .map(|code| {
                let file = lang::load_file(&self.project.root, code).unwrap_or_default();
                let done = texts.iter().filter(|t| file.texts.get(*t).is_some_and(|v| !v.is_empty())).count();
                let name = if file.name.is_empty() { lang::language_name(code) } else { file.name.clone() };
                Language { code: code.clone(), name, done, total: texts.len(), builtin_ui: !lang::builtin_ui(code).is_empty() }
            })
            .collect()
    }

    /// The table of `code`: what its file has, with every text of the game (new ones empty).
    pub fn lang_table(&self, code: &str) -> Result<LangTable, String> {
        if !valid_code(code) {
            return Err(format!("\"{code}\" is not a language code (like de, fr or pt-br)"));
        }
        if code == self.project.config.language {
            return Err(format!("{code} is the language the game is written in"));
        }
        let texts: Vec<String> = lang::content_texts(&self.project).into_iter().collect();
        let (file, unused) = lang::template(&self.project, code, lang::load_file(&self.project.root, code));
        Ok(LangTable { code: code.to_string(), file, texts, unused, dirty: false })
    }

    /// Adds a language to the game (when it isn't one yet) and writes its file with every
    /// text, not translated yet. Everything is saved first, so the maps' texts are current.
    pub fn add_language(&mut self, code: &str) -> Result<String, String> {
        self.export_translation(code)
    }

    /// Takes a language off the game's list. Its file stays (what was translated isn't lost).
    pub fn remove_language(&mut self, code: &str) -> Result<String, String> {
        if !self.project.config.languages.iter().any(|c| c == code) {
            return Err(format!("the game isn't offered in \"{code}\""));
        }
        self.begin(&format!("Take the language {code} off the game"));
        self.project.config.languages.retain(|c| c != code);
        self.defs_dirty = true;
        Ok(format!("{code} is no longer offered; lang/{code}.ron stays, with what was translated"))
    }

    /// The asset library's translations into `code` of the texts of the library assets the project
    /// holds (its definitions as the project has them, the script functions of
    /// `scripts/library.rhai`): what fills a language's empty translations when it is added or
    /// updated. Empty when there is no library yet (adding a language doesn't make one).
    pub fn library_translations(&mut self, code: &str) -> BTreeMap<String, String> {
        if self.lib.lib.is_none() && !library::library_dir().join("project.ron").is_file() {
            return BTreeMap::new();
        }
        self.lib.ensure_loaded();
        let Some(lib) = self.lib.lib.as_ref() else { return BTreeMap::new() };
        let Some(file) = lang::load_file(&lib.root, code) else { return BTreeMap::new() };
        let mut held = rustpg2d_engine::defs::Database::default();
        for a in library::all_assets(&self.project.db).iter().filter(|a| library::exists(&lib.db, a)) {
            held.copy_from(&self.project.db, a.0, &a.1);
        }
        let scripts = std::fs::read_to_string(self.project.scripts_dir().join(library::LIBRARY_SCRIPT)).unwrap_or_default();
        let texts = lang::asset_texts(&held, [scripts.as_str()]);
        file.texts.into_iter().filter(|(k, v)| !v.is_empty() && texts.contains(k)).collect()
    }

    /// Fills the empty translations of `file` (a language `code`'s) from the asset library
    /// ([`Workspace::library_translations`]); never one that has a translation. Returns how many.
    pub(crate) fn fill_from_library(&mut self, code: &str, file: &mut LangFile) -> usize {
        let mut n = 0;
        for (k, v) in self.library_translations(code) {
            if let Some(have) = file.texts.get_mut(&k).filter(|t| t.is_empty()) {
                *have = v;
                n += 1;
            }
        }
        n
    }

    /// Writes a table as its language's file.
    pub fn save_lang_table(&mut self, table: &mut LangTable) -> Result<String, String> {
        let path = self.lang_path(&table.code);
        rustpg2d_engine::project::write_ron(&path, &table.file).map_err(|e| format!("{e:#}"))?;
        self.watch_note(&path);
        table.dirty = false;
        Ok(format!("lang/{}.ron: {}, {} not translated yet", table.code, crate::words::count_of(table.texts.len(), "text"), table.missing()))
    }
}

/// A font found for text the editor's own font can't draw (Japanese, Chinese, Korean…).
#[derive(Clone, Debug, PartialEq)]
pub struct FoundFont {
    /// Where it comes from: the project's font's name, or the file's.
    pub name: String,
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// The folders this computer keeps its fonts in.
fn system_font_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "windows") {
        let windir = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from);
        out.push(windir.join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            out.push(PathBuf::from(local).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        out.extend(["/System/Library/Fonts", "/System/Library/Fonts/Supplemental", "/Library/Fonts"].map(PathBuf::from));
        if let Some(h) = &home {
            out.push(h.join("Library/Fonts"));
        }
    } else {
        // (fontconfig's usual folders.)
        if let Some(d) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".local/share"))) {
            out.push(d.join("fonts"));
        }
        if let Some(h) = &home {
            out.push(h.join(".fonts"));
        }
        out.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/run/host/fonts"].map(PathBuf::from));
    }
    out
}

/// Font files under `dir` (a few folders deep).
fn font_files(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                font_files(&p, depth - 1, out);
            }
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc")) {
            out.push(p);
        }
    }
}

/// Words in the names of fonts that usually have Japanese, Chinese or Korean: looked at first.
const WIDE_FONT_HINTS: &[&str] = &["cjk", "droidsansfallback", "wqy", "wenquanyi", "msyh", "yahei", "msgothic", "yugoth", "meiryo", "malgun", "simsun", "simhei", "mingliu", "pingfang", "hiragino", "applesdgothic", "notosansjp", "notosanssc", "notosanstc", "notosanskr", "han", "gothic", "mincho", "song", "hei", "kai", "batang", "gulim", "unifont"];

/// The first of `files` that has every one of `chars` (hinted names first). Big collections are
/// read whole, so only the files that may have them are opened.
fn first_with(files: Vec<PathBuf>, chars: &[char]) -> Option<(PathBuf, Vec<u8>)> {
    let wide = chars.iter().any(|c| (*c as u32) >= 0x2E80);
    let hinted = |p: &PathBuf| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase().replace([' ', '-', '_'], "")).unwrap_or_default();
        WIDE_FONT_HINTS.iter().any(|h| n.contains(h))
    };
    let (mut first, rest): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| !wide || hinted(p));
    // (Regular before bold or light, Sans before Serif: the editor's text is plain.)
    first.sort_by_key(|p| {
        let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        (!n.contains("regular") as u8 + n.contains("bold") as u8 + n.contains("light") as u8 + n.contains("black") as u8 + n.contains("thin") as u8, n.contains("serif") as u8, n)
    });
    // (The others only up to a point: a computer may have thousands.)
    for p in first.into_iter().chain(rest.into_iter().take(400)) {
        let Ok(bytes) = std::fs::read(&p) else { continue };
        if rustpg2d_engine::fonts::Coverage::of(&bytes).is_some_and(|c| chars.iter().all(|ch| c.has(*ch))) {
            return Some((p, bytes));
        }
    }
    None
}

/// A font of this computer with every one of `chars`, `None` when there is none.
pub fn system_font_with(chars: &[char]) -> Option<FoundFont> {
    let mut files = Vec::new();
    for d in system_font_dirs() {
        font_files(&d, 4, &mut files);
    }
    let (path, bytes) = first_with(files, chars)?;
    Some(FoundFont { name: path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string()), path, bytes })
}

impl Workspace {
    /// One of the project's fonts (*Fonts*) that has every one of `chars`: the font the game
    /// shows that language in. `None` when none does.
    pub fn project_font_with(&self, chars: &[char]) -> Option<FoundFont> {
        // (The ones the game's roles name first.)
        let mut fonts: Vec<&rustpg2d_engine::fonts::FontDef> = self.project.db.fonts.iter().collect();
        let roles = serde_json::to_string(&self.project.config.fonts).unwrap_or_default();
        fonts.sort_by_key(|f| !roles.contains(&format!("\"{}\"", f.id)));
        for f in fonts {
            let path = self.project.root.join(&f.file);
            let Ok(bytes) = std::fs::read(&path) else { continue };
            if rustpg2d_engine::fonts::Coverage::of(&bytes).is_some_and(|c| chars.iter().all(|ch| c.has(*ch))) {
                return Some(FoundFont { name: if f.name.is_empty() { f.id.clone() } else { f.name.clone() }, path, bytes });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::refactor::RefKind;

    #[test]
    fn a_language_is_added_translated_and_counted() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-langs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.make_def(RefKind::Item, "Golden key", None).unwrap();
        ws.make_def(RefKind::Quest, "The lost ring", None).unwrap();
        ws.history_frame(None);
        assert!(ws.languages().is_empty());
        // What is no code, and the game's own language, are refused.
        assert!(ws.add_language("d").is_err() && ws.add_language(&ws.project.config.language.clone()).is_err());
        assert!(ws.lang_table("d e").is_err());
        // Added: on the game's list, its file written with every text, none translated.
        let said = ws.add_language("de").unwrap();
        assert!(said.starts_with("lang/de.ron: "), "{said}");
        let langs = ws.languages();
        assert_eq!((langs.len(), langs[0].code.as_str(), langs[0].name.as_str(), langs[0].done, langs[0].builtin_ui), (1, "de", "Deutsch", 0, true));
        assert!(langs[0].total >= 2);
        let mut table = ws.lang_table("de").unwrap();
        assert!(table.texts.iter().any(|t| t == "Golden key") && table.texts.iter().any(|t| t == "The lost ring"));
        assert_eq!((table.missing(), table.dirty), (table.texts.len(), false));
        // Translated and written: counted, and read by the game's own reader.
        table.set("Golden key", "Goldener Schlüssel");
        assert!(table.dirty && table.status().ends_with(":changed"));
        assert_eq!(table.shown("schlüssel", false), ["Golden key"]);
        assert!(!table.shown("", true).contains(&"Golden key"));
        ws.save_lang_table(&mut table).unwrap();
        assert!(!table.dirty);
        assert_eq!(ws.languages()[0].done, 1);
        let read = lang::load_file(&dir, "de").unwrap();
        assert_eq!(read.texts.get("Golden key").map(String::as_str), Some("Goldener Schlüssel"));
        // A text the game no longer has: its translation is kept until it is taken out.
        ws.run_line("defs.delete item golden_key").unwrap();
        ws.save_all();
        let mut table = ws.lang_table("de").unwrap();
        assert_eq!(table.unused, ["Golden key"]);
        assert_eq!(table.drop_unused(), 1);
        assert!(table.dirty && !table.file.texts.contains_key("Golden key"));
        // Taken off the list, the file stays.
        ws.remove_language("de").unwrap();
        assert!(ws.languages().is_empty() && dir.join("lang/de.ron").is_file());
        assert!(ws.remove_language("de").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_language_added_later_takes_the_librarys_translations_of_its_assets() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-langs-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in ["library", "game"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
            crate::files::create_project(&dir.join(part)).unwrap();
        }
        {
            let mut lib = Workspace::new(dir.join("library"), crate::Gpu::No).unwrap();
            lib.make_def(RefKind::Prop, "Lantern", None).unwrap();
            lib.make_def(RefKind::Prop, "Barrel", None).unwrap();
            lib.save_defs();
            let texts = [("Lantern", "Laterne"), ("Barrel", "Fass"), ("Lamp", "Lampe")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            rustpg2d_engine::project::write_ron(&dir.join("library/lang/de.ron"), &LangFile { name: "Deutsch".into(), texts, ..Default::default() }).unwrap();
        }
        let mut ws = Workspace::new(dir.join("game"), crate::Gpu::No).unwrap();
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&dir.join("library")).unwrap());
        // The lantern taken while the game had no German: no translation came with it.
        ws.library_add_many(&[(RefKind::Prop, "lantern".into())]).unwrap();
        ws.make_def(RefKind::Item, "Lamp", None).unwrap();
        ws.save_all();
        assert!(!dir.join("game/lang/de.ron").exists());
        // German added: the lantern's text is translated, the game's own lamp is not (the
        // library's "Lamp" is no asset the game took), the barrel isn't in the game at all.
        let said = ws.add_language("de").unwrap();
        assert!(said.contains("1 translated from the asset library"), "{said}");
        let table = ws.lang_table("de").unwrap();
        assert_eq!((table.translation("Lantern"), table.translation("Lamp")), ("Laterne", ""));
        assert!(!table.file.texts.contains_key("Barrel"));
        // A translation the game has stays as it is when the table is made again.
        let mut table = ws.lang_table("de").unwrap();
        table.set("Lantern", "Leuchte");
        ws.save_lang_table(&mut table).unwrap();
        let said = ws.export_translation("de").unwrap();
        assert!(!said.contains("asset library"), "{said}");
        assert_eq!(ws.lang_table("de").unwrap().translation("Lantern"), "Leuchte");
        // One emptied again is filled again.
        let mut table = ws.lang_table("de").unwrap();
        table.set("Lantern", "");
        ws.save_lang_table(&mut table).unwrap();
        ws.export_translation("de").unwrap();
        assert_eq!(ws.lang_table("de").unwrap().translation("Lantern"), "Laterne");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_font_for_what_the_editors_font_lacks_is_found_in_the_project_or_on_this_computer() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-langs-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_project(&dir).unwrap();
        let ws = Workspace::new(dir.clone(), crate::Gpu::No).unwrap();
        // A project without fonts of its own has none for them.
        assert!(ws.project_font_with(&['\u{65E5}', '\u{672C}']).is_none());
        // This computer: when it has a font with Japanese, it is found (and has them all).
        if let Some(f) = system_font_with(&['\u{65E5}', '\u{672C}', '\u{8A9E}']) {
            let c = rustpg2d_engine::fonts::Coverage::of(&f.bytes).unwrap();
            assert!(c.has('\u{65E5}') && c.has('\u{8A9E}'), "{}", f.path.display());
        }
        // Nothing has a character of the private use area beyond the planes.
        assert!(first_with(Vec::new(), &['\u{10FFFD}']).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
