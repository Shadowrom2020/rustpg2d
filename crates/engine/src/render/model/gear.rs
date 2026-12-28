//! What a figure holds and wears and what it does ([`Gear`], [`PoseReq`]): the pieces it is drawn
//! with ([`parts_of`]), what hangs at its hip or back, and the animation its gear plays.

use super::*;

/// What a character holds: the weapon (or the tool it uses), its left-hand item, a carried prop.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Gear {
    pub weapon: Option<String>,
    pub offhand: Option<String>,
    pub carrying: String,
    /// A backpack (`EquipSlot::Back`): its model on the upper back.
    pub back: Option<String>,
    /// In combat (`runtime/battle.rs`): the weapon's stance and a one-handed weapon in the hand;
    /// out of it the plain idle and walk, and a one-handed weapon hangs at the hip, a two-handed one across the back.
    pub ready: bool,
    /// Worn items whose [`crate::defs::ItemDef::wear`] may show on the figure: clothing, body
    /// armour, cloak, headgear, in that order (a later one takes a slot from an earlier one).
    pub worn: Vec<String>,
    /// In bed ([`Gear::on_furniture`] with [`crate::defs::Pose::Lie`]): what goes over the clothes
    /// is taken off; [`parts_of`] then shows only clothing.
    pub lying: bool,
    /// A weapon that just left the hand (thrown) and still chooses the attack clip, whose swing plays
    /// out with the hand empty ([`Models::anim_for`]).
    pub swing: Option<String>,
    /// The attack being made is a melee one (a stat block's blade) while a ranged weapon is in hand: its clip is a
    /// one-handed swing (`attack_1h`, else the plain `attack`), not the bow's draw ([`Models::anim_for`]).
    pub melee: bool,
}

impl Gear {
    /// From equipment, a carried prop and the tool in use (it replaces the weapon).
    pub fn of(eq: &crate::state::Equipment, carrying: &str, tool: Option<&str>) -> Gear {
        use crate::defs::EquipSlot;
        Gear {
            weapon: tool.or(eq.item(EquipSlot::Weapon)).map(str::to_string),
            offhand: eq.item(EquipSlot::Offhand).map(str::to_string),
            carrying: carrying.to_string(),
            back: eq.item(EquipSlot::Back).map(str::to_string),
            ready: false,
            worn: [EquipSlot::Clothing, EquipSlot::Body, EquipSlot::Feet, EquipSlot::Hands, EquipSlot::Cloak, EquipSlot::Head].into_iter().filter_map(|s| eq.item(s)).map(str::to_string).collect(),
            lying: false,
            swing: None,
            melee: false,
        }
    }

    /// What a figure using furniture in `pose` shows of this gear: everything it wears (the same
    /// pieces as standing) and its backpack; sitting, also a weapon that hangs at the hip out of
    /// combat; nothing in its hands (no carried prop, no drawn, long or two-handed weapon, no
    /// shield). Lying in a bed: only its clothes, no armour, headgear or cloak (the worn items of the
    /// clothing slot; with none, the clothes of its look or its body: see [`parts_of`]).
    pub fn on_furniture(&self, db: &Database, pose: crate::defs::Pose) -> Gear {
        let worn = Gear { worn: self.worn.clone(), ..Gear::default() };
        if pose == crate::defs::Pose::Lie {
            let clothes = self.worn.iter().filter(|i| db.item(i).and_then(|d| d.equip_slot()) == Some(crate::defs::EquipSlot::Clothing)).cloned().collect();
            return Gear { worn: clothes, lying: true, ..Gear::default() };
        }
        let rest = Gear { ready: false, ..self.clone() };
        Gear { weapon: sheathed(db, &rest, "sit").map(str::to_string), offhand: sheathed_offhand(db, &rest, "sit").map(str::to_string), back: self.back.clone(), ..worn }
    }

    pub fn equipment(&self) -> crate::state::Equipment {
        use crate::inventory::ItemStack;
        let one = |i: &Option<String>| i.as_ref().map(|i| ItemStack::new(i, 1));
        crate::state::Equipment { weapon: one(&self.weapon), offhand: one(&self.offhand), back: one(&self.back), ..Default::default() }
    }
}

