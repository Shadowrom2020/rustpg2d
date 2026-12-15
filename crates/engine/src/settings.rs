//! Player options (graphics, sound, text): chosen in the game's Options menu and kept between
//! sessions per game in `$XDG_CONFIG_HOME/rustpg/<game>/settings.ron` (`~/.config/...`;
//! `$RUSTPG_SETTINGS_DIR` overrides the folder).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub fullscreen: bool,
    /// How much of the world the view shows: closer (larger), normal, or wider (more of it).
    pub view_size: ViewSize,
    /// The size of the windows, the HUD and their texts against the world, as a scale (0 = by the
    /// window's size, [`auto_interface_scale`]; else one of [`INTERFACE_SIZES`]).
    pub interface_size: f32,
    /// The world in three dimensions: the sun's shadows (None: as the device suits, on with a
    /// graphics card, off on a software renderer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadows: Option<bool>,
    /// The world in three dimensions: smooth edges (4x MSAA; None: as the device suits, as
    /// [`Settings::shadows`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smoothing: Option<bool>,
    /// The world in three dimensions: what stands at or over water mirrored in it (None: as the
    /// device suits, as [`Settings::shadows`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reflections: Option<bool>,
    /// How much of the textures' detail goes to the graphics card (`render::detail`): as the view
    /// shows it, all of it, or less to save memory.
    pub texture_detail: TextureDetail,
    pub show_fps: bool,
    /// Volumes 0..1.
    pub master_volume: f32,
    pub music_volume: f32,
    pub effects_volume: f32,
    /// Environmental sounds: rain and other weather.
    pub ambience_volume: f32,
    /// Dialog text speed multiplier (0 = instant).
    pub text_speed: f32,
    /// Screen shake, the red flash when hurt and the hit-stop (off for players who find them
    /// unpleasant).
    pub screen_effects: bool,
    /// Damage numbers rising from hits.
    pub damage_numbers: bool,
    /// Quest markers: over a quest's target, at the screen's edge, on the world map.
    pub quest_markers: bool,
    /// Keys the player changed (Options › Controls): action id -> key names; other actions keep
    /// their default keys.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub keys: std::collections::BTreeMap<String, Vec<String>>,
    /// Plugins' keys the player changed: `plugin/key` -> a key with its modifiers (`alt+q`), "" =
    /// none; the others keep the game's defaults.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub plugin_keys: std::collections::BTreeMap<String, String>,
    /// The language the player chose (code; None = the system's language if the game has it,
    /// else the game's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Accessibility: the size of what players read (dialogs, toasts, speech bubbles, captions,
    /// the item details): 0 = normal, 1 = large (125 %), 2 = larger (150 %).
    pub text_size: u8,
    /// Accessibility: sound effects with a caption show it (`SoundDef::caption`).
    pub captions: bool,
    /// Accessibility: the HUD, dialogs, toasts and captions on opaque dark panels with bright
    /// borders and plain colours; outlined damage numbers.
    pub high_contrast: bool,
    /// Accessibility: holding Attack keeps attacking, holding E keeps working a tree, a rock,
    /// a crop (in the world, not in dialogs or windows).
    pub hold_repeat: bool,
    /// Fights: the hero's reactions (Shield, Uncanny Dodge, Hellish Rebuke, Protection) by rule
    /// instead of asking each time.
    pub auto_reactions: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { fullscreen: false, view_size: ViewSize::Normal, interface_size: 0.0, shadows: None, smoothing: None, reflections: None, texture_detail: TextureDetail::Automatic, show_fps: false, master_volume: 1.0, music_volume: 0.8, effects_volume: 1.0, ambience_volume: 0.7, text_speed: 1.0, screen_effects: true, damage_numbers: true, quest_markers: true, keys: Default::default(), plugin_keys: Default::default(), language: None, text_size: 0, captions: false, high_contrast: false, hold_repeat: false, auto_reactions: false }
    }
}

