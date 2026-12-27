//! A building prop's shape ([`BuildingShape`]): its roof, doors, windows and chimneys.

use super::*;

/// A building's shape ([`PropDef::building`]): its footprint is the prop's hitbox (width east to
/// west, depth north to south), measures in world pixels, pictures tiled over walls and roof.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BuildingShape {
    /// The style it is built in: how its walls stand, what they show and what is built onto it. Empty = natural walls
    /// with its own pictures and nothing built on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// How uneven it is, in place of its style's: 0 = straight, 1 = as an old house.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uneven: Option<f32>,
    /// Parts of its style it goes without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<StylePart>,
    /// The walls' height up to the eaves.
    #[serde(default = "wall_height")]
    pub height: f32,
    #[serde(default)]
    pub roof: RoofKind,
    /// Which way the ridge runs (gable, hip and shed roofs).
    #[serde(default)]
    pub ridge: Ridge,
    /// How steep the roof is: its rise per pixel across (1 = 45 degrees).
    #[serde(default = "roof_pitch")]
    pub pitch: f32,
    /// How far the roof reaches past the walls.
    #[serde(default = "roof_overhang")]
    pub overhang: f32,
    /// The walls' picture (tiled).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub wall: TextureRef,
    /// The roof's picture (tiled; its top towards the ridge). A building that names one keeps it, whatever its style;
    /// empty = one of its style's roofs, chosen from the place it stands at (without a style: plain).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub roof_picture: TextureRef,
    /// The gables' picture (the walls' when empty).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub gable: TextureRef,
    /// A base along the bottom of the walls (stone under timber), `base_height` high.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub base: TextureRef,
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub base_height: f32,
    /// The boards along the roof's edges (the roof's picture, darkened, when empty).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub trim: TextureRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chimneys: Vec<Chimney>,
    /// Whether it has walls; without them it is a roof alone, `height` above the ground (over a
    /// room of wall props).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub walls: bool,
    /// Buildings it is joined to (an L-shaped house of two): where they meet, its roof runs on
    /// into theirs and each hides what the other covers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<Join>,
    /// Whether its windows light up from inside when it gets dark: the panes glow warm and a
    /// little light falls on the ground under each, worked out from the windows themselves (on
    /// maps whose light isn't *Bright*). Once the hero has been inside (the map its door leads to)
    /// and left every lamp, candle and hearth there out, they stay dark until a light is lit
    /// again. Off for a house nobody lives in.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub lit_windows: bool,
    /// Whether it is round: its walls stand on the circle (an ellipse when the hitbox isn't
    /// square) inside its hitbox, a tower. It is walked around by that round shape; its doors and
    /// windows are placed by their *angle* around it, and its roof is a cone or a dome (a gable,
    /// hip or shed roof is built as a cone).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    /// A round room instead of a tower: how thick its wall is (0 = a building). It has no roof:
    /// a ring of wall, its *height* high, stands on the circle inside the hitbox, with a floor
    /// painted under it on the map. Its doors are gaps in the wall to walk through (the wall goes
    /// on above them), its windows show on the inside. Where the wall stands in front of the
    /// hero it goes down to a low kerb, as wall blocks do. 16 with a height of 48 sits beside
    /// the wall blocks of a house's rooms.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub room_wall: f32,
}

/// Another building prop a building is joined to ([`BuildingShape::joins`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Join {
    pub prop: String,
    /// Where its footprint's north-west corner is, from this one's (world pixels, both unturned).
    pub at: [f32; 2],
}

/// The serde defaults: 64 px walls, a gable roof 3/4 steep reaching 6 px past them.
impl Default for BuildingShape {
    fn default() -> Self {
        BuildingShape { style: String::new(), uneven: None, without: vec![], height: wall_height(), roof: RoofKind::Gable, ridge: Ridge::Auto, pitch: roof_pitch(), overhang: roof_overhang(), wall: TextureRef::default(), roof_picture: TextureRef::default(), gable: TextureRef::default(), base: TextureRef::default(), base_height: 0.0, trim: TextureRef::default(), openings: vec![], chimneys: vec![], walls: true, joins: vec![], lit_windows: true, round: false, room_wall: 0.0 }
    }
}

