//! Project fonts: [`FontDef`] (`defs/fonts.ron`: a TTF / OTF file under `fonts/` with its
//! pixel size and licence) and [`FontRoles`] (`ProjectConfig::fonts`: which font the dialogs,
//! windows, HUD, title screen and numbers use, and the fallbacks tried per character). After a
//! project's own fonts the game draws with the fonts built into it ([`BUILTIN`], all under the SIL
//! Open Font License: Alegreya Sans, Alegreya, Cinzel, EB Garamond, IM FELL English Italic and
//! Noto Serif CJK cut to the runtime's texts; [`builtin_covers`]), then with `gfx`'s ProggyClean.
//! `runtime/text.rs` draws with them; the editor's problem check asks [`Coverage`].

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// A font file of the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FontDef {
    pub id: String,
    /// Name shown in the editor.
    #[serde(default)]
    pub name: String,
    /// TTF / OTF file, relative to the project root (`fonts/…`).
    pub file: String,
    /// The pixel size a pixel font is drawn for (its glyphs sit on that grid): drawn sizes snap
    /// to whole multiples of it, so it stays crisp. 0 = a smooth font, drawn at any size.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pixel: u32,
    /// Size against the built-in font: 1 = text asked for at 20 px is drawn at 20 px (before
    /// snapping); fonts that look small at the same size take more.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: f32,
    /// Moves the text down (+) or up (-) by this part of the drawn size, for fonts whose baseline
    /// sits differently from the built-in font's.
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub offset_y: f32,
    /// The font's licence text (a file under `fonts/`), exported with the font.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub license: String,
    /// Who made it ("monogram by datagoblin, CC0").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credit: String,
}

impl Default for FontDef {
    fn default() -> Self {
        FontDef { id: String::new(), name: String::new(), file: String::new(), pixel: 0, scale: 1.0, offset_y: 0.0, license: String::new(), credit: String::new() }
    }
}

impl FontDef {
    /// The editor's "+ New" value.
    pub fn fresh(id: &str) -> Self {
        FontDef { id: id.to_string(), name: id.to_string(), ..Default::default() }
    }

    /// The pixel size `size` (asked for as with the built-in font) is drawn at: scaled, and for
    /// a pixel font snapped to a whole multiple of its pixel size (at least once).
    pub fn draw_size(&self, size: f32) -> f32 {
        let s = size * if self.scale > 0.0 { self.scale } else { 1.0 };
        if self.pixel > 0 {
            let p = self.pixel as f32;
            (s / p).round().max(1.0) * p
        } else {
            s.round().max(1.0)
        }
    }
}

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_zero_f(v: &f32) -> bool {
    *v == 0.0
}

/// What a piece of text is: picks the font it is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Menus, windows, tooltips: everything without a role of its own.
    Ui,
    /// Dialog and choice boxes, speech bubbles, captions.
    Dialog,
    /// The HUD: bars, the action bar, toasts, numbers over heads.
    Hud,
    /// The game's name on the title screen.
    Title,
    /// The lettering of maps drawn on parchment (names of places, the map's title).
    Map,
    /// Numbers that stand alone: hit points, damage over heads, prices, money, a sheet's scores.
    Number,
}

impl Role {
    pub const ALL: [Role; 6] = [Role::Ui, Role::Dialog, Role::Hud, Role::Title, Role::Map, Role::Number];

    pub fn name(self) -> &'static str {
        match self {
            Role::Ui => "ui",
            Role::Dialog => "dialog",
            Role::Hud => "hud",
            Role::Title => "title",
            Role::Map => "map",
            Role::Number => "number",
        }
    }
}

