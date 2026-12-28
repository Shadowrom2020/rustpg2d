//! All definitions of a project ([`Database`]): its lists, looked up by id and by kind ([`Def`], [`with_def_kind!`](crate::with_def_kind)), and the
//! structures ([`StructureDef`]).

use super::*;

/// All definitions of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Database {
    pub textures: Vec<TextureDef>,
    pub items: Vec<ItemDef>,
    pub props: Vec<PropDef>,
    pub characters: Vec<CharacterDef>,
    pub sounds: Vec<SoundDef>,
    pub quests: Vec<crate::quest::QuestDef>,
    /// Multi-tile assets for the editor (houses, walls, rooms…); the game doesn't use them.
    pub structures: Vec<StructureDef>,
    /// Spells (`ProjectConfig::skills.magic` switches magic on).
    pub spells: Vec<crate::skills::SpellDef>,
    /// Crafting recipes.
    pub recipes: Vec<crate::crafting::RecipeDef>,
    /// Achievements (the game's; unlocks are the player's, see `achievements::Progress`).
    pub achievements: Vec<crate::achievements::AchievementDef>,
    /// Races (humans, goblins, elves…; the player picks one in the creator).
    pub races: Vec<crate::races::RaceDef>,
    /// 3D character models.
    pub models: Vec<ModelDef>,
    /// Ground materials (the painted ground of maps).
    pub materials: Vec<crate::ground::MaterialDef>,
    /// Scatter sets (the editor's scatter brush: forests, flowers).
    pub scatter: Vec<crate::decor::ScatterDef>,
    /// Fonts (`ProjectConfig::fonts` picks which the game uses).
    pub fonts: Vec<crate::fonts::FontDef>,
    /// UI skins (`ProjectConfig::skin` picks the one the game uses).
    pub skins: Vec<crate::skin::SkinDef>,
    /// Common events: named action lists (*Call common event*, parallel / autorun ones).
    pub common_events: Vec<crate::common_events::CommonEventDef>,
    /// Backgrounds the character creator offers (the SRD's Acolyte, a project's own).
    pub backgrounds: Vec<crate::backgrounds::BackgroundDef>,
    /// Classes (the SRD's twelve, a project's own): the hero's and party members'.
    pub classes: Vec<crate::classes::ClassDef>,
    /// Diseases (the SRD's Cackle Fever, Sewer Plague, Sight Rot; a monster's own).
    pub diseases: Vec<crate::diseases::DiseaseDef>,
    /// Cut-scenes as timelines (*Play cutscene* plays one by its id).
    pub cutscenes: Vec<crate::cutscenes::CutsceneDef>,
    /// Animations (spells, attacks, class actions, items, *Play effect*).
    pub animations: Vec<crate::animations::AnimationDef>,
    /// Visual scripts: script functions made of nodes (the editor's *Nodes* tab).
    pub visual_scripts: Vec<crate::visual::VisualScript>,
    /// World maps: places and the routes between them (the travel screen).
    pub world_maps: Vec<crate::worldmaps::WorldMapDef>,
    /// Mounts and vehicles for journeys on world maps.
    pub vehicles: Vec<crate::vehicles::VehicleDef>,
    /// Feats (the SRD 5.2.1's origin, general, fighting style feats and epic boons).
    pub feats: Vec<crate::feats::FeatDef>,
    /// Gods the heroes may worship (0.42; the engine's own: the SRD 5.2.1 has none).
    pub gods: Vec<crate::gods::GodDef>,
    /// Styles of buildings: how a kind of house is made (0.46).
    pub building_styles: Vec<BuildingStyleDef>,
    /// Id → position caches of the hot lists ([`Database::reindex`]); never wrong, see [`DefIndex`].
    #[doc(hidden)]
    pub index: DefIndex,
}

