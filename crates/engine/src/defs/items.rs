//! Items ([`ItemDef`]): weapons, armour, what they do on the figure ([`ItemAnims`]), seeds and their crops.

use super::*;

impl ItemDef {
    /// The +N bonus of a magic weapon, ammunition, armor or shield (0 = none).
    pub fn magic_bonus(&self) -> i32 {
        self.magic.as_ref().map_or(0, |m| m.bonus)
    }

    /// Whether it needs attunement to work.
    pub fn needs_attunement(&self) -> bool {
        self.magic.as_ref().is_some_and(|m| m.attunement)
    }

    /// Its charges, or a plain item's uses (0 = none).
    pub fn max_charges(&self) -> u32 {
        self.magic.as_ref().map_or(0, |m| m.charges).max(self.uses)
    }

    /// The equipment slot this item goes into, if it can be equipped.
    pub fn equip_slot(&self) -> Option<EquipSlot> {
        if !self.tool.is_empty() {
            Some(EquipSlot::Tool)
        } else if self.weapon.is_some() {
            Some(EquipSlot::Weapon)
        } else {
            self.armor.as_ref().map(|a| a.slot)
        }
    }
}

/// Makes an item a weapon.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Weapon {
    /// The SRD damage dice of a hit ("1d8"; the wielder's ability modifier is added; empty = 1d4,
    /// an improvised weapon's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dice: String,
    /// Shoots projectiles instead of swinging.
    #[serde(default)]
    pub ranged: Option<Ranged>,
    /// A long weapon (spears, staffs, polearms): characters carry it in both hands while the left
    /// one is free, never at the hip, and thrust with it. Only the look: the *Reach* property is
    /// what reaches 10 ft.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub long: bool,
    /// A condition (and / or ongoing damage) for whoever the weapon hits (melee or projectile);
    /// until 0.27 a status effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<crate::srd::ConditionSpec>,
    /// What its hits do: slashing, piercing, fire… (`None` = untyped: no resistance applies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<crate::srd::DamageType>,
    /// The SRD's category: simple or martial (proficiency); `None` = none, as a character's own
    /// weapon (always proficient).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<WeaponCategory>,
    /// The SRD's weapon properties.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<WeaponProperty>,
    /// Versatile: the dice with both hands ("1d10").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub versatile: String,
    /// Thrown: the normal and long range in feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrown_ft: Option<(u32, u32)>,
    /// An animation (`defs/animations.ron`) played on whoever a hit of it lands on (turn-based
    /// fights; "" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hit_anim: String,
    /// Its mastery property (SRD 5.2.1): what a hit or a miss of it does besides damage, for a
    /// wielder whose Weapon Mastery covers this kind of weapon (`None` = none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastery: Option<Mastery>,
    /// A flask that bursts on what it hits (alchemist's fire): only thrown, never struck with, and its damage is its dice alone.
    /// The attack roll hits as any other; a creature hit then makes this saving throw (DC 8 + the thrower's Dexterity modifier +
    /// proficiency bonus): failed, all the damage and the weapon's condition; passed, half the damage and no condition. An object
    /// makes none and takes all of it. `None` = an ordinary weapon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_save: Option<crate::srd::Ability>,
    /// The creature types it harms (`undead`, `fiend`: holy water's). A hit on any other creature or on an object does nothing: no
    /// damage, no condition, no saving throw; what shatters is used up all the same. Empty = it harms everyone and everything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harms: Vec<String>,
}

/// A weapon's mastery property (SRD 5.2.1, *Mastery Properties*): usable only by a character
/// whose Weapon Mastery feature covers the kind of weapon. New variants are appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Mastery {
    /// A melee hit: one more attack roll against a second creature within 5 ft of the first and
    /// within reach; its damage without the ability modifier (unless negative). Once a turn.
    Cleave,
    /// A miss still deals damage equal to the attack's ability modifier, of the weapon's type.
    Graze,
    /// The extra attack of the *Light* property is part of the Attack action instead of a bonus
    /// action, once a turn.
    Nick,
    /// A hit pushes a Large or smaller creature up to 10 ft straight away.
    Push,
    /// A hit gives the creature disadvantage on its next attack roll before the wielder's next turn.
    Sap,
    /// A hit that deals damage takes 10 ft off the creature's speed until the wielder's next turn
    /// (not more than 10 ft however often it is hit).
    Slow,
    /// A hit forces a Constitution saving throw (DC 8 + the attack's ability modifier + the
    /// proficiency bonus) or the creature is knocked prone.
    Topple,
    /// A hit that deals damage gives advantage on the wielder's next attack roll against that
    /// creature before the end of its next turn.
    Vex,
}