/// A pose to draw: which frame of which animation, facing where, holding what.
#[derive(Clone, Debug)]
pub struct PoseReq<'a> {
    pub look: &'a Appearance,
    pub gear: &'a Gear,
    /// "walk", "idle", "attack", "hurt" or an extra animation ("sit", "fish"…).
    pub anim: &'a str,
    /// Seconds into the animation (looping), or for one-shots the fraction 0..1 when `once`.
    pub time: f32,
    pub once: bool,
    pub facing: Facing,
    /// Turned a further 45° from `facing` (-1, 0, 1; positive turns as from down towards right):
    /// characters walking diagonally ([`diagonal_turn`]).
    pub turn: i8,
    /// A portrait: the head and shoulders close up ([`BUST`] pixels square, the rest pose).
    pub bust: bool,
}

/// The extra turn of a character that faces `facing` and moves along `heading` (screen
/// pixels): -1 or 1 when the heading is one of the four diagonals next to the facing, else 0.
pub fn diagonal_turn(facing: Facing, heading: Vec2) -> i8 {
    if heading.length_squared() < 1e-6 {
        return 0;
    }
    // Eighths of a turn, as `facing_yaw` counts them: 0 down, 2 right, 4 up, -2 left.
    let k = (heading.x.atan2(heading.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    let f = (facing_yaw(facing) / std::f32::consts::FRAC_PI_4).round() as i32;
    let d = (k - f).rem_euclid(8);
    match d {
        1 => 1,
        7 => -1,
        _ => 0,
    }
}

/// The compass direction a pose shows (for `status`): `s`, `se`, `e`, `ne`, `n`, `nw`, `w`, `sw`.
pub fn compass(facing: Facing, turn: i8) -> &'static str {
    let f = (facing_yaw(facing) / std::f32::consts::FRAC_PI_4).round() as i32;
    ["s", "se", "e", "ne", "n", "nw", "w", "sw"][(f + turn as i32).rem_euclid(8) as usize]
}

/// What a model plays for a figure animation: (animation, time, once). `now`: the clock in
/// seconds (idle and extra animations loop on it).
pub fn anim_req(anim: super::super::character::Anim, now: f32) -> (&'static str, f32, bool) {
    use super::super::character::{Anim, LAYOUT_FRAMES};
    match anim {
        Anim::Walk(c) => ("walk", (c as f32 + 0.5) / LAYOUT_FRAMES as f32, true),
        Anim::Walking(t) => ("walk", t as f32 / 100.0, false),
        Anim::Idle(_) => ("idle", now, false),
        // Wind-up, swing, follow-through, recover: points of the clip (strikes sit in its
        // middle; the player's swing shows the last three).
        Anim::Attack(k) => ("attack", [0.22, 0.42, 0.58, 0.8][k.min(3) as usize], true),
        Anim::Hurt => ("hurt", 0.4, true),
        Anim::Extra(n, _) => (n, now, false),
        // (Without a model's hit point; `Models::clip_req` places them by it.)
        Anim::Windup(p) => ("attack", DEFAULT_HIT * p as f32 / 1000.0, true),
        Anim::Swing(p) => ("attack", DEFAULT_HIT + (1.0 - DEFAULT_HIT) * p as f32 / 1000.0, true),
        Anim::Strike(p) => ("attack", strike_time(DEFAULT_HIT, p), true),
        Anim::Blow(p) => ("attack", p.min(1000) as f32 / 1000.0, true),
        Anim::Block(p) => ("block", DEFAULT_HIT * p as f32 / 1000.0, true),
        // (1000: the clip's last frame, where the body lies.)
        Anim::Die(p) => ("die", p.min(1000) as f32 / 1000.0, true),
        Anim::Once(n, p) => (n, p.min(1000) as f32 / 1000.0, true),
    }
}

/// The player's strike (`k` per mille of it) in a clip whose blow lands at `hit`: the damage is
/// dealt at once, so the wind-up (from 60 % of it) is hurried through the first quarter and the
/// blow lands there; the rest of the clip follows.
fn strike_time(hit: f32, k: u16) -> f32 {
    const LAND: f32 = 0.25;
    let p = k.min(1000) as f32 / 1000.0;
    if p < LAND {
        hit * (0.6 + 0.4 * p / LAND)
    } else {
        hit + (1.0 - hit) * (p - LAND) / (1.0 - LAND)
    }
}

/// The weapon that hangs at the hip instead of being in the hand: out of combat (`!gear.ready`),
/// not attacking or blocking (`anim`: the clip's animation name), a one-handed melee weapon with
/// a 3D model that isn't long (spears stay in the hands: [`crate::defs::Weapon::long`]).
pub fn sheathed<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.weapon.as_deref()?;
    hangs(db, id).then_some(id)
}

