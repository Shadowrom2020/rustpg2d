//! Thrown weapons (the SRD's Thrown property): a throw takes the weapon out of the thrower's
//! hand and it lands on the ground next to the target, as an ordinary item pile. The thrower
//! fights with what it has left (the hero with another weapon or bare hands, a character with its
//! other attacks, else an unarmed strike) until it steps onto the weapon again, which picks it up
//! (free in a fight). After the fight the surviving characters take back what they threw; the
//! hero's lies there until picked up.

use gfx::prelude::*;

use super::{AttackSpec, Who};
use crate::defs::{EquipSlot, ItemDef};
use crate::grid::TilePos;
use crate::runtime::Game;

/// A weapon a fighter threw this fight.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct Thrown {
    /// The stat block attack it was ("" = the hero's weapon).
    pub attack: String,
    /// The item that landed (None: no item stands for the attack, nothing lies there).
    pub item: Option<String>,
    /// Its pile on the ground (a dropped item's uid).
    pub drop: Option<u32>,
    /// Thrown from the left hand (two-weapon fighting): picked up, it goes back there.
    pub offhand: bool,
    /// Let go of because it burned (Heat Metal): that spell's source; "" = thrown.
    pub hot: String,
}

/// Whether item `d` is metal, as Heat Metal asks: Heavy or Medium armor but hide; a weapon but those of wood, leather and rope
/// (by its SRD index).
pub(in crate::runtime) fn is_metal(d: &ItemDef) -> bool {
    use crate::defs::ArmorCategory::{Heavy, Medium};
    let armor = d.armor.as_ref().is_some_and(|a| matches!(a.category, Some(Heavy | Medium)));
    const OTHER: [&str; 14] = ["hide-armor", "club", "greatclub", "quarterstaff", "whip", "net", "sling", "blowgun", "shortbow", "longbow", "crossbow-light", "crossbow-hand", "crossbow-heavy", "hide"];
    (armor || d.weapon.as_ref().is_some_and(|w| w.ranged.is_none())) && !OTHER.contains(&d.srd.as_str())
}

/// Whether `gear`, an entry of a stat block's Gear line ("Chain Mail"), is the SRD's Heavy or Medium armor of metal (the game may have no
/// such item, or call it otherwise).
fn metal_armor(gear: &str) -> bool {
    let g = gear.to_ascii_lowercase();
    ["mail", "plate", "splint", "chain shirt"].iter().any(|x| g.contains(x))
}

/// Whether item `d` is the weapon a stat block attack named `attack` uses (by name, id or SRD
/// index: "Spear", "spear", "Light Hammer" ~ `light-hammer`).
pub(super) fn item_for_attack(d: &ItemDef, attack: &str) -> bool {
    let a = attack.trim();
    !a.is_empty() && d.weapon.is_some() && (d.name.eq_ignore_ascii_case(a) || d.id.eq_ignore_ascii_case(a) || (!d.srd.is_empty() && d.srd == a.to_ascii_lowercase().replace(' ', "-")))
}