impl BuildingShape {
    /// Whether it is a round room ([`BuildingShape::room_wall`]): a ring of wall without a roof.
    pub fn is_room(&self) -> bool {
        self.round && self.walls && self.room_wall > 0.0
    }

    /// Every picture it uses (empty ones too): renames and library exports go through them.
    pub fn pictures(&self) -> Vec<&TextureRef> {
        let mut out = vec![&self.wall, &self.roof_picture, &self.gable, &self.base, &self.trim];
        out.extend(self.openings.iter().map(|o| &o.picture));
        out.extend(self.chimneys.iter().map(|c| &c.picture));
        out
    }

    /// [`BuildingShape::pictures`] to change.
    pub fn pictures_mut(&mut self) -> Vec<&mut TextureRef> {
        let mut out = vec![&mut self.wall, &mut self.roof_picture, &mut self.gable, &mut self.base, &mut self.trim];
        out.extend(self.openings.iter_mut().map(|o| &mut o.picture));
        out.extend(self.chimneys.iter_mut().map(|c| &mut c.picture));
        out
    }
}

fn wall_height() -> f32 {
    64.0
}
fn roof_pitch() -> f32 {
    0.75
}
fn roof_overhang() -> f32 {
    6.0
}

/// The kind of a building's roof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RoofKind {
    /// Two slopes meeting at the ridge, the walls rising to it at both ends.
    #[default]
    Gable,
    /// Four slopes: the ends slope too.
    Hip,
    /// One slope, high at the back.
    Shed,
    /// Flat, with a low edge around it.
    Flat,
    /// A cone rising to a point (round buildings; a box one gets a hip roof).
    Cone,
    /// A dome, round over the walls (round buildings; a box one gets a hip roof).
    Dome,
}

/// Which way a roof's ridge runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Ridge {
    /// Along the building's longer side.
    #[default]
    Auto,
    EastWest,
    NorthSouth,
}

/// A side of a building.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WallSide {
    #[default]
    South,
    East,
    North,
    West,
}

/// A door or window in a building's wall ([`BuildingShape::openings`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Opening {
    /// The wall it is in (south when not given; a round building's go by *angle* instead).
    #[serde(default)]
    pub side: WallSide,
    /// Where its middle is along the wall: world pixels from the wall's west end (south and north
    /// walls) or north end (east and west walls).
    pub at: f32,
    pub picture: TextureRef,
    /// Width and height in world pixels.
    #[serde(default = "opening_size")]
    pub size: [f32; 2],
    /// How high its bottom is above the ground (0 = a door).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub sill: f32,
    /// On a round building, where its middle is around the wall instead of *side* and *at*:
    /// degrees from the south, turning toward the east (90 = east, 180 = north, 270 = west).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub angle: f32,
    /// On a round building, how deep a door (an opening without a sill) is set into the wall:
    /// the wall is opened that far over the door's width and height, its sides and its top lined
    /// with the wall, and the door's picture stands flat and straight at the back (0 = the
    /// picture on the wall's face, bent along the curve).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub depth: f32,
    /// A door whose picture has a round top (as wide as the door): the wall of a building with a style is open in that shape,
    /// the door set into it. Since 0.46.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub arched: bool,
}

/// The serde defaults: a door 24 x 32 px in the south wall's west end.
impl Default for Opening {
    fn default() -> Self {
        Opening { side: WallSide::South, at: 0.0, picture: TextureRef::default(), size: opening_size(), sill: 0.0, angle: 0.0, depth: 0.0, arched: false }
    }
}

fn opening_size() -> [f32; 2] {
    [24.0, 32.0]
}

/// A chimney on a building's roof ([`BuildingShape::chimneys`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Chimney {
    /// Its middle: world pixels from the footprint's west and north edges.
    pub at: [f32; 2],
    #[serde(default)]
    pub picture: TextureRef,
    /// Width and depth in world pixels.
    #[serde(default = "chimney_size")]
    pub size: [f32; 2],
    /// How far it rises above the roof.
    #[serde(default = "chimney_rise")]
    pub rise: f32,
}

fn chimney_size() -> [f32; 2] {
    [12.0, 12.0]
}
fn chimney_rise() -> f32 {
    14.0
}