/// The second weapon, the left hand's, that hangs at the right hip out of combat (as
/// [`sheathed`] the right hand's at the left).
pub fn sheathed_offhand<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.offhand.as_deref()?;
    hangs(db, id).then_some(id)
}

/// The weapon slung across the back instead of being in the hands: out of combat, not attacking or blocking (as
/// [`sheathed`]), a two-handed melee weapon with a 3D model that isn't long and is held in the fist (a greatsword, a
/// maul: from an arm hanging down it stuck out level ahead of the body, through whatever stood there). Polearms are
/// carried upright in the hand.
pub fn slung<'a>(db: &Database, gear: &'a Gear, anim: &str) -> Option<&'a str> {
    if gear.ready || anim.starts_with("attack") || anim.starts_with("block") {
        return None;
    }
    let id = gear.weapon.as_deref()?;
    let d = db.item(id)?;
    let two_handed = d.weapon.as_ref().is_some_and(|w| w.ranged.is_none() && w.has(crate::defs::WeaponProperty::TwoHanded) && !w.long);
    (two_handed && d.model.as_ref().is_some_and(|m| m.hold == HoldStyle::Grip)).then_some(id)
}

/// Whether item `id` hangs at the hip out of combat: a one-handed melee weapon with a 3D model
/// that isn't long.
pub(super) fn hangs(db: &Database, id: &str) -> bool {
    let Some(d) = db.item(id) else { return false };
    d.weapon.as_ref().is_some_and(|w| w.ranged.is_none() && !w.has(crate::defs::WeaponProperty::TwoHanded) && !w.long && d.model.is_some())
}

/// The animation name an item names for a base animation (`attack`, `idle`, `walk`, `block`).
fn item_anim(db: &Database, item: Option<&String>, base: &str) -> Option<String> {
    let d = db.item(item?)?;
    let a = crate::defs::ItemAnims::of(d);
    let name = match base {
        "attack" => a.attack,
        "idle" => a.idle,
        "walk" => a.walk,
        "block" => a.block,
        _ => String::new(),
    };
    (!name.is_empty()).then_some(name)
}

