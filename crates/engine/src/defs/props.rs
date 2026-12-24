//! Props ([`PropDef`]): their states, locks and containers, what is walked on, gathered from and used.

use super::*;

/// What happens to a prop when its lock is opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OnUnlock {
    /// Stays as it is (containers then simply open).
    Nothing,
    /// The prop disappears (gates, rubble, ...).
    Disappear,
    /// Switches the prop to one of its states (look + whether it blocks movement).
    ToState { state: String },
}

/// A lock that needs a key item, or can be picked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LockSpec {
    /// Item id of the key.
    pub key: String,
    /// The key is used up when unlocking.
    #[serde(default = "yes")]
    pub consume_key: bool,
    #[serde(default = "on_unlock_default")]
    pub on_unlock: OnUnlock,
    /// Shown without the key ("" = "It's locked. You need <key name>.").
    #[serde(default)]
    pub locked_text: String,
    /// Shown when unlocking ("" = "Unlocked with <key name>.").
    #[serde(default)]
    pub unlock_text: String,
    /// Once open, the player can lock it again if they have the key (without a key item:
    /// close it again). Not possible for props that disappear when unlocked.
    #[serde(default)]
    pub relock: bool,
    /// Shown when locking it again ("" = "Locked with <key name>." / "Closed.").
    #[serde(default)]
    pub lock_text: String,
    /// Picking it without the key: a DEX (Thieves' Tools) check against this DC (0 = it can't
    /// be picked).
    #[serde(default)]
    pub pick_dc: u32,
}

pub(super) fn yes() -> bool {
    true
}
pub(super) fn is_true(b: &bool) -> bool {
    *b
}
impl LockSpec {
    /// Whether an opened lock can be locked (closed) again.
    pub fn can_relock(&self) -> bool {
        self.relock && self.on_unlock != OnUnlock::Disappear
    }
}

fn on_unlock_default() -> OnUnlock {
    OnUnlock::Nothing
}

impl Default for LockSpec {
    fn default() -> Self {
        LockSpec {
            key: String::new(),
            consume_key: true,
            on_unlock: OnUnlock::Nothing,
            locked_text: String::new(),
            unlock_text: String::new(),
            pick_dc: 0,
            relock: false,
            lock_text: String::new(),
        }
    }
}

/// A lootable container (chest, barrel, ...): its size, starting contents and lock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ContainerSpec {
    /// How many slots it has. Its starting items take a slot each (more of the same item share
    /// one, up to its stack size); what finds no slot is left out. 0 = one slot.
    pub size: u32,
    /// Starting contents, placed into the slots in order.
    #[serde(default)]
    pub items: Vec<ItemStack>,
    /// All must hold for the container to open.
    #[serde(default)]
    pub conditions: Vec<Condition>,
    /// Message shown when the conditions don't hold.
    #[serde(default)]
    pub locked_text: String,
    /// State the prop switches to the first time it is opened ("" = no change).
    #[serde(default)]
    pub open_state: String,
}