impl Mastery {
    pub const ALL: [Mastery; 8] = [Mastery::Cleave, Mastery::Graze, Mastery::Nick, Mastery::Push, Mastery::Sap, Mastery::Slow, Mastery::Topple, Mastery::Vex];

    /// Its name (English: translated where shown).
    pub fn label(self) -> &'static str {
        match self {
            Mastery::Cleave => "Cleave",
            Mastery::Graze => "Graze",
            Mastery::Nick => "Nick",
            Mastery::Push => "Push",
            Mastery::Sap => "Sap",
            Mastery::Slow => "Slow",
            Mastery::Topple => "Topple",
            Mastery::Vex => "Vex",
        }
    }

    /// Its id (`cleave`), as autoplay and status say it.
    pub fn id(self) -> String {
        self.label().to_ascii_lowercase()
    }

    pub fn parse(s: &str) -> Option<Mastery> {
        Mastery::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(s.trim()))
    }
}

/// A weapon's SRD category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WeaponCategory {
    Simple,
    Martial,
}

/// The SRD's weapon properties. New variants are appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WeaponProperty {
    /// Shoots its ammunition (`Ranged::ammo`).
    Ammunition,
    /// Attacks with STR or DEX, the better.
    Finesse,
    /// Disadvantage on its attack rolls without Strength 13 (a melee weapon) or Dexterity 13 (a
    /// ranged one).
    Heavy,
    /// Two light weapons make the off-hand attack.
    Light,
    /// One attack with it per action.
    Loading,
    /// 10 ft of reach (2 tiles).
    Reach,
    /// A ranged attack by throwing it (`Weapon::thrown_ft`), with the melee ability.
    Thrown,
    /// Needs both hands.
    TwoHanded,
    /// Its larger die with both hands (`Weapon::versatile`).
    Versatile,
}

impl WeaponProperty {
    pub const ALL: [WeaponProperty; 9] = [
        WeaponProperty::Ammunition,
        WeaponProperty::Finesse,
        WeaponProperty::Heavy,
        WeaponProperty::Light,
        WeaponProperty::Loading,
        WeaponProperty::Reach,
        WeaponProperty::Thrown,
        WeaponProperty::TwoHanded,
        WeaponProperty::Versatile,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WeaponProperty::Ammunition => "Ammunition",
            WeaponProperty::Finesse => "Finesse",
            WeaponProperty::Heavy => "Heavy",
            WeaponProperty::Light => "Light",
            WeaponProperty::Loading => "Loading",
            WeaponProperty::Reach => "Reach",
            WeaponProperty::Thrown => "Thrown",
            WeaponProperty::TwoHanded => "Two-handed",
            WeaponProperty::Versatile => "Versatile",
        }
    }

    /// By the SRD's index (`two-handed`).
    pub fn parse(s: &str) -> Option<WeaponProperty> {
        WeaponProperty::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(s) || p.label().to_ascii_lowercase().replace(' ', "-") == s.to_ascii_lowercase())
    }
}

impl Weapon {
    pub fn has(&self, p: WeaponProperty) -> bool {
        self.properties.contains(&p)
    }

    /// How far it reaches in fights, in tiles (0 for a ranged weapon): 2 (10 ft) with the *Reach*
    /// property, else 1.
    pub fn reach_tiles(&self) -> i32 {
        match () {
            _ if self.ranged.is_some() => 0,
            _ if self.has(WeaponProperty::Reach) => 2,
            _ => 1,
        }
    }

    /// The damage dice of a hit: `dice`, else an improvised weapon's 1d4.
    pub fn damage_dice(&self) -> String {
        match self.dice.trim() {
            "" => "1d4".into(),
            d => d.to_string(),
        }
    }

    /// How long a swing or a shot of it takes outside fights (the attack's animation, the pause
    /// before the next swing at a tree or a vein), in seconds: by its properties.
    pub fn swing_time(&self) -> f32 {
        match () {
            _ if self.has(WeaponProperty::Loading) => 0.9,
            _ if self.ranged.is_some() => 0.5,
            _ if self.has(WeaponProperty::Heavy) => 0.6,
            _ if self.has(WeaponProperty::Light) => 0.35,
            _ => 0.45,
        }
    }

    /// An unarmed strike (SRD 5.2.1): 1 + the Strength modifier, bludgeoning (a monk's Martial Arts die replaces
    /// the 1).
    pub fn unarmed() -> Self {
        Weapon { damage_type: Some(crate::srd::DamageType::Bludgeoning), ..Weapon::melee("1") }
    }

    /// A melee weapon of these damage dice.
    pub fn melee(dice: &str) -> Self {
        Weapon { dice: dice.into(), ..Default::default() }
    }
    /// A ranged weapon of these damage dice.
    pub fn ranged(dice: &str, ranged: Ranged) -> Self {
        Weapon { ranged: Some(ranged), ..Weapon::melee(dice) }
    }
}

