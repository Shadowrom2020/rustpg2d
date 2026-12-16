//! What characters hold in their hands: the weapon (or a tool in use) and what is in the left
//! hand, each in the hand its kind puts it in ([`Hand`]). Items are shown in the hand by their
//! own 3D model (`ItemDef.model`, placed on the hand bones by `render::model`); an item without
//! one is held but not shown. A carried prop (`Action::Carry`) fills both hands: it is shown by
//! its own 3D model ([`carried_model`]) in front of the body; a prop drawn from a picture is
//! carried but not shown.

use crate::defs::{Database, EquipSlot, ItemDef, Weapon, WeaponProperty};
use crate::state::Equipment;

/// A light weapon for two-weapon fighting: the *Light* property, or a character's own weapon
/// without an SRD category that isn't long.
pub fn light(w: &Weapon) -> bool {
    w.has(WeaponProperty::Light) || (w.category.is_none() && !w.long() && !w.has(WeaponProperty::TwoHanded))
}

/// Why item `d`, a weapon, can't be held in the left hand (`None`: it can): only a light melee
/// weapon goes there (the SRD's two-weapon fighting). The text is a runtime text; `{}` stands
/// for the weapon's name.
pub fn left_hand_refusal(d: &ItemDef) -> Option<&'static str> {
    let w = d.weapon.as_ref()?;
    if !d.tool.is_empty() {
        Some("The left hand takes only a light melee weapon")
    } else if w.has(WeaponProperty::TwoHanded) {
        Some("The {} needs both hands")
    } else if w.ranged.is_some() || !light(w) {
        Some("The left hand takes only a light melee weapon")
    } else {
        None
    }
}

/// Whether equipment slot `slot` takes item `id`: its own slot ([`Database::slot_of`]), a ring
/// either ring slot, and the left hand a light melee weapon besides its shields and lights.
pub fn slot_takes(db: &Database, slot: EquipSlot, id: &str) -> bool {
    match db.slot_of(id) {
        Some(s) if s == slot => true,
        Some(EquipSlot::Ring) => slot == EquipSlot::Ring2,
        Some(EquipSlot::Weapon) => slot == EquipSlot::Offhand && db.item(id).is_some_and(|d| left_hand_refusal(d).is_none()),
        _ => false,
    }
}

/// Why item `id` can't go into equipment slot `slot` (`None`: it can, [`slot_takes`]), as the
/// log says it: the Equip action and `equip(target, item, slot)`.
pub fn slot_refusal(db: &Database, slot: EquipSlot, id: &str) -> Option<String> {
    if slot_takes(db, slot, id) {
        return None;
    }
    let Some(d) = db.item(id) else { return Some(format!("no item '{id}'")) };
    if slot == EquipSlot::Offhand && db.slot_of(id) == Some(EquipSlot::Weapon) {
        if let Some(why) = left_hand_refusal(d) {
            return Some(if why.contains("{}") { why.replace("{}", &d.name) } else { format!("{why}, not the {}", d.name) });
        }
    }
    Some(match db.slot_of(id) {
        Some(own) => format!("the {} goes in the {own:?} slot, not in the {slot:?} slot", d.name),
        None => format!("the {} can't be worn or held", d.name),
    })
}

/// The equipped slot of `eq` that has to be emptied before `item` goes into `slot`: the left
/// hand for a two-handed weapon, a two-handed weapon for anything in the left hand.
pub fn hand_conflict(db: &Database, eq: &Equipment, item: &str, slot: EquipSlot) -> Option<EquipSlot> {
    let two_handed = |id: &str| db.item(id).and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.has(WeaponProperty::TwoHanded));
    match slot {
        EquipSlot::Weapon if two_handed(item) && eq.offhand.is_some() => Some(EquipSlot::Offhand),
        EquipSlot::Offhand if eq.item(EquipSlot::Weapon).is_some_and(two_handed) => Some(EquipSlot::Weapon),
        _ => None,
    }
}

/// The ability modifier on the damage of the left hand's bonus attack (the SRD's two-weapon
/// fighting): none unless it is negative; the fighting style *Two-Weapon Fighting* (`style`)
/// adds it.
pub fn offhand_damage_mod(modifier: i32, style: bool) -> i32 {
    if modifier > 0 && !style {
        0
    } else {
        modifier
    }
}

/// The weapon held in the left hand of `eq` (a second weapon; `None` for a shield, a light or
/// nothing).
pub fn offhand_weapon<'a>(db: &'a Database, eq: &Equipment) -> Option<&'a Weapon> {
    db.item(eq.item(EquipSlot::Offhand)?)?.weapon.as_ref()
}