impl Default for ContainerSpec {
    fn default() -> Self {
        ContainerSpec { size: 8, items: vec![], conditions: vec![], locked_text: String::new(), open_state: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PropDef {
    pub id: String,
    pub name: String,
    /// The picture drawn on the map for the default state (named `default_state`): a frame of a
    /// texture. Only for a prop without a 3D model (a painted tree, a rug, a block's faces);
    /// a prop drawn as a model ([`PropDef::model`], a building) names none.
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub texture: TextureRef,
    /// A picture of the prop (a PNG of the project, at most 256 x 256 pixels; usually
    /// `icons/props/<id>.png`): what the editor's cards, pickers and the library show of it, and
    /// where a prop is shown as a picture and not on the map. Empty: the editor shows its own
    /// picture of the model (or of its texture).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Whether the default state blocks movement.
    #[serde(default)]
    pub solid: bool,
    /// Name of the default state (the one placed props start in).
    #[serde(default = "default_state_name")]
    pub default_state: String,
    /// Further states (e.g. "open", "destroyed"), each with its own model or texture.
    #[serde(default)]
    pub states: Vec<PropState>,
    /// Collision / interaction box (w, h) in pixels, anchored bottom-center.
    #[serde(default = "default_box")]
    pub hitbox: [f32; 2],
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// Default container for every placed instance (instances can override it).
    #[serde(default)]
    pub container: Option<ContainerSpec>,
    /// Default lock for every placed instance (instances can override it).
    #[serde(default)]
    pub lock: Option<LockSpec>,
    /// Light of the default state (e.g. a lit lamp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// Furniture: where and how a character uses it (sits, lies, stands at it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_spot: Option<UseSpot>,
    /// Work: where a character working at it stands (an activity's *At*: the smith at the anvil,
    /// the baker at the dough table), from its feet, and the way it faces; turned with the copy.
    /// None: the worker stays at its stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_spot: Option<WorkSpot>,
    /// Gathering: hitting it with a tool gives items (ore veins, trees, bushes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gather: Option<Gather>,
    /// A state that changes back after some in-game time (a depleted vein refills).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regrow: Option<Regrow>,
    /// A farm plot: seeds (items with a crop) are planted on it and grow over in-game time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plot: bool,
    /// A low prop (a barrel, a chair, a fence): when solid it stops walking but not shots or
    /// sight. Solid props that aren't low stop both (trees, statues, stalls).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub low: bool,
    /// Difficult terrain where it stands (undergrowth, rubble): moving there costs double in
    /// fights (as scenery or a placed prop's tile).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub difficult: bool,
    /// Lightly obscures where it stands (bushes, tall grass, reeds): fighters there are seen
    /// dimly and can hide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub obscures: bool,
    /// Lies flat on the ground (a rug, a mat, a puddle): drawn under everyone like scenery on
    /// the ground instead of sorted by its feet, and placed as furniture by its picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat: bool,
    /// A door: E opens it (its "open" state) and closes it again (its first state); a lock keeps
    /// it shut until its key or a lockpick opens it, and with the key closing it locks it again.
    /// Characters walking their routes open unlocked doors (and locked ones they carry the key
    /// of) and close them behind them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub door: bool,
    /// A ladder: the player climbs it (characters keep off), placed as scenery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub climb: bool,
    /// A climbable wall or rope rather than a ladder: the Athletics DC to get onto it (0 = no
    /// check). A failed check finds no hold; a hero with a climb speed needs none.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub climb_dc: u32,
    /// The SRD's object statistics: armor class, hit points, a damage threshold, forcing it open,
    /// what breaking does (`None` = it can't be broken or forced).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<crate::srd::objects::ObjectStats>,
    /// A trap on it (a needle in a chest's lock): it springs when the prop is used unless found
    /// and disarmed first (`srd::traps`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<crate::srd::traps::TrapSpec>,
    /// Placed on a grid of this many pixels (16 or 32: wall pieces); 0 = anywhere.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub snap: u16,
    /// A 3D model (a [`ModelDef`] id) shown instead of the picture: rendered from the isometric
    /// angle like the figures and turned with the placed prop. Its origin is the middle of the
    /// footprint (the hitbox) on the ground. States can name their own ([`PropState::model`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Drawn as a block this many world pixels high (walls, counters): its hitbox raised as a box
    /// with its picture on the faces, so a row of them is one wall; blocks in front of the hero
    /// are cut down to a stub ([`crate::render::iso::draw_block`]). 0 = drawn as its picture.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub block: f32,
    /// A building built from its measurements: walls around the hitbox, a roof, doors, windows
    /// and chimneys, turned by the engine into a 3D model ([`crate::building`]) drawn like
    /// [`PropDef::model`] (that one, when set, wins).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building: Option<BuildingShape>,
    /// Whether it casts a shadow from the sun and has a soft contact shadow where it stands; off
    /// for a door in its wall, a window's glow and props that are only light.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shadow: bool,
    /// Where its picture stands: pixels to the right and down from the prop's place (the
    /// middle of its hitbox's front edge). 0, 0 puts the middle of the picture's lower edge
    /// there; a picture whose foot is elsewhere (a leaning tree, room painted under a base,
    /// a sign hanging beside its post) is moved until it stands right. Pictures only: a 3D
    /// model stands on the middle of the hitbox.
    #[serde(default, skip_serializing_if = "is_origin")]
    pub picture_offset: [f32; 2],
    /// A counter (a market stall): using it talks to whoever keeps it (stands in, behind or in
    /// front of it), from its front; its own triggers run only when nobody does ("No one is
    /// here."). Props that do nothing themselves act like this anyway.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub counter: bool,
    /// A thing to use (a sign to read, a lever, a notice board): placed on a map it is an
    /// object there straight away, with a name to give and events of its own, instead of
    /// scenery that only stands there. Props with events, states, things in them, a lock or a
    /// spot to sit on are objects anyway.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interactive: bool,
    /// What it is on a map drawn in ink (the map screen and the minimap, when the UI skin has a
    /// map look): a tree, a rock, a well… or nothing. *Auto* decides from the prop: a building,
    /// a door, a wall or fence piece, something cut with an axe (a tree) or mined (a rock), a
    /// bush, furniture; anything else is left off the map.
    #[serde(default, skip_serializing_if = "MapSymbol::is_auto")]
    pub map_symbol: MapSymbol,
    /// Walked on: its top is a floor above the ground (a pier's deck, a bridge, a ramp, a stage).
    /// Whoever stands on its footprint (the hitbox) is drawn standing on that top, and so is
    /// what lies or stands there (dropped things, a barrel, a lantern). Only the drawing goes up:
    /// walking stays on the map's tiles, so the tiles under it must be walkable (over water,
    /// paint them *Walkable* in the collision layer, as the pier and bridge structures do).
    /// Nothing = an ordinary prop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk_on: Option<WalkOn>,
    /// A window: how much daylight it lets into a room on a map lit *Indoors* (0 = none, it is no
    /// window; 1 = a plain window, more for a large or clear one, less for small or coloured panes).
    /// By day the sun through it lies on the floor as the window's shape, moving with the hour and
    /// long and orange at dusk, and the room around it is lit; at night it lets in nothing. Which
    /// side is inside comes from the room it looks into (else from the way it faces). Its own
    /// light (of its states) is not used indoors.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub window: f32,
    /// Sways in the wind (a 3D model outdoors): how far its top moves to and fro, in world pixels
    /// (0 = it stands still; 2 to 4 for a tree, about 2 for reeds). The sway grows with the height
    /// above the ground, so the foot never moves; neighbours sway out of step. A state with a model
    /// of its own (a felled tree's stump) stands still, and nothing sways on a map lit *Indoors*.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub wind: f32,
}

/// A prop's top that is walked on ([`PropDef::walk_on`]): how high it is and its shape along the
/// prop's length (the way it faces).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WalkOn {
    /// How high its top is where it is highest (world pixels above the ground; 12 is about half a
    /// metre, a tile is 32). Make it the height of the model's planks.
    #[serde(default = "deck_height")]
    pub height: f32,
    /// Its shape along its length (the way the prop faces): *Flat* everywhere; a *Ramp* from the
    /// ground at its back up to its height at its front; an *Arch* from the ground at both ends up
    /// to its height in the middle; a *Sag* at its height at both ends, hanging lower in the middle.
    #[serde(default)]
    pub shape: WalkShape,
    /// How far a *Sag* hangs in its middle (world pixels below its height). Other shapes ignore it.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub dip: f32,
    /// The footstep sound on it (a sound id); empty: the ground's under it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub step: String,
}

fn deck_height() -> f32 {
    12.0
}

impl Default for WalkOn {
    fn default() -> Self {
        WalkOn { height: deck_height(), shape: WalkShape::Flat, dip: 0.0, step: String::new() }
    }
}

/// The shape of a walked-on top along its length ([`WalkOn::shape`]). New shapes go at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WalkShape {
    /// The same height everywhere (a deck, a stage).
    #[default]
    Flat,
    /// From the ground at its back up to its height at its front (onto a pier from the quay).
    Ramp,
    /// From the ground at both ends up to its height in the middle (an arched bridge).
    Arch,
    /// Its height at both ends, `dip` lower in the middle (a rope bridge between two landings).
    Sag,
}

/// What a prop is on a map drawn in ink ([`PropDef::map_symbol`]). The symbols drawn from the
/// skin's symbol picture come in its frame order ([`MapSymbol::PICTURES`]). New symbols go at
/// the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MapSymbol {
    /// Decided from the prop (see [`PropDef::map_symbol`]).
    #[default]
    Auto,
    /// Left off the map (small things: pots, candles, lamps).
    None,
    /// A broad-leaved tree: a round crown.
    Tree,
    /// A pine or fir.
    Conifer,
    /// A bush or a shrub.
    Bush,
    /// A rock, a boulder, an ore vein, a stalagmite.
    Rock,
    /// A building: its footprint outlined, the roof hatched along its ridge.
    Building,
    /// A piece of wall: a thick line along it.
    Wall,
    /// A piece of fence or hedge: a thin line with posts.
    Fence,
    /// Furniture, a chest, a counter: its outline from above.
    Furniture,
    /// A well.
    Well,
    /// A signpost or notice board.
    Sign,
    /// Something to find the way by: a statue, a shrine, a fountain.
    Landmark,
    /// A grave or tombstone.
    Grave,
    /// A tower (a watchtower, a bell tower).
    Tower,
    /// A windmill: its sails.
    Windmill,
    /// A campfire: a ring of stones.
    Campfire,
    /// A market stall.
    Stall,
    /// A cave's mouth.
    Cave,
    /// A door: a gap in the wall with its swing.
    Door,
    /// A bridge or jetty: planks across.
    Bridge,
    /// A ship's hull: its footprint drawn as a hull from above, pointed at the bow (the model's east
    /// end when it faces south, turned with it), planks along it. Set it on a ship's hull walked on;
    /// its raised decks and stairs that lie on the hull are *None*.
    Ship,
}