/// Equipment slots of the character sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EquipSlot {
    Head,
    Body,
    Weapon,
    /// Left hand: a shield or a light (not while holding a two-handed weapon).
    Offhand,
    /// Clothing (its defense and speed; the figure's art shows what it wears).
    Clothing,
    /// A tool used for an activity (a fishing rod, later pickaxes, hoes, …): held in the
    /// right hand while it is being used, the weapon otherwise.
    Tool,
    /// On the back: a backpack (its `ItemDef::bag_slots` enlarge the player's inventory).
    Back,
    /// Worn magic items (not drawn on the model): an amulet or necklace.
    Neck,
    /// A cloak or cape.
    Cloak,
    /// A belt.
    Belt,
    /// Boots.
    Feet,
    /// Gloves, gauntlets or bracers.
    Hands,
    /// A ring (the first of two).
    Ring,
    /// The second ring.
    Ring2,
    /// A stack of ammunition (arrows, bolts…): what ranged weapons shoot first.
    Ammo,
}

impl EquipSlot {
    /// Slot by name as scripts write it: "clothing", "head", "body", "weapon", "offhand", "tool",
    /// "back".
    pub fn parse(s: &str) -> Option<EquipSlot> {
        Some(match s.to_ascii_lowercase().as_str() {
            "clothing" | "clothes" | "outfit" => EquipSlot::Clothing,
            "head" | "helmet" => EquipSlot::Head,
            "body" | "armor" => EquipSlot::Body,
            "weapon" | "hand" | "right" => EquipSlot::Weapon,
            "offhand" | "left" | "left hand" | "shield" => EquipSlot::Offhand,
            "tool" => EquipSlot::Tool,
            "back" | "backpack" | "bag" => EquipSlot::Back,
            "neck" | "amulet" | "necklace" => EquipSlot::Neck,
            "cloak" | "cape" => EquipSlot::Cloak,
            "belt" | "waist" => EquipSlot::Belt,
            "feet" | "boots" => EquipSlot::Feet,
            "hands" | "gloves" | "bracers" | "gauntlets" => EquipSlot::Hands,
            "ring" | "ring1" => EquipSlot::Ring,
            "ring2" => EquipSlot::Ring2,
            "ammo" | "ammunition" | "quiver" => EquipSlot::Ammo,
            _ => return None,
        })
    }
    pub const ALL: [EquipSlot; 15] = [
        EquipSlot::Clothing,
        EquipSlot::Head,
        EquipSlot::Body,
        EquipSlot::Weapon,
        EquipSlot::Offhand,
        EquipSlot::Tool,
        EquipSlot::Back,
        EquipSlot::Neck,
        EquipSlot::Cloak,
        EquipSlot::Belt,
        EquipSlot::Feet,
        EquipSlot::Hands,
        EquipSlot::Ring,
        EquipSlot::Ring2,
        EquipSlot::Ammo,
    ];
    /// The slots of worn magic items (rings, amulets, cloaks…): not drawn on the model.
    pub const WORN: [EquipSlot; 7] = [EquipSlot::Neck, EquipSlot::Cloak, EquipSlot::Belt, EquipSlot::Feet, EquipSlot::Hands, EquipSlot::Ring, EquipSlot::Ring2];
    /// A slot of worn magic items.
    pub fn worn(self) -> bool {
        Self::WORN.contains(&self)
    }
    pub fn label(self) -> &'static str {
        match self {
            EquipSlot::Clothing => "Clothing",
            EquipSlot::Head => "Head",
            EquipSlot::Body => "Body",
            EquipSlot::Weapon => "Weapon",
            EquipSlot::Offhand => "Left hand",
            EquipSlot::Tool => "Tool",
            EquipSlot::Back => "Backpack",
            EquipSlot::Neck => "Neck",
            EquipSlot::Cloak => "Cloak",
            EquipSlot::Belt => "Belt",
            EquipSlot::Feet => "Feet",
            EquipSlot::Hands => "Hands",
            EquipSlot::Ring => "Ring",
            EquipSlot::Ring2 => "Second ring",
            EquipSlot::Ammo => "Ammunition",
        }
    }
}

/// Clothing, helmets, body armor and left-hand items (shields, lanterns, torches).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Armor {
    /// `Clothing`, `Head`, `Body`, `Offhand` or `Back` (backpacks).
    pub slot: EquipSlot,
    /// Damage types its wearer resists (half damage): `fire`, `poison`…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<String>,
    /// The SRD's armor category: clothing (no AC), light, medium, heavy or a shield; `None` =
    /// none (no AC: a lantern, a torch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<ArmorCategory>,
    /// Body armor: its armor class (+ DEX up to `dex_max`); a shield: what it adds.
    #[serde(default)]
    pub base_ac: i32,
    /// The DEX modifier it allows at most (`None` = all: light armor; medium 2, heavy 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dex_max: Option<i32>,
    /// The STR it needs, else the wearer is 10 ft slower (heavy armor).
    #[serde(default)]
    pub str_min: i32,
    /// Disadvantage on Stealth checks while worn.
    #[serde(default)]
    pub stealth_disadvantage: bool,
}