/// A multi-tile asset ("structure"): painted ground, decorations, collision overrides and
/// entities that the editor places on a map in one click (a house, a wall segment, a room…).
/// Placing it writes ordinary ground, decorations and entities, so the game never needs it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StructureDef {
    pub id: String,
    pub name: String,
    /// Group in the editor's palette ("Buildings", "Walls", "Rooms", "Nature", …).
    #[serde(default)]
    pub category: String,
    /// Size in tiles.
    pub w: u32,
    pub h: u32,
    /// Collision override per tile (`CollisionOverride` as a byte; 0 = keep the map's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collision: Vec<u8>,
    /// Entities placed with it (doors, chests, signs…); positions are relative to the
    /// structure's top-left corner (uids are assigned when placing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<crate::entity::EntityInstance>,
    /// Material ids of the painted ground; a `ground` cell holds its slot here plus one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<String>,
    /// Ground cells (`ground::CELLS` per tile each way, row by row): 0 = keep the map's,
    /// `StructureDef::CLEAR_GROUND` = no ground, else a `materials` slot plus one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ground: Vec<u8>,
    /// Prop ids of the decorations; `Decor::def` indexes into this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor_defs: Vec<String>,
    /// Decorations, feet positions relative to the structure's top-left corner (pixels).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor: Vec<crate::decor::Decor>,
    /// Per tile: 1 = placing removes the map's decorations standing there (row by row).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<u8>,
}

/// Id → position caches of the lists the game looks up per entity per frame (items, props,
/// characters, sheets). A hit is verified (`list[i].id == id`) and a miss or a stale
/// entry falls back to the linear search, so a list edited in place (the editor's forms, the
/// agent server) only makes lookups slower until [`Database::reindex`] runs, never wrong.
#[derive(Clone, Default)]
pub struct DefIndex {
    textures: std::collections::HashMap<String, usize>,
    items: std::collections::HashMap<String, usize>,
    props: std::collections::HashMap<String, usize>,
    characters: std::collections::HashMap<String, usize>,
}

/// A cache is not content: two databases with the same definitions are equal.
impl PartialEq for DefIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for DefIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DefIndex({} ids)", self.textures.len() + self.items.len() + self.props.len() + self.characters.len())
    }
}

impl Database {
    /// Rebuilds the id caches after the lists changed (loading, translating, the editor's forms,
    /// the agent server). Lookups stay correct without it; this keeps them fast.
    pub fn reindex(&mut self) {
        fn build<T: Def>(list: &[T]) -> std::collections::HashMap<String, usize> {
            let mut m = std::collections::HashMap::with_capacity(list.len());
            for (i, d) in list.iter().enumerate() {
                m.entry(d.id().to_string()).or_insert(i); // the first of a duplicated id, like `find`
            }
            m
        }
        self.index = DefIndex { textures: build(&self.textures), items: build(&self.items), props: build(&self.props), characters: build(&self.characters) };
    }

