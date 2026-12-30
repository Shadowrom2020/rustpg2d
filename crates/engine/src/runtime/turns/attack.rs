//! Attacks: what a fighter can attack with ([`AttackSpec`]), whether and how well ([`Game::can_attack`], cover, advantage), the roll
//! ([`Game::make_attack`]) and the damage.

use super::*;

/// An attack, ready to roll.
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct AttackSpec {
    pub name: String,
    /// The poison item coating the weapon or ammunition (`poisons.rs`; "" = none).
    pub poison: String,
    pub bonus: i32,
    /// Damage dice with the modifier ("1d8+3").
    pub dice: String,
    pub damage_type: Option<DamageType>,
    pub ranged: bool,
    /// Melee reach / ranged normal and long range, in tiles.
    pub reach: i32,
    pub range: i32,
    pub long: i32,
    /// The lowest natural d20 that is critical (20; 19 for a keen blade).
    pub crit_on: u32,
    /// A condition a hit gives (a weapon's, a touch's).
    pub effect: Option<ConditionSpec>,
    pub projectile: Option<crate::runtime::combat::ShotLook>,
    /// Brutal Critical: more weapon dice on a critical melee hit.
    pub brutal: u32,
    /// Great Weapon Fighting: damage dice of 1 or 2 count as 3.
    pub reroll_low: bool,
    /// The ability it uses (rage's damage: STR); `None` = unknown (a monster's).
    pub ability: Option<Ability>,
    /// A spell attack (no weapon riders).
    pub spell: bool,
    /// One of Flurry of Blows' strikes (Open Hand Technique).
    pub flurry: bool,
    /// A finesse weapon (Sneak Attack).
    pub finesse: bool,
    /// A loading weapon: one attack with it per action.
    pub loading: bool,
    /// Rolled with disadvantage (a heavy weapon in Small hands).
    pub disadvantage: bool,
    /// A melee weapon thrown (a spear, a dagger, a javelin): the AI walks up and strikes instead
    /// when it can reach a foe this turn.
    pub thrown: bool,
    /// More damage of other types on a hit (a monster's: a dragon's bite's fire).
    pub extra: Vec<crate::srd::DamagePart>,
    /// What a hit does besides damage (a monster's: a wolf's bite knocks prone).
    pub riders: Vec<crate::srd::HitRider>,
    /// What makes the hit: a plain weapon, a silvered one, magic (resistances to nonmagical
    /// attacks).
    pub hit: crate::srd::HitKind,
    /// A net (SRD 5.2.1): no attack roll but a Dexterity save, restrained on a failure (escape DC
    /// 10; Huge or larger: no effect), no damage (`throwing.rs`).
    pub net: bool,
    /// The animation its hits play on the target (a weapon's, an attack's; "" = none).
    pub anim: String,
    /// The bonus attack with the weapon in the left hand (two-weapon fighting): a throw throws
    /// that one.
    pub offhand: bool,
    /// The weapon's mastery property, when the attacker's Weapon Mastery covers it (`mastery.rs`).
    pub mastery: Option<crate::defs::Mastery>,
    /// The ability modifier the attack uses (Graze's damage, Topple's DC, what Cleave leaves out).
    pub ability_mod: i32,
    /// How far the attacker had run straight at the target when it rolled (feet; [`Game::run_ft`]): what a charge adds.
    pub run_ft: u32,
    /// Its shot flies from this one instead of from the attacker (Chromatic Orb leaping on).
    pub from: Option<Who>,
    /// A flask that bursts (`Weapon::burst_save`): the saving throw a creature it hits makes for half its damage and none of its effect.
    pub burst_save: Option<Ability>,
    /// The creature types a hit of it harms (`Weapon::harms`; none = everyone).
    pub harms: Vec<String>,
}

impl AttackSpec {
    /// The straight run (feet) what a charge adds asks for (`moved_ft` of its riders and more damage); 0 = nothing does.
    pub(in crate::runtime) fn charge_ft(&self) -> u32 {
        self.riders.iter().map(|r| r.moved_ft).chain(self.extra.iter().map(|x| x.moved_ft)).max().unwrap_or(0)
    }
}

/// A hit that would drop a foe to 0 HP, held while the player chooses: kill or knock out.
#[derive(Clone, Debug)]
pub(in crate::runtime) struct PendingBlow {
    pub who: Who,
    pub target: Who,
    /// Its damage parts (rolled), before the target's defenses.
    pub parts: Vec<(i32, Option<DamageType>)>,
    pub crit: bool,
    pub hit: crate::srd::HitKind,
    /// The attack's line in the log, which gets what is taken.
    pub logged: String,
}

impl Game {
    // --------------------------------------------------------------------------- attacks

    /// The attacks a combatant can make: the hero's weapon, a stat block's attacks.
    pub(in crate::runtime) fn attack_specs(&self, who: Who) -> Vec<AttackSpec> {
        match who {
            // (In a beast's shape: the beast's attacks.)
            Who::HERO if self.world.hero.shape.is_none() => {
                let w = self.attack_weapon();
                // (A flask that bursts is thrown, never struck with.)
                if w.burst_save.is_some() {
                    return vec![self.weapon_spec(&w, false, true)];
                }
                let mut v = vec![self.hero_spec(&w, false)];
                // A thrown weapon: a ranged attack too (it stays in hand: a simplification).
                if w.has(crate::defs::WeaponProperty::Thrown) && w.thrown_ft.is_some() && w.ranged.is_none() {
                    v.push(self.weapon_spec(&w, false, true));
                }
                v
            }
            _ => {
                let Some(mut b) = self.who_block(who) else { return Vec::new() };
                // (Its mouth is full: a giant toad's Bite.)
                let full = self.mouth_full(who, &b);
                b.attacks.retain(|a| !full.contains(&a.name));
                let effect = self.who_index(who).and_then(|i| self.touch_effect(i));
                // (A party member in its Wild Shape: the beast's attacks alone, nothing of the weapon in its hand.)
                let shaped = self.member_shape(who).is_some();
                let hand = self.who_index(who).filter(|_| !shaped);
                let projectile = hand.and_then(|i| self.loaded.entities[i].fighter.weapon.as_ref().and_then(|w| w.ranged.as_ref().map(|r| ShotLook::Picture(r.projectile.clone()))));
                // (A party member's Improved Critical.)
                let crit_on = self.who_traits(who).map_or(20, |t| t.crit_from);
                // (A party member's weapon: STR in melee, DEX at range; two-handed or not.)
                let classed = !shaped && who.npc().is_some_and(|uid| self.member_class(uid).is_some());
                let finesse = hand.is_some_and(|i| self.loaded.entities[i].fighter.weapon.as_ref().is_some_and(|w| w.has(crate::defs::WeaponProperty::Finesse)));
                // (A thrown weapon flies as the icon of the weapon in its hand.)
                let gear = hand.map(|i| self.gear_of(&self.loaded.entities[i]));
                let weapon_icon = gear.and_then(|g| g.item(crate::defs::EquipSlot::Weapon)).and_then(|id| self.project.db.item(id)).map(|d| ShotLook::Picture(d.icon.clone()));
                let gone = self.thrown_attacks(who);
                // (Magic Weapons, a magic or silvered weapon in its hand: through resistances to
                // nonmagical attacks.)
                let held = gear.and_then(|g| g.item(crate::defs::EquipSlot::Weapon)).and_then(|id| self.project.db.item(id));
                let hit = if b.features.iter().any(|f| f.name.eq_ignore_ascii_case("Magic Weapons")) || held.is_some_and(|d| d.magic.is_some()) {
                    crate::srd::HitKind::Magical
                } else if held.is_some_and(|d| d.silvered) {
                    crate::srd::HitKind::Silvered
                } else {
                    crate::srd::HitKind::Plain
                };
                let in_hand = hand.and_then(|i| self.loaded.entities[i].fighter.weapon.as_ref());
                let flask = in_hand.filter(|w| w.burst_save.is_some());
                // (Whether attack `name` is made with the weapon in its hand.)
                let with_it = |name: &str| classed || name.is_empty() || held.is_some_and(|d| throwing::item_for_attack(d, name));
                let harms_of = |name: &str| in_hand.filter(|w| !w.harms.is_empty() && with_it(name)).map_or(Vec::new(), |w| w.harms.clone());
                // (Both hands free: a versatile weapon's two-handed damage, for a character whose
                // equipment shows it: a weapon in hand, nothing in the left.)
                let two_hands = gear.is_some_and(|eq| eq.item(crate::defs::EquipSlot::Weapon).is_some() && eq.item(crate::defs::EquipSlot::Offhand).is_none());
                let mut specs: Vec<AttackSpec> = b.attacks
                    .iter()
                    .filter(|a| !gone.contains(&a.name))
                    .flat_map(|a| {
                        // (A flask that bursts, in its hand: thrown, never struck with.)
                        if let Some(w) = flask.filter(|_| with_it(&a.name)) {
                            let (n, l) = w.thrown_ft.unwrap_or((20, 20));
                            return vec![AttackSpec { name: a.name.clone(), bonus: a.bonus, dice: w.damage_dice(), damage_type: w.damage_type, ranged: true, range: (n / 5).max(1) as i32, long: (l / 5).max(1) as i32, crit_on, effect: w.effect.clone(), projectile: weapon_icon.clone(), ability: Some(Ability::Str), thrown: true, hit, anim: w.hit_anim.clone(), burst_save: w.burst_save, harms: w.harms.clone(), ..Default::default() }];
                        }
                        let mut v = Vec::new();
                        if a.reach_ft > 0 {
                            let dice = if two_hands && !a.versatile.is_empty() { a.versatile.clone() } else { a.dice.clone() };
                            v.push(AttackSpec { name: a.name.clone(), bonus: a.bonus, dice, damage_type: a.damage_type, ranged: false, reach: (a.reach_ft / 5).max(1) as i32, range: 0, long: 0, crit_on, effect: effect.clone(), projectile: None, ability: classed.then_some(Ability::Str), finesse, extra: a.extra.clone(), riders: a.on_hit.clone(), hit, anim: a.anim.clone(), harms: harms_of(&a.name), ..Default::default() });
                        }
                        if a.range_ft > 0 {
                            // (Melee or ranged: a thrown weapon.)
                            let thrown = a.reach_ft > 0;
                            let projectile = if thrown { weapon_icon.clone().or_else(|| projectile.clone()) } else { projectile.clone() };
                            v.push(AttackSpec { name: a.name.clone(), bonus: a.bonus, dice: a.dice.clone(), damage_type: a.damage_type, ranged: true, reach: 0, range: (a.range_ft / 5).max(1) as i32, long: (a.long_ft.max(a.range_ft) / 5).max(1) as i32, crit_on, effect: None, projectile, ability: classed.then_some(if thrown { Ability::Str } else { Ability::Dex }), finesse, thrown, extra: a.extra.clone(), riders: a.on_hit.clone(), hit, anim: a.anim.clone(), harms: harms_of(&a.name), ..Default::default() });
                        }
                        v
                    })
                    .collect();
                // Its weapons thrown, its mouth full, and nothing else left: an unarmed strike (1 + STR).
                if specs.is_empty() && !(gone.is_empty() && full.is_empty()) {
                    let m = b.abilities.modifier(Ability::Str);
                    specs.push(AttackSpec { crit_on, ..Self::bare_hands(m, crate::srd::abilities::proficiency_bonus(b.proficiency_level())) });
                } else if classed {
                    // (A party member's Weapon Mastery: the weapon in its hand's.)
                    self.member_mastery(who, &mut specs);
                }
                // (A party member's coated weapon or ammunition, 0.44.)
                if hand.is_some() && self.sheet(who).is_some_and(|s| s.coating.is_some()) {
                    for s in specs.iter_mut().filter(|s| !s.thrown) {
                        s.poison = self.member_coated(who, s.ranged);
                    }
                }
                specs
            }
        }
    }