/// An armor's SRD category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ArmorCategory {
    /// No armor class: clothes, helmets, backpacks, lights.
    Clothing,
    Light,
    Medium,
    Heavy,
    Shield,
}

impl ArmorCategory {
    pub const ALL: [ArmorCategory; 5] = [ArmorCategory::Clothing, ArmorCategory::Light, ArmorCategory::Medium, ArmorCategory::Heavy, ArmorCategory::Shield];

    pub fn label(self) -> &'static str {
        match self {
            ArmorCategory::Clothing => "Clothing",
            ArmorCategory::Light => "Light armor",
            ArmorCategory::Medium => "Medium armor",
            ArmorCategory::Heavy => "Heavy armor",
            ArmorCategory::Shield => "Shield",
        }
    }

    /// The proficiency it needs (`light-armor`, `shields`; clothing none).
    pub fn proficiency(self) -> Option<&'static str> {
        match self {
            ArmorCategory::Clothing => None,
            ArmorCategory::Light => Some("light-armor"),
            ArmorCategory::Medium => Some("medium-armor"),
            ArmorCategory::Heavy => Some("heavy-armor"),
            ArmorCategory::Shield => Some("shields"),
        }
    }
}

impl Armor {
    /// Armor of a slot with nothing else (clothing).
    pub fn clothing(slot: EquipSlot) -> Armor {
        Armor { slot, resistances: Vec::new(), category: Some(ArmorCategory::Clothing), base_ac: 0, dex_max: None, str_min: 0, stealth_disadvantage: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Ranged {
    /// The shot's picture in flight: a picture file of the project, drawn pointing right and
    /// turned to where it flies (an arrow, a bolt; the example's are in `icons/shots/`). Empty: a
    /// thin line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub projectile: String,
    /// Maximum distance in tiles (turn-based combat: the normal range; farther than it, up to
    /// `long_range`, attacks have disadvantage).
    #[serde(default = "default_range")]
    pub range: f32,
    /// The long range in tiles (0 = twice `range`).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub long_range: f32,
    /// Item consumed per shot ("" = unlimited).
    #[serde(default)]
    pub ammo: String,
}

fn default_range() -> f32 {
    8.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Its icon: a picture file of the project (up to 64 x 64 pixels; the default place is
    /// `icons/items/<id>.png`). Empty: a plain stand-in is shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Removed from the inventory when used (only if an `on_use` trigger ran).
    #[serde(default)]
    pub consumable: bool,
    /// Triggers (event `UseItem`) run when the item is used without a target.
    #[serde(default)]
    pub on_use: Vec<Trigger>,
    /// Using a weapon item from the inventory equips it.
    #[serde(default)]
    pub weapon: Option<Weapon>,
    /// Helmet / body armor (equipped like weapons).
    #[serde(default)]
    pub armor: Option<Armor>,
    /// How many fit in one inventory slot.
    #[serde(default = "default_max_stack")]
    pub max_stack: u32,
    /// Base trade value (merchants without their own price use it; 0 = worthless).
    #[serde(default)]
    pub value: u32,
    /// Gives light while equipped (e.g. a lantern in the left hand) or lying on the ground.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightSpec>,
    /// Its 3D model, shown in a character's hand (an item without one is held but not shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ItemModel>,
    /// The piece style a 3D model character shows while it wears the item (an armour, a helmet,
    /// a cloak: [`ModelPart::style`]); "" = nothing changes on the figure.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wear: String,
    /// Using the item teaches this spell (scrolls, spell books); "" = none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub teaches: String,
    /// What kind of tool it is ("fishing rod", "pickaxe", …; "" = no tool): tools go into the
    /// Tool slot and are what activities ask for (a fishing spot needs a fishing rod).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tool: String,
    /// Whom a healing item (its *on use* heals) is used on: the player, a companion, or a choice
    /// between them while companions are around.
    #[serde(default, skip_serializing_if = "UseTarget::is_player")]
    pub use_on: UseTarget,
    /// A seed: what grows from it on a farm plot (`PropDef::plot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    /// Food: its *on use* healing gets the player's *Food* skill bonus.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub food: bool,
    /// A backpack (armor in the `Back` slot): this many more inventory slots while the player
    /// wears it.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub bag_slots: u32,
    /// The animations a character plays with it in hand (weapons, shields): names that models map
    /// to clips. Empty ones are estimated from the weapon ([`ItemAnims::estimate`]).
    #[serde(default, skip_serializing_if = "ItemAnims::is_empty")]
    pub anims: ItemAnims,
    /// Furniture: using the item in a home of the player's (`WorldState.maps.homes`) places this prop
    /// on the free tile in front; picking the prop up gives the item back. "" = not furniture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub furniture: String,
    /// An animation (`defs/animations.ron`) played on whoever uses it ("" = none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub use_anim: String,
    /// The SRD equipment it is (`longsword`, `thieves-tools`, `chain-mail`): proficiency by name,
    /// the tools rules; "" = none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub srd: String,
    /// Its cost in copper pieces (the SRD's; 0 = its `value` in the shop's currency).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub cost_cp: u32,
    /// Its weight in pounds (what the hero carries counts against their carrying capacity).
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub weight: f32,
    /// Money: what one is worth in copper pieces (cp 1, sp 10, ep 50, gp 100, pp 1000); 0 = not money.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub coin_cp: u32,
    /// A magic item: rarity, attunement, its +N bonus, effects, charges, spells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic: Option<crate::srd::magic_items::MagicItem>,
    /// Uses of a plain item (a healer's kit's 10), counted like a magic item's charges
    /// (`ItemStack::spent`); 0 = none.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub uses: u32,
    /// A silvered weapon or ammunition: gets through resistances "from nonmagical attacks that
    /// aren't silvered" (a werewolf's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silvered: bool,
    /// A poison (the SRD's): injury and contact ones coat the weapon in hand when used,
    /// ingested and inhaled ones are given by *Expose to poison*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poison: Option<crate::srd::poisons::PoisonDef>,
    /// A quest item: left behind on the ground (in a corpse that went) it stays until taken,
    /// where other loot goes a day later (the project's *Loot on the ground lasts*).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quest: bool,
}

/// Animation names of an item (`ItemDef::anims`); "" = by its kind ([`ItemAnims::estimate`]),
/// and a model without the named clip plays its plain one (`attack`, `idle`, `walk`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct ItemAnims {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub attack: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub idle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub walk: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub block: String,
}

/// The standard animation names the editor offers (models map them to clips): attacks, idles,
/// blocks.
pub const STANDARD_ANIMS: [&str; 14] = [
    "attack_1h",
    "attack_2h",
    "attack_thrust",
    "attack_bow",
    "attack_crossbow",
    "attack_cast",
    "attack_unarmed",
    "idle_1h",
    "idle_2h",
    "idle_bow",
    "idle_spear",
    "block_shield",
    "block_weapon",
    "block_2h",
];

impl ItemAnims {
    pub fn is_empty(&self) -> bool {
        self.attack.is_empty() && self.idle.is_empty() && self.walk.is_empty() && self.block.is_empty()
    }

    /// The animations an item has by its kind: a ranged weapon shoots (`attack_crossbow` when its
    /// id or name says crossbow, else `attack_bow`, idling `idle_bow`), a long one thrusts
    /// (`attack_thrust`, `idle_spear`), another two-handed one swings overhead (`attack_2h`,
    /// `idle_2h`, parrying `block_2h`), other weapons slash (`attack_1h`, `idle_1h`,
    /// `block_weapon`); a shield blocks (`block_shield`).
    pub fn estimate(item: &ItemDef) -> ItemAnims {
        let named = |w: &str| item.id.to_lowercase().contains(w) || item.name.to_lowercase().contains(w);
        let (attack, idle, block) = match &item.weapon {
            Some(w) if w.ranged.is_some() => (if named("crossbow") { "attack_crossbow" } else { "attack_bow" }, "idle_bow", ""),
            // (A long weapon thrusts, also a one-handed spear: the SRD's spear is versatile.)
            Some(w) if w.long => ("attack_thrust", "idle_spear", "block_2h"),
            Some(w) if w.has(WeaponProperty::TwoHanded) => ("attack_2h", "idle_2h", "block_2h"),
            Some(_) => ("attack_1h", "idle_1h", "block_weapon"),
            None if item.is_shield() => ("", "", "block_shield"),
            None => ("", "", ""),
        };
        ItemAnims { attack: attack.into(), idle: idle.into(), walk: String::new(), block: block.into() }
    }

    /// The item's own names, the estimated ones filling the empty ones.
    pub fn of(item: &ItemDef) -> ItemAnims {
        let e = Self::estimate(item);
        let a = &item.anims;
        let pick = |own: &String, est: String| if own.is_empty() { est } else { own.clone() };
        ItemAnims { attack: pick(&a.attack, e.attack), idle: pick(&a.idle, e.idle), walk: pick(&a.walk, e.walk), block: pick(&a.block, e.block) }
    }
}

/// The serde defaults (what an entry with only `id`, `name` and `icon` loads as). The editor's
/// "+ New" value is [`ItemDef::fresh`].
impl Default for ItemDef {
    fn default() -> Self {
        ItemDef {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            icon: String::new(),
            consumable: false,
            on_use: vec![],
            weapon: None,
            armor: None,
            max_stack: default_max_stack(),
            value: 0,
            light: None,
            model: None,
            wear: String::new(),
            teaches: String::new(),
            tool: String::new(),
            use_on: UseTarget::default(),
            crop: None,
            food: false,
            bag_slots: 0,
            anims: ItemAnims::default(),
            furniture: String::new(),
            use_anim: String::new(),
            srd: String::new(),
            cost_cp: 0,
            weight: 0.0,
            coin_cp: 0,
            magic: None,
            uses: 0,
            silvered: false,
            poison: None,
            quest: false,
        }
    }
}

impl ItemDef {
    /// How its 3D model is held, how long it is (world pixels) and, when its shape can't tell,
    /// how far along its length it is held, by its kind, for a model of this size (`ext`: its
    /// length, width and thickness, [`crate::model::extents`]): shields on the forearm, lights upright (long ones, torches) or hanging
    /// (lanterns), bows upright at their middle, weapons and tools in the fist; two-handed
    /// weapons about a character's height (40), bows 30, one-handed weapons and tools 24.
    pub fn hold_by_kind(&self, ext: [f32; 3]) -> (HoldStyle, f32, Option<f32>) {
        let mut e = ext;
        e.sort_by(|a, b| b.total_cmp(a));
        let long = e[0] > e[1].max(1e-6) * 2.2;
        let offhand = self.armor.as_ref().is_some_and(|a| a.slot == EquipSlot::Offhand);
        if self.armor.as_ref().is_some_and(|a| a.slot == EquipSlot::Back) {
            return (HoldStyle::Back, 16.0, None);
        }
        match &self.weapon {
            _ if offhand && self.light.is_some() => if long { (HoldStyle::Upright, 16.0, None) } else { (HoldStyle::Hang, 12.0, None) },
            _ if offhand => (HoldStyle::Strap, 18.0, None),
            Some(w) if w.ranged.is_some() && e[0] > e[1].max(1e-6) * 1.6 => (HoldStyle::Upright, 30.0, Some(0.5)),
            Some(w) if w.ranged.is_some() => (HoldStyle::Grip, 24.0, None),
            Some(w) if w.has(WeaponProperty::TwoHanded) => (HoldStyle::Grip, 44.0, None),
            _ => (HoldStyle::Grip, 24.0, None),
        }
    }

    /// A new item as the editor creates it.
    pub fn fresh(id: &str) -> Self {
        ItemDef { id: id.into(), name: "New item".into(), ..Default::default() }
    }

    /// Whether it is a shield (armor of the shield category).
    pub fn is_shield(&self) -> bool {
        self.armor.as_ref().is_some_and(|a| a.category == Some(ArmorCategory::Shield))
    }
}

/// What grows from a seed (`ItemDef::crop`): its stages one after another, the last one is the
/// ripe crop, harvested with E for `harvest` (the plot is then empty again).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Crop {
    #[serde(default)]
    pub stages: Vec<CropStage>,
    #[serde(default)]
    pub harvest: Vec<LootEntry>,
}

/// One look of a growing crop and how many in-game hours it lasts (the last, ripe stage's
/// hours don't count).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CropStage {
    pub texture: TextureRef,
    #[serde(default)]
    pub hours: f32,
}

impl Crop {
    /// In-game hours from planting to ripe.
    pub fn grow_hours(&self) -> f32 {
        let n = self.stages.len().saturating_sub(1);
        self.stages[..n].iter().map(|s| s.hours.max(0.0)).sum()
    }