    fn lookup<'a, T: Def>(list: &'a [T], index: &std::collections::HashMap<String, usize>, id: &str) -> Option<&'a T> {
        if let Some(d) = index.get(id).and_then(|&i| list.get(i)) {
            if d.id() == id {
                return Some(d);
            }
        }
        list.iter().find(|d| d.id() == id)
    }

    pub fn texture(&self, id: &str) -> Option<&TextureDef> {
        Self::lookup(&self.textures, &self.index.textures, id)
    }
    /// Item id -> tool kind of every tool item (`ItemDef::tool`).
    pub fn tool_kinds(&self) -> crate::crafting::ToolKinds {
        self.items.iter().filter(|d| !d.tool.is_empty()).map(|d| (d.id.clone(), d.tool.clone())).collect()
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        Self::lookup(&self.items, &self.index.items, id)
    }

    /// The kind of ammunition an item is: its SRD index (`arrow`: plain and +1 arrows alike), else
    /// its id. A ranged weapon shoots every ammunition of its `Ranged::ammo`'s kind.
    pub fn ammo_kind<'a>(&'a self, id: &'a str) -> &'a str {
        self.item(id).map(|d| d.srd.as_str()).filter(|s| !s.is_empty()).unwrap_or(id)
    }

    /// Whether `item` is ammunition `weapon_ammo` (a weapon's `Ranged::ammo`) stands for.
    pub fn ammo_fits(&self, item: &str, weapon_ammo: &str) -> bool {
        !weapon_ammo.is_empty() && (item == weapon_ammo || self.ammo_kind(item) == self.ammo_kind(weapon_ammo))
    }

    /// Whether an item is ammunition: one of the SRD's, or of a kind a ranged weapon shoots.
    pub fn is_ammunition(&self, id: &str) -> bool {
        let Some(d) = self.item(id) else { return false };
        if d.weapon.is_some() || d.armor.is_some() {
            return false;
        }
        crate::srd::equipment::AMMUNITION.contains(&d.srd.as_str())
            || self.items.iter().filter_map(|w| w.weapon.as_ref()?.ranged.as_ref()).any(|r| self.ammo_fits(id, &r.ammo))
    }

    /// The equipment slot an item goes into: [`ItemDef::equip_slot`], or the ammunition slot.
    pub fn slot_of(&self, id: &str) -> Option<EquipSlot> {
        let d = self.item(id)?;
        d.equip_slot().or_else(|| self.is_ammunition(id).then_some(EquipSlot::Ammo))
    }
    pub fn prop(&self, id: &str) -> Option<&PropDef> {
        Self::lookup(&self.props, &self.index.props, id)
    }
    pub fn character(&self, id: &str) -> Option<&CharacterDef> {
        Self::lookup(&self.characters, &self.index.characters, id)
    }
    pub fn quest(&self, id: &str) -> Option<&crate::quest::QuestDef> {
        self.quests.iter().find(|d| d.id == id)
    }
    pub fn sound(&self, id: &str) -> Option<&SoundDef> {
        self.sounds.iter().find(|d| d.id == id)
    }
    pub fn structure(&self, id: &str) -> Option<&StructureDef> {
        self.structures.iter().find(|d| d.id == id)
    }
    pub fn spell(&self, id: &str) -> Option<&crate::skills::SpellDef> {
        self.spells.iter().find(|d| d.id == id)
    }
    pub fn scatter_set(&self, id: &str) -> Option<&crate::decor::ScatterDef> {
        self.scatter.iter().find(|d| d.id == id)
    }
    pub fn font(&self, id: &str) -> Option<&crate::fonts::FontDef> {
        self.fonts.iter().find(|d| d.id == id)
    }
    pub fn skin(&self, id: &str) -> Option<&crate::skin::SkinDef> {
        self.skins.iter().find(|d| d.id == id)
    }
    pub fn common_event(&self, id: &str) -> Option<&crate::common_events::CommonEventDef> {
        self.common_events.iter().find(|d| d.id == id)
    }
    pub fn cutscene(&self, id: &str) -> Option<&crate::cutscenes::CutsceneDef> {
        self.cutscenes.iter().find(|d| d.id == id)
    }
    pub fn animation(&self, id: &str) -> Option<&crate::animations::AnimationDef> {
        if id.is_empty() {
            return None;
        }
        self.animations.iter().find(|d| d.id == id)
    }

    pub fn material(&self, id: &str) -> Option<&crate::ground::MaterialDef> {
        self.materials.iter().find(|d| d.id == id)
    }

    pub fn achievement(&self, id: &str) -> Option<&crate::achievements::AchievementDef> {
        self.achievements.iter().find(|d| d.id == id)
    }
    pub fn recipe(&self, id: &str) -> Option<&crate::crafting::RecipeDef> {
        self.recipes.iter().find(|d| d.id == id)
    }

    pub fn race(&self, id: &str) -> Option<&crate::races::RaceDef> {
        self.races.iter().find(|d| d.id == id)
    }

    /// A race with its parent race folded in (a subrace's whole SRD data, [`RaceDef::merged`]).
    pub fn race_full(&self, id: &str) -> Option<crate::races::RaceDef> {
        let r = self.race(id)?;
        Some(r.merged(self.race(&r.parent)))
    }

    pub fn background(&self, id: &str) -> Option<&crate::backgrounds::BackgroundDef> {
        self.backgrounds.iter().find(|d| d.id == id)
    }

    pub fn class(&self, id: &str) -> Option<&crate::classes::ClassDef> {
        self.classes.iter().find(|d| d.id == id)
    }

    pub fn disease(&self, id: &str) -> Option<&crate::diseases::DiseaseDef> {
        self.diseases.iter().find(|d| d.id == id)
    }

    pub fn world_map(&self, id: &str) -> Option<&crate::worldmaps::WorldMapDef> {
        self.world_maps.iter().find(|d| d.id == id)
    }

    pub fn vehicle(&self, id: &str) -> Option<&crate::vehicles::VehicleDef> {
        self.vehicles.iter().find(|d| d.id == id)
    }

    pub fn feat(&self, id: &str) -> Option<&crate::feats::FeatDef> {
        self.feats.iter().find(|d| d.id == id)
    }

    pub fn god(&self, id: &str) -> Option<&crate::gods::GodDef> {
        self.gods.iter().find(|d| d.id == id)
    }

    pub fn building_style(&self, id: &str) -> Option<&BuildingStyleDef> {
        self.building_styles.iter().find(|d| d.id == id)
    }

    pub fn model(&self, id: &str) -> Option<&ModelDef> {
        self.models.iter().find(|d| d.id == id)
    }

    /// A character definition's faction: its own, else its race's ("" = none).
    pub fn faction_of(&self, character: &str) -> String {
        let Some(c) = self.character(character) else { return String::new() };
        if !c.faction.is_empty() {
            return c.faction.clone();
        }
        self.race(&c.race).map(|r| r.faction.clone()).unwrap_or_default()
    }

    /// A character's sex: its own, else by its look (a race's female body or a model marked female: female).
    pub fn character_sex(&self, c: &CharacterDef) -> crate::state::Sex {
        if let Some(s) = c.sex {
            return s;
        }
        let body = c.appearance.model.as_str();
        let female = !body.is_empty() && (self.races.iter().any(|r| r.bodies_female.iter().any(|b| b == body)) || self.models.iter().any(|m| m.id == body && m.female));
        if female { crate::state::Sex::Female } else { crate::state::Sex::Male }
    }

    /// The race whose bodies include `body` (the first one).
    pub fn race_of_body(&self, body: &str) -> Option<&crate::races::RaceDef> {
        (!body.is_empty()).then(|| self.races.iter().find(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| b == body))).flatten()
    }

    /// Size of characters with this body (its race's; 1 without one).
    pub fn body_size(&self, body: &str) -> f32 {
        self.race_of_body(body).map_or(1.0, |r| r.size.clamp(0.25, 4.0))
    }
    /// Recipes of a crafting station, in definition order.
    pub fn recipes_at<'a>(&'a self, station: &'a str) -> impl Iterator<Item = &'a crate::crafting::RecipeDef> + 'a {
        self.recipes.iter().filter(move |r| r.station == station)
    }

    /// Ids of all definitions of a kind (for editor dropdowns).
    pub fn ids(&self, kind: EntityKind) -> Vec<String> {
        match kind {
            EntityKind::Prop => self.props.iter().map(|d| d.id.clone()).collect(),
            EntityKind::Character => self.characters.iter().map(|d| d.id.clone()).collect(),
            EntityKind::Item => self.items.iter().map(|d| d.id.clone()).collect(),
        }
    }

    /// Triggers defined on the definition behind an entity.
    /// Max stack sizes of all items (installed into inventories).
    pub fn stack_limits(&self) -> std::sync::Arc<std::collections::HashMap<String, u32>> {
        std::sync::Arc::new(self.items.iter().map(|d| (d.id.clone(), d.max_stack.max(1))).collect())
    }

    /// The container of a placed entity: its own override, else the prop definition's.
    pub fn container_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a ContainerSpec> {
        if e.kind != EntityKind::Prop {
            return None;
        }
        e.container.as_ref().or_else(|| self.prop(&e.def).and_then(|d| d.container.as_ref()))
    }

    /// The merchant spec of a placed character (instance override or its definition's).
    pub fn shop_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a ShopSpec> {
        if e.kind != EntityKind::Character {
            return None;
        }
        e.shop.as_ref().or_else(|| self.character(&e.def).and_then(|d| d.shop.as_ref()))
    }

    /// The lock of a placed entity: its own override, else the prop definition's.
    pub fn lock_of<'a>(&'a self, e: &'a crate::entity::EntityInstance) -> Option<&'a LockSpec> {
        if e.kind != EntityKind::Prop {
            return None;
        }
        e.lock.as_ref().or_else(|| self.prop(&e.def).and_then(|d| d.lock.as_ref()))
    }

    pub fn def_triggers(&self, kind: EntityKind, id: &str) -> &[Trigger] {
        match kind {
            EntityKind::Prop => self.prop(id).map(|d| &d.triggers[..]),
            EntityKind::Character => self.character(id).map(|d| &d.triggers[..]),
            EntityKind::Item => None,
        }
        .unwrap_or(&[])
    }
}