/// Which hand holds an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    /// The weapon hand (the default for weapons and tools).
    #[default]
    Right,
    /// The shield hand (left-hand items; bows).
    Left,
    /// Both hands: between them (two-handed weapons, carried props).
    Both,
}

/// Something in a character's hands.
#[derive(Clone, Debug, PartialEq)]
pub struct InHand {
    /// Item id, or the prop id of a carried prop.
    pub id: String,
    pub hand: Hand,
    /// A carried prop (not an item).
    pub carried: bool,
}

/// What a character holds: a carried prop alone (in both hands), else the weapon (`tool`, a
/// tool in use, instead of it) and the left hand's item, each in the hand its kind puts it in:
/// left-hand items and bows the left, two-handed weapons (and long ones while the left hand is
/// free) both, others the right.
pub fn in_hands(db: &Database, eq: &Equipment, carrying: &str, tool: Option<&str>) -> Vec<InHand> {
    if !carrying.is_empty() {
        return db.prop(carrying).map(|p| InHand { id: p.id.clone(), hand: Hand::Both, carried: true }).into_iter().collect();
    }
    let weapon = tool.or(eq.item(EquipSlot::Weapon));
    let left = eq.item(EquipSlot::Offhand);
    let mut out = Vec::new();
    for (id, offhand) in [(weapon, false), (left, true)] {
        let Some(d) = id.and_then(|id| db.item(id)) else { continue };
        let hand = if offhand {
            Hand::Left
        } else {
            match &d.weapon {
                // (A one-handed shooter, a hand crossbow, beside something in the left hand: the right.)
                Some(w) if w.ranged.is_some() && (w.has(WeaponProperty::TwoHanded) || left.is_none()) => Hand::Left,
                Some(w) if w.two_handed || (w.long() && left.is_none()) => Hand::Both,
                _ => Hand::Right,
            }
        };
        out.push(InHand { id: d.id.clone(), hand, carried: false });
    }
    out
}