    /// The stage shown `hours` after planting (the last one = ripe); None without stages.
    pub fn stage_at(&self, hours: f64) -> Option<usize> {
        if self.stages.is_empty() {
            return None;
        }
        let mut t = 0.0f64;
        for (k, s) in self.stages.iter().enumerate().take(self.stages.len() - 1) {
            t += s.hours.max(0.0) as f64;
            if hours < t {
                return Some(k);
            }
        }
        Some(self.stages.len() - 1)
    }

    pub fn is_ripe(&self, hours: f64) -> bool {
        self.stage_at(hours) == Some(self.stages.len().saturating_sub(1)) && !self.stages.is_empty()
    }
}

/// Whom a healing item is used on (`ItemDef::use_on`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum UseTarget {
    /// Always the player (as before).
    #[default]
    Player,
    /// Only companions (a salve for the dog).
    Ally,
    /// The player or a companion: with companions on the map the player chooses.
    Choose,
}

impl UseTarget {
    pub const ALL: [UseTarget; 3] = [UseTarget::Player, UseTarget::Ally, UseTarget::Choose];

    fn is_player(&self) -> bool {
        *self == UseTarget::Player
    }

    pub fn label(self) -> &'static str {
        match self {
            UseTarget::Player => "Player",
            UseTarget::Ally => "Companions",
            UseTarget::Choose => "Player or companion",
        }
    }
}