impl MapSymbol {
    pub const ALL: [MapSymbol; 22] = [
        MapSymbol::Auto,
        MapSymbol::None,
        MapSymbol::Tree,
        MapSymbol::Conifer,
        MapSymbol::Bush,
        MapSymbol::Rock,
        MapSymbol::Building,
        MapSymbol::Wall,
        MapSymbol::Fence,
        MapSymbol::Furniture,
        MapSymbol::Well,
        MapSymbol::Sign,
        MapSymbol::Landmark,
        MapSymbol::Grave,
        MapSymbol::Tower,
        MapSymbol::Windmill,
        MapSymbol::Campfire,
        MapSymbol::Stall,
        MapSymbol::Cave,
        MapSymbol::Door,
        MapSymbol::Bridge,
        MapSymbol::Ship,
    ];

    /// The symbols drawn as pictures, in the order of the symbol picture's frames.
    pub const PICTURES: [MapSymbol; 13] = [
        MapSymbol::Tree,
        MapSymbol::Conifer,
        MapSymbol::Bush,
        MapSymbol::Rock,
        MapSymbol::Well,
        MapSymbol::Sign,
        MapSymbol::Landmark,
        MapSymbol::Grave,
        MapSymbol::Tower,
        MapSymbol::Windmill,
        MapSymbol::Campfire,
        MapSymbol::Stall,
        MapSymbol::Cave,
    ];

