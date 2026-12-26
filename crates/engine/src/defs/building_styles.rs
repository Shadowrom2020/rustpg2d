//! How a kind of building is made ([`BuildingStyleDef`]): how uneven its walls are, what its walls and roofs show, what is
//! built onto it. A building names its style ([`BuildingShape::style`]); [`crate::building`] builds from both.

use super::*;

/// A style of building: how crooked its walls stand, which pictures its walls and roofs show, and what is built onto
/// them (timber frames, stones, dormers, turrets, shutters, ivy). Every building that names it is a little different: what
/// is left open here (which wall, a turret or none) is chosen from the place it stands at, and stays so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BuildingStyleDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// What it looks like, for whoever chooses it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// How uneven walls and roofs are: 0 = straight, 1 = as an old house (walls bulge, edges wave, ridges sag). A
    /// building can say its own.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub uneven: f32,
    /// How far the walls lean, times the usual (0 = upright).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub lean: f32,
    /// How much the walls draw in from the foot to the eaves, as a share of the width (0.06 = a heavy, sloping wall).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub batter: f32,
    /// How far a round tower's roof draws in and bends over at its tip (0 = a plain cone, 1 = a crooked hat).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub bend: f32,
    /// Pictures for the walls: each building shows one of them in place of its own. Empty = the building's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<TextureRef>,
    /// Pictures for the upper storey and the gables, one for each building. Empty = as below.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upper_walls: Vec<TextureRef>,
    /// Pictures for the roofs: each building that names no roof picture of its own shows one of them. A building that names
    /// one keeps it (a red roof, a chapel's slate, thatch).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roofs: Vec<TextureRef>,
    /// Where the upper storey begins (0 = none). Only on buildings high enough for one above it.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub storey_from: f32,
    /// How far the upper storey stands out over the lower one, on beams.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub storey_out: f32,
    /// Where a frame of timber is built onto the walls.
    #[serde(default, skip_serializing_if = "TimberFrame::is_none")]
    pub frame: TimberFrame,
    /// The timbers' picture (its grain running across it).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub timber: TextureRef,
    /// The picture of sills, lintels, rafters and brackets (the timbers' when empty).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub trim: TextureRef,
    /// The picture of single stones: along the foot, at the corners, in buttresses and chimneys.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub stone: TextureRef,
    /// How many rough stones stand along the foot of the walls and out of the plaster (0 = none, 1 = many).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub foot_stones: f32,
    /// Whether the corners are of larger stones, long and short in turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corner_stones: bool,
    /// How many of the buildings have buttresses: 0 = none, 1 = every one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub buttresses: f32,
    /// Pictures of a wall laid bare where the plaster fell (see-through round the edge); a building shows one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<TextureRef>,
    /// How weathered it is: damp at the foot, dark under the eaves, streaks under the windows, moss on the roof (0 to 1).
    #[serde(default = "stains", skip_serializing_if = "is_stains")]
    pub stains: f32,
    /// A tuft of ivy (see-through round it), what climbs the walls is made of.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub ivy_picture: TextureRef,
    /// How many of the buildings have ivy: 0 = none, 1 = every one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub ivy: f32,
    /// Pictures of doors and windows drawn without a frame: these get a sill, a lintel and shutters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub framed: Vec<TextureRef>,
    /// Pictures of the boards the shutters are made of; a building's are all of one. Empty = no shutters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shutters: Vec<TextureRef>,
    /// The window in dormers, turrets and bay windows.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub window: TextureRef,
    /// A dormer window in the roof for every so many pixels of its length (0 = none).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub dormers: f32,
    /// How many of the buildings wide enough have a small turret at a corner: 0 = none, 1 = every one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub turrets: f32,
    /// How many of the buildings have one of their windows standing out of the wall as a bay: 0 = none, 1 = every one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub bay_windows: f32,
    /// How many of the buildings have a small roof on brackets over the door: 0 = none, 1 = every one.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub porches: f32,
    /// How far crooked chimneys of rough stone rise, times what the building says (0 = the building's own plain ones).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub chimneys: f32,
    /// Whether the rafters' ends show under the eaves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rafters: bool,
}

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn stains() -> f32 {
    0.6
}
fn is_stains(v: &f32) -> bool {
    *v == stains()
}

/// The serde defaults: natural walls and nothing built onto them. A building without a style is built as this.
impl Default for BuildingStyleDef {
    fn default() -> Self {
        BuildingStyleDef {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            uneven: one(),
            lean: one(),
            batter: 0.0,
            bend: 0.0,
            walls: Vec::new(),
            upper_walls: Vec::new(),
            roofs: Vec::new(),
            storey_from: 0.0,
            storey_out: 0.0,
            frame: TimberFrame::None,
            timber: TextureRef::default(),
            trim: TextureRef::default(),
            stone: TextureRef::default(),
            foot_stones: 0.0,
            corner_stones: false,
            buttresses: 0.0,
            patches: Vec::new(),
            stains: stains(),
            ivy_picture: TextureRef::default(),
            ivy: 0.0,
            framed: Vec::new(),
            shutters: Vec::new(),
            window: TextureRef::default(),
            dormers: 0.0,
            turrets: 0.0,
            bay_windows: 0.0,
            porches: 0.0,
            chimneys: 0.0,
            rafters: false,
        }
    }
}

impl BuildingStyleDef {
    /// A new one, as the editor makes it.
    pub fn fresh(id: &str) -> Self {
        BuildingStyleDef { id: id.to_string(), name: id.to_string(), ..Default::default() }
    }

    /// Every picture it uses (empty ones too): renames, library exports and the buildings' shared pages go through them.
    pub fn pictures(&self) -> Vec<&TextureRef> {
        let one = [&self.timber, &self.trim, &self.stone, &self.ivy_picture, &self.window];
        one.into_iter().chain([&self.walls, &self.upper_walls, &self.roofs, &self.patches, &self.framed, &self.shutters].into_iter().flatten()).collect()
    }

    /// [`BuildingStyleDef::pictures`] to change.
    pub fn pictures_mut(&mut self) -> Vec<&mut TextureRef> {
        let one = [&mut self.timber, &mut self.trim, &mut self.stone, &mut self.ivy_picture, &mut self.window];
        one.into_iter().chain([&mut self.walls, &mut self.upper_walls, &mut self.roofs, &mut self.patches, &mut self.framed, &mut self.shutters].into_iter().flatten()).collect()
    }
}

/// Where a style builds a frame of timber onto the walls ([`BuildingStyleDef::frame`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TimberFrame {
    /// Nowhere.
    #[default]
    None,
    /// On the upper storey and the gables.
    Upper,
    /// On the whole wall above its base, and the gables.
    Whole,
}

impl TimberFrame {
    pub fn is_none(&self) -> bool {
        *self == TimberFrame::None
    }
}

/// A part of its style a building can go without ([`BuildingShape::without`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum StylePart {
    /// The style's walls: it shows its own pictures there.
    Walls,
    /// The upper storey standing out.
    Storey,
    /// The timber frame.
    Frame,
    /// Stones along the foot and at the corners, and buttresses.
    Stones,
    /// Bare places in the plaster.
    Patches,
    Ivy,
    /// Sills, lintels and shutters.
    Shutters,
    Dormers,
    Turret,
    BayWindow,
    Porch,
    /// The crooked chimneys: it has its own plain ones.
    Chimneys,
}