/// The pieces the figure of `look` shows on body model `body`, as model ids in slot order: the
/// body's own ([`ModelDef::parts`]), replaced per slot by the look's choices
/// ([`Appearance::parts`]) and then by what it wears ([`Gear::worn`] items with a
/// [`crate::defs::ItemDef::wear`] style); pieces hidden by another ([`crate::defs::ModelPart::hides`]) are left out.
/// A piece is named by its model id or by its style (the body's own piece of that style).
/// In bed ([`Gear::lying`]) the look leaves out the pieces that items worn over the clothes
/// show (a style some item of another slot than clothing wears: armour, a helmet, a hood, a
/// cloak), so the body's own piece of that slot shows, or none.
pub fn parts_of(db: &Database, body: &str, look: &Appearance, gear: &Gear) -> Vec<String> {
    let Some(def) = db.model(body) else { return Vec::new() };
    if def.parts.is_empty() && look.parts.is_empty() && gear.worn.is_empty() {
        return Vec::new();
    }
    let fits = |m: &ModelDef| m.part.as_ref().is_some_and(|p| p.fits.is_empty() || p.fits.iter().any(|f| f == body));
    let styled = |style: &str| db.models.iter().find(|m| m.part.as_ref().is_some_and(|p| !p.style.is_empty() && p.style == style) && fits(m));
    let piece = |name: &str| -> Option<&ModelDef> {
        match db.model(name).filter(|m| m.part.is_some()) {
            Some(m) if fits(m) => Some(m),
            // Another body's piece: this body's piece of the same style.
            Some(m) => m.part.as_ref().filter(|p| !p.style.is_empty()).and_then(|p| styled(&p.style)),
            None => styled(name),
        }
    };
    let mut slots: std::collections::BTreeMap<&str, &ModelDef> = std::collections::BTreeMap::new();
    for name in &def.parts {
        if let Some(m) = piece(name) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    // A piece of the look taken off in bed: its style is what an item worn over the clothes shows.
    let over_clothes = |m: &ModelDef| {
        let style = m.part.as_ref().map_or("", |p| p.style.as_str());
        !style.is_empty() && db.items.iter().any(|i| i.wear == style && i.equip_slot().is_some_and(|s| s != crate::defs::EquipSlot::Clothing))
    };
    for (slot, name) in &look.parts {
        if gear.lying && piece(name).is_some_and(over_clothes) {
            continue;
        }
        if name.is_empty() || name == crate::defs::NO_PART {
            slots.remove(slot.as_str());
        } else if let Some(m) = piece(name) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    for item in &gear.worn {
        if let Some(m) = db.item(item).filter(|i| !i.wear.is_empty()).and_then(|i| piece(&i.wear)) {
            slots.insert(m.part.as_ref().map_or("", |p| p.slot.as_str()), m);
        }
    }
    let hidden: Vec<&str> = slots.values().flat_map(|m| m.part.iter().flat_map(|p| p.hides.iter().map(String::as_str))).collect();
    slots.iter().filter(|(slot, _)| !hidden.contains(slot)).map(|(_, m)| m.id.clone()).collect()
}

impl Models {
    /// The animation a character with `gear` plays for `base` ("attack", "idle", "walk", "block"):
    /// the weapon's (or bare hands' `attack_unarmed`), for idle and block the left-hand item's
    /// next, as far as model `id` has the clip; else the plain one (`block` without a clip:
    /// `idle`).
    pub fn anim_for(&self, db: &Database, id: &str, gear: &Gear, base: &str) -> String {
        // Out of combat: standing and walking relaxed, whatever is in hand.
        if !gear.ready && matches!(base, "idle" | "walk") {
            return base.into();
        }
        let has = |n: &str| self.clip_map(id, n).is_some();
        let mut wanted: Vec<String> = Vec::new();
        match base {
            "attack" => {
                let weapon = gear.weapon.as_ref().or(gear.swing.as_ref());
                // (A blade's blow with a bow in hand: a swing of the free hand, not the bow drawn point blank.)
                if gear.melee && weapon.and_then(|w| db.item(w)).is_some_and(|d| d.weapon.as_ref().is_some_and(|w| w.ranged.is_some())) {
                    wanted.push("attack_1h".into());
                    return wanted.into_iter().find(|n| has(n)).unwrap_or_else(|| base.into());
                }
                wanted.extend(item_anim(db, weapon, base));
                if weapon.is_none() {
                    wanted.push("attack_unarmed".into());
                }
            }
            "idle" | "block" => {
                // A shield blocks before the weapon parries; standing, the weapon shows first.
                let (first, second) = if base == "block" { (&gear.offhand, &gear.weapon) } else { (&gear.weapon, &gear.offhand) };
                wanted.extend(item_anim(db, first.as_ref(), base));
                wanted.extend(item_anim(db, second.as_ref(), base));
            }
            "walk" => wanted.extend(item_anim(db, gear.weapon.as_ref(), base)),
            _ => {}
        }
        wanted.into_iter().find(|n| has(n)).unwrap_or_else(|| if base == "block" { "idle".into() } else { base.into() })
    }

    /// What model `look.model` plays for `anim` holding `gear`: (animation name, time, once). Like
    /// [`anim_req`], with the animation chosen by the gear ([`Models::anim_for`]) and attacks and
    /// blocks placed by the clip's hit point.
    pub fn clip_req(&self, db: &Database, look: &Appearance, gear: &Gear, anim: super::super::character::Anim, now: f32) -> (String, f32, bool) {
        use super::super::character::Anim;
        let (base, time, once) = anim_req(anim, now);
        let id = look.model.as_str();
        let name = match base {
            "attack" | "idle" | "walk" | "block" => self.anim_for(db, id, gear, base),
            other => return (other.to_string(), time, once),
        };
        let hit = self.clip_map(id, &name).map_or(DEFAULT_HIT, |c| c.hit_point());
        let p = |k: u16| k.min(1000) as f32 / 1000.0;
        let time = match anim {
            Anim::Windup(k) | Anim::Block(k) => hit * p(k),
            Anim::Swing(k) => hit + (1.0 - hit) * p(k),
            Anim::Strike(k) => strike_time(hit, k),
            // Blocking without a block clip: standing (idle loops on the clock).
            _ if base == "block" => now,
            _ => time,
        };
        let once = once && !(base == "block" && name == "idle");
        (name, time, once)
    }

    /// Where the blow of the attack clip `look` plays holding `gear` lands: the share of the clip
    /// ([`ClipMap::hit`], else [`DEFAULT_HIT`]).
    pub fn hit_share(&self, db: &Database, look: &Appearance, gear: &Gear) -> f32 {
        let id = look.model.as_str();
        let name = self.anim_for(db, id, gear, "attack");
        self.clip_map(id, &name).map_or(DEFAULT_HIT, |c| c.hit_point())
    }
}