/// How large the world is drawn ([`Settings::view_size`]): on top of the view's scale, which
/// follows the window's size (`render::iso::normal_scale`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ViewSize {
    /// A quarter larger: less of the world.
    Closer,
    #[default]
    Normal,
    /// A fifth smaller: more of the world.
    Wider,
}

impl ViewSize {
    pub const ALL: [ViewSize; 3] = [ViewSize::Closer, ViewSize::Normal, ViewSize::Wider];

    /// The scale it multiplies the view's with.
    pub fn factor(self) -> f32 {
        match self {
            ViewSize::Closer => 1.25,
            ViewSize::Normal => 1.0,
            ViewSize::Wider => 0.8,
        }
    }

    /// Its name in the Options menu.
    pub fn name(self) -> &'static str {
        match self {
            ViewSize::Closer => "Closer",
            ViewSize::Normal => "Normal",
            ViewSize::Wider => "Wider",
        }
    }
}
/// How much of the textures' detail goes to the graphics card ([`Settings::texture_detail`],
/// `render::detail`): the mipmap levels finer than the view shows are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextureDetail {
    /// As much as the window and the view size show: never less than a texel to a screen pixel.
    #[default]
    Automatic,
    /// Every level of every texture (as before 0.42).
    Full,
    /// At least one level less where the texture has the detail to spare (half the width).
    Half,
    /// At least two levels less where it has (a quarter of the width).
    Quarter,
}

impl TextureDetail {
    pub const ALL: [TextureDetail; 4] = [TextureDetail::Automatic, TextureDetail::Full, TextureDetail::Half, TextureDetail::Quarter];

    /// Its name in the Options menu (English; `Full` is a beard's name too: translated by its own key).
    pub fn name(self) -> &'static str {
        match self {
            TextureDetail::Automatic => "Automatic",
            TextureDetail::Full => "Full",
            TextureDetail::Half => "Half",
            TextureDetail::Quarter => "Quarter",
        }
    }

    /// Its word in `status` and `RUSTPG_TEXTURE_DETAIL`.
    pub fn word(self) -> &'static str {
        match self {
            TextureDetail::Automatic => "auto",
            TextureDetail::Full => "full",
            TextureDetail::Half => "half",
            TextureDetail::Quarter => "quarter",
        }
    }

    /// The option of a [`TextureDetail::word`] (or its name).
    pub fn parse(s: &str) -> Option<TextureDetail> {
        let s = s.trim();
        TextureDetail::ALL.into_iter().find(|d| d.word().eq_ignore_ascii_case(s) || d.name().eq_ignore_ascii_case(s))
    }

    /// The top levels skipped at least wherever the texture allows (Half 1, Quarter 2).
    pub fn floor(self) -> u32 {
        match self {
            TextureDetail::Automatic | TextureDetail::Full => 0,
            TextureDetail::Half => 1,
            TextureDetail::Quarter => 2,
        }
    }
}

/// The interface sizes offered (Options › Graphics): 0 = by the window's size, then scales.
pub const INTERFACE_SIZES: [f32; 10] = [0.0, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];

/// The interface's scale by the window's size (`w` × `h` points, without the interface's scale):
/// the layouts were made for 1280 x 720, so a window of that size is 1, 1920 x 1080 is 1.5 and
/// 3840 x 2160 is 3; smaller windows go down to 0.6 so the windows still fit. In steps of 0.05.
pub fn auto_interface_scale(w: f32, h: f32) -> f32 {
    let s = (w / 1280.0).min(h / 720.0).clamp(0.6, 4.0);
    (s * 20.0).floor() / 20.0
}

/// The largest interface scale at which the game's largest windows (the character window, about
/// 960 x 700 points with its tabs) still fit a window of `w` × `h` points: a chosen size larger than
/// that is drawn at this one. In steps of 0.05, at least 0.5.
pub fn largest_interface_scale(w: f32, h: f32) -> f32 {
    ((w / 960.0).min(h / 700.0) * 20.0).floor().max(10.0) / 20.0
}

/// Text sizes (Options › Accessibility): the scale and its name.
pub const TEXT_SIZES: [(f32, &str); 3] = [(1.0, "Normal"), (1.25, "Large"), (1.5, "Larger")];