fn default_max_stack() -> u32 {
    crate::inventory::DEFAULT_STACK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unarmed_strike_deals_1_plus_strength_by_the_srd() {
        let w = Weapon::unarmed();
        assert_eq!((w.damage_dice().as_str(), w.damage_type), ("1", Some(crate::srd::DamageType::Bludgeoning)));
        // (With STR +3 the hit is "1+3": always 4, and a critical hit doubles no dice.)
        let dice = format!("{}{:+}", w.damage_dice(), 3);
        assert_eq!(crate::srd::Expr::parse(&dice).map(|e| e.roll(&crate::srd::dice::NoMods).total).ok(), Some(4));
        assert_eq!(crate::srd::combat::crit_dice(&dice), dice);
    }

    #[test]
    fn fights_reach_ten_feet_only_with_the_reach_property() {
        let mut w = Weapon { long: true, category: Some(WeaponCategory::Simple), ..Weapon::melee("1d6") };
        assert!(w.long && w.reach_tiles() == 1, "the SRD's spear (or a staff): carried long, reaches 5 ft");
        w.properties.push(WeaponProperty::Reach);
        assert_eq!(w.reach_tiles(), 2, "a glaive");
    }

    #[test]
    fn items_name_their_animations_or_go_by_their_kind() {
        let item = |w: &str| ron::from_str::<ItemDef>(&format!("(id: \"x\", name: \"X\", icon: \"icons/items/s_0.png\", {w})")).unwrap();
        let weapon = |extra: &str| item(&format!("weapon: Some((dice: \"1d6\"{extra}))"));
        // No `anims`: estimated by the kind of weapon.
        let sword = weapon("");
        assert!(sword.anims.is_empty());
        assert_eq!(ItemAnims::of(&sword), ItemAnims { attack: "attack_1h".into(), idle: "idle_1h".into(), walk: String::new(), block: "block_weapon".into() });
        let spear = weapon(", long: true, properties: [TwoHanded]");
        assert_eq!((ItemAnims::of(&spear).attack.as_str(), ItemAnims::of(&spear).idle.as_str()), ("attack_thrust", "idle_spear"));
        assert_eq!(ItemAnims::of(&weapon(", long: false, properties: [TwoHanded]")).attack, "attack_2h");
        let bow = weapon(", ranged: Some((projectile: \"icons/shots/arrow.png\", speed: 400.0, range: 8.0, ammo: \"arrows\"))");
        assert_eq!((ItemAnims::of(&bow).attack.as_str(), ItemAnims::of(&bow).idle.as_str()), ("attack_bow", "idle_bow"));
        let crossbow = ItemDef { name: "Heavy Crossbow".into(), ..bow.clone() };
        assert_eq!(ItemAnims::of(&crossbow).attack, "attack_crossbow");
        // A shield blocks; a lantern in the left hand doesn't.
        assert_eq!(ItemAnims::of(&item("armor: Some((slot: Offhand, category: Some(Shield), base_ac: 2))")).block, "block_shield");
        assert!(ItemAnims::of(&item("armor: Some((slot: Offhand))")).is_empty());
        // Own names win, the empty ones are estimated; only the given ones are written.
        let own = ItemDef { anims: ItemAnims { attack: "attack_2h".into(), ..Default::default() }, ..sword };
        assert_eq!((ItemAnims::of(&own).attack.as_str(), ItemAnims::of(&own).idle.as_str()), ("attack_2h", "idle_1h"));
        let text = ron::to_string(&own).unwrap();
        assert!(text.contains("anims:(attack:\"attack_2h\")"), "{text}");
        assert_eq!(ron::from_str::<ItemDef>(&text).unwrap().anims, own.anims);
        assert!(!ron::to_string(&bow).unwrap().contains("anims"));
    }

    /// An improvised weapon without dice does 1d4; only a long weapon says so.
    #[test]
    fn a_weapon_writes_what_it_is() {
        assert_eq!(ron::from_str::<Weapon>("()").unwrap().damage_dice(), "1d4");
        assert!(!ron::to_string(&Weapon::melee("1d8")).unwrap().contains("long"));
    }

    #[test]
    fn weapons_and_armor() {
        let mut item: ItemDef = ron::from_str(r#"(id: "cap", name: "Cap", icon: "icons/items/items_0.png")"#).unwrap();
        assert_eq!(item.equip_slot(), None);
        assert_eq!(item.max_stack, crate::inventory::DEFAULT_STACK);
        item.armor = Some(Armor::clothing(EquipSlot::Head));
        assert_eq!(item.equip_slot(), Some(EquipSlot::Head));
        item.weapon = Some(Weapon::melee("1d4"));
        assert_eq!(item.equip_slot(), Some(EquipSlot::Weapon));
    }

    #[test]
    fn ammunition_of_a_kind_fits_its_weapons() {
        let item = |id: &str, srd: &str| ItemDef { srd: srd.into(), ..ItemDef::fresh(id) };
        let mut bow = item("bow", "shortbow");
        bow.weapon = Some(Weapon::ranged("1d4", Ranged { projectile: "icons/shots/arrow.png".into(), range: 6.0, ammo: "arrows".into(), long_range: 0.0 }));
        let mut db = Database { items: vec![bow, item("arrows", "arrow"), item("arrow-plus-1", "arrow"), item("bolts", "crossbow-bolt"), item("pebble", ""), item("relic", "")], ..Default::default() };
        db.reindex();
        assert!(db.ammo_fits("arrow-plus-1", "arrows"), "+1 arrows are arrows");
        assert!(db.ammo_fits("arrows", "arrows"));
        assert!(!db.ammo_fits("bolts", "arrows"));
        assert!(!db.ammo_fits("arrows", ""), "a weapon without ammunition takes none");
        assert_eq!(db.slot_of("arrow-plus-1"), Some(EquipSlot::Ammo));
        assert_eq!(db.slot_of("bolts"), Some(EquipSlot::Ammo), "the SRD's ammunition without a weapon here");
        assert_eq!(db.slot_of("pebble"), None);
        assert_eq!(db.slot_of("bow"), Some(EquipSlot::Weapon));
        // A project's own ammunition: what one of its weapons shoots.
        db.items[0].weapon.as_mut().unwrap().ranged.as_mut().unwrap().ammo = "relic".into();
        assert_eq!(db.slot_of("relic"), Some(EquipSlot::Ammo));
        assert_eq!(EquipSlot::parse("quiver"), Some(EquipSlot::Ammo));
    }
}

#[cfg(test)]
mod use_on_tests {
    use super::*;

    #[test]
    fn items_default_to_the_player() {
        let old: ItemDef = ron::from_str(r#"(id: "potion", name: "Red Potion", icon: "icons/items/items_1.png")"#).unwrap();
        assert_eq!(old.use_on, UseTarget::Player);
        assert!(!ron::to_string(&old).unwrap().contains("use_on"), "the default isn't written");
        let d = ItemDef { use_on: UseTarget::Choose, ..old };
        let back: ItemDef = ron::from_str(&ron::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.use_on, UseTarget::Choose);
    }
}

#[cfg(test)]
mod crop_tests {
    use super::*;

    #[test]
    fn crop_stages_over_time() {
        let st = |h: f32| CropStage { texture: TextureRef::new("props", 0), hours: h };
        let c = Crop { stages: vec![st(8.0), st(16.0), st(99.0)], harvest: vec![] };
        assert_eq!(c.grow_hours(), 24.0, "the ripe stage's hours don't count");
        assert_eq!((c.stage_at(0.0), c.stage_at(7.9), c.stage_at(8.0), c.stage_at(23.9)), (Some(0), Some(0), Some(1), Some(1)));
        assert!(!c.is_ripe(23.9) && c.is_ripe(24.0) && c.is_ripe(500.0));
        assert_eq!(Crop::default().stage_at(5.0), None);
        // Old items and props have no crop / plot; a saved plot keeps its planting.
        let it: ItemDef = ron::from_str(r#"(id: "seed", name: "Seed", icon: "icons/items/items_0.png")"#).unwrap();
        assert!(it.crop.is_none());
        let p: PropDef = ron::from_str(r#"(id: "soil", name: "Soil", texture: (texture: "props", frame: 0))"#).unwrap();
        assert!(!p.plot);
        let st: crate::state::EntityState = ron::from_str(r#"(active: true, x: 1.0, y: 2.0, facing: Down, planted: Some((seed: "wheat_seeds", at: 30.5)))"#).unwrap();
        assert_eq!(st.planted.unwrap().bonus, 0.0);
    }
}

#[cfg(test)]
mod food_tests {
    #[test]
    fn recipes_and_items_from_before_cooking_load() {
        let r: crate::crafting::RecipeDef = ron::from_str("(id: \"a\", result: \"b\")").unwrap();
        assert_eq!(r.station_state, "");
        let it: crate::defs::ItemDef = ron::from_str(r#"(id: "apple", name: "Apple", icon: "icons/items/items_3.png")"#).unwrap();
        assert!(!it.food);
    }
}
