//! What the hero and a party member have alike (0.45, *A firm base*): the class and its levels, experience, spells and
//! slots, hit dice, conditions, contagions, the bag and what is worn… The hero's is [`crate::state::WorldState::hero`], a member's
//! [`crate::state::Companion::sheet`]; the running game asks for either with `Game::sheet(who)`.
//!
//! In a save the fields stand among those of the hero's world and of the member's record, as they did when each had its
//! own (`xp: 300` beside `current_map: …`; no `hero: (…)`): [`write_flat`] and [`read_flat`]. serde's own `flatten` can't
//! do that in RON: it writes such a struct as a map (`{"xp": 300}`) and reads nothing else (the test
//! `serdes_flatten_reads_no_save` in `tests/play/save_round_trip.rs`).

use std::collections::BTreeMap;

use serde::ser::{Error, Impossible, SerializeStruct};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::inventory::Inventory;
use crate::state::{Equipment, HeroShape};

/// The state of one of the party's characters that is the same kind for the hero and a member.
///
/// A member's conditions and weapon's poison are its entity's while it is on the map with the hero
/// (`RtEntity::effects`, `coating`): what stands here is what was last written (`sync_companion_hp`: a map left, a save).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct CharacterState {
    /// What it carries: its bag's slots (the hero's inventory), as many as the project says and those of the backpack it
    /// wears. One of no slots at all: nothing was ever put in it (a save of before a member's was its own).
    #[serde(default = "no_bag")]
    pub inventory: Inventory,
    /// What it wears and holds (not part of the bag's slots).
    pub equipment: Equipment,
    /// Its class (its subclass and choices): the first one, which has every level the classes taken later
    /// (`more_classes`) don't. `None`: the hero has none (a d10 hit die, no features), a member its definition's class at
    /// its level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::classes::HeroClass>,
    /// The classes taken later (multiclassing, SRD 5.2.1), in the order taken, each with its level (`HeroClass::level`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more_classes: Vec<crate::classes::HeroClass>,
    /// The class the last level went to ("" = the first): the level-up window offers it first.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub levelled_class: String,
    /// Experience points gained in total (experience and levels).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub xp: u64,
    /// The level; 0 = 1 for the hero (see [`crate::state::WorldState::player_level`]), its definition's for a member.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub level: u32,
    /// The hit points each level up gave (the hit die's roll; level 2 first; a missing entry = the die's average):
    /// `progression::max_hp` adds CON to them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hp_rolls: Vec<i32>,
    /// The hit dice spent since the last long rest by their sides (d10 -> 2). The hero's only with classes of different
    /// hit dice (a hero of one class: `WorldState::hit_dice`); a member's always.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_spent: BTreeMap<u32, u32>,
    /// Temporary hit points (SRD 5.2.1): lost before hit points, not added together (the higher counts), gone after a
    /// long rest.
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub temp_hp: i32,
    /// Uses of the class resources spent since their rest (resource id -> uses: rages, ki, Lay on Hands' hit points;
    /// `relentless-rage` counts Relentless Rage's saves).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spent: BTreeMap<String, i32>,
    /// Spells prepared for the day (prepared casters and wizards; the known ones, cantrips and a wizard's spellbook, are
    /// `WorldState::spells` and `Companion::spells`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
    /// Spell slots spent since their rest, by slot level (index 0 = level 1).
    #[serde(skip_serializing_if = "slots_unspent")]
    pub slots_spent: [u32; 9],
    /// Pact Magic slots spent since a rest, with the Spellcasting feature of another class too (its slots are then apart
    /// from `slots_spent` and come back after a short rest).
    #[serde(skip_serializing_if = "crate::is_zero")]
    pub pact_spent: u32,
    /// The spell concentrated on: (its effects' source, `spell@player` or `spell@uid`; seconds left).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concentration: Option<(String, f32)>,
    /// Tactical Master: the property the attacks use instead of their weapon's mastery (Push, Sap or Slow; `None` = the
    /// weapon's own).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tactical_mastery: Option<crate::defs::Mastery>,
    /// Heroic Inspiration is to be spent on the next failed d20 test (always so with the option *Auto*; with *Keep it*
    /// only once the player armed it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inspiration_armed: bool,
    /// The beast shape it is in (Wild Shape; the hero's Polymorph), `None` in its own. A member's `abilities` there are
    /// its own INT, WIS and CHA kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<HeroShape>,
    /// The magic items it is attuned to (item ids, at most three).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attuned: Vec<String>,
    /// Its conditions (poisoned, prone, exhaustion…) and ongoing damage or healing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<crate::srd::ActiveCondition>,
    /// The poison on its weapon or ammunition (one dose; Basic Poison on ammunition: three).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coating: Option<crate::srd::poisons::Coating>,
    /// The magical contagions it caught (incubating or sick; the field keeps the older word).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diseases: Vec<crate::diseases::ActiveDisease>,
    /// Contagions it can't catch again until then (id: game hours; Cackle Fever's year).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub immune_until: BTreeMap<String, f64>,
    /// Food, water and the march of the day (the survival rules; untouched while they are off).
    #[serde(skip_serializing_if = "is_default_survival")]
    pub survival: crate::srd::survival::Survival,
}