    pub fn is_auto(&self) -> bool {
        *self == MapSymbol::Auto
    }

    /// Its frame in the symbol picture (counted from the first symbol's), `None` for the
    /// symbols drawn from the prop's shape (buildings, walls, fences, furniture, doors, bridges, ships).
    pub fn frame(self) -> Option<u32> {
        MapSymbol::PICTURES.iter().position(|s| *s == self).map(|k| k as u32)
    }

    /// Lower-case name (`status`, tests).
    pub fn name(self) -> &'static str {
        match self {
            MapSymbol::Auto => "auto",
            MapSymbol::None => "none",
            MapSymbol::Tree => "tree",
            MapSymbol::Conifer => "conifer",
            MapSymbol::Bush => "bush",
            MapSymbol::Rock => "rock",
            MapSymbol::Building => "building",
            MapSymbol::Wall => "wall",
            MapSymbol::Fence => "fence",
            MapSymbol::Furniture => "furniture",
            MapSymbol::Well => "well",
            MapSymbol::Sign => "sign",
            MapSymbol::Landmark => "landmark",
            MapSymbol::Grave => "grave",
            MapSymbol::Tower => "tower",
            MapSymbol::Windmill => "windmill",
            MapSymbol::Campfire => "campfire",
            MapSymbol::Stall => "stall",
            MapSymbol::Cave => "cave",
            MapSymbol::Door => "door",
            MapSymbol::Bridge => "bridge",
            MapSymbol::Ship => "ship",
        }
    }
}

/// The serde defaults (what an entry with only `id`, `name` and `texture` loads as: not solid,
/// a 24 x 16 px hitbox). The editor's "+ New" value is [`PropDef::fresh`].
impl Default for PropDef {
    fn default() -> Self {
        PropDef {
            id: String::new(),
            name: String::new(),
            texture: TextureRef::default(),
            picture: String::new(),
            solid: false,
            default_state: default_state_name(),
            states: vec![],
            hitbox: default_box(),
            triggers: vec![],
            container: None,
            lock: None,
            light: None,
            use_spot: None,
            work_spot: None,
            gather: None,
            regrow: None,
            plot: false,
            low: false,
            difficult: false,
            obscures: false,
            flat: false,
            door: false,
            climb: false,
            climb_dc: 0,
            object: None,
            trap: None,
            snap: 0,
            model: String::new(),
            block: 0.0,
            building: None,
            shadow: true,
            counter: false,
            interactive: false,
            picture_offset: [0.0, 0.0],
            map_symbol: MapSymbol::Auto,
            walk_on: None,
            window: 0.0,
            wind: 0.0,
        }
    }
}

impl PropDef {
    /// A new prop as the editor creates it: solid, a 28 x 16 px hitbox.
    pub fn fresh(id: &str) -> Self {
        PropDef { id: id.into(), name: "New prop".into(), solid: true, hitbox: [28.0, 16.0], ..Default::default() }
    }
}

/// A prop the player gathers from (`PropDef::gather`): `hits` hits with a tool of kind `tool`
/// (equipped or carried; "" = bare hands) roll `loot`, then the prop switches to `then_state`
/// (it can't be gathered in that state).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Gather {
    #[serde(default)]
    pub tool: String,
    #[serde(default = "three")]
    pub hits: u32,
    #[serde(default)]
    pub loot: Vec<LootEntry>,
    #[serde(default)]
    pub then_state: String,
}

fn three() -> u32 {
    3
}

/// A prop state that turns into another one after `hours` in-game hours (`PropDef::regrow`),
/// also while the player is on another map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Regrow {
    pub from: String,
    #[serde(default)]
    pub to: String,
    pub hours: f32,
}

/// How a character uses a piece of furniture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Pose {
    /// Chairs, benches: a short rest.
    #[default]
    Sit,
    /// Beds: sleeping skips time.
    Lie,
    /// Counters, anvils, desks: only facing it.
    Stand,
}

impl Pose {
    pub const ALL: [Pose; 3] = [Pose::Sit, Pose::Lie, Pose::Stand];
    pub fn label(self) -> &'static str {
        match self {
            Pose::Sit => "Sit",
            Pose::Lie => "Lie (bed)",
            Pose::Stand => "Stand",
        }
    }
}

/// The spot of a piece of furniture: where the user's feet go (relative to the prop's feet,
/// pixels) and how they are posed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UseSpot {
    #[serde(default)]
    pub pose: Pose,
    #[serde(default)]
    pub offset: [f32; 2],
    /// The way the user looks (chairs: any of the four). In a bed: the side the head is on
    /// (Up = at the top, an upright bed; Left / Right = a sideways bed; Down = at the bottom).
    #[serde(default)]
    pub facing: crate::entity::Facing,
    /// Beds: the sleeper takes a long rest: 8 hours pass from lying down, and they wake with
    /// all a long rest gives (hit points, hit dice, spell slots, a level of exhaustion less).
    /// Off: they sleep until *Sleep until*.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub long_rest: bool,
    /// Beds without *Long rest*: the hour sleeping lasts until.
    #[serde(default = "default_wake")]
    pub sleep_until: f32,
    /// Drawn over the user while it is used (a bed's blanket); empty sheet = nothing.
    #[serde(default)]
    pub cover: TextureRef,
    /// The furniture can only be used when these hold (a paid inn room)...
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<crate::events::Condition>,
    /// ...else this is shown ("" = "You can't use that now.").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub refuse_text: String,
}