/// What every definition list shares: an id and its list in the [`Database`]. [`with_def_kind!`]
/// picks the type of a [`RefKind`](crate::refactor::RefKind) at run time, so one generic function
/// serves all twelve lists (the library, the agent server, renames).
pub trait Def: Clone + PartialEq + std::fmt::Debug + Serialize + serde::de::DeserializeOwned + 'static {
    const KIND: crate::refactor::RefKind;
    fn id(&self) -> &str;
    fn id_mut(&mut self) -> &mut String;
    fn list(db: &Database) -> &Vec<Self>;
    fn list_mut(db: &mut Database) -> &mut Vec<Self>;
    /// Other definitions this one refers to (library dependencies); none by default.
    fn refs(&self) -> Vec<(crate::refactor::RefKind, String)> {
        Vec::new()
    }
}

macro_rules! impl_def {
    ($t:ty, $kind:expr, $field:ident $(, refs = $refs:expr)?) => {
        impl Def for $t {
            const KIND: crate::refactor::RefKind = $kind;
            fn id(&self) -> &str {
                &self.id
            }
            fn id_mut(&mut self) -> &mut String {
                &mut self.id
            }
            fn list(db: &Database) -> &Vec<Self> {
                &db.$field
            }
            fn list_mut(db: &mut Database) -> &mut Vec<Self> {
                &mut db.$field
            }
            $(fn refs(&self) -> Vec<(crate::refactor::RefKind, String)> {
                $refs(self)
            })?
        }
    };
}