impl Game {
    /// A net thrown (SRD 5.2.1, *Net*: one of the Attack action's attacks, 15 ft): the target makes
    /// a Dexterity saving throw against 8 + the thrower's Dexterity modifier and proficiency bonus or
    /// is restrained until it escapes (DC 10); a Huge or larger one succeeds by itself. The net
    /// lands by the target. True when it holds.
    pub(super) fn throw_net(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        use crate::srd::conditions::{self, Condition, ConditionSpec};
        let dc = self.thrown_dc(who);
        self.forces_save(who, target);
        let caught = self.who_size(target) < crate::srd::Size::Huge && !self.who_check(target, "dex", dc, true).is_some_and(|r| r.success == Some(true));
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.hidden = false;
            }
        }
        let (aname, tname) = (self.who_name(who), self.who_name(target));
        let result = if caught { crate::lang::tr_ui(Condition::Restrained.name()).into_owned() } else { crate::lang::tr_ui("saved").into_owned() };
        let net = self.thrown_item_name(who, spec);
        self.fight_log(format!("{aname} > {tname} ({net}): {} {dc}: {result}", crate::lang::tr_ui("DC")));
        // (It flies from the hand to the target, and lands there.)
        let (hand, _) = self.body_points(who, spec.offhand);
        let (_, chest) = self.body_points(target, false);
        if let Some(p) = &spec.projectile {
            self.fly_visual(hand, chest, caught, self.who_look_scale(target), p.clone());
        }
        if spec.thrown {
            self.after_throw(who, target, spec);
        }
        if caught {
            let tag = self.who_tag(who);
            if let Some(l) = self.who_conditions_mut(target) {
                conditions::apply(l, &ConditionSpec::new(Condition::Restrained, 0.0));
                conditions::set_origin(l, Condition::Restrained, &tag, 10);
            }
        }
        caught
    }

    /// The item a thrown attack throws: the hero's weapon in hand; a character's weapon in hand
    /// when it is the attack's, else the project's item for the attack (an orc's javelin).
    pub(super) fn thrown_item(&self, who: Who, spec: &AttackSpec) -> Option<String> {
        // (The left hand's: its own weapon.)
        if spec.offhand {
            return self.offhand_item(who);
        }
        match who {
            Who::HERO => self.worn(who, EquipSlot::Weapon).map(str::to_string),
            _ => {
                let held = self.worn(who, EquipSlot::Weapon).filter(|id| self.project.db.item(id).is_some_and(|d| item_for_attack(d, &spec.name) || spec.name.is_empty()));
                held.map(str::to_string).or_else(|| self.project.db.items.iter().find(|d| item_for_attack(d, &spec.name)).map(|d| d.id.clone()))
            }
        }
    }

    /// What a throw throws, as the player reads it ("Spear").
    pub(in crate::runtime) fn thrown_item_name(&self, who: Who, spec: &AttackSpec) -> String {
        self.thrown_item(who, spec).and_then(|id| self.project.db.item(&id).map(|d| crate::lang::tr(&d.name))).unwrap_or_else(|| spec.name.clone())
    }

    /// After a throw: the weapon leaves the hand and lands next to the target; the attack is gone
    /// until it is picked up again. A consumable one (a flask, a vial) shatters instead.
    pub(super) fn after_throw(&mut self, who: Who, target: Who, spec: &AttackSpec) {
        let at = (self.space_anchor(target), self.space_n(target));
        self.leaves_hand(who, at, spec, "");
    }

    /// `who` burns itself on the metal of spell `source` (Heat Metal): it lets go of the metal weapon in its hand, which lands
    /// beside it and is picked up again as a thrown one. False when it can't: it wears metal armor (then that is what glows),
    /// or holds no weapon of metal.
    pub(super) fn lets_go_of_metal(&mut self, who: Who, source: &str) -> bool {
        if self.fight.is_none() || self.in_own_shape(who) || self.in_spell_shape(who) {
            return false;
        }
        let db = &self.project.db;
        let worn = self.worn(who, EquipSlot::Body).and_then(|id| db.item(id)).is_some_and(is_metal);
        let gear = self.who_block(who).is_some_and(|b| b.gear.iter().any(|g| metal_armor(g)));
        if worn || gear {
            return false;
        }
        let held = self.attack_specs(who).into_iter().find(|s| !s.spell && self.thrown_item(who, s).and_then(|id| self.project.db.item(&id)).is_some_and(is_metal));
        let Some(spec) = held else { return false };
        let at = (self.space_anchor(who), self.space_n(who));
        self.leaves_hand(who, at, &spec, source);
        true
    }

    /// Whether `who` let go of what spell `source` heats and hasn't taken it up again.
    pub(super) fn let_go_of(&self, who: Who, source: &str) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.thrown.iter().any(|t| t.hot == source))
    }

    /// The weapon of `spec` leaves `who`'s hand: thrown at what stands at `at` (the first tile of its space and how many it is wide), or
    /// (`hot`: the spell that heats it, or `drop`) dropped.
    pub(in crate::runtime) fn leaves_hand(&mut self, who: Who, at: (TilePos, i32), spec: &AttackSpec, hot: &str) {
        let item = self.thrown_item(who, spec);
        let hand = if spec.offhand { EquipSlot::Offhand } else { EquipSlot::Weapon };
        // Out of the hand (seen there until the release, `shown.rs`: the rules have it gone now).
        let release = |g: &mut Self, id: &String| g.show(crate::runtime::shown::Show::Release(who, spec.offhand, id.clone()));
        // (A creature's own attack may throw what it doesn't hold.)
        if let Some(id) = item.as_ref().filter(|id| self.worn(who, hand) == Some(id.as_str())) {
            release(self, id);
            if let Some(slot) = self.worn_mut(who, hand) {
                match slot {
                    Some(s) if s.count > 1 => s.count -= 1,
                    _ => *slot = None,
                }
            }
            self.things_changed(who);
        }
        // A consumable one shatters (a flask of alchemist's fire, a vial of acid): nothing lands.
        let shatters = item.as_ref().and_then(|id| self.project.db.item(id)).is_some_and(|d| d.consumable);
        // On the ground next to the target.
        let drop = item.as_ref().filter(|_| !shatters).map(|id| {
            let at = self.landing_spot(who, at);
            self.place_drop(id, 1, at)
        });
        // (Its pile seen when the flight gets there.)
        if let Some(uid) = drop {
            self.show(crate::runtime::shown::Show::Pile(uid));
        }
        let name = self.who_name(who);
        let what = item.as_ref().and_then(|id| self.project.db.item(id)).map_or(spec.name.clone(), |d| crate::lang::tr(&d.name));
        self.fight_log(crate::lang::tr_ui(if hot.is_empty() { "{} throws the {}" } else { "{} drops the {}" }).replacen("{}", &name, 1).replacen("{}", &what, 1));
        if shatters {
            return;
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            // (The hero has no stat block to lose an attack of, and the left hand's weapon is none of one's: the attacks stay.)
            f.thrown.push(Thrown { attack: if who == Who::HERO || spec.offhand { String::new() } else { spec.name.clone() }, item, drop, offhand: spec.offhand, hot: hot.to_string() });
        }
    }

    /// Where a thrown weapon lands: a free tile next to the target on the thrower's side, else
    /// the target's own tile.
    fn landing_spot(&self, who: Who, (a, n): (TilePos, i32)) -> Vec2 {
        let from = self.who_tile(who);
        // (Round the target's whole space.)
        let space = super::rules::footprint(a, n);
        let mut near: Vec<TilePos> = (-1..=n).flat_map(|dx| (-1..=n).map(move |dy| (a.0 + dx, a.1 + dy))).filter(|t| !space.contains(t)).collect();
        near.sort_by_key(|t| (t.0 - from.0).abs().max((t.1 - from.1).abs()));
        let free = near.into_iter().find(|t| self.loaded.map.in_bounds(t.0, t.1) && !self.tile_solid(t.0, t.1) && self.who_at(*t).is_none());
        self.tile_spot(free.unwrap_or(a))
    }

    /// The tiles where weapons `who` threw lie (its AI walks there to take them back).
    pub(super) fn thrown_tiles(&self, who: Who) -> Vec<TilePos> {
        let Some(f) = self.fight.as_ref().and_then(|c| c.fighter(who)) else { return Vec::new() };
        f.thrown.iter().filter_map(|t| t.drop).filter_map(|uid| self.loaded.entities.iter().find(|e| e.uid == uid && e.active)).map(|e| self.tile_of(e.body.pos)).collect()
    }

    /// `who` stepped onto tile `t`: it picks up the weapons it threw that lie there.
    pub(super) fn pick_up_thrown(&mut self, who: Who, t: TilePos) {
        let Some(thrown) = self.fight.as_ref().and_then(|c| c.fighter(who)).map(|f| f.thrown.clone()) else { return };
        for (k, th) in thrown.iter().enumerate().rev() {
            let Some(uid) = th.drop else { continue };
            let Some(i) = self.loaded.entities.iter().position(|e| e.uid == uid && e.active) else { continue };
            if self.tile_of(self.loaded.entities[i].body.pos) != t {
                continue;
            }
            self.take_back(who, i, th);
            if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
                f.thrown.remove(k);
            }
        }
    }

    /// The pile `i` (a thrown weapon) goes back into `who`'s hand (into the bag when the hand
    /// is full).
    fn take_back(&mut self, who: Who, i: usize, th: &Thrown) {
        let Some(item) = th.item.clone() else { return };
        let e = &mut self.loaded.entities[i];
        e.count = e.count.saturating_sub(1);
        e.active = e.count > 0;
        let (map, uid, left) = (self.loaded.map.name.clone(), e.uid, e.count);
        self.world.set_dropped_count(&map, uid, left);
        // (Into the hand it was thrown from.)
        let hand = if th.offhand { EquipSlot::Offhand } else { EquipSlot::Weapon };
        let one = crate::inventory::ItemStack::new(&item, 1);
        match self.worn_mut(who, hand) {
            Some(h) if h.is_none() => {
                *h = Some(one);
                self.things_changed(who);
            }
            _ => {
                if self.bag_add(who, one) > 0 {
                    // (No room for it: at its feet.)
                    let at = self.who_pos(who);
                    self.place_drop(&item, 1, at);
                }
            }
        }
        if self.fight.is_some() {
            let name = self.who_name(who);
            let what = self.project.db.item(&item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
            self.fight_log(crate::lang::tr_ui("{} picks up the {}").replacen("{}", &name, 1).replacen("{}", &what, 1));
        }
    }

    /// The fight is over: the surviving characters take back what they threw (the hero's
    /// weapons lie there until picked up).
    pub(super) fn return_thrown(&mut self) {
        let Some(c) = &self.fight else { return };
        let back: Vec<(Who, Thrown)> = c.order.iter().filter(|f| f.who != Who::HERO && !f.out).flat_map(|f| f.thrown.iter().map(move |t| (f.who, t.clone()))).collect();
        for (who, th) in back {
            if let Some(i) = th.drop.and_then(|uid| self.loaded.entities.iter().position(|e| e.uid == uid && e.active)) {
                self.take_back(who, i, &th);
            }
        }
    }

    /// The stat block attacks `who` threw away this fight (left out of its attacks).
    pub(super) fn thrown_attacks(&self, who: Who) -> Vec<String> {
        self.fight.as_ref().and_then(|c| c.fighter(who)).map_or(Vec::new(), |f| f.thrown.iter().map(|t| t.attack.clone()).filter(|a| !a.is_empty()).collect())
    }
}