    /// An unarmed strike (1 + STR) of one with Strength modifier `m` and proficiency bonus `prof`.
    fn bare_hands(m: i32, prof: i32) -> AttackSpec {
        AttackSpec { name: crate::lang::tr_ui("Unarmed strike").into_owned(), bonus: prof + m, dice: (1 + m).max(1).to_string(), damage_type: Some(DamageType::Bludgeoning), reach: 1, crit_on: 20, ability: Some(Ability::Str), ..Default::default() }
    }

    /// The attacks the AI's `who` has against `foes`: its own, or its bare hands when none of them harms any of those (holy water
    /// in hand and nobody undead there: `Weapon::harms`).
    pub(super) fn ai_specs(&self, who: Who, foes: &[Who]) -> Vec<AttackSpec> {
        let specs = self.attack_specs(who);
        if specs.iter().all(|s| s.harms.is_empty()) || foes.is_empty() || foes.iter().any(|f| specs.iter().any(|s| self.harmed_by(*f, s))) {
            return specs;
        }
        vec![Self::bare_hands(self.who_mod(who, Ability::Str), self.who_prof(who))]
    }

    /// Whether a hit of `spec` harms `target`: one of the creature types its weapon names, if it names any (`Weapon::harms`).
    pub(in crate::runtime) fn harmed_by(&self, target: Who, spec: &AttackSpec) -> bool {
        spec.harms.is_empty() || crate::skills::type_matches(&self.who_kind(target), &spec.harms)
    }

    /// Says that a hit did nothing to `name` (`Weapon::harms`).
    pub(in crate::runtime) fn say_no_effect(&mut self, name: &str) {
        let line = format!("{name}: {}", crate::lang::tr_ui("no effect"));
        if self.fight.is_some() {
            self.fight_log(line);
        } else {
            self.ui.toast(line);
        }
    }

    /// The hero's attack with weapon `w` (`offhand`: no ability modifier on the damage).
    pub(in crate::runtime) fn hero_spec(&self, w: &crate::defs::Weapon, offhand: bool) -> AttackSpec {
        self.weapon_spec(w, offhand, false)
    }

    /// The bonus attacks with the weapon in `who`'s left hand (two-weapon fighting): a strike,
    /// and a throw for a thrown weapon. Its damage has no ability modifier unless that is
    /// negative; the fighting style *Two-Weapon Fighting* adds it. The weapon's own +N counts.
    pub(in crate::runtime) fn offhand_specs(&self, who: Who) -> Vec<AttackSpec> {
        let Some(w) = self.offhand_weapon(who) else { return Vec::new() };
        let thrown = w.has(crate::defs::WeaponProperty::Thrown) && w.thrown_ft.is_some() && w.ranged.is_none();
        // (The hero's attacks are made from his weapon and training, anyone else's with its stat block's scores.)
        let mut v = match who {
            Who::HERO => {
                let mut v = vec![self.weapon_spec(&w, true, false)];
                if thrown {
                    v.push(self.weapon_spec(&w, true, true));
                }
                v
            }
            _ => self.npc_offhand_specs(who, &w, thrown),
        };
        v.retain(|s| s.burst_save.is_none() || s.thrown);
        let name = self.offhand_item(who).and_then(|id| self.project.db.item(&id).map(|d| crate::lang::tr(&d.name))).unwrap_or_default();
        for s in &mut v {
            s.offhand = true;
            s.name = name.clone();
        }
        v
    }

    /// A character's bonus attacks with weapon `w` in its left hand, from its stat block: the
    /// better of STR and DEX for a finesse weapon (else STR), its proficiency bonus (a party
    /// member's only with proficiency in the weapon), the weapon's +N.
    fn npc_offhand_specs(&self, who: Who, w: &crate::defs::Weapon, thrown: bool) -> Vec<AttackSpec> {
        use crate::classes::FightingStyle as F;
        use crate::defs::WeaponProperty as P;
        let Some(b) = self.who_block(who) else { return Vec::new() };
        let Some(d) = self.offhand_item(who).and_then(|id| self.project.db.item(&id)) else { return Vec::new() };
        let m = |a: Ability| b.abilities.modifier(a);
        let ability = if w.has(P::Finesse) && m(Ability::Dex) > m(Ability::Str) { Ability::Dex } else { Ability::Str };
        let classed = who.npc().is_some_and(|uid| self.member_class(uid).is_some());
        let proficient = !classed || crate::srd::equipment::weapon_proficient(|p| b.proficiencies.iter().any(|x| crate::srd::abilities::proficiency_id(x) == p), w, &d.srd);
        let prof = if proficient { crate::srd::abilities::proficiency_bonus(b.proficiency_level()) } else { 0 };
        let t = self.who_traits(who);
        let style = t.as_ref().is_some_and(|t| t.styles.contains(&F::TwoWeaponFighting));
        let magic = self.item_bonus(who, &d.id);
        let md = m(ability);
        let dmg = crate::hands::offhand_damage_mod(md, style) + magic +t.as_ref().map_or(0, |t| t.bonus(crate::classes::BonusTo::Damage));
        let bonus = md + prof + magic + t.as_ref().map_or(0, |t| t.bonus(crate::classes::BonusTo::Attack));
        let dice = if dmg == 0 || w.burst_save.is_some() { w.damage_dice() } else { format!("{}{dmg:+}", w.damage_dice()) };
        let hit = if d.magic.is_some() || b.features.iter().any(|f| f.name.eq_ignore_ascii_case("Magic Weapons")) {
            crate::srd::HitKind::Magical
        } else if d.silvered {
            crate::srd::HitKind::Silvered
        } else {
            crate::srd::HitKind::Plain
        };
        let crit_on = t.as_ref().map_or(20, |t| t.crit_from).min(20);
        let mastery = if classed { self.mastery_for(who, &d.id) } else { None };
        let strike = AttackSpec { bonus, dice, damage_type: w.damage_type, reach: w.reach_tiles(), crit_on, effect: w.effect.clone(), ability: Some(ability), finesse: w.has(P::Finesse), hit, anim: w.hit_anim.clone(), mastery, ability_mod: md, burst_save: w.burst_save, harms: w.harms.clone(), ..Default::default() };
        let mut v = vec![strike.clone()];
        if thrown {
            let (n, l) = w.thrown_ft.unwrap_or((20, 60));
            v.push(AttackSpec { ranged: true, reach: 0, range: (n / 5).max(1) as i32, long: (l / 5).max(1) as i32, projectile: Some(ShotLook::Picture(d.icon.clone())), thrown: true, effect: w.effect.clone().filter(|_| w.burst_save.is_some()), ..strike });
        }
        v
    }