impl_def!(TextureDef, crate::refactor::RefKind::Texture, textures);
impl_def!(ItemDef, crate::refactor::RefKind::Item, items, refs = crate::refactor::refs_of_item);
impl_def!(PropDef, crate::refactor::RefKind::Prop, props, refs = crate::refactor::refs_of_prop);
impl_def!(CharacterDef, crate::refactor::RefKind::Character, characters, refs = crate::refactor::refs_of_character);
impl_def!(SoundDef, crate::refactor::RefKind::Sound, sounds);
impl_def!(crate::quest::QuestDef, crate::refactor::RefKind::Quest, quests, refs = crate::refactor::refs_of_quest);
impl_def!(StructureDef, crate::refactor::RefKind::Structure, structures, refs = crate::refactor::refs_of_structure);
impl_def!(crate::skills::SpellDef, crate::refactor::RefKind::Spell, spells, refs = crate::refactor::refs_of_spell);
impl_def!(crate::crafting::RecipeDef, crate::refactor::RefKind::Recipe, recipes, refs = crate::refactor::refs_of_recipe);
impl_def!(crate::achievements::AchievementDef, crate::refactor::RefKind::Achievement, achievements);
impl_def!(crate::races::RaceDef, crate::refactor::RefKind::Race, races, refs = crate::refactor::refs_of_race);
impl_def!(ModelDef, crate::refactor::RefKind::Model, models, refs = crate::refactor::refs_of_model);
impl_def!(crate::ground::MaterialDef, crate::refactor::RefKind::Material, materials, refs = crate::refactor::refs_of_material);
impl_def!(crate::decor::ScatterDef, crate::refactor::RefKind::Scatter, scatter, refs = crate::refactor::refs_of_scatter);
impl_def!(crate::fonts::FontDef, crate::refactor::RefKind::Font, fonts);
impl_def!(crate::skin::SkinDef, crate::refactor::RefKind::Skin, skins, refs = crate::refactor::refs_of_skin);
impl_def!(crate::common_events::CommonEventDef, crate::refactor::RefKind::CommonEvent, common_events, refs = crate::refactor::refs_of_common_event);
impl_def!(crate::backgrounds::BackgroundDef, crate::refactor::RefKind::Background, backgrounds, refs = crate::refactor::refs_of_background);
impl_def!(crate::classes::ClassDef, crate::refactor::RefKind::Class, classes, refs = crate::refactor::refs_of_class);
impl_def!(crate::diseases::DiseaseDef, crate::refactor::RefKind::Disease, diseases);
impl_def!(crate::cutscenes::CutsceneDef, crate::refactor::RefKind::Cutscene, cutscenes, refs = crate::refactor::refs_of_cutscene);
impl_def!(crate::animations::AnimationDef, crate::refactor::RefKind::Animation, animations, refs = crate::refactor::refs_of_animation);
impl_def!(crate::visual::VisualScript, crate::refactor::RefKind::VisualScript, visual_scripts, refs = crate::refactor::refs_of_visual_script);
impl_def!(crate::worldmaps::WorldMapDef, crate::refactor::RefKind::WorldMap, world_maps, refs = crate::refactor::refs_of_world_map);
impl_def!(crate::vehicles::VehicleDef, crate::refactor::RefKind::Vehicle, vehicles, refs = crate::refactor::refs_of_vehicle);
impl_def!(crate::feats::FeatDef, crate::refactor::RefKind::Feat, feats, refs = crate::refactor::refs_of_feat);
impl_def!(crate::gods::GodDef, crate::refactor::RefKind::God, gods);
impl_def!(BuildingStyleDef, crate::refactor::RefKind::BuildingStyle, building_styles, refs = crate::refactor::refs_of_building_style);

