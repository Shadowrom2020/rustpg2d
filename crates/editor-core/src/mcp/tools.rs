//! The tool catalogue agents see: one thin `#[tool]` per tool that turns its parameters into a
//! [`Call`] for the main thread. The parameter structs' doc comments become the JSON schema
//! descriptions, so they are written for the agent. Also the prompts.
//!
//! Conventions (also in `Documentation/manual/13-ai-agents.md`): coordinates are tiles (origin top-left, x right,
//! y down; an entity stands on the tile of its feet); rects are `x, y, w, h`; `map` omitted means
//! the map open in the editor; definitions, entities, zones and triggers are JSON in the serde
//! form of the engine's types (externally tagged enums), so what `get_*` returns is valid input.

use std::collections::BTreeMap;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Prompt, PromptArgument};
use rmcp::{tool, tool_router, ErrorData};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::exec::{Reply, ShotSpec};
use super::server::Handler;

/// The parameters abbreviated for the call log.
fn summary<T: Serialize>(p: &T) -> String {
    let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
    if let Value::Object(m) = &mut v {
        m.retain(|_, v| !v.is_null());
    }
    let s = serde_json::to_string(&v).unwrap_or_default();
    if s.chars().count() > 80 {
        format!("{}…", s.chars().take(79).collect::<String>())
    } else {
        s
    }
}