/// Text speeds: slow, normal, fast, instant.
pub const TEXT_SPEEDS: [(f32, &str); 4] = [(0.5, "Slow"), (1.0, "Normal"), (2.0, "Fast"), (0.0, "Instant")];

impl Settings {
    /// The interface's scale in a window of `w` × `h` points ([`Settings::interface_size`]).
    pub fn interface_scale(&self, w: f32, h: f32) -> f32 {
        let s = if self.interface_size > 0.0 { self.interface_size.clamp(0.5, 4.0) } else { auto_interface_scale(w, h) };
        s.min(largest_interface_scale(w, h))
    }

    /// The scale of what players read ([`Settings::text_size`]).
    pub fn text_scale(&self) -> f32 {
        TEXT_SIZES.get(self.text_size as usize).map_or(1.0, |t| t.0)
    }

    /// Folder of a game's settings (by the game's name).
    pub fn dir(game_name: &str) -> Option<PathBuf> {
        if let Some(d) = std::env::var_os("RUSTPG_SETTINGS_DIR") {
            return Some(PathBuf::from(d).join(crate::release::slug(game_name)));
        }
        let base = crate::paths::config_base()?;
        let slug = crate::release::slug(game_name);
        Some(crate::paths::own_folder(&base).join(slug))
    }