/// The 3D model a carried prop is shown as: the model of its first state (`PropDef::model`, a
/// building's own); `None` for a prop drawn from a picture (or no prop by that id).
pub fn carried_model(db: &Database, carrying: &str) -> Option<String> {
    let model = db.prop(carrying)?.model_at(0);
    (!model.is_empty()).then(|| model.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{ItemDef, TextureRef, Weapon};
    use crate::inventory::ItemStack;

    fn db() -> Database {
        let mut db = Database::default();
        let item = |id: &str| ItemDef { id: id.into(), name: id.into(), icon: "icons/items/items_1.png".into(), ..Default::default() };
        db.items.push(ItemDef { weapon: Some(Weapon::melee(2, 0.4)), ..item("sword") });
        let mut bow = ItemDef { weapon: Some(Weapon::melee(1, 0.5)), ..item("bow") };
        bow.weapon.as_mut().unwrap().ranged = Some(crate::defs::Ranged { projectile: "icons/shots/arrow.png".into(), speed: 100.0, range: 6.0, ammo: String::new(), long_range: 0.0 });
        db.items.push(bow);
        db.items.push(item("shield"));
        db.items.push(ItemDef { weapon: Some(Weapon { two_handed: true, ..Weapon::melee(2, 0.5) }), ..item("spear") });
        // The SRD's spear: versatile, a long reach, not two-handed.
        db.items.push(ItemDef { weapon: Some(Weapon { reach: 1.9, ..Weapon::melee(2, 0.5) }), ..item("srd_spear") });
        db.props.push(crate::defs::PropDef { id: "crate".into(), texture: TextureRef::new("props", 3), ..crate::defs::PropDef::fresh("crate") });
        db
    }

    #[test]
    fn items_go_into_their_hands() {
        let db = db();
        let hands = |eq: &Equipment, carrying: &str, tool: Option<&str>| in_hands(&db, eq, carrying, tool).into_iter().map(|h| (h.id, h.hand, h.carried)).collect::<Vec<_>>();
        let eq = Equipment { weapon: Some(ItemStack::new("sword", 1)), offhand: Some(ItemStack::new("shield", 1)), ..Default::default() };
        assert_eq!(hands(&eq, "", None), vec![("sword".into(), Hand::Right, false), ("shield".into(), Hand::Left, false)]);
        // A bow goes into the left hand; a tool replaces the weapon; a carried prop replaces all.
        let bow = Equipment { weapon: Some(ItemStack::new("bow", 1)), ..Default::default() };
        assert_eq!(hands(&bow, "", None)[0].1, Hand::Left);
        assert_eq!(hands(&eq, "", Some("bow"))[0].0, "bow");
        assert_eq!(hands(&eq, "crate", None), vec![("crate".into(), Hand::Both, true)]);
        // Two-handed: both hands.
        let spear = Equipment { weapon: Some(ItemStack::new("spear", 1)), ..Default::default() };
        assert_eq!(hands(&spear, "", None)[0].1, Hand::Both);
        // A long weapon that isn't two-handed: both hands while the left is free, else the right.
        let long = Equipment { weapon: Some(ItemStack::new("srd_spear", 1)), ..Default::default() };
        assert_eq!(hands(&long, "", None)[0].1, Hand::Both);
        let long_shield = Equipment { offhand: Some(ItemStack::new("shield", 1)), ..long };
        assert_eq!(hands(&long_shield, "", None)[0].1, Hand::Right);
    }

    /// The SRD's weapons as the left hand sees them: (id, properties, two-handed, ranged).
    fn srd_db() -> Database {
        use crate::defs::{WeaponCategory, WeaponProperty as P};
        let mut db = db();
        let weapon = |id: &str, props: &[P], ranged: bool| {
            let mut w = Weapon { category: Some(WeaponCategory::Simple), properties: props.to_vec(), two_handed: props.contains(&P::TwoHanded), ..Weapon::melee(1, 0.5) };
            if ranged {
                w.ranged = Some(crate::defs::Ranged { projectile: "icons/shots/arrow.png".into(), speed: 100.0, range: 6.0, ammo: "bolts".into(), long_range: 24.0 });
            }
            ItemDef { id: id.into(), name: id.replace('_', " "), icon: "icons/items/items_1.png".into(), weapon: Some(w), ..Default::default() }
        };
        db.items.push(weapon("dagger", &[P::Finesse, P::Light, P::Thrown], false));
        db.items.push(weapon("shortsword", &[P::Finesse, P::Light], false));
        db.items.push(weapon("longsword", &[P::Versatile], false));
        db.items.push(weapon("greataxe", &[P::Heavy, P::TwoHanded], false));
        db.items.push(weapon("hand_crossbow", &[P::Ammunition, P::Light, P::Loading], true));
        db.items.push(ItemDef { tool: "fishing".into(), ..weapon("rod", &[P::Light], false) });
        let mut shield = ItemDef { id: "wooden_shield".into(), name: "Shield".into(), icon: "icons/items/items_3.png".into(), ..Default::default() };
        shield.armor = Some(crate::defs::Armor { category: Some(crate::defs::ArmorCategory::Shield), base_ac: 2, ..crate::defs::Armor::clothing(EquipSlot::Offhand) });
        db.items.push(shield);
        db.reindex();
        db
    }

    #[test]
    fn the_left_hand_takes_a_light_melee_weapon() {
        let db = srd_db();
        let why = |id: &str| left_hand_refusal(db.item(id).unwrap());
        assert_eq!((why("dagger"), why("shortsword")), (None, None));
        // A one-handed weapon that isn't light, a shooter, a tool: refused with the reason; a
        // two-handed one needs both hands.
        assert_eq!(why("longsword"), Some("The left hand takes only a light melee weapon"));
        assert_eq!(why("hand_crossbow"), Some("The left hand takes only a light melee weapon"));
        assert_eq!(why("rod"), Some("The left hand takes only a light melee weapon"));
        assert_eq!(why("greataxe"), Some("The {} needs both hands"));
        // The slots: a dagger goes into either hand, a shield only the left, a longsword only the right.
        assert!(slot_takes(&db, EquipSlot::Offhand, "dagger") && slot_takes(&db, EquipSlot::Weapon, "dagger"));
        assert!(slot_takes(&db, EquipSlot::Offhand, "wooden_shield") && !slot_takes(&db, EquipSlot::Weapon, "wooden_shield"));
        assert!(!slot_takes(&db, EquipSlot::Offhand, "longsword") && slot_takes(&db, EquipSlot::Weapon, "longsword"));
        assert!(!slot_takes(&db, EquipSlot::Offhand, "greataxe") && !slot_takes(&db, EquipSlot::Head, "dagger"));
        // Light: the property, or a character's own weapon without an SRD category that isn't long.
        assert!(light(db.item("shortsword").unwrap().weapon.as_ref().unwrap()) && !light(db.item("longsword").unwrap().weapon.as_ref().unwrap()));
        assert!(light(&Weapon::melee(2, 0.4)) && !light(&Weapon { reach: 1.9, ..Weapon::melee(2, 0.4) }));
    }

    #[test]
    fn a_slot_asked_for_says_why_it_refuses() {
        let db = srd_db();
        // What the slot takes: no reason.
        assert_eq!(slot_refusal(&db, EquipSlot::Offhand, "dagger"), None);
        assert_eq!(slot_refusal(&db, EquipSlot::Weapon, "dagger"), None);
        assert_eq!(slot_refusal(&db, EquipSlot::Offhand, "wooden_shield"), None);
        // The left hand: the weapon's reason, naming it.
        assert_eq!(slot_refusal(&db, EquipSlot::Offhand, "greataxe").as_deref(), Some("The greataxe needs both hands"));
        assert_eq!(slot_refusal(&db, EquipSlot::Offhand, "longsword").as_deref(), Some("The left hand takes only a light melee weapon, not the longsword"));
        // Another slot, an unknown item.
        assert_eq!(slot_refusal(&db, EquipSlot::Head, "dagger").as_deref(), Some("the dagger goes in the Weapon slot, not in the Head slot"));
        assert_eq!(slot_refusal(&db, EquipSlot::Weapon, "wooden_shield").as_deref(), Some("the Shield goes in the Offhand slot, not in the Weapon slot"));
        assert_eq!(slot_refusal(&db, EquipSlot::Weapon, "nothing").as_deref(), Some("no item 'nothing'"));
    }

    #[test]
    fn two_hands_and_one_weapon_that_needs_both() {
        let db = srd_db();
        let eq = |w: Option<&str>, l: Option<&str>| Equipment { weapon: w.map(|w| ItemStack::new(w, 1)), offhand: l.map(|l| ItemStack::new(l, 1)), ..Default::default() };
        // A two-handed weapon empties the left hand (a second weapon or a shield); something for the
        // left hand empties a two-handed weapon's right hand.
        assert_eq!(hand_conflict(&db, &eq(None, Some("dagger")), "greataxe", EquipSlot::Weapon), Some(EquipSlot::Offhand));
        assert_eq!(hand_conflict(&db, &eq(None, Some("wooden_shield")), "greataxe", EquipSlot::Weapon), Some(EquipSlot::Offhand));
        assert_eq!(hand_conflict(&db, &eq(Some("greataxe"), None), "dagger", EquipSlot::Offhand), Some(EquipSlot::Weapon));
        // One-handed weapons in both hands, a shield replacing the second weapon (the same slot): no conflict.
        assert_eq!(hand_conflict(&db, &eq(Some("dagger"), None), "shortsword", EquipSlot::Offhand), None);
        assert_eq!(hand_conflict(&db, &eq(Some("dagger"), Some("shortsword")), "wooden_shield", EquipSlot::Offhand), None);
        assert_eq!(hand_conflict(&db, &eq(None, Some("dagger")), "longsword", EquipSlot::Weapon), None);
        // The left hand's weapon is the second weapon; a shield is none.
        assert!(offhand_weapon(&db, &eq(Some("dagger"), Some("shortsword"))).is_some());
        assert!(offhand_weapon(&db, &eq(Some("dagger"), Some("wooden_shield"))).is_none());
        // Drawn: a weapon in each hand; a one-handed shooter in the right while the left holds something.
        let hands = |e: &Equipment| in_hands(&db, e, "", None).into_iter().map(|h| (h.id, h.hand)).collect::<Vec<_>>();
        assert_eq!(hands(&eq(Some("dagger"), Some("shortsword"))), vec![("dagger".into(), Hand::Right), ("shortsword".into(), Hand::Left)]);
        assert_eq!(hands(&eq(Some("hand_crossbow"), Some("dagger")))[0].1, Hand::Right);
        assert_eq!(hands(&eq(Some("hand_crossbow"), None))[0].1, Hand::Left);
    }

    #[test]
    fn the_second_attack_adds_no_modifier_but_a_negative_one() {
        // (DEX +3 with a dagger: 1d4 on the second attack, 1d4+3 with Two-Weapon Fighting; a weak
        // fighter's -1 always counts.)
        assert_eq!(offhand_damage_mod(3, false), 0);
        assert_eq!(offhand_damage_mod(3, true), 3);
        assert_eq!(offhand_damage_mod(-1, false), -1);
        assert_eq!(offhand_damage_mod(0, true), 0);
    }

    #[test]
    fn a_carried_prop_is_shown_by_its_model() {
        let mut db = db();
        // A painted crate is carried but not shown; one with a model shows it (its first
        // state's: an open state's model doesn't count); a building, its own.
        assert_eq!(carried_model(&db, "crate"), None);
        assert_eq!(carried_model(&db, ""), None);
        assert_eq!(carried_model(&db, "nothing"), None);
        let p = &mut db.props[0];
        p.model = "crate_3d".into();
        p.states.push(crate::defs::PropState { name: "open".into(), texture: TextureRef::new("props", 4), solid: false, light: None, model: "crate_open_3d".into(), hours: None });
        assert_eq!(carried_model(&db, "crate").as_deref(), Some("crate_3d"));
        db.props.push(crate::defs::PropDef { building: Some(Default::default()), ..crate::defs::PropDef::fresh("hut") });
        assert_eq!(carried_model(&db, "hut"), Some(crate::building::model_id("hut")));
    }
}