impl Game {
    /// The item piles lying on tile `t` (entity indices).
    pub(super) fn piles_at(&self, t: TilePos) -> Vec<usize> {
        (0..self.loaded.entities.len()).filter(|&i| {
            let e = &self.loaded.entities[i];
            e.active && e.kind == crate::entity::EntityKind::Item && e.count > 0 && self.tile_of(e.body.pos) == t
        }).collect()
    }

    /// `who` picks up the piles on tile `t` (free in a fight): the hero into the bag (what doesn't
    /// fit stays), a party member into its own. Returns how many stacks it took.
    pub(super) fn pick_up_at(&mut self, who: Who, t: TilePos) -> usize {
        let mut taken = Vec::new();
        for i in self.piles_at(t) {
            let (item, count) = (self.loaded.entities[i].def.clone(), self.loaded.entities[i].count);
            let spent = self.world.dropped_spent(&self.loaded.map.name, self.loaded.entities[i].uid);
            let stack = crate::inventory::ItemStack { spent, ..crate::inventory::ItemStack::new(&item, count) };
            let left = self.bag_add(who, stack);
            if left == count {
                continue;
            }
            let e = &mut self.loaded.entities[i];
            e.count = left;
            e.active = left > 0;
            self.persist(i);
            let name = self.project.db.item(&item).map_or(item.clone(), |d| crate::lang::tr(&d.name));
            taken.push(if count - left > 1 { format!("{} × {name}", count - left) } else { name });
        }
        if !taken.is_empty() {
            self.audio.play(&self.project.config.sfx.pickup);
            let line = crate::lang::tr_ui("{} picks up {}").replacen("{}", &self.who_name(who), 1).replacen("{}", &taken.join(", "), 1);
            if self.fight.is_some() {
                self.fight_log(line);
            } else {
                self.ui.toast(line);
            }
        }
        taken.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stat_block_attack_finds_its_weapon() {
        let spear = ItemDef { name: "Spear".into(), weapon: Some(crate::defs::Weapon::melee("1d6")), ..ItemDef::fresh("spear") };
        let hammer = ItemDef { name: "Hammer of Doom".into(), srd: "light-hammer".into(), weapon: Some(crate::defs::Weapon::melee("1d6")), ..ItemDef::fresh("lh") };
        assert!(item_for_attack(&spear, "Spear") && item_for_attack(&spear, "spear"));
        assert!(item_for_attack(&hammer, "Light Hammer"), "by its SRD index");
        assert!(!item_for_attack(&spear, "Javelin") && !item_for_attack(&spear, ""));
        let rope = ItemDef { name: "Spear".into(), ..ItemDef::fresh("rope") };
        assert!(!item_for_attack(&rope, "Spear"), "only weapons");
    }

    #[test]
    fn metal_is_told_from_wood_and_leather() {
        use crate::defs::{ArmorCategory, Weapon};
        let weapon = |srd: &str| ItemDef { srd: srd.into(), weapon: Some(Weapon::melee("1d6")), ..ItemDef::fresh("w") };
        let armor = |srd: &str, c: ArmorCategory| ItemDef { srd: srd.into(), armor: Some(ron::from_str(&format!("(slot: Body, category: Some({c:?}))")).unwrap()), ..ItemDef::fresh("a") };
        assert!(is_metal(&weapon("scimitar")) && is_metal(&weapon("dagger")));
        assert!(!is_metal(&weapon("club")) && !is_metal(&weapon("quarterstaff")) && !is_metal(&ItemDef::fresh("bread")));
        assert!(is_metal(&armor("chain-mail", ArmorCategory::Heavy)) && is_metal(&armor("breastplate", ArmorCategory::Medium)));
        for gear in ["Chain Mail", "Chain Shirt", "Breastplate", "Half Plate Armor", "Splint Armor", "Scale Mail"] {
            assert!(metal_armor(gear), "{gear}");
        }
        assert!(!["Hide Armor", "Studded Leather Armor", "Leather Armor", "Shield", "Scimitar"].iter().any(|g| metal_armor(g)));
        assert!(!is_metal(&armor("hide-armor", ArmorCategory::Medium)) && !is_metal(&armor("leather-armor", ArmorCategory::Light)));
    }
}