    /// The hero's attack with weapon `w` (`offhand`: no ability modifier on the damage; `thrown`:
    /// a thrown weapon's ranged attack) by the SRD: finesse (STR or DEX, the better), versatile
    /// (its larger die with the off-hand free), reach, heavy (disadvantage for the Small),
    /// loading, the proficiency bonus only with proficiency.
    pub(in crate::runtime) fn weapon_spec(&self, w: &crate::defs::Weapon, offhand: bool, thrown: bool) -> AttackSpec {
        use crate::classes::FightingStyle as F;
        use crate::defs::WeaponProperty as P;
        let t = self.hero_traits().unwrap_or_default();
        let ranged = w.ranged.is_some() || thrown;
        let unarmed = self.current_weapon().is_none() && !offhand;
        let (str_m, dex_m) = (self.world.person.abilities.modifier(Ability::Str), self.world.person.abilities.modifier(Ability::Dex));
        let ability = if w.has(P::Finesse) {
            if dex_m > str_m { Ability::Dex } else { Ability::Str }
        } else if w.ranged.is_some() {
            Ability::Dex
        } else {
            Ability::Str
        };
        let mut m = self.world.person.abilities.modifier(ability);
        // Shillelagh: a melee weapon's new die, the spellcasting ability, magical hits.
        // (The right hand's weapon: the spell names one weapon.)
        let shillelagh = if ranged || unarmed || offhand { None } else { conditions::buffs(&self.world.hero.effects).find_map(|b| if let conditions::Buff::WeaponDie { dice } = b { Some(dice.clone()) } else { None }) };
        if shillelagh.is_some() {
            m = m.max(self.spell_mod(Who::HERO));
        }
        let free_hand = self.world.hero.equipment.item(crate::defs::EquipSlot::Offhand).is_none();
        let mut base_dice = if !offhand && !thrown && w.has(P::Versatile) && !w.versatile.is_empty() && free_hand { w.versatile.clone() } else { w.damage_dice() };
        if let Some(d) = &shillelagh {
            base_dice = d.clone();
        }
        // Martial Arts: an unarmed strike with DEX if better, the class's martial arts die.
        if unarmed && t.martial_arts {
            m = m.max(dex_m);
            let die = self.who_number(Who::HERO, "martial_arts.dice_value").max(4);
            base_dice = format!("1d{die}");
        }
        // Alter Self's claws or horns: their die on a bare hand, the spellcasting ability if better.
        let grown = if unarmed { conditions::buffs(&self.world.hero.effects).find_map(|b| if let conditions::Buff::NaturalWeapon { dice, damage_type } = b { Some((dice.clone(), *damage_type)) } else { None }) } else { None };
        if let Some((d, _)) = &grown {
            m = m.max(self.spell_mod(Who::HERO));
            base_dice = d.clone();
        }
        // The proficiency bonus with proficiency in the weapon (bare hands always).
        let slot = if offhand { crate::defs::EquipSlot::Offhand } else { crate::defs::EquipSlot::Weapon };
        let srd = self.world.hero.equipment.item(slot).and_then(|id| self.project.db.item(id)).map_or(String::new(), |d| d.srd.clone());
        let proficient = unarmed || crate::srd::equipment::weapon_proficient(|p| self.world.is_proficient(p), w, &srd);
        let prof = if proficient { crate::srd::abilities::proficiency_bonus(self.world.player_level()) } else { 0 };
        // The off-hand adds a positive modifier only with Two-Weapon Fighting.
        let dmg_mod = if offhand { crate::hands::offhand_damage_mod(m, t.styles.contains(&F::TwoWeaponFighting)) } else { m };
        // Magic: the weapon's +N (its ammunition's when shooting), the items' bonuses.
        let mut magic = if unarmed { 0 } else { self.world.hero.equipment.item(slot).map_or(0, |id| self.item_bonus(Who::HERO, id)) };
        // What makes the hit: a magic or silvered weapon, or the ammunition shot.
        let mut made_of: Vec<String> = if unarmed { Vec::new() } else { self.world.hero.equipment.item(slot).map(str::to_string).into_iter().collect() };
        if let Some(r) = w.ranged.as_ref().filter(|r| !r.ammo.is_empty() && !thrown) {
            if let Some((ammo, ..)) = self.next_ammo(Who::HERO, &r.ammo) {
                magic += self.item_bonus(Who::HERO, &ammo);
                made_of.push(ammo);
            }
        }
        let made = |f: &dyn Fn(&crate::defs::ItemDef) -> bool| made_of.iter().any(|id| self.project.db.item(id).is_some_and(f));
        let hit = if shillelagh.is_some() || made(&|d| d.magic.is_some()) {
            crate::srd::HitKind::Magical
        } else if made(&|d| d.silvered) {
            crate::srd::HitKind::Silvered
        } else {
            crate::srd::HitKind::Plain
        };
        let dmg_mod = dmg_mod + magic + t.bonus(crate::classes::BonusTo::Damage);
        // (A net does no damage: no modifier on its 0. What bursts does its dice alone.)
        let dice = if dmg_mod == 0 || srd == "net" || w.burst_save.is_some() { base_dice } else { format!("{base_dice}{dmg_mod:+}") };
        let (range, long) = match (&w.ranged, thrown) {
            (_, true) => w.thrown_ft.map_or((4, 12), |(n, l)| ((n / 5).max(1) as i32, (l / 5).max(1) as i32)),
            (Some(r), _) => (r.range.round() as i32, if r.long_range > 0.0 { r.long_range } else { r.range * 2.0 }.round() as i32),
            (None, _) => (0, 0),
        };
        // (Heavy, SRD 5.2.1: disadvantage without Strength 13 for a melee weapon, Dexterity 13 for a ranged one.)
        let heavy = w.has(P::Heavy) && self.world.person.abilities.score(if w.ranged.is_some() { Ability::Dex } else { Ability::Str }) < 13;
        // (Its mastery, when the hero's Weapon Mastery covers it; bare hands have none.)
        let mastery = if unarmed { None } else { self.world.hero.equipment.item(slot).and_then(|id| self.mastery_for(Who::HERO, id)) };
        let item_icon = self.world.hero.equipment.item(slot).and_then(|id| self.project.db.item(id)).map(|d| ShotLook::Picture(d.icon.clone()));
        AttackSpec {
            name: String::new(),
            // (Archery: +2 to ranged attacks.)
            bonus: m + prof + magic + t.bonus(crate::classes::BonusTo::Attack) + if w.ranged.is_some() && t.styles.contains(&F::Archery) { 2 } else { 0 },
            dice,
            damage_type: grown.map_or(w.damage_type, |g| Some(g.1)),
            ranged,
            reach: if ranged { 0 } else { w.reach_tiles() },
            range,
            long,
            // (Improved / Superior Critical.)
            crit_on: t.crit_from.min(20),
            effect: w.effect.clone(),
            projectile: if thrown { item_icon } else { w.ranged.as_ref().map(|r| ShotLook::Picture(r.projectile.clone())) },
            thrown,
            brutal: if ranged { 0 } else { t.brutal_dice },
            // (Great Weapon Fighting: a melee weapon in both hands, two-handed or versatile.)
            reroll_low: !ranged && !offhand && (w.has(P::TwoHanded) || (w.has(P::Versatile) && free_hand)) && t.styles.contains(&F::GreatWeaponFighting),
            ability: Some(ability),
            spell: false,
            flurry: false,
            finesse: w.has(P::Finesse),
            loading: w.has(P::Loading),
            disadvantage: heavy,
            hit,
            poison: self.coated_attack(&made_of),
            net: srd == "net",
            anim: w.hit_anim.clone(),
            mastery,
            ability_mod: m,
            burst_save: w.burst_save,
            harms: w.harms.clone(),
            ..Default::default()
        }
    }

    /// A combatant's melee attack (opportunity attacks, readied ones).
    pub(in crate::runtime) fn melee_spec(&self, who: Who) -> Option<AttackSpec> {
        self.attack_specs(who).into_iter().find(|s| !s.ranged)
    }

    /// `who`'s attacks when no throw was chosen: those that aren't throws, or the throw when it has nothing else (a flask in its hand).
    pub(in crate::runtime) fn plain_specs(&self, who: Who) -> Vec<AttackSpec> {
        let mut specs = self.attack_specs(who);
        if specs.iter().any(|s| !s.thrown) {
            specs.retain(|s| !s.thrown);
        }
        specs
    }