/// Runs `$body` with `$T` bound to the definition type of `$kind` (a
/// [`RefKind`](crate::refactor::RefKind)); `$else` for `Map` and `Skill` (a proficiency id), which
/// are no definitions.
///
/// ```ignore
/// let n = with_def_kind!(kind, |T| T::list(&db).len(), else => 0);
/// ```
#[macro_export]
macro_rules! with_def_kind {
    ($kind:expr, |$T:ident| $body:expr, else => $else:expr) => {
        match $kind {
            $crate::refactor::RefKind::Texture => {
                type $T = $crate::defs::TextureDef;
                $body
            }
            $crate::refactor::RefKind::Item => {
                type $T = $crate::defs::ItemDef;
                $body
            }
            $crate::refactor::RefKind::Prop => {
                type $T = $crate::defs::PropDef;
                $body
            }
            $crate::refactor::RefKind::Character => {
                type $T = $crate::defs::CharacterDef;
                $body
            }
            $crate::refactor::RefKind::Sound => {
                type $T = $crate::defs::SoundDef;
                $body
            }
            $crate::refactor::RefKind::Quest => {
                type $T = $crate::quest::QuestDef;
                $body
            }
            $crate::refactor::RefKind::Structure => {
                type $T = $crate::defs::StructureDef;
                $body
            }
            $crate::refactor::RefKind::Spell => {
                type $T = $crate::skills::SpellDef;
                $body
            }
            $crate::refactor::RefKind::Recipe => {
                type $T = $crate::crafting::RecipeDef;
                $body
            }
            $crate::refactor::RefKind::Achievement => {
                type $T = $crate::achievements::AchievementDef;
                $body
            }
            $crate::refactor::RefKind::Race => {
                type $T = $crate::races::RaceDef;
                $body
            }
            $crate::refactor::RefKind::Model => {
                type $T = $crate::defs::ModelDef;
                $body
            }
            $crate::refactor::RefKind::Material => {
                type $T = $crate::ground::MaterialDef;
                $body
            }
            $crate::refactor::RefKind::Scatter => {
                type $T = $crate::decor::ScatterDef;
                $body
            }
            $crate::refactor::RefKind::Font => {
                type $T = $crate::fonts::FontDef;
                $body
            }
            $crate::refactor::RefKind::Skin => {
                type $T = $crate::skin::SkinDef;
                $body
            }
            $crate::refactor::RefKind::CommonEvent => {
                type $T = $crate::common_events::CommonEventDef;
                $body
            }
            $crate::refactor::RefKind::Background => {
                type $T = $crate::backgrounds::BackgroundDef;
                $body
            }
            $crate::refactor::RefKind::Class => {
                type $T = $crate::classes::ClassDef;
                $body
            }
            $crate::refactor::RefKind::Disease => {
                type $T = $crate::diseases::DiseaseDef;
                $body
            }
            $crate::refactor::RefKind::Cutscene => {
                type $T = $crate::cutscenes::CutsceneDef;
                $body
            }
            $crate::refactor::RefKind::Animation => {
                type $T = $crate::animations::AnimationDef;
                $body
            }
            $crate::refactor::RefKind::VisualScript => {
                type $T = $crate::visual::VisualScript;
                $body
            }
            $crate::refactor::RefKind::WorldMap => {
                type $T = $crate::worldmaps::WorldMapDef;
                $body
            }
            $crate::refactor::RefKind::Vehicle => {
                type $T = $crate::vehicles::VehicleDef;
                $body
            }
            $crate::refactor::RefKind::Feat => {
                type $T = $crate::feats::FeatDef;
                $body
            }
            $crate::refactor::RefKind::God => {
                type $T = $crate::gods::GodDef;
                $body
            }
            $crate::refactor::RefKind::BuildingStyle => {
                type $T = $crate::defs::BuildingStyleDef;
                $body
            }
            $crate::refactor::RefKind::Skill | $crate::refactor::RefKind::Map => $else,
        }
    };
}