/// Which fonts the game uses (`ProjectConfig::fonts`): font ids; empty = the built-in font for
/// `ui`, and `ui`'s font for the others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FontRoles {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ui: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dialog: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hud: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Tried per character, in order, when a role's font has no glyph for it (e.g. a CJK font);
    /// the built-in fonts come last. A role without a font of the project keeps its built-in
    /// font for the letters that one has and takes these for the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback: Vec<String>,
    /// The lettering of maps drawn on parchment (the UI skin's map look): names of places and
    /// the map's title, and the journal's pages. Letters it lacks come from the windows' font
    /// (`ui`), then the fallbacks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub map: String,
    /// Numbers that stand alone: hit points, damage over heads, prices, money, a sheet's scores
    /// (empty = the HUD's font when the project sets one, else the windows' font, else the
    /// built-in EB Garamond).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
}

impl FontRoles {
    pub fn is_empty(&self) -> bool {
        *self == FontRoles::default()
    }

    /// The font id a role is set to (empty: none).
    pub fn get(&self, role: Role) -> &str {
        match role {
            Role::Ui => &self.ui,
            Role::Dialog => &self.dialog,
            Role::Hud => &self.hud,
            Role::Title => &self.title,
            Role::Map => &self.map,
            Role::Number => &self.number,
        }
    }

    pub fn get_mut(&mut self, role: Role) -> &mut String {
        match role {
            Role::Ui => &mut self.ui,
            Role::Dialog => &mut self.dialog,
            Role::Hud => &mut self.hud,
            Role::Title => &mut self.title,
            Role::Map => &mut self.map,
            Role::Number => &mut self.number,
        }
    }

    /// The font a role draws with first: its own, else `ui`'s (numbers: the HUD's, then `ui`'s;
    /// empty = the built-in fonts).
    pub fn resolve(&self, role: Role) -> &str {
        let own = self.get(role);
        if !own.is_empty() {
            own
        } else if role == Role::Number && !self.hud.is_empty() {
            &self.hud
        } else {
            &self.ui
        }
    }

    /// The fonts a role tries in order (ids, without the built-in font at the end). The map's
    /// lettering tries the windows' font after its own (a lettering font may have no Cyrillic).
    pub fn chain(&self, role: Role) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let ui = (role == Role::Map).then_some(self.ui.as_str());
        for id in std::iter::once(self.resolve(role)).chain(ui).chain(self.fallback.iter().map(String::as_str)) {
            if !id.is_empty() && !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    /// Every font id used.
    pub fn ids(&self) -> impl Iterator<Item = &String> {
        [&self.ui, &self.dialog, &self.hud, &self.title, &self.map, &self.number].into_iter().chain(self.fallback.iter()).filter(|s| !s.is_empty())
    }
}

/// A font built into the game: what a role draws with when the project sets no font for it, and
/// what every role tries after the project's fonts.
pub struct Builtin {
    /// Its id in `status` (`fonts=`).
    pub id: &'static str,
    pub name: &'static str,
    pub bytes: &'static [u8],
    /// Size against the size asked for (as [`FontDef::scale`]): the layouts were made for the
    /// pixel font the game had before, whose letters are larger at a size.
    pub scale: f32,
    /// A CJK font: which glyph forms it has (the Japanese ones are tried first unless the language
    /// is Chinese).
    pub cjk: Option<Cjk>,
}

/// The glyph forms of a CJK font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cjk {
    Japanese,
    Chinese,
}

/// The fonts built into the game, all under the SIL Open Font License 1.1 (each licence beside
/// its file in `crates/engine/fonts/`, all of them in exported games' `rustpg2d-LICENSE.txt`:
/// [`crate::release::ENGINE_LICENSE`]). Made by `scripts/fonts/build.py`.
pub const BUILTIN: [Builtin; 8] = [
    Builtin { id: "sans", name: "Alegreya Sans", bytes: include_bytes!("../fonts/AlegreyaSans-Regular.ttf"), scale: 1.0, cjk: None },
    Builtin { id: "sans_medium", name: "Alegreya Sans Medium", bytes: include_bytes!("../fonts/AlegreyaSans-Medium.ttf"), scale: 1.0, cjk: None },
    Builtin { id: "serif", name: "Alegreya", bytes: include_bytes!("../fonts/Alegreya-Regular.ttf"), scale: 1.0, cjk: None },
    Builtin { id: "title", name: "Cinzel SemiBold", bytes: include_bytes!("../fonts/Cinzel-SemiBold.ttf"), scale: 0.9, cjk: None },
    Builtin { id: "numbers", name: "EB Garamond Medium", bytes: include_bytes!("../fonts/EBGaramond-Medium.ttf"), scale: 1.0, cjk: None },
    Builtin { id: "lettering", name: "IM FELL English Italic", bytes: include_bytes!("../fonts/IMFeENit28P.ttf"), scale: 1.0, cjk: None },
    Builtin { id: "cjk_ja", name: "Noto Serif CJK JP", bytes: include_bytes!("../fonts/NotoSerifCJKjp-Runtime.otf"), scale: 1.0, cjk: Some(Cjk::Japanese) },
    Builtin { id: "cjk_zh", name: "Noto Serif CJK SC", bytes: include_bytes!("../fonts/NotoSerifCJKsc-Runtime.otf"), scale: 1.0, cjk: Some(Cjk::Chinese) },
];