    /// The attack `spec` can make on `target` from where `who` stands, or why not.
    pub(in crate::runtime) fn can_attack(&self, who: Who, target: Who, spec: &AttackSpec) -> Result<(), &'static str> {
        // Charmed: never against the charmer.
        if self.charmed_by(who) == Some(target) {
            return Err("Charmed");
        }
        if self.harmless(who) {
            return Err("Not in this shape");
        }
        if self.parted(who, target) {
            return Err(if self.walled_in(who, target) { "Out of reach: inside a creature" } else { "Out of reach: not in this world" });
        }
        let dist = self.who_dist(who, target);
        if spec.ranged {
            if dist > spec.long.max(spec.range) {
                return Err("Out of range");
            }
            if self.cover(who, target) == Cover::Total {
                return Err("No line of sight");
            }
        } else if dist > spec.reach.max(1) {
            return Err("Out of reach");
        } else if self.chasm_apart(who, target) {
            // (One at the bottom of a chasm, the other above: `chasms.rs`.)
            return Err("Out of reach: the chasm");
        } else if self.out_of_melee_height(who, target) {
            // (Levitate: up in the air, out of a blade's reach.)
            return Err("Out of reach: it hangs in the air");
        } else if self.spaces_walled_off((self.space_anchor(who), self.space_n(who)), (self.space_anchor(target), self.space_n(target))) {
            // (A long reach goes through no wall and no shut door.)
            return Err("No line of sight");
        }
        Ok(())
    }

    /// The cheapest tile of `reach` from which `who` can attack `target` with one of its attacks
    /// that aren't throws (what a click on a foe out of reach walks to): next to it for a blade, a
    /// tile in range that sees it for a bow (a foe behind a stall: around the stall, not up to
    /// the foe). On a tie the farther from the target.
    pub(in crate::runtime) fn attack_spot(&self, who: Who, target: Who, reach: &Reach) -> Option<TilePos> {
        let specs = self.plain_specs(who);
        let (mn, ta, tn) = (self.space_n(who), self.space_anchor(target), self.space_n(target));
        let from = |p: TilePos| {
            let dist = rules::space_dist(rules::space_anchor(p, mn), mn, ta, tn);
            // (No attack of its own but throws: next to it, as before.)
            let cover = self.cover_from(p, who, target);
            let high = self.out_of_melee_height(who, target);
            let ok = if specs.is_empty() { dist <= 1 && !high } else { specs.iter().any(|s| if s.ranged { dist <= s.long.max(s.range) && cover != Cover::Total } else { dist <= s.reach.max(1) && !high && !self.spaces_walled_off((rules::space_anchor(p, mn), mn), (ta, tn)) }) };
            ok.then_some((cover, dist))
        };
        reach.iter().filter_map(|(p, (cost, _))| from(*p).map(|(c, d)| (*p, *cost, c, d))).min_by_key(|(p, cost, c, d)| (*cost, *c, -d, *p)).map(|(p, ..)| p)
    }

    /// The cover `target` has against `who`: lines from the attacker's tile centre to the
    /// target tile's corners, blocked by walls, tall props and other creatures.
    pub(in crate::runtime) fn cover(&self, who: Who, target: Who) -> Cover {
        // (A big attacker: from the tile of its space that sees best.)
        self.who_space(who).into_iter().map(|a| self.cover_from(a, who, target)).min().unwrap_or_default()
    }

    /// Whether nothing (a wall, a tall thing) stands between `who` and tile `t`.
    pub(in crate::runtime) fn clear_way(&self, who: Who, t: TilePos) -> bool {
        let ts = self.ts();
        let (a, n) = (self.space_anchor(who), self.space_n(who));
        let space = rules::footprint(a, n);
        let from = vec2((a.0 as f32 + n as f32 / 2.0) * ts, (a.1 as f32 + n as f32 / 2.0) * ts);
        let to = vec2((t.0 as f32 + 0.5) * ts, (t.1 as f32 + 0.5) * ts);
        crate::grid::line_tiles(from, to, ts).filter(|p| !space.contains(p)).all(|p| !self.blocks_shot(p.0, p.1))
    }

    /// The corners of the space of `n` tiles at `t` cover is told by (a little inside it).
    fn cover_corners(&self, t: TilePos, n: i32) -> [Vec2; 4] {
        let ts = self.ts();
        let (inset, size) = (0.15 * ts, n as f32 * ts);
        [(inset, inset), (size - inset, inset), (inset, size - inset), (size - inset, size - inset)].map(|(dx, dy)| vec2(t.0 as f32 * ts + dx, t.1 as f32 * ts + dy))
    }

    /// Whether walls, shut doors or other tall things stand all the way across between the space `a` (its first tile, its size) and
    /// the space `b`, as for a shot (total cover, creatures aside): no reach goes through. Low things (a table, a fence) stop none, and
    /// spaces side by side always meet.
    pub(in crate::runtime) fn spaces_walled_off(&self, a: (TilePos, i32), b: (TilePos, i32)) -> bool {
        if rules::space_dist(a.0, a.1, b.0, b.1) <= 1 {
            return false;
        }
        let space = rules::footprint(b.0, b.1);
        !self.line_open(a, b, |_, p| space.contains(&p) || !self.blocks_shot(p.0, p.1))
    }

    /// Whether one of the lines from the middles of space `a`'s tiles to the corners of space `b` is open: `step` says it of each step
    /// from a tile to the next.
    fn line_open(&self, a: (TilePos, i32), b: (TilePos, i32), step: impl Fn(TilePos, TilePos) -> bool) -> bool {
        let ts = self.ts();
        let corners = self.cover_corners(b.0, b.1);
        rules::footprint(a.0, a.1).into_iter().any(|from| {
            corners.iter().any(|to| {
                let mut was = from;
                crate::grid::line_tiles(vec2((from.0 as f32 + 0.5) * ts, (from.1 as f32 + 0.5) * ts), *to, ts).all(|p| step(std::mem::replace(&mut was, p), p))
            })
        })
    }

    /// Whether walls, shut doors or other tall things hide the place at tile `t` from `who`: the lines of [`Self::spaces_walled_off`], for
    /// a look at the ground. A thin wall counts where it stands, on the edge of its tile: it hides that tile's floor from across it, also
    /// from the tile beside it, and not from one who looks along it.
    pub(in crate::runtime) fn place_walled_off(&self, who: Who, t: TilePos) -> bool {
        let occ = &self.loaded.occupancy;
        let tall = |p: TilePos| self.blocks_shot(p.0, p.1);
        // (Of a thin wall's tile the floor is open, unless something else tall stands there.)
        let stops = |p: TilePos| tall(p) && !(occ.thin(p.0, p.1) && !occ.has(p.0, p.1, crate::runtime::occupancy::OCC_PROP));
        // (Nor is there a place to see inside a wall; whoever stands there, in a high-backed chair, is no wall.)
        let taken = self.who_at(t).is_some();
        !self.line_open((self.space_anchor(who), self.space_n(who)), (t, 1), |was, p| {
            // (Exactly through the corner two walls touch at.)
            let squeezed = was.0 != p.0 && was.1 != p.1 && stops((p.0, was.1)) && stops((was.0, p.1));
            let across = occ.step_cut(was, p) && (tall(was) || tall(p));
            (!stops(p) || (p == t && taken)) && !squeezed && !across
        })
    }

    /// The cover `target` would have against `who` standing on tile `a`.
    pub(in crate::runtime) fn cover_from(&self, a: TilePos, who: Who, target: Who) -> Cover {
        // (Arcane Hand's Interposing Hand between the two: half cover at least, however near they are.)
        let tag = self.who_tag(who);
        let hand = conditions::buffs(self.who_conditions(target)).any(|b| matches!(b, conditions::Buff::Interposed { mark } if *mark == tag));
        let cover = self.cover_on_way(a, who, target);
        if hand { cover.max(Cover::Half) } else { cover }
    }

    /// [`Self::cover_from`] by what stands on the way alone.
    fn cover_on_way(&self, a: TilePos, who: Who, target: Who) -> Cover {
        // (Inside the target there is nothing in the way.)
        if self.swallower(who) == Some(target) {
            return Cover::None;
        }
        let ts = self.ts();
        // (The target's whole space: a big creature's square.)
        let (t, n) = (self.space_anchor(target), self.space_n(target));
        if rules::space_dist(a, 1, t, n) <= 1 {
            return Cover::None;
        }
        let space = rules::footprint(t, n);
        let from = vec2((a.0 as f32 + 0.5) * ts, (a.1 as f32 + 0.5) * ts);
        let creatures: Vec<TilePos> = self.fighter_tiles(who).into_iter().filter(|(w, _, _)| *w != target && *w != who).map(|(_, _, p)| p).collect();
        let corners = self.cover_corners(t, n);
        // Walls and tall props block lines; creatures in the way give half cover at most (the SRD).
        let (mut walls, mut creature) = (0, false);
        for to in corners {
            let (mut wall, mut body) = (false, false);
            for p in crate::grid::line_tiles(from, to, ts).filter(|p| *p != a && !space.contains(p)) {
                wall |= self.blocks_shot(p.0, p.1) || self.loaded.occupancy.has(p.0, p.1, super::occupancy::OCC_HIGH);
                body |= creatures.contains(&p);
            }
            if wall {
                walls += 1;
            } else if body {
                creature = true;
            }
        }
        let cover = Cover::of_lines(walls, corners.len());
        if creature && cover < Cover::Half {
            Cover::Half
        } else {
            cover
        }
    }

    /// Who charmed `who` (still in the fight), if anyone.
    pub(in crate::runtime) fn charmed_by(&self, who: Who) -> Option<Who> {
        self.who_of_tag(conditions::origin_of(self.who_conditions(who), Condition::Charmed))
    }

    /// The source of `who`'s fear while it can see it (the frightened condition's rules count
    /// only then); None = not frightened, the source unknown or out of sight.
    pub(in crate::runtime) fn fear_in_sight(&self, who: Who) -> Option<Who> {
        let s = self.who_of_tag(conditions::origin_of(self.who_conditions(who), Condition::Frightened))?;
        let gone = self.fight.as_ref().and_then(|c| c.fighter(s)).is_none_or(|f| f.out);
        (!gone && self.cover(who, s) != Cover::Total).then_some(s)
    }

    /// `who`'s condition rules in a fight: frightened counts only while its source is in sight
    /// (an unknown source: always).
    fn fight_rules(&self, who: Who) -> conditions::Rules {
        let list = self.who_conditions(who);
        let fear_by = conditions::origin_of(list, Condition::Frightened);
        if conditions::has(list, Condition::Frightened) && !fear_by.is_empty() && self.fear_in_sight(who).is_none() {
            let calm: Vec<_> = list.iter().filter(|a| a.condition != Some(Condition::Frightened)).cloned().collect();
            return conditions::rules(&calm);
        }
        conditions::rules(list)
    }

    /// The situation of an attack (for advantage and disadvantage).
    fn situation(&self, who: Who, target: Who, spec: &AttackSpec) -> AttackSituation {
        let dist = self.who_dist(who, target);
        let me = self.fight_rules(who);
        let them = conditions::rules(self.who_conditions(target));
        let c = self.fight.as_ref();
        let my_side = c.and_then(|c| c.fighter(who)).map(|f| f.side);
        let enemy_adjacent = c.is_some_and(|c| {
            c.order.iter().any(|f| Some(f.side) != my_side && !f.out && !f.down && self.who_dist(f.who, who) <= 1 && conditions::can_act(self.who_conditions(f.who)))
        });
        AttackSituation {
            ranged: spec.ranged,
            adjacent: dist <= 1,
            enemy_adjacent,
            long_range: spec.ranged && dist > spec.range,
            attacker_disadvantage: me.attack_disadvantage || spec.disadvantage || (!spec.spell && self.who_armor_untrained(who)) || self.grappled_elsewhere(who, target) || self.attack_baned(who, spec) || self.cursed_against(who, target),
            // (Unseen: invisible, hidden, or the target can't see it: darkness, fog.)
            // (Truesight, blindsight, See Invisibility: the invisible are seen; can_see knows.)
            attacker_unseen: c.and_then(|c| c.fighter(who)).is_some_and(|f| f.hidden && !self.perceives(target, who)) || !self.can_see(target, who),
            target_prone: conditions::has(self.who_conditions(target), Condition::Prone),
            target_helpless: conditions::has(self.who_conditions(target), Condition::Restrained) || them.str_dex_saves_fail || them.blinded,
            target_unseen: !self.can_see(who, target),
            // (Dodge: only against an attacker it can see; lost when incapacitated or at speed 0. SRD 5.2.1.)
            target_dodging: self.dodge_holds(target) && self.can_see(target, who),
            // The Grappler feat: advantage against the creature it grapples (counted as a helping hand).
            // (And Reckless Attack: the attacker's on its STR melee attacks, the target's on all.)
            // (Pack Tactics: an ally of the attacker's next to the target.)
            helped: c.is_some_and(|c| c.helped.contains(&target)) || (c.and_then(|c| c.fighter(who)).is_some_and(|f| f.grappling == Some(target)) && self.has_grapple_advantage(who)) || self.reckless_edge(who, target, spec) || self.pack_tactics(who, target),
        }
    }

    /// Whether a bane on `who` gives this attack of its disadvantage (Heat Metal, Vicious Mockery's next one, Ray of
    /// Enfeeblement on Strength's).
    fn attack_baned(&self, who: Who, spec: &AttackSpec) -> bool {
        conditions::buffs(self.who_conditions(who)).any(|b| conditions::attack_bane(b, spec.ability, !spec.ranged && !spec.spell))
    }

    /// Whether a curse gives `who` disadvantage on its attacks against `target` alone (Bestow Curse).
    fn cursed_against(&self, who: Who, target: Who) -> bool {
        let tag = self.who_tag(target);
        conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::AttacksOn { mark } if *mark == tag))
    }

    /// The banes on `who`'s next attack roll alone (Vicious Mockery) are spent by this one.
    fn spend_attack_banes(&mut self, who: Who, spec: &AttackSpec) {
        let strength = !spec.ranged && !spec.spell;
        if let Some(l) = self.who_conditions_mut(who) {
            l.retain(|a| !a.buff.as_ref().is_some_and(|b| matches!(b, conditions::Buff::Disadvantage { once: true, .. }) && conditions::attack_bane(b, spec.ability, strength)));
        }
    }

    /// Whether `who` could make an opportunity attack: it can act and nothing keeps it from it (Shocking Grasp).
    pub(super) fn can_strike_leaving(&self, who: Who) -> bool {
        let list = self.who_conditions(who);
        conditions::can_act(list) && !conditions::buffs(list).any(|b| matches!(b, conditions::Buff::NoOpportunity | conditions::Buff::Indifferent))
    }

    /// `who` makes a foe roll a saving throw, or attacks it: a rage goes on (SRD 5.2.1, *Rage*).
    pub(super) fn forces_save(&mut self, who: Who, target: Who) {
        let side = |w: Who| self.fight.as_ref().and_then(|c| c.fighter(w)).map(|f| f.side);
        if side(who) == side(target) {
            return;
        }
        if let Some(fx) = self.fx_mut(who) {
            fx.rage_kept = true;
        }
    }

    /// Whether `who`'s Dodge holds: it took the action, can act and can move (SRD 5.2.1, *Dodge*).
    pub(in crate::runtime) fn dodge_holds(&self, who: Who) -> bool {
        self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.dodging) && conditions::can_act(self.who_conditions(who)) && self.who_speed(who) > 0
    }

    /// Whether `who` is grappled by someone other than `target` (SRD 5.2.1, *Grappled*: disadvantage on attacks against
    /// any target but the grappler). A grapple whose grappler is unknown counts for nobody.
    pub(in crate::runtime) fn grappled_elsewhere(&self, who: Who, target: Who) -> bool {
        let list = self.who_conditions(who);
        let by = conditions::origin_of(list, Condition::Grappled);
        conditions::has(list, Condition::Grappled) && grappled_disadvantage(by, &self.who_tag(target))
    }

    /// The chance (0-1) `spec` hits `target` (the UI).
    pub(in crate::runtime) fn hit_chance(&self, who: Who, target: Who, spec: &AttackSpec) -> f32 {
        let spec = &self.buffed(who, spec);
        let mut odds = rules::odds(&self.situation(who, target, spec));
        odds.advantage |= self.steady(who);
        let mode = odds.mode();
        let ac = self.who_ac(target) + self.cover(who, target).ac_bonus();
        rules::AttackRoll::chance(spec.bonus, ac, mode)
    }

    /// Rolls an attack of `who` on `target` and applies its damage and condition (the
    /// reactions to it in between, `reactions.rs`: an asked one holds the attack).
    pub(in crate::runtime) fn make_attack(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        // (What is seen of it waits for its blow while it is made; an attack it makes in turn, Cleave's, has its own.)
        let outer = self.shown.hold.take();
        let made = self.attack_roll(who, target, spec);
        self.shown.hold = outer;
        made
    }

    /// [`Self::make_attack`]: the roll and what follows.
    fn attack_roll(&mut self, who: Who, target: Who, spec: &AttackSpec) -> bool {
        // (Time Stop ends when its caster attacks another.)
        self.time_stop_broken(who, target);
        // Sanctuary, Mirror Image: the attack may be over before its roll.
        if self.defences_before(who, target, spec) {
            return false;
        }
        // A net (SRD 5.2.1, gear): no attack roll, a Dexterity save (`throwing.rs`).
        if spec.net {
            return self.throw_net(who, target, spec);
        }
        let mut spec = self.buffed(who, spec);
        // (A charge counts for the attack right after it.)
        spec.run_ft = self.run_ft(who, target);
        if let Some(c) = self.fight.as_mut().filter(|c| c.current().who == who) {
            c.turn.run.clear();
        }
        // (Bless / Bane: a die on the attack roll.)
        spec.bonus += self.buff_roll(who, true) - self.corroded_weapon(who, &spec);
        let spec = &spec;
        let sit = self.situation(who, target, spec);
        let mut odds = rules::odds(&sit);
        self.spend_attack_banes(who, spec);
        // (A buff's advantage on the next attack, spent by it; attacks at an exposed target:
        // Guiding Bolt's once, Shining Smite's; Blur, Protection from Evil and Good.)
        odds.advantage |= self.take_next_attack(who, target);
        odds.advantage |= self.take_exposed(target);
        // (Foresight: advantage on its attack rolls.)
        odds.advantage |= conditions::buffs(self.who_conditions(who)).any(|b| matches!(b, conditions::Buff::Advantage { attacks: true, .. }));
        // (A hobgoblin captain's Aura of Authority.)
        odds.advantage |= self.rallied(who);
        odds.disadvantage |= self.defence_disadvantage(who, target);
        // (Escape the Horde: opportunity attacks at it have disadvantage.)
        odds.disadvantage |= self.resolving.opportunity && self.who_traits(target).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::EscapeTheHorde));
        // (Weapon mastery: its Vex on the target, a Sap on it; spent by this roll.)
        let (vex, sap) = self.mastery_odds(who, target);
        (odds.advantage, odds.disadvantage) = (odds.advantage || vex, odds.disadvantage || sap);
        // (Steady Aim: this turn's next attack roll, whatever it is.)
        if self.steady(who) {
            odds.advantage = true;
            if let Some(c) = &mut self.fight {
                c.turn.steady = false;
            }
        }
        let mode = odds.mode();
        let cover = self.cover(who, target);
        let ac = self.who_ac(target) + cover.ac_bonus();
        let auto_crit = sit.adjacent && conditions::rules(self.who_conditions(target)).hits_crit;
        let mut roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
        // (Lucky: a natural 1 is rolled again.)
        if roll.d20 == 1 && self.who_traits(who).is_some_and(|t| t.riders.contains(&crate::classes::FeatureEffect::Lucky)) {
            roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
        }
        let attack_rec = |label: &str, roll: &rules::AttackRoll| crate::srd::RollRecord { label: label.to_string(), id: "attack".into(), dice: format!("d20 ({})", roll.other.map_or(roll.d20.to_string(), |o| format!("{}/{o}", roll.d20))), modifier: spec.bonus as i64, total: roll.total as i64, dc: ac, success: Some(roll.hit), natural: if roll.d20 == 20 || roll.d20 == 1 { roll.d20 as u8 } else { 0 }, mode };
        let mut label = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("attack"));
        // (Heroic Inspiration: the hero's (a party member's) missed attack is rolled again, SRD 5.2.1; the miss stays in the log.)
        if !roll.hit && self.holds_inspiration(who) && self.spend_heroic(who) {
            self.world.log_roll(attack_rec(&label, &roll));
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("heroic inspiration"));
            if let Some(c) = &mut self.fight {
                c.log(line);
            }
            roll = rules::attack(spec.bonus, ac, mode, spec.crit_on, auto_crit);
            label = format!("{label} ({})", crate::state::HEROIC_REROLL);
        }
        // Boon of Combat Prowess: a miss hits instead, once until its next turn.
        if !roll.hit && self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::HitOnMiss).then_some(())).is_some() && self.once(who, "hit-on-miss") {
            roll.hit = true;
            let line = format!("{}: {}", self.who_name(who), crate::lang::tr_ui("Peerless Aim"));
            if let Some(c) = &mut self.fight {
                c.log(line);
            }
        }
        // Autoplay `crit always|never`: the hits of the player's side.
        let party = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.side == Side::Party);
        if let (true, Some(always)) = (party && roll.hit, self.juice.crit_mode) {
            roll.crit = always;
        }
        // Bardic Inspiration; attacking an enemy keeps a rage going.
        self.inspire_attack(who, &mut roll);
        self.forces_save(who, target);
        self.note_unseen_blow(who, target);
        // Attacking gives a hidden attacker away; Help is used up.
        if let Some(c) = &mut self.fight {
            if let Some(f) = c.fighter_mut(who) {
                f.hidden = false;
            }
            c.helped.retain(|w| *w != target);
        }
        self.acted_openly(who);
        let (aname, tname) = (self.who_name(who), self.who_name(target));
        let weapon = if spec.name.is_empty() { String::new() } else { format!(" ({})", spec.name) };
        let result = if roll.crit {
            crate::lang::tr_ui("critical hit").into_owned()
        } else if roll.hit {
            crate::lang::tr_ui("hit").into_owned()
        } else {
            crate::lang::tr_ui("miss").into_owned()
        };
        let cover_text = if cover == Cover::None { String::new() } else { format!(" [{}]", crate::lang::tr_ui(cover.id())) };
        let line = format!("{aname} > {tname}{weapon}: {}{cover_text}: {result}", roll.text());
        self.world.log_roll(attack_rec(&label, &roll));
        let logged = line.clone();
        if let Some(c) = &mut self.fight {
            c.log(line);
        }
        // Face the target; a ranged attack flies.
        let (from, to) = (self.who_pos(who), self.who_pos(target));
        let d = to - from;
        if let Some(f) = Facing::from_vec(d.x, d.y) {
            match self.who_index(who) {
                None => self.player_mut().facing = f,
                Some(i) => self.loaded.entities[i].body.facing = f,
            }
        }
        // Its attack clip, once (a spell's attack: none, casting has no clip of its own). What is seen and heard of
        // the attack waits for the clip's blow, a shot's for its arrival (`shown.rs`): the rules are decided now.
        if !spec.spell {
            if let Some(i) = self.who_index(who) {
                self.loaded.entities[i].fighter.strike_melee = !spec.ranged;
            }
            self.start_fight_strike(who);
            self.shown.hold = self.blow_hold(who, target, spec);
            if self.holding() {
                let hp = self.who_hp(target).0;
                self.show(Show::Target(target, hp));
            }
        }
        // (From the hand that shoots or throws to the target's chest; past it on a miss; it leaves the hand at the blow.)
        if let Some(p) = &spec.projectile {
            let hand = spec.from.map_or_else(|| self.body_points(who, spec.offhand).0, |w| self.body_points(w, false).1);
            let (_, chest) = self.body_points(target, false);
            let (shots, wait) = (self.effects.projectiles.len(), self.shots_land());
            self.show(Show::Shot(hand, chest, roll.hit, self.who_look_scale(target), p.clone()));
            // (An orb's leap sets off when the orb is there, and what it does is seen where it lands.)
            if spec.from.is_some() {
                self.leap_holds(shots, wait, target);
            } else if spec.spell {
                // (A bolt from the caster's hand: what it does is seen when it arrives, as a weapon's shot.)
                self.leap_holds(shots, 0.0, target);
            }
        }
        self.show(Show::Sound(self.project.config.sfx.attack.clone()));
        // A thrown weapon leaves the hand and lands next to the target (hit or miss).
        if spec.thrown {
            self.after_throw(who, target, spec);
        }
        if !roll.hit {
            let head = (to, self.ts() * 1.1);
            self.miss_number(head);
            // (Graze: damage on a miss.)
            self.mastery_miss(who, target, spec);
            self.resolving.missed = true;
            return false;
        }
        // The target's reaction to the hit (Shield, Parry, Uncanny Dodge…).
        let react = match self.hit_reaction(who, target, spec, &roll, &logged) {
            reactions::ReactNow::Wait => return true,
            reactions::ReactNow::Use(c) => c,
            reactions::ReactNow::None => reactions::ReactChoice::Pass,
        };
        self.land_attack(who, target, spec, roll, logged, react)
    }

    /// A hit's damage and what comes with it, after the target's reaction `react`: a Shield or
    /// Parry that raises the AC above the roll turns it into a miss.
    pub(super) fn land_attack(&mut self, who: Who, target: Who, spec: &AttackSpec, roll: rules::AttackRoll, logged: String, react: reactions::ReactChoice) -> bool {
        let mode = roll.mode;
        let to = self.who_pos(target);
        if self.ac_reaction(target, react, &roll) {
            // (Its shot, flying at the chest, passes by instead.)
            self.shot_turns_to_miss();
            if let Some(l) = self.fight.as_mut().and_then(|c| c.log.iter_mut().rev().find(|l| **l == logged)) {
                l.push_str(&format!(" > {}", crate::lang::tr_ui("miss")));
            }
            let head = (to, self.ts() * 1.1);
            self.miss_number(head);
            self.mastery_miss(who, target, spec);
            self.resolving.missed = true;
            return false;
        }
        // (Holy water on one who is neither a Fiend nor an Undead: nothing at all, and no save.)
        if !self.harmed_by(target, spec) {
            self.resolving.said = Some(super::Said::Onto(logged));
            self.resolving.taken = self.combat_damage_parts(target, &[(0, spec.damage_type)], roll.crit, Some(who), spec.hit);
            self.resolving.faces = Vec::new();
            let name = self.who_name(target);
            self.say_no_effect(&name);
            return true;
        }
        // Divine Smite: the hero is asked (by rule a critical hit).
        let (smite, smite_spell) = match self.smite_check(who, target, spec, &roll, &logged, react) {
            reactions::SmiteNow::Wait => return true,
            reactions::SmiteNow::Yes(slot) => (Some(slot), None),
            reactions::SmiteNow::Spell(id, slot) => (None, Some((id, slot))),
            reactions::SmiteNow::No => (None, None),
        };
        let dice = if roll.crit { rules::crit_dice(&spec.dice) } else { spec.dice.clone() };
        // (A net does no damage: it restrains; nor does an attack without dice: a roper's Tentacle.)
        let harmless = spec.net || spec.dice.trim().is_empty();
        let mut faces = Vec::new();
        let mut amount = if harmless { 0 } else { roll_faces(&dice, spec.reroll_low, &mut faces) };
        // Savage Attacker: once per turn a weapon's damage dice are rolled twice, the better counts.
        if !harmless && !spec.spell && self.who_rider(who, |e| (*e == crate::classes::FeatureEffect::SavageAttacker).then_some(())).is_some() && self.once(who, "savage") {
            let again = roll_damage(&dice, spec.reroll_low);
            self.fight_log(format!("{}: {} {amount} / {again}", self.who_name(who), crate::lang::tr_ui("Savage Attacker")));
            amount = amount.max(again);
        }
        // Brutal Critical: one more weapon die per step on a critical melee hit.
        if roll.crit && spec.brutal > 0 {
            if let Some((n, sides)) = first_dice(&spec.dice) {
                let _ = n;
                amount += roll_damage(&format!("{}d{sides}", spec.brutal), spec.reroll_low);
            }
        }
        // The attacker's riders (Sneak Attack…), the target's reaction (Deflect Attacks).
        amount += self.rider_damage(who, target, spec, mode, roll.crit);
        // (A die on its weapon's damage: Ray of Enfeeblement's 1d8 off.)
        if !spec.spell {
            amount = (amount + self.damage_die(who)).max(0);
        }
        let amount = self.react_to_hit(target, spec, amount, react);
        // More damage of other types (a dragon's bite's fire), doubled on a critical hit.
        let mut parts = vec![(amount, spec.damage_type)];
        for x in spec.extra.iter().filter(|x| x.moved_ft <= spec.run_ft && x.max_size.is_none_or(|z| self.who_size(target) <= z)) {
            let dice = if roll.crit { rules::crit_dice(&x.dice) } else { x.dice.clone() };
            parts.push((features::roll_or_zero(&dice), x.damage_type));
        }
        // Improved Divine Smite; Divine Smite's slot.
        parts.extend(self.melee_riders(who, spec, roll.crit));
        if let Some(slot) = smite {
            parts.push(self.smite_part(who, target, slot, roll.crit));
        }
        // (A smite spell, Shining Smite: its slot and bonus action, its damage with the hit's.)
        if let Some((id, slot)) = &smite_spell {
            parts.extend(self.smite_spell_damage(who, target, id, *slot, roll.crit));
        }
        // The buffs' damage on weapon hits (Divine Favor, Hunter's Mark, a smite).
        if !spec.spell {
            for (dice, t) in self.hit_buffs(who, target) {
                let dice = if roll.crit { rules::crit_dice(&dice) } else { dice };
                parts.push((roll_damage(&dice, false), t.or(spec.damage_type)));
            }
        }
        // (More damage of the hit's effects that no save stands before: a poisoned bow's.)
        for r in spec.riders.iter().filter(|r| Self::rider_joins(r) && (mode == Mode::Advantage || !r.with_advantage) && r.moved_ft <= spec.run_ft && r.max_size.is_none_or(|z| self.who_size(target) <= z)) {
            let dice = if roll.crit { rules::crit_dice(&r.dice) } else { r.dice.clone() };
            parts.push((roll_damage(&dice, false), r.damage_type));
        }
        // (Uncanny Dodge: half of all of it; Superior Hunter's Defense: resistance to a type of it.)
        self.dodge_hit(who, target, &mut parts, react);
        if react == reactions::ReactChoice::HuntersDefense {
            self.hunters_defense(target, &parts);
        }
        // (A flask that bursts on it: a saving throw for half of it, and none of its effect.)
        let burst_saved = spec.burst_save.is_some_and(|a| self.burst_save(who, target, a, &mut parts));
        let total: i32 = parts.iter().map(|p| p.0).sum();
        // The hit's animation on the target.
        if !spec.anim.is_empty() {
            self.show(Show::Anim(spec.anim.clone(), target));
        }
        // A finishing blow of the player's in melee: Kill or Knock out? (held until chosen)
        if self.asks_knock_out(who, target, spec, &parts) {
            // (The blow lands: a coating's dose is spent on it.)
            if !spec.poison.is_empty() {
                let poison = spec.poison.clone();
                self.spend_coating(who, &poison);
            }
            if let Some(c) = &mut self.fight {
                c.pending_blow = Some(PendingBlow { who, target, parts, crit: roll.crit, hit: spec.hit, logged });
            }
            // (Asked before the swing: the clip starts on the answer, `shown.rs`.)
            self.ask_before_blow(who);
            self.open_fight_menu(menu::MenuKind::Finish, menu::finish_rows());
            return true;
        }
        let lies = |g: &Game| g.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.down && !f.out);
        let lay = lies(self);
        // (What is taken of it goes onto the attack's line: "hit, 7".)
        self.resolving.said = Some(super::Said::Onto(logged));
        self.resolving.reacted_to = true;
        let taken = self.combat_damage_parts(target, &parts, roll.crit, Some(who), spec.hit);
        self.resolving.reacted_to = false;
        let dropped = !lay && lies(self);
        if let Some((id, slot)) = &smite_spell {
            self.smite_spell_rest(who, target, id, *slot);
        }
        // (Fire Shield: a melee hit from next to it burns the attacker.)
        if !spec.ranged {
            self.retaliate(who, target);
        }
        self.hit_takes_max_hp(who, target, spec, &taken, dropped, mode == Mode::Advantage);
        self.on_hit_saves(who, target, spec);
        self.hit_riders(who, target, spec, &taken, dropped, mode == Mode::Advantage);
        // The weapon's mastery (Cleave, Push, Sap, Slow, Topple, Vex).
        self.mastery_hit(who, target, spec, total);
        // A coated weapon or arrow: the poison's dose.
        if !spec.poison.is_empty() {
            self.deliver_coating(who, target, &spec.poison);
        }
        if let Some(fx) = spec.effect.as_ref().filter(|_| !burst_saved) {
            self.blamed(Some(who), |g| g.give_condition(target, fx));
        }
        // Hurt: the hero's Hellish Rebuke at the attacker.
        if taken.iter().any(|x| x.0 > 0) {
            self.hurt_reaction(who, target);
        }
        self.reflexes(who, target);
        self.resolving.taken = taken;
        self.resolving.faces = faces;
        true
    }

    /// The DC of the saving throw against what `who` throws (a net, a flask): 8 + its Dexterity modifier + proficiency bonus.
    pub(super) fn thrown_dc(&self, who: Who) -> i32 {
        8 + self.who_mod(who, Ability::Dex) + self.who_prof(who)
    }

    /// `target`, hit by a flask that bursts (`Weapon::burst_save`), saves with `ability`: passed, `parts` are halved (Evasion: nothing is
    /// left; a failed one halves them). True when it saved.
    fn burst_save(&mut self, who: Who, target: Who, ability: Ability, parts: &mut [(i32, Option<DamageType>)]) -> bool {
        let dc = self.thrown_dc(who);
        self.forces_save(who, target);
        // (Cover helps a Dexterity save as it helps the armor class.)
        let cover = if ability == Ability::Dex { self.cover(who, target).ac_bonus() } else { 0 };
        let rec = self.who_check(target, ability.id(), dc - cover, true);
        let saved = rec.as_ref().is_some_and(|r| r.success == Some(true));
        let evasion = ability == Ability::Dex && self.who_traits(target).is_some_and(|t| t.evasion);
        match (saved, evasion) {
            (true, true) => parts.iter_mut().for_each(|p| p.0 = 0),
            (true, false) | (false, true) => features::halve_whole(parts),
            (false, false) => {}
        }
        let line = format!("{}: {}", self.who_name(target), Self::save_said(ability, rec.as_ref(), dc - cover));
        self.fight_log(line);
        saved
    }

    // ----------------------------------------------------------------------- damage, 0 HP

    /// Damage in a fight: through the target's resistances; the hero and party members fall
    /// at 0 HP (death saves), others die.
    pub(in crate::runtime) fn combat_damage(&mut self, target: Who, amount: i32, t: Option<DamageType>, crit: bool, by: Option<Who>) {
        self.combat_damage_parts(target, &[(amount, t)], crit, by, crate::srd::HitKind::Plain);
    }

    /// The target's defenses, in a fight and outside one: its own (the hero's race and items, a stat block's: a party member's with its
    /// class, race and items, a beast's shape's) and its buffs' resistances.
    pub(in crate::runtime) fn fight_defenses(&self, target: Who) -> crate::srd::Defenses {
        let mut defenses = match target {
            Who::HERO => self.player_defenses(),
            _ if self.member_shape(target).is_some() || self.who_index(target).is_some_and(|i| self.loaded.entities[i].companion.is_some()) => self.who_block(target).map(|b| b.defenses()).unwrap_or_default(),
            _ => self.who_index(target).and_then(|i| self.stat_block(&self.loaded.entities[i]).map(|s| s.defenses())).unwrap_or_default(),
        };
        defenses.resistances.extend(self.buff_resistances(target));
        defenses
    }

    /// Whether the player chooses what a hit does that drops `target` to 0 HP: a melee hit by the
    /// fighter whose turn the player plays on a fighter of the other side.
    fn asks_knock_out(&self, who: Who, target: Who, spec: &AttackSpec, parts: &[(i32, Option<DamageType>)]) -> bool {
        let Some(c) = &self.fight else { return false };
        let (Some(me), Some(them)) = (c.fighter(who), c.fighter(target)) else { return false };
        if spec.ranged || spec.spell || c.current().who != who || c.current().ai || me.side != Side::Party || them.side == Side::Party || them.down || them.out {
            return false;
        }
        let Some(i) = self.who_index(target) else { return false };
        // (A beast's shape at 0 HP: the creature is back, not down. One who can't die: neither.)
        if self.cannot_die(i) {
            return false;
        }
        if self.loaded.entities[i].shape.is_some() || self.loaded.entities[i].summon.is_some() {
            return false;
        }
        let hp = self.hp_of(&self.loaded.entities[i]);
        let defenses = self.fight_defenses(target);
        let n: i32 = parts.iter().map(|(a, t)| defenses.apply_hit(*a, *t, spec.hit)).sum();
        let n = if self.shares_with(target).is_some() { n / 2 } else { n };
        hp > 0 && n >= hp
    }

    /// The player's answer to Kill / Knock out: the held hit lands.
    pub(in crate::runtime) fn finish_blow(&mut self, knock_out: bool) {
        let Some(b) = self.fight.as_mut().and_then(|c| c.pending_blow.take()) else { return };
        if let Some(c) = &mut self.fight {
            c.knocking = knock_out;
        }
        // (Asked before the swing, which starts now: what the blow does is seen when it lands, `shown.rs`.)
        self.after_blow(b.who, b.target, |g| {
            g.resolving.said = Some(super::Said::Onto(b.logged));
            g.combat_damage_parts(b.target, &b.parts, b.crit, Some(b.who), b.hit);
        });
        if let Some(c) = &mut self.fight {
            c.knocking = false;
        }
    }

    /// Damage of several parts (a dragon's bite: piercing and fire) in a fight: each part
    /// through the target's defenses (`hit`: a magic weapon gets through resistance to
    /// nonmagical attacks), one hit of the sum. What the target took of each (temporary hit points' share too).
    pub(in crate::runtime) fn combat_damage_parts(&mut self, target: Who, parts: &[(i32, Option<DamageType>)], crit: bool, by: Option<Who>, hit: crate::srd::HitKind) -> super::Taken {
        self.blamed(by, |g| g.deal_parts(target, parts, crit, by, hit))
    }

    fn deal_parts(&mut self, target: Who, parts: &[(i32, Option<DamageType>)], crit: bool, by: Option<Who>, hit: crate::srd::HitKind) -> super::Taken {
        let mut shared = None;
        let taken = self.damage_on(target, parts, crit, by, hit, &mut shared);
        // (Whom a cloaker is attached to takes as much as the cloaker did.)
        if let Some((bearer, n)) = shared.filter(|s| s.1 > 0) {
            let name = self.who_name(bearer);
            self.damage_said_of(format!("{name}: "), bearer, &[(n, None)], None, crate::srd::HitKind::Magical);
        }
        taken
    }

    /// Whom `who` is attached to with an effect that shares its damage (`ActiveCondition::shares`: a cloaker's Attach).
    fn shares_with(&self, who: Who) -> Option<Who> {
        let c = self.fight.as_ref()?;
        c.order.iter().filter(|f| !f.out && f.who != who).map(|f| f.who).find(|w| self.who_conditions(*w).iter().any(|a| a.shares && self.caster_in_fight(&a.source) == Some(who)))
    }

    /// [`Self::combat_damage_parts`] on `target` alone; `shared`: who takes as much with it, and how much.
    fn damage_on(&mut self, target: Who, parts: &[(i32, Option<DamageType>)], crit: bool, by: Option<Who>, hit: crate::srd::HitKind, shared: &mut Option<(Who, i32)>) -> super::Taken {
        let said = self.resolving.said.take();
        // (Out of the world, Etherealness: nobody else's doing reaches it.)
        // (Of one inside a creature that one's inside, which hurts it.)
        if self.apart(target) && by.is_some_and(|b| self.parted(b, target) && self.swallower(target) != Some(b)) {
            self.log_taken(said, 0, 0);
            return Default::default();
        }
        if let Some(by) = by {
            self.time_stop_broken(by, target);
        }
        // (Fire on a troll: no regeneration at the start of its next turn.)
        self.regeneration_hit(target, &parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect::<Vec<_>>());
        if self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.mon.regen_down) {
            self.log_taken(said, 0, 0);
            return Vec::new();
        }
        // (Superior Hunter's Defense against damage that is no attack's hit: by rule, an attack's is asked for or decided at the hit.)
        if !std::mem::take(&mut self.resolving.reacted_to) {
            self.hunters_defense(target, parts);
        }
        let defenses = self.fight_defenses(target);
        // (The Boon of Irresistible Offense: the attacker's damage of these types ignores resistance.)
        let ignore = by.and_then(|w| self.who_traits(w)).map(|t| t.ignore_resistance).unwrap_or_default();
        let bare = crate::srd::Defenses { resistances: Vec::new(), ..defenses.clone() };
        // (Rage's resistance counts per part: bludgeoning, piercing and slashing only.)
        let mut each: super::Taken = parts
            .iter()
            .map(|(a, t)| {
                let n = if t.is_some_and(|t| ignore.iter().any(|x| x.eq_ignore_ascii_case(t.id()))) {
                    bare.apply_hit(*a, *t, hit)
                } else {
                    self.rage_halves(target, defenses.apply_hit(*a, *t, hit), *t)
                };
                (n, *t)
            })
            .collect();
        let whole: i32 = each.iter().map(|x| x.0).sum();
        let mut n = whole;
        // Script hook: the damage can change (0 = none).
        if self.hooked("damage") && n > 0 {
            use crate::hooks;
            let attacker = match by {
                // (Scripts call the hero "player".)
                Some(Who::HERO) => "player".to_string(),
                Some(w) => self.who_name(w),
                None => String::new(),
            };
            let (name, def) = match target {
                Who::HERO => ("player".to_string(), String::new()),
                _ => self.who_index(target).map_or((String::new(), String::new()), |i| (self.loaded.entities[i].name.clone(), self.loaded.entities[i].def.clone())),
            };
            let m = self.hook("damage", hooks::map([("attacker", attacker.into()), ("target", name.into()), ("target_def", def.into()), ("amount", (n as i64).into()), ("crit", crit.into())]));
            n = hooks::int(&m, "amount", n as i64).clamp(0, i32::MAX as i64) as i32;
        }
        // (An attached cloaker: half, rounded down; the other takes the same.)
        if let Some(bearer) = self.shares_with(target) {
            n /= 2;
            *shared = Some((bearer, n));
        }
        let taken = n;
        if n != whole {
            // (A script or a cloaker's share changed the sum: each part by as much.)
            each.iter_mut().for_each(|x| x.0 = (x.0 as i64 * n as i64 / whole.max(1) as i64) as i32);
        }
        if let Some(by) = by {
            self.hurt_from_inside(target, by, taken);
        }
        let lying = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.down);
        self.log_taken(said, taken, self.temp_hp_of(target).clamp(0, taken.max(0)));
        // Temporary hit points, also of one lying at 0 hit points (rage's resistance was counted per part).
        if !lying || self.temp_hp_of(target) > 0 {
            n = self.class_absorb(target, n, None);
        }
        let party = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.side == Side::Party);
        let down = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.down);
        let head = (self.who_pos(target), self.ts() * 1.1);
        if down {
            // Damage while down: a failed death save (a crit, two); as much as the maximum HP
            // kills outright. None taken (immune, resisted to nothing): nothing happens. What temporary
            // hit points take of it is damage taken too (SRD 5.2.1).
            if taken <= 0 {
                return each;
            }
            if rules::massive_damage(0, taken, self.who_max_hp(target)) {
                self.dies_instantly(target);
                return each;
            }
            let out = self.fight.as_mut().and_then(|c| c.fighter_mut(target)).map(|f| f.saves.hit(crit));
            if out == Some(DeathOutcome::Dead) {
                self.dies(target);
            }
            return each;
        }
        // (Asleep from a poison: the hit wakes it; it ends what damage ends. Also when temporary hit points take it all: that is
        // damage taken too, SRD 5.2.1 *Lose Temporary Hit Points First*: "If you have Temporary Hit Points and take damage".)
        if taken > 0 {
            self.wake_poisoned(target);
            self.hurt_ends(target);
            // (Dealing damage gives it away as an attack does: Invisibility, Sanctuary.)
            if let Some(by) = by.filter(|b| *b != target) {
                self.acted_openly(by);
            }
        }
        if n <= 0 {
            if party && taken > 0 {
                let kinds: Vec<Option<DamageType>> = parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
                self.disease_fit(target, &kinds);
            }
            if taken > 0 {
                self.after_damage(target, by);
            }
            self.damage_taken(target, taken);
            return each;
        }
        let kind = if party { NumberKind::Hurt } else if crit { NumberKind::Crit } else { NumberKind::Hit };
        self.damage_number(head, n, kind);
        self.show(Show::Sound(self.project.config.sfx.hit.clone()));
        self.loses_hp(target, n, parts);
        self.after_damage(target, by);
        // (Warding Bond's caster takes the same; concentration: a CON save.)
        self.damage_taken(target, taken);
        each
    }

    /// `target` loses `n` hit points, and what comes of it: at 0 hit points down, dead, knocked out or lying to regenerate, unless
    /// something keeps it at 1. `parts`: the damage they come from (none: something that isn't damage, a sea hag's Death Glare).
    pub(super) fn loses_hp(&mut self, target: Who, n: i32, parts: &[(i32, Option<DamageType>)]) {
        let party = self.fight.as_ref().and_then(|c| c.fighter(target)).is_some_and(|f| f.side == Side::Party);
        match target {
            Who::HERO => {
                let before = self.hp();
                let mut hp = (before - n).max(0);
                // (At 0 HP a beast's shape ends: the hero falls as themselves.)
                if hp == 0 {
                    self.hero_falls_as_self();
                }
                if hp == 0 && (self.death_ward(target) || self.relentless(target)) {
                    hp = 1;
                }
                self.world.hero.hp = Some(hp);
                self.show(Show::HeroHurt);
                if hp == 0 && rules::massive_damage(before, n, self.player_max_hp()) {
                    self.dies_instantly(target);
                } else if hp == 0 {
                    self.falls(target);
                } else {
                    // (Hurt and sick: a contagion's fit, Cackle Fever's laughter.)
                    let kinds: Vec<Option<DamageType>> = parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
                    self.disease_fit(Who::HERO, &kinds);
                }
            }
            _ => {
                let Some(i) = self.who_index(target) else { return };
                let before = self.hp_of(&self.loaded.entities[i]);
                let mut hp = (before - n).max(0);
                self.set_hp(target, hp);
                if hp == 0 && (self.death_ward(target) || (party && self.relentless(target))) {
                    hp = 1;
                    self.set_hp(target, hp);
                }
                let Some(i) = self.who_index(target) else { return };
                self.show(Show::Hurt(target, before));
                let e = &self.loaded.entities[i];
                // (A party member's Wild Shape ends at 0 hit points, its own: it falls as itself.)
                if self.hp_of(e) == 0 && self.member_shape(target).is_some() {
                    let uid = e.uid;
                    self.revert_member(uid);
                }
                // (A character in a beast's shape: itself again, the rest carried over.)
                let (before, n) = self.npc_shape_takes(i, before, n);
                // (One who can't die: on 1 hit point.)
                if self.hp_of(&self.loaded.entities[i]) == 0 {
                    self.spared(i);
                }
                let e = &self.loaded.entities[i];
                if self.hp_of(e) == 0 {
                    let max = e.max_hp;
                    let knocking = self.fight.as_ref().is_some_and(|c| c.knocking);
                    // (A summoned creature of the party vanishes at 0 HP, SRD 5.2.1: no death saves.)
                    let summoned = e.summon.is_some();
                    if party && rules::massive_damage(before, n, max) {
                        self.dies_instantly(target);
                    } else if party && summoned {
                        self.dies(target);
                    } else if party {
                        self.falls(target);
                    } else if knocking {
                        self.knocked_out(target);
                    } else if !self.regeneration_falls(target) {
                        self.dies(target);
                    }
                } else {
                    self.hp_dropped(i, before);
                    // (Hurt and sick, a party member as the hero: a contagion's fit.)
                    if party {
                        let kinds: Vec<Option<DamageType>> = parts.iter().filter(|p| p.0 > 0).map(|p| p.1).collect();
                        self.disease_fit(target, &kinds);
                    }
                }
            }
        }
    }
}