/// The lists by kind: generic over a [`Def`] type, or by a [`RefKind`](crate::refactor::RefKind)
/// known at run time.
impl Database {
    pub fn get<T: Def>(&self, id: &str) -> Option<&T> {
        T::list(self).iter().find(|d| d.id() == id)
    }

    pub fn get_mut<T: Def>(&mut self, id: &str) -> Option<&mut T> {
        T::list_mut(self).iter_mut().find(|d| d.id() == id)
    }

    pub fn position<T: Def>(&self, id: &str) -> Option<usize> {
        T::list(self).iter().position(|d| d.id() == id)
    }

    /// Puts `def` in: over the one with its id, or at the end. True when it replaced one.
    pub fn upsert<T: Def>(&mut self, def: T) -> bool {
        let list = T::list_mut(self);
        let replaced = match list.iter().position(|d| d.id() == def.id()) {
            Some(i) => {
                list[i] = def;
                true
            }
            None => {
                list.push(def);
                false
            }
        };
        self.reindex();
        replaced
    }

    /// Removes the definition `id`; true when there was one.
    pub fn remove<T: Def>(&mut self, id: &str) -> bool {
        let list = T::list_mut(self);
        let n = list.len();
        list.retain(|d| d.id() != id);
        let removed = list.len() != n;
        self.reindex();
        removed
    }