/// The built-in fonts a role tries in order (ids of [`BUILTIN`]), after the project's own.
pub fn builtin_chain(role: Role) -> &'static [&'static str] {
    match role {
        Role::Ui => &["sans", "numbers", "cjk_ja", "cjk_zh"],
        Role::Dialog => &["serif", "numbers", "cjk_ja", "cjk_zh"],
        Role::Hud => &["sans_medium", "numbers", "cjk_ja", "cjk_zh"],
        Role::Title => &["title", "numbers", "cjk_ja", "cjk_zh"],
        Role::Map => &["lettering", "serif", "numbers", "cjk_ja", "cjk_zh"],
        Role::Number => &["numbers", "sans_medium", "cjk_ja", "cjk_zh"],
    }
}

/// The id of the built-in lettering of maps (IM FELL English Italic) in `status` (`fonts=`).
pub const LETTERING_ID: &str = "lettering";

/// The built-in font `id` ([`BUILTIN`]).
pub fn builtin(id: &str) -> Option<&'static Builtin> {
    BUILTIN.iter().find(|b| b.id == id)
}

/// What the built-in fonts cover together (read once).
fn builtin_coverage() -> &'static Coverage {
    static COVER: std::sync::OnceLock<Coverage> = std::sync::OnceLock::new();
    COVER.get_or_init(|| {
        let mut all = Coverage::default();
        for b in &BUILTIN {
            if let Some(c) = Coverage::of(b.bytes) {
                all.chars.extend(c.chars);
            }
        }
        all
    })
}

/// Whether the game draws `c` without a project font: the built-in fonts ([`BUILTIN`]: Latin with
/// its extensions, Greek, Cyrillic, the characters of the runtime's Japanese and Chinese texts with
/// the kana) or `gfx`'s ProggyClean (Latin-1 and the euro sign).
pub fn builtin_covers(c: char) -> bool {
    proggy_covers(c) || builtin_coverage().has(c)
}

/// Whether `gfx`'s own font (ProggyClean, what is drawn when no font has a character) has `c`:
/// Latin-1 and the euro sign.
pub fn proggy_covers(c: char) -> bool {
    matches!(c as u32, 0x20..=0x7e | 0xa0..=0xff | 0x20ac)
}

/// Characters that need no glyph (line breaks, tabs, zero-width marks).
pub fn invisible(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}')
}

/// The characters a font file has glyphs for (from its character maps).
#[derive(Clone, Debug, Default)]
pub struct Coverage {
    chars: BTreeSet<u32>,
}

impl Coverage {
    /// Reads a TTF / OTF file's character maps; `None` if it is no font.
    pub fn of(bytes: &[u8]) -> Option<Coverage> {
        let face = ttf_parser::Face::parse(bytes, 0).ok()?;
        let mut chars = BTreeSet::new();
        for t in face.tables().cmap?.subtables {
            if t.is_unicode() {
                t.codepoints(|c| {
                    if t.glyph_index(c).is_some_and(|g| g.0 != 0) {
                        chars.insert(c);
                    }
                });
            }
        }
        Some(Coverage { chars })
    }