/// The hero's uid: beyond every uid of placed things (counted up from 1) and of what the game makes (`COMPANION_UID_BASE`,
/// `SPAWN_UID_BASE`…). In no map and no save, and no script sees it: they say `player`.
pub const HERO_UID: u32 = u32::MAX;

/// Somebody: the hero, a party member, anyone else on the map, by runtime uid (`Game::body(who)`, `Game::sheet(who)`…).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Who(u32);

impl Who {
    /// The hero.
    pub const HERO: Who = Who(HERO_UID);

    /// Whoever has the runtime uid `uid`.
    pub fn of(uid: u32) -> Who {
        Who(uid)
    }

    pub fn is_hero(self) -> bool {
        self == Who::HERO
    }

    /// The runtime uid of anyone but the hero: for the rules in which the hero really differs, and for what keeps `None`
    /// as the hero (events, saves).
    pub fn npc(self) -> Option<u32> {
        (!self.is_hero()).then_some(self.0)
    }

    /// The runtime uid ([`HERO_UID`] for the hero).
    pub fn uid(self) -> u32 {
        self.0
    }
}

impl CharacterState {
    /// Takes up to `count` of `item` from the bag, then from what is worn; how many were taken.
    pub fn take(&mut self, item: &str, count: u32) -> u32 {
        let mut taken = self.inventory.remove(item, count);
        for slot in crate::defs::EquipSlot::ALL {
            if taken == count {
                break;
            }
            let s = self.equipment.slot_mut(slot);
            if let Some(st) = s.as_mut().filter(|st| st.item == item) {
                let n = (count - taken).min(st.count);
                st.count -= n;
                taken += n;
                if st.count == 0 {
                    *s = None;
                }
            }
        }
        taken
    }
}

/// The bag of a save that has none.
fn no_bag() -> Inventory {
    Inventory::new(0)
}

fn slots_unspent(s: &[u32; 9]) -> bool {
    s.iter().all(|n| *n == 0)
}

fn is_default_survival(s: &crate::srd::survival::Survival) -> bool {
    *s == crate::srd::survival::Survival::default()
}

// ------------------------------------------------------------------ two structs saved as one

/// Reads a struct saved by [`write_flat`]: the same text read twice, each struct taking the fields it knows (unknown
/// ones are ignored). `whole` is the derived reader of the outer one. RON alone (`RawValue`).
pub(crate) fn read_flat<'de, D: Deserializer<'de>, T, P: serde::de::DeserializeOwned>(d: D, whole: impl FnOnce(&mut ron::Deserializer) -> ron::Result<T>) -> Result<(T, P), D::Error> {
    use serde::de::Error;
    let raw = <Box<ron::value::RawValue>>::deserialize(d)?;
    let outer = ron::Deserializer::from_str(raw.get_ron()).map_err(D::Error::custom).and_then(|mut r| whole(&mut r).map_err(|e| D::Error::custom(r.span_error(e))))?;
    let part = ron::from_str(raw.get_ron()).map_err(D::Error::custom)?;
    Ok((outer, part))
}