    /// [`Self::remove`] by kind; true when there was one.
    pub fn remove_def(&mut self, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.remove::<T>(id), else => false)
    }

    pub fn has(&self, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.get::<T>(id).is_some(), else => false)
    }

    pub fn ids_of(&self, kind: crate::refactor::RefKind) -> Vec<String> {
        crate::with_def_kind!(kind, |T| T::list(self).iter().map(|d| d.id().to_string()).collect(), else => Vec::new())
    }

    pub fn index_of(&self, kind: crate::refactor::RefKind, id: &str) -> Option<usize> {
        crate::with_def_kind!(kind, |T| self.position::<T>(id), else => None)
    }

    /// Renames the definition `old` (only it: [`crate::refactor::rename_in_db`] rewrites the
    /// references). True when there was one.
    pub fn rename(&mut self, kind: crate::refactor::RefKind, old: &str, new: &str) -> bool {
        let renamed = crate::with_def_kind!(
            kind,
            |T| match self.get_mut::<T>(old) {
                Some(d) => {
                    *d.id_mut() = new.to_string();
                    true
                }
                None => false,
            },
            else => false
        );
        self.reindex();
        renamed
    }

    /// Do `self` and `other` define `id` the same way (both missing counts as the same)?
    pub fn same(&self, other: &Database, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(kind, |T| self.get::<T>(id) == other.get::<T>(id), else => true)
    }

    /// Copies `from`'s definition of `id` in (over the one with the same id, or at the end).
    /// True when `from` has it.
    pub fn copy_from(&mut self, from: &Database, kind: crate::refactor::RefKind, id: &str) -> bool {
        crate::with_def_kind!(
            kind,
            |T| match from.get::<T>(id) {
                Some(d) => {
                    self.upsert(d.clone());
                    true
                }
                None => false,
            },
            else => false
        )
    }

    /// The definitions `id` refers to directly (none for kinds without references, or an unknown id).
    pub fn refs_of(&self, kind: crate::refactor::RefKind, id: &str) -> Vec<(crate::refactor::RefKind, String)> {
        let mut refs = crate::with_def_kind!(kind, |T| self.get::<T>(id).map(|d| d.refs()).unwrap_or_default(), else => Vec::new());
        // An item that shows on the figure needs the pieces of its style (every body's).
        if let Some(it) = self.item(id).filter(|i| kind == crate::refactor::RefKind::Item && !i.wear.is_empty()) {
            refs.extend(self.models.iter().filter(|m| m.part.as_ref().is_some_and(|p| p.style == it.wear)).map(|m| (crate::refactor::RefKind::Model, m.id.clone())));
        }
        self.texture_or_animation(refs)
    }

    /// A field that names a texture or an animation (*Play effect*, a spell's impact) reports
    /// both: the animation is kept when there is one of that id, else the sheet.
    fn texture_or_animation(&self, refs: Vec<(crate::refactor::RefKind, String)>) -> Vec<(crate::refactor::RefKind, String)> {
        use crate::refactor::RefKind::{Animation, Texture};
        let both = |id: &str| refs.iter().any(|(k, r)| *k == Texture && r == id) && refs.iter().any(|(k, r)| *k == Animation && r == id);
        let keep = |k: crate::refactor::RefKind, id: &str| match k {
            Texture if both(id) => self.animation(id).is_none(),
            Animation if both(id) => self.animation(id).is_some(),
            _ => true,
        };
        refs.iter().filter(|(k, id)| keep(*k, id)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The id caches speed lookups up and can never return the wrong definition: lists edited
    /// in place without `reindex` still resolve correctly (through the linear fallback).
    #[test]
    fn index_is_never_wrong() {
        let mut db = Database::default();
        for id in ["a", "b", "c"] {
            db.items.push(ItemDef::fresh(id));
        }
        db.reindex();
        assert_eq!(db.item("b").map(|d| d.id.as_str()), Some("b"));
        // Edited in place: swapped, renamed, one removed, one added.
        db.items.swap(0, 2);
        db.items[1].id = "bee".into();
        db.items.remove(0);
        db.items.push(ItemDef::fresh("d"));
        assert_eq!(db.items.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["bee", "a", "d"]);
        assert!(db.item("c").is_none() && db.item("b").is_none());
        assert_eq!(db.item("bee").map(|d| d.id.as_str()), Some("bee"));
        assert_eq!(db.item("d").map(|d| d.id.as_str()), Some("d"));
        db.reindex();
        assert_eq!(db.item("a").map(|d| d.id.as_str()), Some("a"));
        // Equality ignores the cache.
        let mut other = db.clone();
        other.index = DefIndex::default();
        assert_eq!(db, other);
    }

    /// One generic path to every definition list, by type or by kind.
    #[test]
    fn database_by_kind() {
        use crate::refactor::RefKind;
        let mut db = Database::default();
        db.items.push(ItemDef::fresh("sword"));
        db.props.push(PropDef::fresh("chest"));
        assert!(db.has(RefKind::Item, "sword") && !db.has(RefKind::Item, "chest") && !db.has(RefKind::Map, "village"));
        assert_eq!(db.ids_of(RefKind::Prop), ["chest"]);
        assert_eq!(db.index_of(RefKind::Item, "sword"), Some(0));
        assert_eq!(db.get::<ItemDef>("sword").map(|d| d.name.as_str()), Some("New item"));
        assert!(db.rename(RefKind::Item, "sword", "blade") && !db.rename(RefKind::Item, "sword", "x"));
        assert_eq!(db.ids_of(RefKind::Item), ["blade"]);
        let mut other = Database::default();
        assert!(!other.same(&db, RefKind::Item, "blade") && other.same(&db, RefKind::Item, "nothing"));
        assert!(other.copy_from(&db, RefKind::Prop, "chest") && !other.copy_from(&db, RefKind::Prop, "nothing"));
        assert!(other.same(&db, RefKind::Prop, "chest"));
        assert!(other.upsert(PropDef { name: "Box".into(), ..PropDef::fresh("chest") }));
        assert_eq!(other.props.len(), 1);
        assert!(other.remove::<PropDef>("chest") && other.props.is_empty());
        assert_eq!(<ItemDef as Def>::KIND, RefKind::Item);
        assert!(RefKind::DEFS.iter().all(|k| db.ids_of(*k).len() <= 1));
    }
}