    /// Coverage of exactly these characters (tests, previews).
    pub fn from_chars(chars: impl IntoIterator<Item = char>) -> Coverage {
        Coverage { chars: chars.into_iter().map(|c| c as u32).collect() }
    }

    pub fn has(&self, c: char) -> bool {
        self.chars.contains(&(c as u32))
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_snap_to_the_pixel_grid() {
        let f = FontDef { pixel: 12, ..FontDef::fresh("m") };
        assert_eq!(f.draw_size(20.0), 24.0);
        assert_eq!(f.draw_size(16.0), 12.0);
        assert_eq!(f.draw_size(4.0), 12.0, "never below one pixel size");
        assert_eq!(f.draw_size(31.0), 36.0);
        let big = FontDef { scale: 1.5, ..f.clone() };
        assert_eq!(big.draw_size(16.0), 24.0);
        let smooth = FontDef { pixel: 0, ..f };
        assert_eq!(smooth.draw_size(20.4), 20.0);
    }

    #[test]
    fn roles_fall_back_to_ui_and_the_fallbacks() {
        let r = FontRoles { ui: "mono".into(), title: "big".into(), fallback: vec!["cjk".into(), "mono".into()], ..Default::default() };
        assert_eq!(r.chain(Role::Dialog), vec!["mono", "cjk"]);
        // Numbers: their own, else the HUD's, else the windows' font.
        assert_eq!(r.chain(Role::Number), vec!["mono", "cjk"]);
        let h = FontRoles { hud: "hud".into(), ..r.clone() };
        assert_eq!(h.chain(Role::Number), vec!["hud", "cjk", "mono"]);
        assert_eq!(r.chain(Role::Title), vec!["big", "cjk", "mono"]);
        assert!(FontRoles::default().chain(Role::Hud).is_empty());
        // The map's lettering: its own font, then the windows' font, then the fallbacks.
        let m = FontRoles { map: "fell".into(), ..r.clone() };
        assert_eq!(m.chain(Role::Map), vec!["fell", "mono", "cjk"]);
        assert_eq!(r.chain(Role::Map), vec!["mono", "cjk"]);
        assert!(FontRoles::default().is_empty());
    }

    #[test]
    fn the_builtin_fonts_cover_more_than_latin_1() {
        assert!("Grüße, Señor! 5 €".chars().all(builtin_covers));
        assert!("Zażółć gęślą jaźń, съешь же ещё".chars().all(builtin_covers));
        assert!("ようこそ".chars().all(builtin_covers));
        assert!(!builtin_covers('\u{10380}'), "Ugaritic is no script of the game's");
    }

    /// Every character of the engine's own language files (the runtime's texts) is in a built-in
    /// font: else `scripts/fonts/build.py` has to cut the CJK fonts again.
    #[test]
    fn the_builtin_fonts_cover_the_runtime_texts() {
        for code in crate::lang::builtin_codes() {
            let ui = crate::lang::builtin_ui(code);
            let missing: BTreeSet<char> = ui.values().flat_map(|t| t.chars()).filter(|&c| !invisible(c) && !builtin_covers(c)).collect();
            assert!(missing.is_empty(), "{code}: no built-in font has {missing:?}: run scripts/fonts/build.py");
        }
    }

    #[test]
    fn every_role_has_builtin_fonts_that_exist() {
        for r in Role::ALL {
            assert!(!builtin_chain(r).is_empty());
            for id in builtin_chain(r) {
                let b = builtin(id).unwrap_or_else(|| panic!("{id}"));
                assert!(Coverage::of(b.bytes).is_some_and(|c| c.len() > 300), "{id} is a font");
            }
        }
    }

    #[test]
    fn defaults_match_the_file_format() {
        let f: FontDef = ron::from_str("(id: \"a\", file: \"fonts/a.ttf\")").unwrap();
        assert_eq!(f, FontDef { id: "a".into(), file: "fonts/a.ttf".into(), ..Default::default() });
        let r: FontRoles = ron::from_str("()").unwrap();
        assert!(r.is_empty());
    }
}