/// Where a character working at a prop stands (`PropDef::work_spot`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WorkSpot {
    /// The worker's feet from the prop's feet (world pixels, x right, y down), for the prop
    /// facing down.
    #[serde(default)]
    pub offset: [f32; 2],
    /// The way the worker faces (toward the prop).
    #[serde(default)]
    pub facing: crate::entity::Facing,
}

fn default_wake() -> f32 {
    7.0
}

impl Default for UseSpot {
    fn default() -> Self {
        UseSpot { pose: Pose::Sit, offset: [0.0, 0.0], facing: Default::default(), long_rest: true, sleep_until: default_wake(), cover: TextureRef::default(), conditions: Vec::new(), refuse_text: String::new() }
    }
}

/// A named look of a prop: its model or texture and whether it blocks movement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PropState {
    pub name: String,
    /// The picture drawn on the map in this state, for a state without a 3D model (none for a
    /// state drawn as a model: [`PropState::model`], or the prop's).
    #[serde(default, skip_serializing_if = "TextureRef::is_empty")]
    pub texture: TextureRef,
    #[serde(default)]
    pub solid: bool,
    /// Light in this state (e.g. "lit"; none for "off").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// The state's own 3D model ([`PropDef::model`]; "" = the prop's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Shown by the clock: from the first hour to the second (in-game hours, 0 to 24; 20 to 6
    /// runs over midnight). Every placed copy and every piece of scenery of the prop shows this
    /// state while the clock is in these hours, and its first state when no state's hours hold
    /// the clock (a window's glass by day, at dusk, at night; a shop's shutters closed at
    /// night). A state set by an event or a script (*Set prop state*, `set_state`) wins over
    /// the hours until the prop is set back to its first state; so does a state chosen for
    /// scenery in the map's Inspector. Empty: the state is only set by events and scripts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<[f32; 2]>,
}

/// Whether in-game hour `h` (0 to 24) lies in `[from, to)`, which may run over midnight
/// (20 to 6). A range whose ends are equal holds no hour.
pub fn in_hours(h: f32, [from, to]: [f32; 2]) -> bool {
    let (h, from, to) = (h.rem_euclid(24.0), from.rem_euclid(24.0), to.rem_euclid(24.0));
    if from <= to {
        from <= h && h < to
    } else {
        h >= from || h < to
    }
}

pub fn default_state_name() -> String {
    "default".into()
}

impl PropDef {
    /// Light of state `i` (0 = default state).
    pub fn state_light(&self, i: usize) -> Option<&LightSpec> {
        if i == 0 {
            self.light.as_ref()
        } else {
            self.states.get(i - 1).and_then(|s| s.light.as_ref())
        }
    }

    /// All state names, the default state first.
    pub fn state_names(&self) -> Vec<String> {
        std::iter::once(self.default_state.clone()).chain(self.states.iter().map(|s| s.name.clone())).collect()
    }
    /// Index of a state (0 = default; "" also means the default state).
    pub fn state_index(&self, name: &str) -> Option<usize> {
        if name.is_empty() || name == self.default_state {
            return Some(0);
        }
        self.states.iter().position(|s| s.name == name).map(|i| i + 1)
    }
    pub fn state_name(&self, index: usize) -> &str {
        if index == 0 { &self.default_state } else { self.states.get(index - 1).map_or("", |s| s.name.as_str()) }
    }

    /// Whether some of its states are shown by the clock ([`PropState::hours`]).
    pub fn has_hours(&self) -> bool {
        self.states.iter().any(|s| s.hours.is_some())
    }

    /// The state (an index, 0 = the first) the clock shows at `hour`: the first whose hours
    /// hold it, else the first state.
    pub fn state_at_hour(&self, hour: f32) -> usize {
        self.states.iter().position(|s| s.hours.is_some_and(|r| in_hours(hour, r))).map_or(0, |i| i + 1)
    }