/// The serializer that writes a struct with `part`'s fields after its own, as if they were its own: handed to the outer
/// struct's derived writer.
pub(crate) fn write_flat<S: Serializer, P: Serialize>(ser: S, part: &P) -> Outer<'_, S, P> {
    Outer { ser, part }
}

pub(crate) struct Outer<'a, S, P> {
    ser: S,
    part: &'a P,
}

pub(crate) struct OuterFields<'a, F, P> {
    fields: F,
    part: &'a P,
}

/// Writes a struct's fields into another one that is being written.
struct Into<'a, F>(&'a mut F);

/// The methods of a serializer that takes nothing but a struct.
macro_rules! only_a_struct {
    ($ok:ty, $err:ty) => {
        type Ok = $ok;
        type Error = $err;
        type SerializeSeq = Impossible<$ok, $err>;
        type SerializeTuple = Impossible<$ok, $err>;
        type SerializeTupleStruct = Impossible<$ok, $err>;
        type SerializeTupleVariant = Impossible<$ok, $err>;
        type SerializeMap = Impossible<$ok, $err>;
        type SerializeStructVariant = Impossible<$ok, $err>;
        only_a_struct!(plain serialize_bool bool, serialize_i8 i8, serialize_i16 i16, serialize_i32 i32, serialize_i64 i64, serialize_u8 u8, serialize_u16 u16, serialize_u32 u32, serialize_u64 u64, serialize_f32 f32, serialize_f64 f64, serialize_char char, serialize_str &str, serialize_bytes &[u8]);
        fn serialize_none(self) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_some<T: ?Sized + Serialize>(self, _: &T) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_unit(self) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_unit_struct(self, _: &'static str) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: &'static str, _: &T) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_newtype_variant<T: ?Sized + Serialize>(self, _: &'static str, _: u32, _: &'static str, _: &T) -> Result<$ok, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeTupleStruct, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_tuple_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self::SerializeTupleVariant, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, $err> {
            Err(<$err>::custom("no struct"))
        }
        fn serialize_struct_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Self::SerializeStructVariant, $err> {
            Err(<$err>::custom("no struct"))
        }
    };
    (plain $($name:ident $t:ty),*) => {
        $(fn $name(self, _: $t) -> Result<Self::Ok, Self::Error> {
            Err(Self::Error::custom("no struct"))
        })*
    };
}

impl<'a, S: Serializer, P: Serialize> Serializer for Outer<'a, S, P> {
    only_a_struct!(S::Ok, S::Error);
    type SerializeStruct = OuterFields<'a, S::SerializeStruct, P>;
    fn serialize_struct(self, name: &'static str, len: usize) -> Result<Self::SerializeStruct, S::Error> {
        Ok(OuterFields { fields: self.ser.serialize_struct(name, len)?, part: self.part })
    }
}

impl<F: SerializeStruct, P: Serialize> SerializeStruct for OuterFields<'_, F, P> {
    type Ok = F::Ok;
    type Error = F::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), F::Error> {
        self.fields.serialize_field(key, value)
    }
    fn end(mut self) -> Result<F::Ok, F::Error> {
        self.part.serialize(Into(&mut self.fields))?;
        self.fields.end()
    }
}

impl<'a, F: SerializeStruct> Serializer for Into<'a, F> {
    only_a_struct!((), F::Error);
    type SerializeStruct = Into<'a, F>;
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeStruct, F::Error> {
        Ok(self)
    }
}