    /// The saved settings of a game (defaults if there are none or they can't be read).
    pub fn load(game_name: &str) -> Settings {
        let Some(path) = Self::dir(game_name).map(|d| d.join("settings.ron")) else { return Settings::default() };
        match crate::sys::read_to_string(&path) {
            Ok(s) => ron::from_str(&s).unwrap_or_else(|e| {
                eprintln!("[settings] {}: {e}; using defaults", path.display());
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self, game_name: &str) -> anyhow::Result<PathBuf> {
        let dir = Self::dir(game_name).ok_or_else(|| anyhow::anyhow!("no home directory"))?;
        let path = dir.join("settings.ron");
        crate::project::write_ron(&path, self)?;
        Ok(path)
    }

    /// Effective volumes of music and effects (master applied).
    pub fn music(&self) -> f32 {
        (self.master_volume * self.music_volume).clamp(0.0, 1.0)
    }
    pub fn effects(&self) -> f32 {
        (self.master_volume * self.effects_volume).clamp(0.0, 1.0)
    }
    pub fn ambience(&self) -> f32 {
        (self.master_volume * self.ambience_volume).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_options_are_off_in_older_files() {
        // A settings file from before the Accessibility page: everything off, normal text.
        let old: Settings = ron::from_str("(zoom: 1.5, text_speed: 2.0)").unwrap();
        // (The zoom of 0.36 is gone: such a file shows the normal view.)
        assert_eq!(old.view_size, ViewSize::Normal);
        assert_eq!((old.text_size, old.captions, old.high_contrast, old.hold_repeat), (0, false, false, false));
        assert_eq!(old.text_scale(), 1.0);
        let larger = Settings { text_size: 2, captions: true, ..old };
        let back: Settings = ron::from_str(&ron::to_string(&larger).unwrap()).unwrap();
        assert_eq!((back.text_scale(), back.captions), (1.5, true));
        // Out of range: normal.
        assert_eq!(Settings { text_size: 9, ..Settings::default() }.text_scale(), 1.0);
    }

    /// A settings file of 0.36 with a gamepad's buttons and their style (the game is played with
    /// mouse and keyboard only since 0.40): it loads with its keys, and is written again without them.
    #[test]
    fn a_file_with_gamepad_entries_loads_and_loses_them() {
        let old = r#"(
    fullscreen: false,
    zoom: 1.5,
    show_fps: true,
    master_volume: 0.9,
    music_volume: 0.8,
    effects_volume: 1.0,
    ambience_volume: 0.7,
    text_speed: 2.0,
    screen_effects: true,
    damage_numbers: true,
    quest_markers: true,
    keys: {
        "attack": ["z"],
    },
    pad: {
        "attack": ["y"],
        "journal": ["lb"],
    },
    plugin_keys: {
        "minimap/toggle": "alt+n",
    },
    pad_style: "playstation",
    language: Some("de"),
    text_size: 1,
    captions: false,
    high_contrast: false,
    hold_repeat: false,
    auto_reactions: false,
)"#;
        let s: Settings = ron::from_str(old).unwrap();
        assert_eq!((s.show_fps, s.text_speed, s.text_size, s.language.as_deref()), (true, 2.0, 1, Some("de")));
        assert_eq!(s.keys.get("attack"), Some(&vec!["z".to_string()]));
        assert_eq!(s.plugin_keys.get("minimap/toggle").map(String::as_str), Some("alt+n"));
        let path = std::env::temp_dir().join(format!("rustpg_settings_pad_{}/settings.ron", std::process::id()));
        crate::project::write_ron(&path, &s).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("pad") && written.contains("\"attack\""), "{written}");
        assert_eq!(ron::from_str::<Settings>(&written).unwrap(), s);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_interface_follows_the_window_unless_chosen() {
        let auto = Settings::default();
        assert_eq!(auto.interface_size, 0.0);
        assert_eq!(auto.interface_scale(1280.0, 720.0), 1.0);
        assert_eq!(auto.interface_scale(1920.0, 1080.0), 1.5);
        assert_eq!(auto.interface_scale(3840.0, 2160.0), 3.0);
        // By the narrower side, never below 0.6, in steps of 0.05.
        assert_eq!(auto.interface_scale(2560.0, 1080.0), 1.5);
        assert_eq!(auto.interface_scale(1024.0, 768.0), 0.8);
        assert_eq!(auto.interface_scale(800.0, 450.0), 0.6);
        let chosen = Settings { interface_size: 1.25, ..auto.clone() };
        assert_eq!(chosen.interface_scale(3840.0, 2160.0), 1.25);
        let back: Settings = ron::from_str("(interface_size: 2.0)").unwrap();
        assert_eq!(back.interface_scale(3840.0, 2160.0), 2.0);
        // Never larger than the largest windows fit: the character window, 960 x 700.
        assert_eq!(chosen.interface_scale(1280.0, 720.0), 1.0);
        assert_eq!(chosen.interface_scale(1920.0, 1080.0), 1.25);
        assert_eq!(back.interface_scale(640.0, 360.0), 0.5);
        assert_eq!(auto.interface_scale(640.0, 360.0), 0.5);
    }

    #[test]
    fn round_trip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("rustpg_settings_{}", std::process::id()));
        std::env::set_var("RUSTPG_SETTINGS_DIR", &dir);
        assert_eq!(Settings::load("My Game"), Settings::default());
        let s = Settings { fullscreen: true, view_size: ViewSize::Wider, music_volume: 0.3, texture_detail: TextureDetail::Half, ..Default::default() };
        let path = s.save("My Game").unwrap();
        assert!(path.ends_with("my-game/settings.ron"));
        assert_eq!(Settings::load("My Game"), s);
        assert!(std::fs::read_to_string(&path).unwrap().contains("texture_detail: Half"));
        // Files from before the option: Automatic.
        assert_eq!(Settings::default().texture_detail, TextureDetail::Automatic);
        assert_eq!(TextureDetail::ALL.map(|d| TextureDetail::parse(d.word())), TextureDetail::ALL.map(Some));
        // Partial / older files fill in defaults.
        std::fs::write(&path, "(view_size: Closer)").unwrap();
        assert_eq!(Settings::load("My Game"), Settings { view_size: ViewSize::Closer, ..Default::default() });
        assert!((s.music() - 0.3).abs() < 1e-6);
        // Files from before the ambience volume get its default.
        std::fs::write(&path, "(effects_volume: 0.5)").unwrap();
        let old = Settings::load("My Game");
        assert_eq!((old.effects_volume, old.ambience_volume), (0.5, 0.7));
        assert!((Settings { master_volume: 0.5, ..old }.ambience() - 0.35).abs() < 1e-6);
        let _ = std::fs::remove_dir_all(dir);
    }
}