// ---------------------------------------------------------------- parameter structs

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct UndoParams {
    /// Steps to undo / redo (default 1, at most 50).
    pub steps: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PatchParams {
    /// A JSON merge patch (RFC 7396): fields to change; `null` removes a field.
    pub patch: Value,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct GetMapParams {
    /// Map name; omitted = the map open in the editor.
    pub map: Option<String>,
    /// Region (tiles). Omitted = the whole map when it has at most 80x50 tiles.
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub w: Option<u32>,
    pub h: Option<u32>,
    /// Print the collision grid (default true).
    pub collision: Option<bool>,
    /// List the entities and zones in the region (default true).
    pub objects: Option<bool>,
    /// Print the painted ground: the material in the middle of each tile (default true).
    pub ground: Option<bool>,
    /// Print the map's own triggers as JSON (what set_triggers with owner {"map":true} replaces; default false).
    pub triggers: Option<bool>,
    /// Only the decorations whose prop id contains this text (e.g. "pine", "pier_deck"); the counts too.
    pub decor_kind: Option<String>,
    /// List the decorations from this one on (0 = the first; default 0): each call lists up to 200, in rows from
    /// the top, and says where the next page starts.
    pub decor_from: Option<usize>,
}

/// A stroke of the Ground tool: points in tiles (fractions allowed; 0.5 = a tile's middle).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GroundLine {
    pub points: Vec<[f32; 2]>,
    /// Width in tiles (default 1).
    pub width: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PaintGroundParams {
    pub map: Option<String>,
    /// Material id (list_defs materials); "" or "-" erases (no ground).
    pub material: String,
    /// Round dabs [x, y, radius] in tiles.
    pub circles: Option<Vec<[f32; 3]>>,
    /// Strokes through points (roads, streams).
    pub lines: Option<Vec<GroundLine>>,
    /// Filled polygons, each a list of [x, y] points in tiles (fields, plazas, lakes).
    pub polygons: Option<Vec<Vec<[f32; 2]>>>,
    /// Filled rectangles [x, y, w, h] in tiles (floors, carpets, fields; fractions allowed down to
    /// the 8 px cells).
    pub rects: Option<Vec<[f32; 4]>>,
    /// Filled ellipses [x, y, half width, half height] in tiles (a long lake, an oval clearing; a
    /// circle when both are equal).
    pub ellipses: Option<Vec<[f32; 4]>>,
    /// Rings [x, y, half width, half height, width] in tiles: only a band that wide along an
    /// ellipse's or a circle's edge (a path round a pond).
    pub rings: Option<Vec<[f32; 5]>>,
    /// Circles [x, y, radius] in tiles whose painted edges are rounded after the shapes are
    /// painted (any material: stair-steps and corners become curves, lone cells go).
    pub smooth: Option<Vec<[f32; 3]>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlaceObjectsParams {
    pub map: Option<String>,
    /// Prop id (list_defs props).
    pub prop: String,
    /// Feet positions [x, y] in tiles (fractions allowed; [3.5, 4] = the middle of tile 3's bottom edge… of row 3).
    pub points: Option<Vec<[f32; 2]>>,
    /// A straight line [x1, y1, x2, y2] (tiles) of the prop on its grid (walls, fences).
    pub line: Option<[f32; 4]>,
    /// "Flat" (under characters), "Sorted" (default: by its feet) or "Above" (over everyone).
    pub layer: Option<String>,
    /// Mirror them (default false).
    pub flip: Option<bool>,
    /// How far they are turned in all, in degrees (0 = facing south, 90 west, 180 north, 270 east): props with a 3D model turn by quarters, props that turn freely (no seat, bed, door, wall or grid of their own: shelves, tables, crates) by any angle.
    pub angle: Option<f32>,
    /// Along a line (since 0.43): points [x, y] in tiles as `points` (two or more; more for corners): the prop placed from point to point, each piece turned so its long side follows the line (cliff pieces, fences, hedges), spread evenly at most `step` apart, its middle on the line. A prop that keeps quarter turns (fences, hedges, walls: anything that doesn't turn freely) is held to rows and columns: each part of a slanted line runs along the row or the column it follows most, and the answer says "held to rows and columns". One undo step, at most 500 pieces.
    pub along: Option<Vec<[f32; 2]>>,
    /// The spacing along the line in tiles (default: the piece's own length, the long side of its hitbox).
    pub step: Option<f32>,
    /// Degrees each piece along the line is turned beyond following it (180: the other face out).
    pub turn: Option<f32>,
    /// Along the line as placed things with numbers (true) or as scenery (false); default: as the Place tool chooses (scenery unless the prop does something by itself).
    pub things: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ScatterParams {
    pub map: Option<String>,
    /// Scatter set id (list_defs scatter).
    pub set: String,
    /// Brush dabs [x, y, radius] in tiles.
    pub circles: Vec<[f32; 3]>,
    /// Random seed (the same seed scatters the same way).
    pub seed: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct EraseObjectsParams {
    pub map: Option<String>,
    /// Areas [x, y, radius] in tiles: the decorations whose feet lie inside go.
    pub circles: Vec<[f32; 3]>,
    /// Only decorations of this prop (default: all).
    pub prop: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FillGroundParams {
    pub map: Option<String>,
    /// Material id; "" or "-" erases.
    pub material: String,
    /// Where to start (tiles, fractions allowed): the connected area of the same material there.
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ObjectParams {
    /// Map name; omitted = the open map.
    pub map: Option<String>,
    /// The entity's or zone's uid (from get_map).
    pub uid: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GenerateArtParams {
    /// "model" (a rigged, animated 3D character: a person), "creature" (an unrigged 3D model of an animal or creature; animate it with fit_rig) "gear" (the 3D model of the existing item `id`: with a description from a clean picture drawn first, its icon as the reference; without one from the icon) "clips" (more animations, `extras`, for the existing rigged 3D model `id`: its file rigged again, the clips fitted to its skeleton; no description needed) or "prop" (the 3D model of the existing prop `id`: a concept from its picture and the description, then a model stood on the ground and sized to its hitbox); pictures: "icon", "portrait" or "image".
    pub kind: String,
    /// Id the asset will get (letters, digits, _).
    pub id: String,
    /// What it looks like: build, colours, clothes, what it holds (characters), the object (icons).
    pub description: String,
    /// 3D characters: "none", "slash", "chop", "thrust", "bow", "club" or "cast" (default none).
    pub attack: Option<String>,
    /// Portraits: the character id whose dialog portrait it becomes when applied.
    pub portrait_for: Option<String>,
    /// 3D characters ("model"): a woman (her sitting clip; the model is marked as a woman's).
    pub female: Option<bool>,
    /// 3D characters ("model"): extra animations, 3 credits each: "craft" (working at an anvil), "farm" (bending to pick crops), "chop" (chopping wood), "sleep" (lying in a bed). "clips": the animations to add, these or the weapon animations "attack_1h", "attack_2h", "attack_thrust", "attack_bow", "attack_cast", "attack_unarmed", "idle_1h", "idle_2h", "block_shield", "block_weapon" and "sneak".
    pub extras: Option<Vec<String>>,
    /// 3D characters and creatures ("model", "creature"): a figure sheet id whose standing frames (front, side, back) are modelled, instead of drawing a turnaround picture first.
    pub from: Option<String>,
    /// Must equal the cost in credits that art_settings / a refused call names: the creator's money.
    pub confirm_credits: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ArtJobParams {
    /// The job number (art_jobs lists them).
    pub job: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ArtApplyParams {
    pub job: u32,
    /// Id of the new asset (default: the job's id).
    pub id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ArtRedoParams {
    pub job: u32,
    /// "walk", "attack" or "picture"; in 3D jobs "views", "model", "rig" or "clips" (the steps after it are made again too).
    pub picture: String,
    /// Must equal the cost a refused call names (one picture; in 3D jobs the step and the steps after it).
    pub confirm_credits: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ViewImageParams {
    /// "texture" or "material"; or "item", "spell", "achievement", "character" (its portrait), "vehicle": the definition's icon file.
    pub kind: String,
    /// The texture's, material's or definition's id.
    pub id: String,
    /// Draw cell borders and frame indices over a texture's image (default true).
    pub grid: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct EditFramesParams {
    /// The texture's id.
    pub texture: String,
    /// "copy_row", "clear_row", "duplicate" (a frame into the next column), "nudge" (move a
    /// frame's pixels), "replace_color".
    pub op: String,
    /// duplicate / nudge / replace_color (scope "frame"): the frame (row * columns + column).
    pub frame: Option<u32>,
    /// copy_row: the source row; clear_row / replace_color (scope "row"): the row.
    pub row: Option<u32>,
    /// copy_row: the target row.
    pub to_row: Option<u32>,
    /// nudge: pixels right / down (negative: left / up).
    pub dx: Option<i32>,
    pub dy: Option<i32>,
    /// replace_color: the colour to replace and the new one, [r, g, b].
    pub from: Option<[u8; 3]>,
    pub to: Option<[u8; 3]>,
    /// replace_color: "frame", "row" or "texture" (the whole picture; default).
    pub scope: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportModelParams {
    /// A `.glb` file on this computer (absolute path): copied into the project's models/.
    pub path: String,
    /// Add its clips to this existing model instead of making a new one.
    #[serde(default)]
    pub clips_for: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ModelInfoParams {
    /// The 3D model's id.
    pub model: String,
    /// List its bones too: each with its parent, its place at rest (x to the model's left, y up, z to the front, in parts of its height) and where its own X, Y and Z axes point at rest: what clip_key's `turn` turns about (default false).
    pub bones: Option<bool>,
    /// With the bones how each is in this clip at `at`: `turn` and `move` as clip_key takes them and, for those that can reach, the place `reach` would name; * = it has a key there. Any clip the model has; omitted with `at` = the one being made.
    pub clip: Option<String>,
    /// The moment for that, in seconds (default 0).
    pub at: Option<f32>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ClipEditParams {
    /// The 3D model's id: one with a skeleton of its own (no piece, none with a rig template).
    pub model: String,
    /// "new" (an empty clip `name`, one second long, starting as the model stands idle), "copy" (clip `from`, any the model has, as `name`), "open" (a clip `name` made before), "save" (into the model's file of made clips), "discard" (drops what isn't saved, closes it), "delete" (clip `name`, made before), "mirror" (left and right changed over in the whole clip), "undo" / "redo" (its last change). Omitted: only what the other fields say, and how the clip is.
    pub op: Option<String>,
    /// The clip's name (new, copy, open, delete).
    pub name: Option<String>,
    /// The clip copied (copy).
    pub from: Option<String>,
    /// Its length in seconds (up to 60, not shorter than its last key).
    pub length: Option<f32>,
    /// Frames a second, 1-60: keys lie on them, and the game draws the clip with it.
    pub fps: Option<f32>,
    /// Animations (idle, wave, attack…) that play the clip from now on. It must be saved: with `op: "save"` it is, first.
    pub plays: Option<Vec<String>>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct BonePose {
    /// The bone's name (model_info with `bones: true` lists them).
    pub bone: String,
    /// Degrees round the bone's own X, Y and Z axes from how it is turned at rest (not from the pose before). Omitted: as it is at that moment.
    pub turn: Option<[f32; 3]>,
    /// Degrees round the bone's own axes from how it is at that moment (after `turn`, if both are given): a nudge.
    pub turn_by: Option<[f32; 3]>,
    /// Its place from its rest place in parts of the model's height (x to the model's left, y up, z to the front, as the body stands at rest). Mostly for the hips, of which the game shows only the up and down; any other bone moved leaves its joint and stretches what hangs between (hands, feet and paws: `reach` instead).
    #[serde(rename = "move")]
    pub place: Option<[f32; 3]>,
    /// Moved on by so much from where it is at that moment.
    pub move_by: Option<[f32; 3]>,
    /// Hands, feet and paws only (model_info marks them "can reach"): the place it comes to, in parts of the model's height from the floor between its feet (x to the model's left, y up, z to the front); the two bones above it turn for it and are keyed too, bent the way they are. Out of reach, the limb is stretched towards it and the answer says where it ended. Done in the order of `bones`: the hips first.
    pub reach: Option<[f32; 3]>,
    /// Hands, feet and paws only: brought so far on from where it is at that moment, in the same numbers.
    pub reach_by: Option<[f32; 3]>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ClipKeyParams {
    /// The 3D model's id; its clip is begun or opened with clip_edit.
    pub model: String,
    /// The moment in seconds (the nearest frame of the clip).
    pub at: f32,
    /// "set" (default: `bones` posed and keyed), "paste" / "paste_mirrored" (the whole pose of a clip at `from_at` keyed here, mirrored: left and right changed over), "remove" (the keys of `names` here), "move" (the keys of `names` here to `to`).
    pub op: Option<String>,
    /// set: the bones and their turns, all keyed as one step. Bones not named go on between their own keys.
    pub bones: Option<Vec<BonePose>>,
    /// set: through the whole clip. The difference each of `bones` makes at `at` (most plainly turn_by, move_by, reach_by) is given to every key that bone has in the clip instead of keying it at `at`; the keys stay as many as they are. For a clip carried over, which has a key in every frame: correcting a few moments would leave the others as they were.
    pub whole: Option<bool>,
    /// remove, move: the bones' names; omitted = every bone with a key at `at`.
    pub names: Option<Vec<String>>,
    /// paste: the clip the pose is taken from, any the model has; omitted = the edited one.
    pub from_clip: Option<String>,
    /// paste: the moment it is taken at, in seconds (default 0).
    pub from_at: Option<f32>,
    /// move: where the keys go, in seconds.
    pub to: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ModelSheetParams {
    /// The 3D model's id: a figure, or a piece (shown on the first figure it fits; on another one: that figure here, the piece in `parts`).
    pub model: String,
    /// Animations, a row each (default: idle, walk, attack).
    pub anims: Option<Vec<String>>,
    /// Facings in column order: down, left, right, up (default: all four).
    pub facings: Option<Vec<String>>,
    /// Moments of each animation per facing, 1-8 (default 4).
    pub moments: Option<u32>,
    /// Pieces to wear: slot -> a piece's id or style ("-" = none). Other slots keep the figure's own.
    pub parts: Option<std::collections::BTreeMap<String, String>>,
    /// Worn items (ids): those with a "Shown as" style change the figure.
    pub worn: Option<Vec<String>>,
    /// The weapon it holds (an item id).
    pub weapon: Option<String>,
    /// Its left-hand item (an item id).
    pub offhand: Option<String>,
    /// The backpack on its back (an item id).
    pub back: Option<String>,
    /// Colours per colour feature: name -> "RRGGBB".
    pub colors: Option<std::collections::BTreeMap<String, String>>,
    /// Enlargement, 1-4 (default 2).
    pub zoom: Option<u32>,
    /// One clip by its name instead of animations: any the model's files hold, or the one being made with clip_edit, saved or not. Then `at` and `views` count, and anims, facings and moments don't; what it wears and holds is shown as in an animation.
    pub clip: Option<String>,
    /// With `clip`: the moments in seconds, a column each, at most 8 (default: four, evenly over the clip).
    pub at: Option<Vec<f32>>,
    /// With `clip`: from where it is seen, a row each, at most 4: [yaw, elevation] in degrees. Yaw 0 = its front to the viewer, 90 = its front to the right, 180 = from behind; elevation 0 = level, 90 = from straight above (default [[0, 0]]).
    pub views: Option<Vec<[f32; 2]>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ModelCheckParams {
    /// The 3D model's id.
    pub model: String,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct CompactModelsParams {
    /// Only these model files (project paths, e.g. "models/kit_robe_m.glb"): only they are stored tightly and only they share a texture with each other; nothing else of the project is changed. Omit for every model file of the project.
    #[serde(default)]
    pub files: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct KitBuildParams {
    /// The kit models to build (their ids); none = the whole kit.
    pub ids: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FitRigParams {
    /// The unrigged 3D model (an animal, a monster).
    pub model: String,
    /// A rigged model whose skeleton and clips it takes: the starter library's rig_quadruped, rig_bird, rig_flyer, rig_blob, rig_floating, or any rigged model; "-" removes the template. Omit to keep it.
    #[serde(default)]
    pub template: Option<String>,
    /// Turns the model about its up axis first (degrees) so it faces the front like the template. Omit to keep.
    #[serde(default)]
    pub turn: Option<f32>,
    /// Joints moved after the fit (replaces the list): offsets in parts of the model's height, x right, y up, z front. Omit to keep.
    #[serde(default)]
    pub joints: Option<Vec<JointNudgeParam>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ShareClipsParams {
    /// The rigged model that gets the animations.
    pub model: String,
    /// The rigged model whose animations it takes (same bone names, e.g. both rigged by Meshy).
    pub from: String,
    /// The animations to copy (e.g. "attack_2h", "block_shield"); omit for every animation whose clip is in one of `from`'s clip files.
    #[serde(default)]
    pub anims: Vec<String>,
    /// Also replace animations `model` maps already (default: they keep their clips).
    #[serde(default)]
    pub replace: bool,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct CarriedClip {
    /// The clip of `from`.
    pub clip: String,
    /// What it is called on `model` (default: the same; a name it has already gets a number).
    pub name: Option<String>,
    /// The animation of `model` that plays it from then on (attack, hurt…), at the speed and with the hit point it has on `from`.
    pub plays: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct CarryClipsParams {
    /// The model that gets the clips: one with a skeleton of its own (no piece, none with a rig template).
    pub model: String,
    /// The model of the project whose clips it gets: any with a skeleton and clips. Exactly one of `from`, `from_library` and `from_file`.
    pub from: Option<String>,
    /// In place of `from`: a model of the asset library (its id), read there: it isn't taken into the project.
    pub from_library: Option<String>,
    /// In place of `from`: a .glb file anywhere on the disk with a skeleton and clips (a Mixamo or Meshy animation; one without a mesh too). Nothing of it but the clips carried comes into the project.
    pub from_file: Option<String>,
    /// Pairs set by hand first: a bone of `model` -> the bone of the source it goes by, or null for none (it keeps its rest pose). Kept in the project for these two models when it differs from the guess.
    pub bones: Option<std::collections::BTreeMap<String, Option<String>>>,
    /// true: what was set by hand between the two is let go of and the bones are guessed again (before `bones`).
    pub guess: Option<bool>,
    /// The clips to carry over. Omitted: nothing is written, the answer is the map and the source's clips.
    pub clips: Option<Vec<CarriedClip>>,
    /// true: a clip made here (or carried before) of the same name is replaced, e.g. after a pair was corrected.
    pub replace: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JointNudgeParam {
    pub joint: String,
    pub offset: [f32; 3],
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct TextureColorsParams {
    /// The texture's id.
    pub texture: String,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScreenshotParams {
    /// Map name; omitted = the open map.
    pub map: Option<String>,
    /// Region (tiles) to frame; omitted = the whole map.
    pub x: Option<u32>,
    pub y: Option<u32>,
    pub w: Option<u32>,
    pub h: Option<u32>,
    /// Zoom (1 = 32 px per tile); omitted = fit the region into the canvas.
    pub zoom: Option<f32>,
    /// Show the tile grid / collision overlay / zones and edges (defaults: as the person set them).
    pub grid: Option<bool>,
    pub collision: Option<bool>,
    pub zones: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateMapParams {
    /// Map name: letters, digits, '_' and '-'.
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Fill the ground with this material (list_defs materials).
    pub fill: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateProjectParams {
    /// Where the project goes, an absolute path: a new or empty folder when the editor keeps projects as folders (RUSTPG_FOLDER_PROJECTS=1), else the project file, ending in `.rpgproject`. Nothing is written outside it (but the editor's own working copy of a project file, in its data folder).
    pub path: String,
    /// What the game is called (default: after the folder or file).
    pub name: Option<String>,
    /// Start with the basics from the asset library, as the home screen's *A new game* does: ground to paint with, a hero who is the player's character, a few props and items, grass on the first map (default true). False: one map `start` with a spawn zone `start`, nothing else.
    pub basics: Option<bool>,
    /// The first map's size in tiles, `[width, height]` (default [40, 30]).
    pub map: Option<[u32; 2]>,
    /// Players make their own character when they start a new game (the character creator; default false).
    pub creator: Option<bool>,
    /// The hero's sex: "ask" (the player chooses; default), "male" or "female".
    pub sex: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct RenameFileParams {
    /// The file, relative to the project (textures/, icons/, models/, sounds/, materials/, fonts/ or tilesets/), e.g. "textures/old.png".
    pub path: String,
    /// Its new path in the project (an asset folder, the same file type).
    pub to: String,
    /// Rename even when a script or plugin mentions it (those can't be followed; default false).
    pub force: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteFileParams {
    /// The file, relative to the project (textures/, icons/, models/, sounds/, materials/, fonts/ or tilesets/).
    pub path: String,
    /// Delete even when definitions, the settings, scripts or plugins still name it (default false).
    pub force: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteMapParams {
    /// The map's name (list_maps).
    pub map: String,
    /// Delete even when other maps' transitions, definitions, scripts or the settings still name it (default false). The start map is never deleted.
    pub force: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetCollisionParams {
    pub map: Option<String>,
    pub cells: Option<Vec<[i32; 2]>>,
    pub rect: Option<[u32; 4]>,
    /// "auto" (from the tiles), "solid" or "walkable".
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct RectParams {
    pub map: Option<String>,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ResizeParams {
    pub map: Option<String>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlaceEntityParams {
    pub map: Option<String>,
    /// "prop", "character" or "item".
    pub kind: String,
    /// Definition id.
    pub def: String,
    /// Tile the entity stands on (left out with `feet`). A prop that hangs on walls (a wall torch): a tile on or in front of a wall piece's or a house's south or east wall, which it goes onto, turned to its face (facing "right" picks the east face at a corner).
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    /// Name scripts and triggers refer to (optional).
    pub name: Option<String>,
    /// "down", "left", "right" or "up".
    pub facing: Option<String>,
    /// A prop's state (default: the definition's).
    pub state: Option<String>,
    /// Stack size of an item pickup.
    pub count: Option<u32>,
    /// Further fields as a merge patch on the entity JSON (triggers, container, shop, schedule, behavior, …).
    pub patch: Option<Value>,
    /// Its feet exactly here instead of on tile x / y, in tiles with fractions (feet at x * 32, y * 32 world pixels: [3.5, 4] = the middle of the bottom edge of tile 3, 3): a prop set against a wall, off the grid.
    pub feet: Option<[f32; 2]>,
    /// How far it is turned in all, in degrees (0 = facing south, 90 west, 180 north, 270 east; instead of facing): props that turn freely take any angle, others the nearest quarter.
    pub angle: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct UpdateParams {
    pub map: Option<String>,
    pub uid: u32,
    /// JSON merge patch on the object as get_object returns it (`uid` can't change; entities take `tile_x` / `tile_y`).
    pub patch: Value,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AddZoneParams {
    pub map: Option<String>,
    pub name: String,
    /// ZoneKind JSON: "Spawn", "Trigger", {"Portal":{"target_map":..,"target_spawn":..,"by_door":false}} (by_door true: left by using the door standing in it, not by walking on), {"Spawner":{"character":..,"count":..,"respawn":"Never"|"OnEnter"|{"After":{"minutes":60.0}}}} (After: minutes of the game's clock, not real time; nobody comes back during a fight), {"Transition":{"target_map":..,"target_zone":..}}, {"FishingSpot":{"rod":..}}, {"Ambience":{"sound":..,"volume":0.6,"fade":4.0}} (a looping sound, full inside, fading out over `fade` tiles), {"Encounter":{"monsters":[{"character":..,"count":..}],"difficulty":"Fixed"|"Low"|"Moderate"|"High","respawn":..,"level":N}} (the listed group, or with a difficulty a group picked from the list within the party's XP budget: the SRD 5.2.1's XP budget per character at the hero's level, times the party; `level` = the party's level it is meant for, which encounter_difficulty rates it at (the game ignores it); the SRD's monsters are library characters: library_add them first), {"Drop":{"height_ft":20,"target_map":"","target_spawn":"bottom"}} (a pit or ledge: the hero falls 1d6 per 10 ft and lands on the nearest spawn of that name, "" map = this one, "" spawn = the tile past the zone; a running hero jumps a narrow one; set its tiles walkable with set_collision). {"Trap":{"trap":{"detect_dc":15,"detect":"Perception","disarm_dc":0,"fall_ft":10,"text":"The floor gives way!"}}} (a hidden trap, here the SRD's hidden pit; fields: detect_dc (0 = never found), detect "Perception"|"Investigation", disarm_dc (DEX with Thieves' Tools, 0 = can't be), attack (a bonus against the hero's AC), save {"ability":"Dex","dc":15,"half":true}, damage "4d10", damage_type, then_save / then_damage / then_type (a second roll after a hit: poison), condition, fall_ft, text, reset "Once"|{"After":{"hours":24.0}}; `preset` only names the SRD sample the editor filled it from; props carry the same as `trap`).
    pub kind: Value,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Triggers (JSON array, see events_reference).
    pub triggers: Option<Value>,
    /// Loot table of a spawner / fishing spot (JSON array of {item, chance, min, max}).
    pub loot: Option<Value>,
    /// true: the zone is the circle or ellipse that fits in x, y, w, h (a round clearing's
    /// encounter, a pond's fishing spot; a tile is in it when its middle is). Default: the rectangle.
    pub round: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct EncounterParams {
    /// Map name; omitted = the open map.
    pub map: Option<String>,
    /// The encounter zone's name (or its uid).
    pub zone: String,
    /// The party's size, the hero included (1 to 8); omitted = the game's (`party_size`, 4 by default).
    pub size: Option<u32>,
    /// The party's level (1 to 20); omitted = the level the zone says it is meant for (its `level`, else 1).
    pub level: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ScaleEncounterParams {
    /// Map name; omitted = the open map.
    pub map: Option<String>,
    /// The encounter zone's name (or its uid).
    pub zone: String,
    /// The difficulty to aim at: "Low", "Moderate" or "High" (its XP budget for the party).
    pub aim: String,
    /// The party's size (1 to 8); omitted = the game's.
    pub size: Option<u32>,
    /// The party's level (1 to 20); omitted = the zone's own, else 1.
    pub level: Option<u32>,
    /// true: change the zone (one step of the history); false or omitted: only say what would change.
    pub apply: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LinkMapsParams {
    pub map: Option<String>,
    /// Transition rect on `map` [x, y, w, h].
    pub rect: [u32; 4],
    pub to_map: String,
    /// Transition rect on `to_map`.
    pub to_rect: [u32; 4],
    /// Zone name on both sides (default: made from the map names).
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct TriggersParams {
    pub map: Option<String>,
    /// Who owns the triggers: {"map":true}, {"entity":UID}, {"zone":UID} or {"def":{"kind":"item"|"prop"|"character","id":..}}.
    pub owner: Value,
    /// The complete trigger list (JSON, see events_reference).
    pub triggers: Vec<Value>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AddTriggerParams {
    pub map: Option<String>,
    /// See set_triggers.
    pub owner: Value,
    /// One trigger (JSON).
    pub trigger: Value,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct MapSettingsParams {
    pub map: Option<String>,
    /// Merge patch over {background: [r,g,b], music: sound id, battle_music: null (the project's battle music) | "" (none) | sound id, lighting: {mode: "Bright"|"Outdoor"|"Dark"|"Indoors", darkness}, fog: bool, weather: {kind: "None"|"Rain"|"Snow"|"Fog", intensity}, wind: {toward: compass degrees (0 north, 90 east), strength: 0 calm .. 0.25 breeze .. 1 storm}, parallax: [..], edges: {north|south|east|west: {target_map, offset, depth} | null}, water_ways: [{at: [x, y] in tiles, a point in the water, way: "Still" | {Toward: degrees}}] (one a body of water; the map.water_way command sets one), party_level: 0..20, the level the party is meant to have on the map (0 = not said; only the editor's Balance page and encounter_difficulty read it)}.
    pub patch: Value,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlaceStructureParams {
    pub map: Option<String>,
    /// Structure id (list_defs structures).
    pub structure: String,
    /// Top-left tile.
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct RenameParams {
    /// "texture", "item", "prop", "character", "sound", "map", "structure", "skill", "spell", "recipe", "material", "scatter" or "font".
    pub kind: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListDefsParams {
    /// "textures", "items", "props", "characters", "sounds", "quests", "structures", "skills", "spells", "recipes", "achievements", "races", "models", "materials", "scatter" or "fonts".
    pub kind: String,
    /// Only ids / names containing this text.
    pub filter: Option<String>,
    /// First row of the page (pages have 200 rows).
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DefParams {
    /// Definition kind (see list_defs).
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DefTemplateParams {
    pub kind: String,
    /// Id of the new definition (default "new_<kind>").
    pub id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct FieldsParams {
    /// Whose fields: a kind of definition (items, props, characters, …), or entity, zone,
    /// settings, map_settings, trigger.
    pub of: String,
    /// Only the fields inside this one: a JSON pointer such as /weapon, /stats/attacks/0 or
    /// /behavior/Chase (a variant by its name).
    pub pointer: Option<String>,
    /// How many levels of groups to list (1 to 4; default 2).
    pub depth: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct UpsertDefParams {
    pub kind: String,
    /// The definition as JSON (get_def / def_template shape). With `merge`, only the fields to change (plus `id`).
    pub def: Value,
    /// Merge into the existing definition instead of replacing it (default false).
    pub merge: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct EditWorldMapParams {
    /// The world map's id.
    pub world: String,
    /// The changes, done in order (each one step of the editor's history; the first that fails stops the rest).
    pub changes: Vec<WorldChange>,
}

/// One change of a world map. `do` says which; the other fields are those it needs.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct WorldChange {
    /// "place_add" (x, y, name), "place_move" (place, x, y), "place_remove" (place), "place_rename" (place, new_id),
    /// "route_add" (from, to, points), "route_remove" (route), "route_rename" (route, new_id), "point_add" (route, x, y, point = before which, else the nearest stretch),
    /// "point_move" (route, point, x, y), "point_remove" (route, point), "set" (place or route, pointer, value).
    #[serde(rename = "do")]
    pub what: String,
    /// The place's id.
    pub place: Option<String>,
    /// The route's id.
    pub route: Option<String>,
    /// A point on the world map's picture (its own points: width x height).
    pub x: Option<f32>,
    pub y: Option<f32>,
    /// A new place's name (its id is made from it).
    pub name: Option<String>,
    /// A new route's places.
    pub from: Option<String>,
    pub to: Option<String>,
    /// A new route's points [[x, y], …] between its places.
    pub points: Option<Vec<[f32; 2]>>,
    /// A route's point, counted from 1.
    pub point: Option<usize>,
    pub new_id: Option<String>,
    /// For "set": the field's JSON pointer in the place or route ("/name", "/known", "/time", "/vehicles") and its value.
    pub pointer: Option<String>,
    pub value: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteDefParams {
    pub kind: String,
    pub id: String,
    /// Delete even when maps, scripts or other definitions still use it (default false).
    pub force: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct EventsRefParams {
    /// "events", "conditions" or "actions" (default: all three).
    pub what: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReadScriptParams {
    /// File name in scripts/ (e.g. "main.rhai").
    pub file: String,
    /// Line range (1-based, inclusive); default: the whole file.
    pub from_line: Option<usize>,
    pub to_line: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct WriteScriptParams {
    /// File name in scripts/ ("*.rhai"; created if new).
    pub file: String,
    /// The whole file's text.
    pub text: String,
    /// Overwrite even if the person has unsaved edits to this file open in the editor (default false).
    pub force: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct CheckScriptParams {
    /// One file; default: all scripts.
    pub file: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ProblemsParams {
    /// Only "error" or "warning" entries; default: both.
    pub severity: Option<String>,
    /// Only one area: "project", "definitions", "maps", "scripts" or "translations"; default: all.
    pub area: Option<String>,
    /// Also read every 3D model's and item model's files once and say which don't load (slower: the
    /// editor loads a model when it is first shown, so a broken one is otherwise found where it shows).
    pub models: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct FilterParams {
    /// Only entries containing this text.
    pub filter: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LangParams {
    /// Language code like "de", "fr", "pt-br".
    pub code: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReadTranslationParams {
    pub code: String,
    /// Only texts without a translation yet (default false).
    pub missing_only: Option<bool>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct WriteTranslationParams {
    pub code: String,
    /// Original text to translation (merged into the file; other entries stay).
    pub texts: BTreeMap<String, String>,
    /// Translations of the game runner's own texts ("English text": "translation"; `{}` keeps a value).
    pub ui: Option<BTreeMap<String, String>>,
    /// The language's name in its own language (e.g. "Deutsch").
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PlayParams {
    /// Autoplay commands separated by ';' (see the autoplay resource), e.g. "wait 2; press e; wait 2; status; shot a". `quit` is appended.
    pub script: String,
    /// Start on this map (default: the open map).
    pub map: Option<String>,
    /// Spawn zone to start at; else `pos`; else the map's "start" spawn or its centre.
    pub spawn: Option<String>,
    /// Tile to start at [x, y].
    pub pos: Option<[i32; 2]>,
    /// Start a new game from the project's start map instead (default false).
    pub from_start: Option<bool>,
    /// Show the title screen first (default false: the game starts right away).
    pub title: Option<bool>,
    /// Language code for the run.
    pub lang: Option<String>,
    /// Seconds before the game is stopped (default 60, at most 900).
    pub timeout_secs: Option<u32>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct LibraryListParams {
    /// "texture", "item", "prop", "character", "sound", "structure", "skill", "spell", "recipe", "material", "scatter" or "font"; default all. With a kind the reply starts with the kind's own filters and the values its library assets have.
    pub kind: Option<String>,
    /// Words looked for in ids, names and tags.
    pub filter: Option<String>,
    /// The kind's own filters (needs `kind`), all of which must fit: {"level": "3", "school": "evocation"} for spells, {"rarity": "rare", "kind": "weapon"} for items, {"cr": "1/4", "type": "beast", "size": "small"} for characters, {"does": "container"} for props, {"sort": "music"} for sounds; a value as listed or as it reads, any case.
    pub filters: Option<BTreeMap<String, String>>,
    /// Only what the project doesn't have yet. Default false.
    pub only_new: Option<bool>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AssetId {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LibraryAddParams {
    /// Library assets to copy into the project (with everything they need). Or leave it out and give `kind` with `filters` / `filter`: everything of the library library_list shows for them.
    #[serde(default)]
    pub assets: Vec<AssetId>,
    /// With `filters` / `filter` instead of `assets`: the kind whose library assets are added.
    pub kind: Option<String>,
    /// Words looked for in ids, names and tags (with `kind`).
    pub filter: Option<String>,
    /// The kind's own filters, as library_list takes them: {"level": "3"} adds every level 3 spell of the library.
    pub filters: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LibrarySendParams {
    /// Project assets to send to the asset library (with everything they need).
    pub assets: Vec<AssetId>,
    /// Replace the library's version of the assets named that it already has (same id: definition, files, script functions) instead of adding the project's version under a new id. What they need that the library has already stays the library's (name it too to send it). Default false.
    pub replace: Option<bool>,
    /// Also send what the assets need that the library has already, as the project has it: replaced with replace, else added under new ids (e.g. a texture the project extended with the frames a new prop shows). Default false.
    pub replace_dependencies: Option<bool>,
    /// Leave the triggers of items, props and characters that run the project's script functions behind (story scripts stay with the game); skills' and spells' functions still travel. Default false.
    pub drop_script_triggers: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct WriteAssetParams {
    /// Project-relative path of the file: under textures/, materials/ or sounds/, ending in .png, .wav or .ogg, under icons/ ending in .png (an icon of at most 64 x 64: icons/items/<id>.png, icons/spells/, icons/achievements/, icons/portraits/, icons/shots/; a prop's picture icons/props/<id>.png, at most 256 x 256), or under fonts/ ending in .ttf / .otf (a font) or .txt (its licence). An existing file is replaced.
    pub path: String,
    /// The file's contents in Base64 …
    pub base64: Option<String>,
    /// … or the absolute path of a file on this computer to copy.
    pub source: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CaptureStructureParams {
    /// Map to capture from (default: the open map).
    pub map: Option<String>,
    /// Top-left tile and size of the region.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Id of the new structure.
    pub id: String,
    pub name: Option<String>,
    /// Category in the editor's Structures palette (e.g. "Buildings").
    pub category: Option<String>,
    /// Include the ground (default true; false for things that sit on any ground, e.g. a market stall).
    pub ground: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackListParams {
    /// Read each source's index to say what it offers (a web address is fetched over the internet; default true). False: the installed packs and the sources' addresses only.
    pub read_sources: Option<bool>,
}

/// Which pack: a file, or a pack a source offers.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackParams {
    /// A pack file on this computer (`.rpgpack`; files of versions before 0.45.0 are refused). Give this, or source and pack.
    pub file: Option<String>,
    /// A source as pack_list lists it: a web address of an index.ron, or a folder with one.
    pub source: Option<String>,
    /// The id of a pack the source offers (pack_list shows the ids); its newest version this editor can use is downloaded and checked against the size and SHA-256 the index names.
    pub pack: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackInstallParams {
    /// A pack file on this computer. Give this, or source and pack.
    pub file: Option<String>,
    /// A source as pack_list lists it.
    pub source: Option<String>,
    /// The id of a pack the source offers.
    pub pack: Option<String>,
    /// What happens to an asset the library already has under the same id with other content: "keep" the library's (default), "replace" it with the pack's (a backup of the library is made first; for an update of an installed pack: also take the pack's version of what was changed in the library), or "copy" (the pack's comes in beside it under a new id).
    pub same: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackShareParams {
    /// Folder to write the pack file into, beside the index.ron that lists it (made or updated): the folder is then a source anyone can add (or upload it to static web space).
    pub folder: String,
    /// The pack's title, shown to whoever installs it.
    pub title: String,
    /// Its version (default "1.0"); a later version with the same id is an update of it.
    pub version: Option<String>,
    /// Its id (default: made from the title): lower-case letters, digits, `_`, `-` and dots, e.g. "anna.forest-props".
    pub id: Option<String>,
    pub author: Option<String>,
    /// The licence its contents are under, by name ("CC BY 4.0", "CC0").
    pub licence: Option<String>,
    /// The credit line a game that uses it must show.
    pub attribution: Option<String>,
    pub description: Option<String>,
    /// Project assets to put in (kind as list_defs takes it, id); what they need (textures, sounds, models, script functions) comes along.
    pub assets: Vec<AssetId>,
    /// Plugins of the project (their ids) to put in too.
    pub plugins: Option<Vec<String>>,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackSourceParams {
    /// A web address of an index.ron (`https://…/index.ron`), or a folder on this computer with one.
    pub address: String,
}

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct PackToProjectParams {
    /// The id of an installed pack (pack_list).
    pub pack: String,
    /// Which of its assets (default: all of them); each with what it needs.
    pub assets: Option<Vec<AssetId>>,
}

// ---------------------------------------------------------------- the tools

type R = Result<CallToolResult, ErrorData>;

/// The tool catalogue, once: each tool's description (its doc comment) and annotations, its
/// name, its [`Call`] variant with the parameter type, the expression the editor's main thread
/// runs for it (`ed` is the [`Workspace`](crate::workspace::Workspace), `p` the parameters) and, where the
/// generic one won't do, the summary for the call log. This generates the `#[tool]` methods of
/// [`Handler`], the [`Call`] enum, [`Call::name`] and `Workspace::mcp_exec`, so a new tool is one
/// entry here plus its `mcp_*` function.
macro_rules! mcp_tools {
    (@summary $p:ident) => {
        summary(&$p)
    };
    (@summary $p:ident, $s:expr) => {
        $s
    };
    (
        plain ( $ed:ident ) { $( $(#[$pa:meta])* $pname:ident : $pvar:ident => $pexec:expr ; )* }
        with_params { $( $(#[$wa:meta])* $wname:ident : $wvar:ident ( $pb:ident : $wparams:ty ) => $wexec:expr $(, summary = $wsum:expr)? ; )* }
    ) => {
        /// A tool call (the parameter structs are those above), executed on the main thread.
        pub enum Call {
            $( $pvar, )*
            $( $wvar($wparams), )*
            /// Takes a finished figure kit build into the project (`kit_build`'s second half, no tool of its own).
            KitTake(Box<super::kit::KitBuilt>),
        }

        impl Call {
            /// The tool's name (the call log).
            pub fn name(&self) -> &'static str {
                match self {
                    $( Call::$pvar => stringify!($pname), )*
                    $( Call::$wvar(_) => stringify!($wname), )*
                    Call::KitTake(_) => "kit_build",
                }
            }
        }

        #[tool_router(vis = "pub(crate)")]
        impl Handler {
            $(
                $(#[$pa])*
                async fn $pname(&self) -> R {
                    self.run(Call::$pvar, String::new()).await
                }
            )*
            $(
                $(#[$wa])*
                async fn $wname(&self, Parameters($pb): Parameters<$wparams>) -> R {
                    let s = mcp_tools!(@summary $pb $(, $wsum)?);
                    self.run(Call::$wvar($pb), s).await
                }
            )*
        }

        impl crate::workspace::Workspace {
            /// Runs a tool call on the main thread (between frames, from `mcp_drain`).
            pub fn mcp_exec(&mut self, call: Call) -> Result<Reply, String> {
                let $ed = self;
                match call {
                    $( Call::$pvar => $pexec, )*
                    $( Call::$wvar($pb) => $wexec, )*
                    Call::KitTake(built) => $ed.mcp_kit_take(*built),
                }
            }
        }
    };
}

mcp_tools! {
plain(ed) {
    /// The open project at a glance: name, start map, player, languages, every map with its size
    /// and spawns, definition counts, scripts, the editor's state and the project check. Start here.
    #[tool(annotations(read_only_hint = true))]
    project_info: ProjectInfo => ed.mcp_project_info();
    /// The editor's state: open map and selection, unsaved changes, undo / redo, open script, last status message.
    #[tool(annotations(read_only_hint = true))]
    editor_state: EditorState => ed.mcp_editor_state();
    /// Saves the open map, the definitions and pixel art (write tools already save; use after undo / redo).
    #[tool(annotations(idempotent_hint = true))]
    save: Save => ed.mcp_save();
    /// Every map: size, materials, decoration, entity and zone counts, spawn zones and transitions to other maps.
    #[tool(annotations(read_only_hint = true))]
    list_maps: ListMaps => ed.mcp_list_maps();
    /// A picture (PNG) of the whole editor window as the person sees it.
    #[tool(annotations(read_only_hint = true))]
    screenshot_editor: ScreenshotEditor => Ok(Reply::Shot(ShotSpec { rect: None, zoom: None, grid: None, collision: None, zones: None, text: "The editor window.".into() }));
    /// The project's script files with the functions each defines.
    #[tool(annotations(read_only_hint = true))]
    list_scripts: ListScripts => ed.mcp_list_scripts();
    /// Generate art with the creator's Meshy account: whether a key is set (never the key), the model and its price per picture, the session's budget and what is left, the sizes and attacks for characters, the prices of 3D steps.
    #[tool(annotations(read_only_hint = true))]
    art_settings: ArtSettings => ed.mcp_art_settings();
    /// Every art job of this session: pictures and their progress, credits spent, finished or failed, added as which asset.
    #[tool(annotations(read_only_hint = true))]
    art_jobs: ArtJobs => ed.mcp_art_jobs();
}
with_params {
    /// Undoes the last edit(s) of the open map (yours or the person's). The map is then unsaved: call save.
    #[tool]
    undo: Undo(p: UndoParams) => ed.mcp_undo(p, false), summary = String::new();
    /// Redoes undone edit(s) of the open map.
    #[tool]
    redo: Redo(p: UndoParams) => ed.mcp_undo(p, true), summary = String::new();
    /// Makes a new project and opens it in the editor, as the home screen's *A new game* does (with the basics from the asset library unless `basics` is false). Only while no project is open (the editor's home screen, or `--headless` started without a project); refused when `path` exists and isn't empty.
    #[tool]
    create_project: CreateProject(p: CreateProjectParams) => ed.mcp_create_project(p);
    /// Changes project settings (project.ron) with a merge patch: name, start_map, start_spawn, player, language, languages, day_minutes, start_hour, inventory_size, creation, sfx, battle_music (a sound id: the music while the player fights; maps may override it in set_map_settings), skills, progression, dialog_portraits, skin (a UI skin id from defs/skins.ron; empty = the built-in look), title (the title screen: background = {"Map": {map (empty = start map), at: [x, y] tile, hour, drift}} or {"Picture": {texture}}, logo {texture, x, y (parts of the window: its middle), scale}, music (sound id), entries [NewGame, Continue, Load, Options, Achievements, Credits, Exit, {"Custom": {label, function, detail}}] (empty = built in), align Left|Center|Right, panel), menu (the pause menu: entries [Resume, Photo, Save, Load, Options, Achievements, Credits, SaveAndQuit, QuitToTitle, {"Custom": …}], align), credits (the Credits page's text), srd (true: the game uses SRD 5.2.1 content, the credits carry its attribution; the project check asks for it when the game does), …
    #[tool(annotations(idempotent_hint = true))]
    set_project_config: SetProjectConfig(p: PatchParams) => ed.mcp_set_project_config(p);
    /// A map region as text: the painted ground (the material in the middle of each tile, with a legend), the collision grid (ground, decorations, overrides), the decorations by prop, and the entities and zones there with their uids. At most 80x50 tiles per call.
    #[tool(annotations(read_only_hint = true))]
    get_map: GetMap(p: GetMapParams) => ed.mcp_get_map(p);
    /// One entity or zone as JSON (the shape update_entity / update_zone patch).
    #[tool(annotations(read_only_hint = true))]
    get_object: GetObject(p: ObjectParams) => ed.mcp_get_object(p);
    /// The image of a texture (PNG, with cell borders and frame indices drawn in by default), a material's texture, or the icon file of an item, spell, achievement, character (portrait) or vehicle.
    #[tool(annotations(read_only_hint = true))]
    view_image: ViewImage(p: ViewImageParams) => ed.mcp_view_image(p);
    /// The exact colours of a texture's image, most used first, with their pixel counts, the animation rows they appear in (figures) and the colour feature they belong to: pick a part's shades for a figure's colour features (upsert_def texture `features: [{name, shades, colors}]`).
    #[tool(annotations(read_only_hint = true))]
    texture_colors: TextureColors(p: TextureColorsParams) => ed.mcp_texture_colors(p);
    /// Imports a rigged 3D character model (a .glb from Meshy, Blender, Mixamo…) as a new model (its clips matched to the animations walk / idle / attack / hurt / sit / … by name), or with clips_for adds the file's clips to that model. Characters use a model with upsert_def `appearance: {model}`; model_info shows what it has. Saves.
    #[tool]
    import_model: ImportModel(p: ImportModelParams) => ed.mcp_import_model(p);
    /// A 3D model: triangles, bones, hands, its clips with their length, which clip each animation plays, and its texture's colours (most used first, the shades for colour features: upsert_def model `features: [{name, shades, colors, default}]`; `default` = the colour a look without one gets). With `bones` and a clip's name also how every bone is turned at a moment of it. Of a piece (hair, a helmet) also how it is moved, turned and sized on its bone (`part.fitted`); of a figure its build (`bone_scales`: a bone's flesh made wider or deeper, the joints where they were).
    #[tool(annotations(read_only_hint = true))]
    model_info: ModelInfo(p: ModelInfoParams) => ed.mcp_model_info(p);
    /// A picture of a 3D model as the game draws it: a contact sheet with a row per animation and the chosen moments of it per facing, with the pieces it wears, what worn items show, what it holds and its colours. Look at it after building or changing a model, or after fitting a piece on its bone (upsert_def model `part.fitted`: `model` the body, `parts` the piece). With `clip` one clip instead, also one being made and not saved, at chosen moments from any side, with what it holds (a crossbow's hands are posed by looking).
    #[tool(annotations(read_only_hint = true))]
    model_sheet: ModelSheet(p: ModelSheetParams) => ed.mcp_model_sheet(p);
    /// Makes an animation clip for a 3D model with a skeleton: begins a new one or a copy, opens one made before, sets its length and speed, saves it (into models/FILE_made.glb beside the model, which every model drawn from the same file lists too; its own files stay as they are), lets animations play it, undoes, mirrors, discards, deletes. Between begin and save the clip is only in the editor, one a model. Typical: clip_edit new, clip_key for each moment, model_sheet with `clip` to look, clip_edit save with `plays`.
    #[tool]
    clip_edit: ClipEditing(p: ClipEditParams) => ed.mcp_clip_edit(p);
    /// Keys of the clip being made (clip_edit): a pose for several bones at a moment (turns, or a hand, foot or paw put in a place with `reach`), a whole pose pasted from another moment or clip, also mirrored, keys removed or moved; or (`whole`) an offset given to every key a bone has. One call is one step of the clip's own undo. Between two keys a bone turns evenly from one to the other. Look at the result with model_sheet `clip`.
    #[tool]
    clip_key: ClipKeys(p: ClipKeyParams) => ed.mcp_clip_key(p);
    /// Checks a 3D model before it is used: its vertices and triangles against what the engine draws in one piece, its colours and colour features, its bones, hands and animations, its finest detail against a pixel of the drawn figure, and for a piece the bones the figures it fits lack. Lines starting with "!" are problems.
    #[tool(annotations(read_only_hint = true))]
    model_check: ModelCheck(p: ModelCheckParams) => ed.mcp_model_check(p);
    /// Makes the project's 3D model files smaller without changing how anything looks: animation keys the keys round them give again are left out and rotations kept as 16-bit numbers, and a texture several model files carry alike goes into one picture under models/textures that their models share (`texture`). `files` limits it to those model files (the others are not read for change or rewritten). Rewrites the files at once (undo doesn't bring them back) and saves; says what it saved.
    #[tool]
    compact_models: CompactModels(p: CompactModelsParams) => ed.mcp_compact_models(p);
    /// Builds models of the figure kit (the scripted figures, sculpted in voxels and smoothed: bodies, outfits, hair, headwear; sources in scripts/art/kit of the R(ust)PG repository) and puts them into the project: the files under models/ and their definitions. Needs the kit's sources (the editor started in the repository, or RUSTPG_KIT), python3 with numpy and Blender for the smoothing (about eight seconds a model: name the ids you changed). The build runs beside the editor for at most an hour (RUSTPG_KIT_TIMEOUT seconds); the call answers when it is done. Saves.
    #[tool]
    kit_build: KitBuild(p: KitBuildParams) => ed.mcp_kit_build(p);
    /// Animates an unrigged model (an animal, a monster: Meshy rigs only people) with a rig template: the template's skeleton is stretched over the model and its walk, idle, attack and hurt clips play. Also turns the model to face the front and moves single joints. Returns the fitted joints; check the result with a play test or the Models tab. Saves.
    #[tool]
    fit_rig: FitRig(p: FitRigParams) => ed.mcp_fit_rig(p);
    /// Lets a rigged model play another rigged model's animations (same bone names, e.g. clips bought for one Meshy figure): the clip files they come from become the model's shared clips, fitted to its bones when it loads, and the animations are mapped with the same clips and hit points. Typical: the weapon animations (attack_1h, attack_2h, attack_thrust, attack_bow, attack_crossbow, attack_cast, attack_unarmed, idle_1h, idle_2h, idle_bow, idle_spear, block_shield, block_weapon, block_2h) that items name (upsert_def item `anims: {attack, idle, walk, block}`, empty = estimated from the weapon). Saves.
    #[tool]
    share_model_clips: ShareModelClips(p: ShareClipsParams) => ed.mcp_share_clips(p);
    /// Carries clips of one model over to another whose skeleton has other bones (a wolf's attack for a cow, a Mixamo figure's wave for a kit figure): from another model of the project (`from`), from one of the asset library (`from_library`) or from a .glb file (`from_file`), neither of which is taken into the project; through a map of their bones, guessed by names and by the shape of the skeletons, corrected with `bones` (kept in the project then). The clips become `model`'s own made clips (clip_edit opens them), in the list of every model of the same file; one that file holds already as it would be carried is used, not written again. First without `clips` to read the map, then with them, then look with model_sheet `clip` beside the same clip of the source (where it is a model of the project): a limb that goes wrong is a wrong pair. No feet are planted: proportions far apart make them slide or sink. For the same bone names share_model_clips needs no copy. One undo step.
    #[tool]
    carry_clips: CarryClips(p: CarryClipsParams) => ed.mcp_carry_clips(p);
    /// Edits the frames of a texture's image: copy / clear a row, duplicate a frame into the next column, nudge a frame's pixels, replace a colour (in a frame, a row or the whole texture). Writes the PNG and reloads the art; view_image shows the result.
    #[tool]
    edit_frames: EditFrames(p: EditFramesParams) => ed.mcp_edit_frames(p);
    /// Starts drawing art with Meshy (characters in the project's style: a walk grid, plus an attack grid; icons, props, portraits, painted images; 3D: a rigged and animated 3D character, an unrigged creature model, an existing item's 3D model from its icon): returns the job number at once. Costs credits: call without confirm_credits first to learn the price, ask the person, then call with confirm_credits = that price. Watch it with art_jobs, look at it with art_result, add it with art_apply.
    #[tool]
    generate_art: GenerateArt(p: GenerateArtParams) => ed.mcp_generate_art(p);
    /// A finished art job's result as an image (characters: the 16-row sheet; walk / idle / attack / hurt rows) to judge before adding it; the raw Meshy pictures too.
    #[tool(annotations(read_only_hint = true))]
    art_result: ArtResult(p: ArtJobParams) => ed.mcp_art_result(p);
    /// Adds a finished art job to the project: the image and its texture, and a character / item / prop using it (if none has that id); 3D jobs: the model files (models/), the 3D model and a character using it, or the item's 3D model. Saves.
    #[tool]
    art_apply: ArtApply(p: ArtApplyParams) => ed.mcp_art_apply(p);
    /// Draws one picture of a finished job again (a bad frame, the wrong look) and converts it again; costs one picture (confirm_credits). In 3D jobs it makes a step again with the steps after it.
    #[tool]
    art_redo: ArtRedo(p: ArtRedoParams) => ed.mcp_art_redo(p);
    /// A rendered picture (PNG) of a map region as the editor draws it, optionally with grid, collision overlay and zones.
    #[tool(annotations(read_only_hint = true))]
    screenshot_map: ScreenshotMap(p: ScreenshotParams) => ed.mcp_screenshot_map(p).map(Reply::Shot);
    /// Creates a map (optionally its ground filled with a material), saves it and opens it in the editor.
    #[tool]
    create_map: CreateMap(p: CreateMapParams) => ed.mcp_create_map(p);
    /// Paints the map's ground with a material (8 px cells; natural edges where materials meet, straight ones for materials with a Straight edge): round dabs, strokes through points with a width (roads, streams), filled polygons, rectangles and ellipses (lakes, clearings, plazas), rings along an ellipse's edge (a path round a pond), in tiles; then smooth rounds the edges inside circles. One undo step.
    #[tool]
    paint_ground: PaintGround(p: PaintGroundParams) => ed.mcp_paint_ground(p);
    /// Fills the connected area of the same ground material (or of no ground) at a point with a material. One undo step.
    #[tool]
    fill_ground: FillGround(p: FillGroundParams) => ed.mcp_fill_ground(p);
    /// Places decorations: a prop as a picture at feet points, or a line of it on its grid. Cheap in great numbers; props that do something (doors, chests, trees to chop) go in with place_entity. One undo step.
    #[tool]
    place_objects: PlaceObjects(p: PlaceObjectsParams) => ed.mcp_place_objects(p);
    /// Scatters a scatter set's props at random inside circles (forests, flowers, rocks), keeping their spacing. One undo step.
    #[tool]
    scatter: Scatter(p: ScatterParams) => ed.mcp_scatter(p);
    /// Removes the decorations inside circles (all, or one prop's). One undo step.
    #[tool]
    erase_objects: EraseObjects(p: EraseObjectsParams) => ed.mcp_erase_objects(p);
    /// Overrides collision for cells / a rect: "solid", "walkable" or back to "auto" (the ground and decorations decide).
    #[tool]
    set_collision: SetCollision(p: SetCollisionParams) => ed.mcp_set_collision(p);
    /// Clears a rectangle: the painted ground, the decorations and entities standing there and the collision overrides.
    #[tool(annotations(destructive_hint = true))]
    clear_region: ClearRegion(p: RectParams) => ed.mcp_clear_region(p);
    /// Resizes a map (the top-left area is kept).
    #[tool]
    resize_map: ResizeMap(p: ResizeParams) => ed.mcp_resize_map(p);
    /// Deletes a whole map: its file goes (a copy is kept in the project's editor/backup; the editor's Undo, Ctrl+Z, brings it back: the `undo` tool takes back map steps only). Refused for the start map, and while other maps' transitions, definitions, scripts or the settings name it (it lists where; `force` deletes anyway, and what named it then leads nowhere).
    #[tool(annotations(destructive_hint = true))]
    delete_map: DeleteMap(p: DeleteMapParams) => ed.mcp_delete_map(p);
    /// Places a prop, character or item pickup on a tile; returns its uid and JSON.
    #[tool]
    place_entity: PlaceEntity(p: PlaceEntityParams) => ed.mcp_place_entity(p);
    /// Changes a placed entity with a merge patch (name, tile_x / tile_y or x / y in pixels (its feet, to the pixel), facing and angle (degrees beyond the facing, −44 to 45, props that turn freely), state, triggers, container, lock, shop, schedule, patrol, behavior (a character's own: Static, {Wander: {radius}}, {Chase: {..}}; null = its definition's), equipment, …).
    #[tool(annotations(idempotent_hint = true))]
    update_entity: UpdateEntity(p: UpdateParams) => ed.mcp_update_entity(p);
    /// Removes a placed entity.
    #[tool(annotations(destructive_hint = true))]
    remove_entity: RemoveEntity(p: ObjectParams) => ed.mcp_remove_entity(p);
    /// Adds a zone (spawn point, portal, trigger area, spawner, transition, fishing spot) with optional triggers; returns its uid.
    #[tool]
    add_zone: AddZone(p: AddZoneParams) => ed.mcp_add_zone(p);
    /// Changes a zone with a merge patch (name, x, y, w, h, kind, triggers, loot).
    #[tool(annotations(idempotent_hint = true))]
    update_zone: UpdateZone(p: UpdateParams) => ed.mcp_update_zone(p);
    /// How hard an encounter zone is for a party by the SRD 5.2.1's XP budget: its monsters' XP (the group the game makes for that party: the listed one, or the one a zone with a difficulty picks), the Low / Moderate / High budgets for the party (per character times its size), and the word: Low, Moderate, High, or Deadly past High. By default the game's party size and the level the zone is meant for (the zone's `level`).
    #[tool(annotations(read_only_hint = true))]
    encounter_difficulty: EncounterDifficulty(p: EncounterParams) => ed.mcp_encounter_difficulty(p);
    /// Scales an encounter zone to a party: more or fewer of the monsters it lists (at least one of each, never other kinds), the XP total nearest to the aimed difficulty's budget without passing it; a zone with a difficulty also gets the aimed one (its group is then picked within that budget). Without `apply` it only says the new numbers; with `apply: true` it changes the zone as one step of the history (undo takes it back). The map is then unsaved: call save.
    #[tool]
    scale_encounter: ScaleEncounter(p: ScaleEncounterParams) => ed.mcp_scale_encounter(p);
    /// Removes a zone.
    #[tool(annotations(destructive_hint = true))]
    remove_zone: RemoveZone(p: ObjectParams) => ed.mcp_remove_zone(p);
    /// Connects two maps with a pair of transition zones (walking into one arrives at the other, keeping the position along it).
    #[tool]
    link_maps: LinkMaps(p: LinkMapsParams) => ed.mcp_link_maps(p);
    /// Replaces the triggers of a map, a placed entity, a zone or a definition (dialogs, choices, quests, scripts…; events_reference has the shapes).
    #[tool(annotations(idempotent_hint = true))]
    set_triggers: SetTriggers(p: TriggersParams) => ed.mcp_set_triggers(p);
    /// Appends one trigger to a map, entity, zone or definition.
    #[tool]
    add_trigger: AddTrigger(p: AddTriggerParams) => ed.mcp_add_trigger(p);
    /// Changes a map's settings with a merge patch: background colour, music, lighting, fog of war, weather, parallax layers, edge links.
    #[tool(annotations(idempotent_hint = true))]
    set_map_settings: SetMapSettings(p: MapSettingsParams) => ed.mcp_set_map_settings(p);
    /// Stamps a structure (a ready-made piece of ground, decorations and props: a house, a well, a camp…) onto a map at a top-left tile.
    #[tool]
    place_structure: PlaceStructure(p: PlaceStructureParams) => ed.mcp_place_structure(p);
    /// Makes a new structure from a map region: its ground, decorations, collision and entities, ready for place_structure.
    #[tool]
    capture_structure: CaptureStructure(p: CaptureStructureParams) => ed.mcp_capture_structure(p);
    /// Renames a definition or map and every reference to it (maps, definitions, scripts).
    #[tool]
    rename: Rename(p: RenameParams) => ed.mcp_rename(p);
    /// Lists the definitions of one kind: id, name and key facts, one per line (paged).
    #[tool(annotations(read_only_hint = true))]
    list_defs: ListDefs(p: ListDefsParams) => ed.mcp_list_defs(p);
    /// One definition as JSON (the shape upsert_def takes).
    #[tool(annotations(read_only_hint = true))]
    get_def: GetDef(p: DefParams) => ed.mcp_get_def(p);
    /// A complete, valid definition of a kind to fill in and pass to upsert_def, with notes on its fields.
    #[tool(annotations(read_only_hint = true))]
    def_template: DefTemplate(p: DefTemplateParams) => ed.mcp_def_template(p);
    /// The fields of a kind of definition, a placed entity, a zone, a map's settings, a trigger or the game's settings, from the editor's field schema: each field's label, what it holds (its unit, the ids it names, its choices), what it is for and its default; `pointer` lists those inside one field.
    #[tool(annotations(read_only_hint = true))]
    fields: Fields(p: FieldsParams) => ed.mcp_fields(p);
    /// Creates or replaces a definition (or merges fields into it); checks the ids and files it refers to, then saves.
    #[tool(annotations(idempotent_hint = true))]
    upsert_def: UpsertDef(p: UpsertDefParams) => ed.mcp_upsert_def(p);
    /// Changes a world map's places and routes as its document in the editor does: add, move, remove or re-id a place; draw, remove or re-id a route; add, move or remove a route's points; set one field of a place or route. Points are the world map's own (width x height of its picture).
    #[tool]
    edit_world_map: EditWorldMap(p: EditWorldMapParams) => ed.mcp_edit_world_map(p);
    /// Every place a definition (kind: items, props, …) or a map (kind: map) is used: placed entities and spawners, map / zone / entity triggers, other definitions, script lines, the project settings; each with where to find it.
    #[tool(annotations(read_only_hint = true))]
    find_usages: FindUsages(p: DefParams) => ed.mcp_find_usages(p);
    /// Deletes a definition unless something still uses it (then it lists the users; `force` deletes anyway). Files are kept.
    #[tool(annotations(destructive_hint = true))]
    delete_def: DeleteDef(p: DeleteDefParams) => ed.mcp_delete_def(p);
    /// The event system's JSON shapes: trigger events per owner, every condition and every action with example values.
    #[tool(annotations(read_only_hint = true))]
    events_reference: EventsReference(p: EventsRefParams) => ed.mcp_events_reference(p);
    /// A script file's text (or a line range).
    #[tool(annotations(read_only_hint = true))]
    read_script: ReadScript(p: ReadScriptParams) => ed.mcp_read_script(p);
    /// Writes a whole script file (Rhai), then checks it: compile errors and unknown ids are reported.
    #[tool(annotations(destructive_hint = true))]
    write_script: WriteScript(p: WriteScriptParams) => ed.mcp_write_script(p);
    /// Checks the scripts: compile errors, unknown item / map / quest / … ids, duplicate functions.
    #[tool(annotations(read_only_hint = true))]
    check_script: CheckScript(p: CheckScriptParams) => ed.mcp_check_script(p);
    /// Everything broken in the project (the editor's Problems panel): unknown ids in definitions, maps and scripts, missing image / sound files, portals and transitions to missing maps / spawns / zones, script errors, maps nothing leads to, characters without a body, untranslated texts, objects a file had to leave out; errors and warnings, each with where it is.
    #[tool(annotations(read_only_hint = true))]
    problems: Problems(p: ProblemsParams) => ed.mcp_problems(p);
    /// The scripting API: every engine function with its parameters and a description, plus the project's own functions.
    #[tool(annotations(read_only_hint = true))]
    scripting_api: ScriptingApi(p: FilterParams) => ed.mcp_scripting_api(p);
    /// Adds a language to the project and writes lang/<code>.ron with every text to translate (existing translations are kept).
    #[tool]
    translation_template: TranslationTemplate(p: LangParams) => ed.mcp_translation_template(p);
    /// The texts of a translation file (original → translation), optionally only the untranslated ones.
    #[tool(annotations(read_only_hint = true))]
    read_translation: ReadTranslation(p: ReadTranslationParams) => ed.mcp_read_translation(p);
    /// Writes translations into lang/<code>.ron (merged; the language is added to the project if new).
    #[tool(annotations(idempotent_hint = true))]
    write_translation: WriteTranslation(p: WriteTranslationParams) => ed.mcp_write_translation(p);
    /// Saves everything and runs the game with an autoplay script (keys, clicks, `status`, `shot NAME` screenshots); returns the game's output lines (`[autoplay]` status lines whole: map, tile, quests, inv, flags, props, dialog_text… come at their end) and the screenshots. The game opens a window on the person's screen.
    #[tool]
    play_test: PlayTest(p: PlayParams) => super::play::plan(ed, p).map(|pl| Reply::PlayPlan(Box::new(pl)));
    /// Assets in the shared library (ready-made tiles, props, characters, items, sounds, structures…) with what each needs, searched and filtered by what a kind is about (a spell's level, school and class; an item's kind and rarity; a monster's challenge rating, type and size; what a prop does).
    #[tool(annotations(read_only_hint = true))]
    library_list: LibraryList(p: LibraryListParams) => ed.mcp_library_list(p);
    /// One library asset as JSON with its dependencies.
    #[tool(annotations(read_only_hint = true))]
    library_info: LibraryInfo(p: DefParams) => ed.mcp_library_info(p);
    /// Copies library assets (and everything they need: textures, sounds, script functions) into the project, as one step of the history: those named, or everything of a kind its filters pick (all the level 3 spells). What the project has under the same id already stays as it is.
    #[tool]
    library_add: LibraryAdd(p: LibraryAddParams) => ed.mcp_library_add(p);
    /// Sends project assets (and everything they need) to the shared asset library; with replace, the library's versions of the same ids are updated.
    #[tool]
    library_send: LibrarySend(p: LibrarySendParams) => ed.mcp_library_send(p);
    /// Packs are how assets travel between projects and people: a pack file (`.rpgpack`) holds definitions (props, characters, items, sounds, structures…) with their files and script functions, plugins and preview pictures, under a manifest (id, title, version, author, licence and its credit line, the packs it needs). Packs are installed into the shared asset library (not into a project: library_add / pack_to_project take assets from there). A source is a place packs are offered at: a web address of an index.ron, or a folder with one; the official source is R(ust)PG's release, with the starter library. This lists the installed packs (id, title, version, what they hold, where they came from) and the sources with what each offers (the newest version of each pack this editor can use, its size, whether it is installed).
    #[tool(annotations(read_only_hint = true))]
    pack_list: PackList(p: PackListParams) => ed.mcp_pack_list(p);
    /// What a pack is and what installing it into the asset library would do, before anything changes: its manifest (id, title, version, author, licence, credit line, description, tags, the packs it needs and which of them are missing), what it holds by kind, what in it runs (script functions, plugins), and its assets in three lists: new to the library, the same as the library's, and differing (the library has that id with other content: pack_install's `same` decides). For a pack that is installed already: what this version changes asset by asset. Give a pack file, or a source and a pack id (downloaded and checked).
    #[tool(annotations(read_only_hint = true))]
    pack_look: PackLook(p: PackParams) => ed.mcp_pack_look(p);
    /// Installs a pack into the asset library (a file, or a pack a source offers: downloaded, its size and SHA-256 checked against the source's index; anything else is refused). A pack that is installed already is updated asset by asset. Look at it with pack_look first. Returns what was added, kept, replaced or copied.
    #[tool]
    pack_install: PackInstall(p: PackInstallParams) => ed.mcp_pack_install(p);
    /// Shares assets of the project as a pack: writes the pack file (with everything the assets need) into a folder and lists it in that folder's index.ron, so the folder is a source others can add with pack_source_add. Returns the file's path.
    #[tool]
    pack_share: PackShare(p: PackShareParams) => ed.mcp_pack_share(p);
    /// Adds a source of packs to the editor's list (kept in the editor's settings): a web address of an index.ron or a folder with one. Its index is read once to check it; returns what it offers.
    #[tool]
    pack_source_add: PackSourceAdd(p: PackSourceParams) => ed.mcp_pack_source_add(p);
    /// Takes a source off the editor's list (what was installed from it stays). The official source can be removed too; adding its address again brings it back.
    #[tool(annotations(destructive_hint = true))]
    pack_source_remove: PackSourceRemove(p: PackSourceParams) => ed.mcp_pack_source_remove(p);
    /// Copies assets of an installed pack (all, or those named) from the asset library into the project, each with what it needs; the project remembers which pack and version they came from (the game's credits and later updates). Saves.
    #[tool]
    pack_to_project: PackToProject(p: PackToProjectParams) => ed.mcp_pack_to_project(p);
    /// Writes an image (PNG) or sound (WAV / Ogg Vorbis) file into the project (textures/, materials/, sounds/; an icon under icons/), a 3D model or clip file (.glb, under models/) or a font, and reloads the art; then point a definition at it with upsert_def.
    #[tool]
    write_asset: WriteAsset(p: WriteAssetParams) => ed.mcp_write_asset(p), summary = format!("{} ({})", p.path, if p.base64.is_some() { "base64" } else { "copy" });
    /// Renames or moves a file of the project's asset folders; the definitions and settings that name it follow (a script or plugin mentioning it stops the rename unless force). One undo step.
    #[tool]
    rename_file: RenameFile(p: RenameFileParams) => ed.mcp_rename_file(p), summary = format!("{} to {}", p.path, p.to);
    /// Deletes a file of the project's asset folders: refused while anything names it unless force; a copy goes into editor/backup/ and Undo brings it back.
    #[tool(annotations(destructive_hint = true))]
    delete_file: DeleteFile(p: DeleteFileParams) => ed.mcp_delete_file(p), summary = p.path.clone();
}
}


// ---------------------------------------------------------------- prompts

/// The prompts offered to agents.
pub fn prompts() -> Vec<Prompt> {
    vec![
        Prompt::new(
            "design_quest",
            Some("Design and build a quest: definitions, dialogs, triggers, scripts, then a play-test"),
            Some(vec![
                PromptArgument::new("theme").with_description("What the quest is about").with_required(true),
                PromptArgument::new("giver").with_description("The character who gives it (id or name; optional)"),
                PromptArgument::new("reward").with_description("Items, xp or skills the player earns (optional)"),
            ]),
        ),
        Prompt::new(
            "build_map",
            Some("Build a new map: terrain, structures, props, a spawn, links to other maps, then a screenshot"),
            Some(vec![
                PromptArgument::new("name").with_description("Map name (letters, digits, _ -)").with_required(true),
                PromptArgument::new("setting").with_description("What the place is: a forest clearing, a harbour town, a cave…").with_required(true),
                PromptArgument::new("width").with_description("Tiles (default 40)"),
                PromptArgument::new("height").with_description("Tiles (default 30)"),
                PromptArgument::new("connect_to").with_description("An existing map to link with a transition (optional)"),
            ]),
        ),
    ]
}

/// The text of prompt `name` with the arguments filled in.
pub fn prompt_text(name: &str, arg: &dyn Fn(&str) -> String) -> Option<String> {
    match name {
        "design_quest" => Some(format!(
            "Design and build a quest for this R(ust)PG project.\nTheme: {theme}\nQuest giver: {giver}\nReward: {reward}\n\n\
Work in these steps, reading before writing:\n\
1. `project_info`, then `list_defs characters`, `list_defs items`, `list_defs quests` to see what exists and the naming style.\n\
2. `def_template quests`, then `upsert_def quests` with the whole quest described in it: title, description, 2-4 stages (the journal lines), xp; `giver` (the placed character's name, or a character definition) and `giver_name` (its name in the dialogs); `requires` (conditions for the offer, e.g. another quest completed for a follow-up); `offer` (lines, question, accept / decline, the lines after each answer); `steps` (per stage how it is done: {{Talk:{{character, lines, when, speaker}}}} (\"\" = back to the giver; `when` e.g. HasItem for a hand-in, then TakeItem in `on_done`), {{Conditions:[..]}} (has items, defeated count, a variable, a flag), \"Reach\" (the stage's target), \"Manual\"; `giver_line`, `on_start` / `on_done` actions, e.g. {{RunScript:{{function}}}}); `rewards` (items, skill_points, actions); `targets` for the quest markers. The game plays all of it: no triggers on the giver are needed.\n\
3. Anything the steps need on the maps: items to find (`place_entity`), a named zone or prop for a Reach step (`add_zone`), an enemy to defeat (a Spawner zone + Defeated condition).\n\
4. Script logic the steps call (`on_start` / `on_done` / reward actions Run script): `write_script` into scripts/<quest>.rhai and `check_script`. `problems` checks the quest (unknown characters, empty conditions, a Reach step without a target).\n\
5. `play_test` with a script that talks to the giver (`talkto NAME`, then `press e` twice per dialog page, `wait 2.5` between) and ends with `status` to confirm `offers=` / `quests=` show the quest; take a `shot`.\n\
Keep every id lowercase with underscores; use {{player}} in dialog texts for the player's name.",
            theme = arg("theme"),
            giver = if arg("giver").is_empty() { "choose a fitting character from the project".to_string() } else { arg("giver") },
            reward = if arg("reward").is_empty() { "something modest that fits the theme".to_string() } else { arg("reward") },
        )),
        "build_map" => Some(format!(
            "Build a new map in this R(ust)PG project.\nName: {name}\nSetting: {setting}\nSize: {w} x {h} tiles\nConnect to: {connect}\n\n\
Steps:\n\
1. `project_info` and `list_maps`; `list_defs materials`, `list_defs scatter`, `list_defs structures` and `list_defs props`.\n\
2. `create_map` with a base material as `fill`, then the painted ground: `paint_ground` lines for roads and streams, polygons for fields, ellipses for lakes, clearings and round plazas, rings for paths round them, circles for patches (natural edges; water blocks walking).\n\
3. Decorations: `scatter` forests, flowers and rocks inside circles; `place_objects` single trees, rocks and furniture, and `line`s of wall and fence sets (layer Above for what should draw over characters); `place_structure` for buildings; `place_entity` for props that do something and characters (give important ones names); `set_collision` where nothing else blocks.\n\
4. `add_zone` a Spawn named \"start\" (and others for arrivals), then `link_maps` to the map to connect, with matching rects on both edges.\n\
5. `set_map_settings` for music, lighting (Outdoor / Dark) and weather.\n\
6. `screenshot_map` to look at the result and fix what looks off; `play_test` with `wait 1; status; shot a` to see it in the game.",
            name = arg("name"),
            setting = arg("setting"),
            w = if arg("width").is_empty() { "40".to_string() } else { arg("width") },
            h = if arg("height").is_empty() { "30".to_string() } else { arg("height") },
            connect = if arg("connect_to").is_empty() { "nothing yet".to_string() } else { arg("connect_to") },
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Documentation/manual/13-ai-agents.md names every tool, and every tool has a description.
    #[test]
    fn docs_list_every_tool() {
        let doc = include_str!("../../../../Documentation/manual/13-ai-agents.md");
        let tools = Handler::tool_router().list_all();
        assert!(tools.len() >= 50, "{} tools", tools.len());
        for t in &tools {
            assert!(t.description.as_deref().is_some_and(|d| !d.is_empty()), "{} has no description", t.name);
            assert!(doc.contains(&format!("`{}", t.name)), "Documentation/manual/13-ai-agents.md doesn't mention `{}`", t.name);
        }
        for p in prompts() {
            assert!(doc.contains(&p.name), "Documentation/manual/13-ai-agents.md doesn't mention the prompt {}", p.name);
            assert!(prompt_text(&p.name, &|_| String::new()).is_some());
        }
    }

    /// Documentation/manual/17-testing.md names every autoplay command of the game runner.
    #[test]
    fn autoplay_docs_are_complete() {
        let src = include_str!("../../../game/src/words.rs");
        let doc = include_str!("../../../../Documentation/manual/17-testing.md");
        let table = src.split("pub const WORDS").nth(1).and_then(|t| t.split("\n];").next()).expect("the autoplay commands' table");
        let names: Vec<&str> = table.lines().filter_map(|l| l.trim().strip_prefix("(\"")?.split('"').next()).collect();
        assert!(names.len() > 20, "{names:?}");
        for n in names {
            assert!(doc.contains(&format!("`{n}")) || doc.contains(&format!(" {n} ")) || doc.contains(&format!("`{n} ")) || doc.contains(&format!("{n}\\|")) || doc.contains(&format!("\\|{n}")), "Documentation/manual/17-testing.md doesn't mention `{n}`");
        }
    }
}