impl<F: SerializeStruct> SerializeStruct for Into<'_, F> {
    type Ok = ();
    type Error = F::Error;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), F::Error> {
        self.0.serialize_field(key, value)
    }
    fn end(self) -> Result<(), F::Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srd::{conditions, Condition, ConditionSpec};
    use crate::state::{Companion, WorldState};

    /// Every field set (written out one by one: a new field must be put here).
    fn full() -> CharacterState {
        let hero_class = |id: &str| crate::classes::HeroClass { class: id.into(), ..Default::default() };
        let mut effects = Vec::new();
        conditions::apply(&mut effects, &ConditionSpec::new(Condition::Poisoned, 30.0));
        CharacterState {
            inventory: Inventory::with_stacks(3, &[crate::inventory::ItemStack { spent: 2, ..crate::inventory::ItemStack::new("wand", 1) }], Default::default()),
            equipment: Equipment { weapon: Some(crate::inventory::ItemStack::new("dagger", 1)), ..Default::default() },
            class: Some(hero_class("wizard")),
            more_classes: vec![crate::classes::HeroClass { level: 2, ..hero_class("cleric") }],
            levelled_class: "cleric".into(),
            xp: 6500,
            level: 5,
            hp_rolls: vec![4, 5, 5, 6],
            hit_dice_spent: BTreeMap::from([(6, 1), (8, 2)]),
            temp_hp: 7,
            spent: BTreeMap::from([("arcane-recovery".into(), 1)]),
            prepared: vec!["shield".into()],
            slots_spent: [1, 2, 0, 0, 0, 0, 0, 0, 0],
            pact_spent: 1,
            concentration: Some(("blur@player".into(), 42.5)),
            tactical_mastery: Some(crate::defs::Mastery::Sap),
            inspiration_armed: true,
            shape: Some(HeroShape { form: "wolf".into(), source: "wild-shape".into(), own_hp: true, ..Default::default() }),
            attuned: vec!["ring-of-protection".into()],
            effects,
            coating: Some(crate::srd::poisons::Coating { poison: "poison-basic-vial".into(), on: "dagger".into(), left: Some(60.0), more: 0 }),
            diseases: vec![crate::diseases::ActiveDisease { id: "sight-rot".into(), dc: 15, sick: true, hp_lost: 2, ..Default::default() }],
            immune_until: BTreeMap::from([("cackle-fever".into(), 99.5)]),
            survival: crate::srd::survival::Survival { food: 0.5, day: Some(3), ..Default::default() },
        }
    }

    /// The hero's and a member's stand among the other fields of a save, as they did when each had its own, and are read
    /// from there again; the save written again is the same.
    #[test]
    fn a_save_keeps_its_layout() {
        let mut w = WorldState { hero: full(), current_map: "village".into(), ..Default::default() };
        w.companions.push(Companion { map: "village".into(), uid: 7, name: "fen".into(), sheet: full(), ..Default::default() });
        w.dead.push(crate::state::DeadMember { member: w.companions[0].clone(), def: "party_wizard".into(), ..Default::default() });
        let text = w.to_ron().unwrap();
        for hidden in ["hero:", "sheet:"] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }
        let fields = ["inventory:", "equipment:", "class: Some", "more_classes:", "levelled_class:", "xp: 6500", "level: 5", "hp_rolls:", "hit_dice_spent:", "temp_hp: 7", "spent:", "prepared:", "slots_spent:", "pact_spent:", "concentration:", "tactical_mastery:", "inspiration_armed:", "shape:", "attuned:", "effects:", "coating:", "diseases:", "immune_until:", "survival:"];
        for f in fields {
            assert!(text.contains(&format!("\n    {f}")), "the hero's {f} beside current_map: {text}");
            assert!(text.contains(&format!("\n            {f}")), "the member's {f} beside its map and uid: {text}");
        }
        let back = WorldState::from_ron(&text).unwrap();
        assert_eq!((&back.hero, &back.companions, &back.dead), (&w.hero, &w.companions, &w.dead));
        assert_eq!(back.to_ron().unwrap(), text);
        // (On one line too, as `ron::to_string` writes.)
        let short: WorldState = ron::from_str(&ron::to_string(&w).unwrap()).unwrap();
        assert_eq!((short.hero, short.companions), (w.hero, w.companions));
    }
}
