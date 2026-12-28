//! Textures: picture files and sprite sheets ([`TextureDef`]) and the pictures taken from them ([`TextureRef`]).

use super::*;

/// The largest [`TextureDef::scale`]: pictures at 8 image pixels per world pixel (the look study).
pub const SHEET_SCALE_MAX: u32 = 8;

/// A texture: a picture file of the project that the engine draws. Cut into several equally
/// sized frames (an effect's animation, emotions, a skin's parts, variants) it is a sprite sheet;
/// a texture of one frame is drawn whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TextureDef {
    pub id: String,
    pub image: String,
    /// Frame size in image pixels.
    pub frame_w: u32,
    pub frame_h: u32,
    /// Image pixels per world pixel (1 to 8: 1 = a pixel per world pixel; 8 = the painted
    /// pictures of the new look, a tile's 32 world pixels painted 256 pixels wide). Positions,
    /// hitboxes and tiles stay in world pixels.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: u32,
    /// What the texture is for (emotion icons over heads, or anything else).
    #[serde(default, skip_serializing_if = "TextureKind::is_texture")]
    pub kind: TextureKind,
    /// Named frame ranges of a sprite sheet (animations, e.g. a walk's frames): offered by the *Effect* /
    /// *Fly* actions and the `tag` option of `effect()` / `fly()`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<FrameTag>,
}

/// A named animation of a sprite sheet: frames `first..=last` at `fps`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FrameTag {
    pub name: String,
    pub first: u32,
    pub last: u32,
    pub fps: f32,
}

/// The serde defaults for the optional fields; `frame_w` / `frame_h` (required in files) are one
/// tile. The editor's "+ New" value is [`TextureDef::fresh`].
impl Default for TextureDef {
    fn default() -> Self {
        TextureDef { id: String::new(), image: String::new(), frame_w: crate::project::TILE_SIZE, frame_h: crate::project::TILE_SIZE, scale: 1, kind: TextureKind::Texture, tags: Vec::new() }
    }
}

impl TextureDef {
    pub fn new(id: &str, image: &str, frame_w: u32, frame_h: u32) -> Self {
        TextureDef { id: id.into(), image: image.into(), frame_w, frame_h, ..Default::default() }
    }

    /// A new texture as the editor creates it (one-tile frames).
    pub fn fresh(id: &str) -> Self {
        Self::new(id, "textures/new.png", crate::project::TILE_SIZE, crate::project::TILE_SIZE)
    }
    /// "goblin_scout" -> "Goblin scout": the id as a label, for pickers.
    pub fn label(&self) -> String {
        let s = self.id.replace('_', " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

/// Role of a texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TextureKind {
    /// Anything else: props, effects, skins, pictures.
    #[default]
    Texture,
    /// Emotion icons shown over characters' heads: every tag (named frame range) is an emotion
    /// (`emote(target, "joy")`, the *Show emotion* action).
    Emotions,
}

impl TextureKind {
    pub const ALL: [TextureKind; 2] = [TextureKind::Texture, TextureKind::Emotions];
    pub fn label(self) -> &'static str {
        match self {
            TextureKind::Texture => "Texture",
            TextureKind::Emotions => "Emotions (icons over heads)",
        }
    }
    fn is_texture(&self) -> bool {
        *self == TextureKind::Texture
    }
}

/// A picture drawn from a texture: a block of `w × h` frames (cells) of it, starting at `frame`
/// (its top-left cell; a texture of one frame: frame 0, drawn whole). A block of several cells of
/// a sprite sheet makes a prop bigger than one frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TextureRef {
    /// The texture's id.
    pub texture: String,
    pub frame: u32,
    /// Width in cells (0 or 1 = single cell).
    #[serde(default = "one_cell", skip_serializing_if = "is_one")]
    pub w: u32,
    /// Height in cells.
    #[serde(default = "one_cell", skip_serializing_if = "is_one")]
    pub h: u32,
}

impl TextureRef {
    /// No texture chosen.
    pub fn is_empty(&self) -> bool {
        self.texture.is_empty()
    }
}

fn one_cell() -> u32 {
    1
}
fn is_one(v: &u32) -> bool {
    *v <= 1
}

impl TextureRef {
    pub fn new(texture: &str, frame: u32) -> Self {
        TextureRef { texture: texture.into(), frame, w: 1, h: 1 }
    }
    /// A `w × h` cell block.
    pub fn block(texture: &str, frame: u32, w: u32, h: u32) -> Self {
        TextureRef { texture: texture.into(), frame, w, h }
    }
    /// Size in cells, at least 1×1.
    pub fn cells(&self) -> (u32, u32) {
        (self.w.max(1), self.h.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sheets of older files are 1x; 1x isn't written out, 2x round-trips.
    #[test]
    fn sheet_scale() {
        let s: TextureDef = ron::from_str(r#"(id: "s", image: "textures/s.png", frame_w: 32, frame_h: 48)"#).unwrap();
        assert_eq!(s.scale, 1);
        assert!(!ron::to_string(&s).unwrap().contains("scale"));
        let hd = TextureDef { scale: 2, ..TextureDef::new("hd", "textures/hd.png", 64, 96) };
        let back: TextureDef = ron::from_str(&ron::to_string(&hd).unwrap()).unwrap();
        assert_eq!(back, hd);
    }

    #[test]
    fn multi_cell_textures() {
        // Older definitions have no size: single cell.
        let old: TextureRef = ron::from_str(r#"(texture: "props", frame: 3)"#).unwrap();
        assert_eq!(old.cells(), (1, 1));
        let big = TextureRef::block("props", 24, 3, 4);
        let s = ron::to_string(&big).unwrap();
        assert_eq!(ron::from_str::<TextureRef>(&s).unwrap(), big);
        // Single-cell pictures don't write the size fields.
        assert!(!ron::to_string(&TextureRef::new("items", 1)).unwrap().contains("w:"));
        assert_eq!(TextureRef::default().cells(), (1, 1));
    }
}