/// The first dice of an expression ("1d8+3" -> (1, 8)).
fn first_dice(expr: &str) -> Option<(u32, u32)> {
    let t = expr.trim();
    let end = t.find(['+', '-']).unwrap_or(t.len());
    let (n, sides) = t[..end].split_once('d')?;
    Some((if n.is_empty() { 1 } else { n.parse().ok()? }, sides.parse().ok()?))
}

/// Rolls damage dice ("2d6+3"), at least 1; `low_as_three`: a die showing 1 or 2 counts as a 3
/// (Great Weapon Fighting, SRD 5.2.1).
pub(in crate::runtime) fn roll_damage(expr: &str, low_as_three: bool) -> i32 {
    roll_faces(expr, low_as_three, &mut Vec::new())
}

/// [`roll_damage`], what each die showed in `faces` (Chromatic Orb leaps when two show the same).
fn roll_faces(expr: &str, low_as_three: bool, faces: &mut Vec<u32>) -> i32 {
    if low_as_three {
        if let Some((n, sides)) = first_dice(expr) {
            let rest: i32 = expr.trim().find(['+', '-']).map_or(0, |k| expr.trim()[k..].replace('+', "").trim().parse().unwrap_or(0));
            let total: i32 = (0..n).map(|_| low_as_three_die(crate::srd::dice::die(sides) as i32)).sum();
            return (total + rest).max(1);
        }
    }
    let Ok(rolled) = crate::srd::Expr::parse(expr).map(|e| e.roll(&crate::srd::dice::NoMods)) else { return 1 };
    faces.extend(&rolled.dice);
    rolled.total.max(1) as i32
}

/// A damage die with Great Weapon Fighting: a 1 or 2 counts as a 3.
fn low_as_three_die(d: i32) -> i32 {
    if d <= 2 {
        3
    } else {
        d
    }
}

/// Whether a grappled attacker has disadvantage against the target tagged `target` (SRD 5.2.1, *Grappled*): against
/// anyone but its grappler (`by`; unknown = no one).
pub(in crate::runtime) fn grappled_disadvantage(by: &str, target: &str) -> bool {
    !by.is_empty() && by != target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grappled_attacker_has_disadvantage_against_others() {
        assert!(!grappled_disadvantage("12", "12"), "the grappler");
        assert!(grappled_disadvantage("12", "player"), "anyone else");
        assert!(!grappled_disadvantage("", "player"), "an unknown grappler");
    }
}