    /// The state a copy shows whose own state is `chosen` (set by an event, a script or the
    /// map's Inspector), at `hour` (`None`: no clock, the editor without its hour): a state
    /// other than the first wins, else the clock decides ([`PropState::hours`]).
    pub fn shown_state(&self, chosen: usize, hour: Option<f32>) -> usize {
        match hour {
            Some(h) if chosen == 0 && self.has_hours() => self.state_at_hour(h),
            _ => chosen,
        }
    }
    /// The 3D model of state `index` ("" = none: the picture is drawn).
    pub fn model_at(&self, index: usize) -> std::borrow::Cow<'_, str> {
        match index.checked_sub(1).and_then(|i| self.states.get(i)).filter(|s| !s.model.is_empty()) {
            Some(s) => std::borrow::Cow::Borrowed(&s.model),
            None if self.model.is_empty() && self.building.is_some() => std::borrow::Cow::Owned(crate::building::model_id(&self.id)),
            None => std::borrow::Cow::Borrowed(&self.model),
        }
    }

    /// What it is on a map drawn in ink: [`PropDef::map_symbol`], or for *Auto* what the prop
    /// says of itself: a building (a round one a tower; a round room nothing: its floor is the
    /// map's ground); a door; a block that isn't low (a wall piece); a thin, low,
    /// solid piece placed on the grid (a fence piece); something gathered with an axe (a tree) or
    /// a pickaxe (a rock); something that hides who stands in it (a bush); furniture, a counter,
    /// a container, a farm plot or a low block (a counter); else nothing.
    pub fn map_symbol(&self) -> MapSymbol {
        if self.map_symbol != MapSymbol::Auto {
            return self.map_symbol;
        }
        let tool = self.gather.as_ref().map(|g| g.tool.to_ascii_lowercase());
        let [w, h] = self.hitbox;
        let thin = w.min(h) <= 8.0 && w.max(h) >= 2.0 * w.min(h);
        if let Some(b) = &self.building {
            match (b.round, b.is_room()) {
                (_, true) => MapSymbol::None,
                (true, false) => MapSymbol::Tower,
                _ => MapSymbol::Building,
            }
        } else if self.door {
            MapSymbol::Door
        } else if self.block > 0.0 && !self.low {
            MapSymbol::Wall
        } else if self.snap > 0 && self.low && self.solid && thin {
            MapSymbol::Fence
        } else if tool.as_deref() == Some("axe") {
            MapSymbol::Tree
        } else if tool.as_deref() == Some("pickaxe") {
            MapSymbol::Rock
        } else if self.obscures {
            MapSymbol::Bush
        } else if self.use_spot.is_some() || self.counter || self.container.is_some() || self.plot || self.block > 0.0 {
            MapSymbol::Furniture
        } else {
            MapSymbol::None
        }
    }

    /// Whether placed copies turn in quarters (a model, a building, a block): their facing then
    /// turns the model and the hitbox. Others only mirror.
    pub fn turns(&self) -> bool {
        !self.model.is_empty() || self.building.is_some() || self.block > 0.0 || self.states.iter().any(|s| !s.model.is_empty())
    }

    /// Whether placed copies also turn by any angle between the quarters (0.42: a shelf set a
    /// little askew, a table turned to the room): a prop that turns ([`PropDef::turns`]) and
    /// belongs to no grid. What keeps the quarters: buildings and blocks (walls, counters), doors
    /// and windows, pieces on a grid of their own (wall pieces, wall-hung things), whatever has a
    /// spot a character walks to, sits or lies on or works at (chairs, beds, workstations), what
    /// is walked on (piers, bridges), counters, ladders and farm plots.
    pub fn turns_freely(&self) -> bool {
        self.turns() && !self.keeps_grid()
    }

    /// Whether placed copies keep to the tiles and the quarter turns ([`PropDef::turns_freely`]
    /// says what does): the editor puts them on the tile grid unless told otherwise, and an angle
    /// between the quarters doesn't turn them.
    pub fn keeps_grid(&self) -> bool {
        self.building.is_some()
            || self.block > 0.0
            || self.door
            || self.window > 0.0
            || self.snap > 0
            || self.use_spot.is_some()
            || self.work_spot.is_some()
            || self.walk_on.is_some()
            || self.counter
            || self.climb
            || self.plot
    }

    /// How high above the ground the prop's underside is (world pixels): a roof alone (a
    /// building without walls) rests on walls of its *height*; everything else stands on
    /// the ground (0). What is raised is drawn after what stands under it.
    pub fn raised_by(&self) -> f32 {
        self.building.as_ref().filter(|b| !b.walls).map_or(0.0, |b| b.height.max(0.0))
    }

    /// The hitbox of a copy facing `f`: width and depth swapped when it is turned a quarter.
    pub fn hitbox_facing(&self, f: crate::entity::Facing) -> [f32; 2] {
        use crate::entity::Facing;
        match f {
            Facing::Left | Facing::Right if self.turns() => [self.hitbox[1], self.hitbox[0]],
            _ => self.hitbox,
        }
    }

    /// Where a copy facing `f` is used: its use spot's offset from the copy's feet and the way its
    /// user looks, turned with the copy when it turns ([`PropDef::turns`]: a bed turned a quarter
    /// is lain on along it, a turned chair sat on facing its new way). The spot turns about the
    /// hitbox's middle, as the model does. None without a use spot.
    pub fn use_spot_facing(&self, f: crate::entity::Facing) -> Option<([f32; 2], crate::entity::Facing)> {
        let spot = self.use_spot.as_ref()?;
        Some(self.spot_facing((spot.offset, spot.facing), f))
    }

    /// Where a character working at a copy facing `f` stands from its feet and the way it faces
    /// ([`PropDef::work_spot`], turned as [`PropDef::use_spot_facing`]). None without a work spot.
    pub fn work_spot_facing(&self, f: crate::entity::Facing) -> Option<([f32; 2], crate::entity::Facing)> {
        let spot = self.work_spot.as_ref()?;
        Some(self.spot_facing((spot.offset, spot.facing), f))
    }

    /// A spot (offset from the feet, facing) of the prop facing down, turned for a copy facing `f`.
    fn spot_facing(&self, (offset, facing): ([f32; 2], crate::entity::Facing), f: crate::entity::Facing) -> ([f32; 2], crate::entity::Facing) {
        use crate::entity::Facing;
        if !self.turns() || f == Facing::Down {
            return (offset, facing);
        }
        // (The models' yaw of a facing, `render::model::facing_yaw`, in exact quarters: sin, cos.)
        let (s, c) = match f {
            Facing::Right => (1.0, 0.0),
            Facing::Up => (0.0, -1.0),
            Facing::Left => (-1.0, 0.0),
            Facing::Down => (0.0, 1.0),
        };
        let turn = |x: f32, y: f32| (x * c + y * s, -x * s + y * c);
        let (x, y) = turn(offset[0], offset[1] + self.hitbox[1] / 2.0);
        let (dx, dy) = facing.dir();
        let (dx, dy) = turn(dx, dy);
        ([x, y - self.hitbox_facing(f)[1] / 2.0], Facing::from_vec(dx, dy).unwrap_or(facing))
    }

    /// Where the picture stands for a prop at `feet` ([`PropDef::picture_offset`]; mirrored
    /// with the picture when `flip`).
    pub fn picture_feet(&self, feet: [f32; 2], flip: bool) -> [f32; 2] {
        let [x, y] = self.picture_offset;
        [feet[0] + if flip { -x } else { x }, feet[1] + y]
    }

    pub fn state_look(&self, index: usize) -> (&TextureRef, bool) {
        match index.checked_sub(1).and_then(|i| self.states.get(i)) {
            Some(s) => (&s.texture, s.solid),
            None => (&self.texture, self.solid),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_with_a_model_turn() {
        use crate::entity::Facing;
        let mut p = PropDef { hitbox: [64.0, 30.0], ..PropDef::fresh("cart") };
        assert!(!p.turns());
        assert_eq!(p.hitbox_facing(Facing::Left), [64.0, 30.0]);
        p.model = "cart_3d".into();
        assert!(p.turns() && p.model_at(0) == "cart_3d");
        assert_eq!((p.hitbox_facing(Facing::Left), p.hitbox_facing(Facing::Up)), ([30.0, 64.0], [64.0, 30.0]));
        p.states.push(PropState { name: "broken".into(), texture: TextureRef::new("s", 1), solid: false, light: None, model: "cart_broken".into(), hours: None });
        assert_eq!((p.model_at(1).as_ref(), p.model_at(5).as_ref()), ("cart_broken", "cart_3d"));
    }

    /// A bed turned a quarter is lain on turned with it: the spot turns about the hitbox's
    /// middle as the model does, the head's side turns too. One that only mirrors keeps its spot.
    #[test]
    fn a_turned_bed_turns_its_use_spot() {
        use crate::entity::Facing;
        // A bed 32 wide and 64 deep; the sleeper's feet 8 px above the foot end, head Up.
        let spot = UseSpot { pose: Pose::Lie, offset: [0.0, -8.0], facing: Facing::Up, ..Default::default() };
        let mut bed = PropDef { hitbox: [32.0, 64.0], use_spot: Some(spot), ..PropDef::fresh("bed") };
        assert_eq!(bed.use_spot_facing(Facing::Right), Some(([0.0, -8.0], Facing::Up)), "a picture only mirrors");
        bed.model = "bed_3d".into();
        assert_eq!(bed.use_spot_facing(Facing::Down), Some(([0.0, -8.0], Facing::Up)));
        // (Its middle 32 px above the feet unturned, 16 turned a quarter: 24 px from the middle,
        // towards the foot end.)
        assert_eq!(bed.use_spot_facing(Facing::Right), Some(([24.0, -16.0], Facing::Left)));
        assert_eq!(bed.use_spot_facing(Facing::Left), Some(([-24.0, -16.0], Facing::Right)));
        assert_eq!(bed.use_spot_facing(Facing::Up), Some(([0.0, -56.0], Facing::Down)));
        // A chair facing Down, turned to face Left.
        let chair = PropDef { hitbox: [24.0, 24.0], model: "chair_3d".into(), use_spot: Some(UseSpot { offset: [0.0, -4.0], ..Default::default() }), ..PropDef::fresh("chair") };
        assert_eq!(chair.use_spot_facing(Facing::Left).map(|s| s.1), Some(Facing::Left));
        assert_eq!(PropDef::fresh("rock").use_spot_facing(Facing::Left), None);
    }

    #[test]
    fn states_by_the_hour() {
        let state = |name: &str, hours: Option<[f32; 2]>| PropState { name: name.into(), texture: TextureRef::new("s", 1), solid: false, light: None, model: String::new(), hours };
        // A window: its first state by day, dusk from 18 to 21, night from 21 over midnight to 6.
        let window = PropDef { states: vec![state("dusk", Some([18.0, 21.0])), state("night", Some([21.0, 6.0]))], ..PropDef::fresh("w") };
        assert!(window.has_hours());
        let at = |h: f32| window.state_name(window.state_at_hour(h)).to_string();
        assert_eq!([at(12.0), at(18.0), at(20.99), at(21.0), at(23.5), at(0.0), at(2.0), at(5.99), at(6.0)], ["default", "dusk", "dusk", "night", "night", "night", "night", "night", "default"]);
        assert_eq!(at(26.0), "night", "hours past 24 are the next day's");
        // What an event or a script chose wins; the first state lets the clock decide; no clock
        // (the editor without its hour) shows what was chosen.
        assert_eq!((window.shown_state(0, Some(2.0)), window.shown_state(1, Some(2.0)), window.shown_state(0, Some(12.0)), window.shown_state(0, None)), (2, 1, 0, 0));
        // Without hours: as before, whatever the clock.
        let lamp = PropDef { states: vec![state("lit", None)], ..PropDef::fresh("l") };
        assert!(!lamp.has_hours());
        assert_eq!((lamp.shown_state(0, Some(2.0)), lamp.shown_state(1, Some(2.0))), (0, 1));
        // Equal ends hold no hour; a range may run up to 24.
        assert!(!in_hours(5.0, [5.0, 5.0]) && in_hours(23.0, [20.0, 24.0]) && !in_hours(0.0, [20.0, 24.0]));
        // Older files load, and a state without hours writes none.
        let old: PropState = ron::from_str(r#"(name: "lit", texture: (texture: "s", frame: 1))"#).unwrap();
        assert_eq!(old.hours, None);
        assert!(!ron::to_string(&old).unwrap().contains("hours"));
        let new: PropState = ron::from_str(r#"(name: "night", texture: (texture: "s", frame: 1), hours: Some((21.0, 6.0)))"#).unwrap();
        assert_eq!(new.hours, Some([21.0, 6.0]));
    }

    #[test]
    fn relockable_locks() {
        // A lock that doesn't say it relocks can't be relocked.
        let old: LockSpec = ron::from_str(r#"(key: "key", on_unlock: ToState(state: "open"))"#).unwrap();
        assert!(old.consume_key && !old.relock && !old.can_relock());
        let gate = LockSpec { relock: true, ..old.clone() };
        assert!(gate.can_relock());
        // Props that disappear when unlocked can't come back.
        assert!(!LockSpec { on_unlock: OnUnlock::Disappear, ..gate }.can_relock());
    }

    #[test]
    fn prop_states() {
        // A gate with a closed and an open state, its lock switching it to the open one.
        let gate: PropDef = ron::from_str(
            r#"(id: "gate", name: "Gate", texture: (texture: "props", frame: 3), solid: true, default_state: "closed",
                states: [(name: "open", texture: (texture: "props", frame: 15), solid: false)],
                lock: Some((key: "key", on_unlock: ToState(state: "open"))))"#,
        )
        .unwrap();
        assert_eq!(gate.state_names(), vec!["closed", "open"]);
        assert_eq!(gate.lock.as_ref().unwrap().on_unlock, OnUnlock::ToState { state: "open".into() });
        let (look, solid) = gate.state_look(1);
        assert_eq!((look.frame, solid), (15, false));
        assert!(gate.state_look(0).1);
        assert_eq!(gate.state_index(""), Some(0));
    }
}

#[cfg(test)]
mod furniture_tests {
    use super::*;

    #[test]
    fn use_spots_in_ron() {
        // Props from before furniture have none; a minimal spot gets the defaults.
        let p: PropDef = ron::from_str("(id: \"bed\", name: \"Bed\", texture: (texture: \"props\", frame: 0))").unwrap();
        assert!(p.use_spot.is_none());
        let s: UseSpot = ron::from_str("(pose: Lie)").unwrap();
        assert_eq!((s.pose, s.sleep_until, s.cover.texture.as_str()), (Pose::Lie, 7.0, ""));
        assert!(!ron::to_string(&p).unwrap().contains("use_spot"));
        // A bed of before 0.40 (only its hour) is a long rest; the switch is written only when off.
        let old: UseSpot = ron::from_str("(pose: Lie, sleep_until: 7.0)").unwrap();
        assert!(old.long_rest && UseSpot::default().long_rest);
        assert!(!ron::to_string(&old).unwrap().contains("long_rest"));
        let until = UseSpot { long_rest: false, ..old };
        let back: UseSpot = ron::from_str(&ron::to_string(&until).unwrap()).unwrap();
        assert!(!back.long_rest && ron::to_string(&until).unwrap().contains("long_rest:false"));
    }
}

#[cfg(test)]
mod gather_tests {
    use super::*;

    #[test]
    fn gathering_props_in_ron() {
        let old: PropDef = ron::from_str(r#"(id: "rock", name: "Rock", texture: (texture: "props", frame: 0))"#).unwrap();
        assert!(old.gather.is_none() && old.regrow.is_none());
        let p: PropDef = ron::from_str(r#"(id: "vein", name: "Vein", texture: (texture: "props", frame: 0), gather: Some((tool: "pickaxe", loot: [(item: "ore", chance: 100.0)], then_state: "mined out")), regrow: Some((from: "mined out", hours: 72.0)))"#).unwrap();
        let g = p.gather.unwrap();
        assert_eq!((g.hits, g.tool.as_str(), g.then_state.as_str()), (3, "pickaxe", "mined out"));
        assert_eq!(p.regrow.unwrap().to, "", "\"\" = back to the default state");
    }
}
