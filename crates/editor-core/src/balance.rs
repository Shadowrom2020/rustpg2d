//! Every fight of the game against the party it is meant for (0.47, *Balance*): what the Balance page
//! (`crates/studio/src/balancepage.rs`) shows. Nothing here changes the project.
//!
//! **Which creatures are one fight.** An encounter zone is a fight, a spawner's group is one. Placed foes (characters that take
//! part in fights and attack the party as the game starts: *Hostile*, or of a faction hostile to the hero's) belong to the nearest
//! zone within [`REACH`] tiles or to the foes within [`REACH`] tiles of them, one bringing the next (six tiles is how far a
//! creature that notices the party calls its kind by default; the engine then takes in who has noticed the party within twelve
//! tiles of the hero). Zones that overlap are one fight (a camp's two groups on one spot), others never. Walls between them aren't looked at. Foes that aren't active when the map
//! is first entered are fights of their own: an event brings them.
//!
//! **How hard it is** is `srd::encounter`'s budget, for a zone through [`Workspace::encounter_facts`]'s own reckoning (the group the
//! game would pick for that party), and what stands beside it added.
//!
//! **How many rounds** is an estimate from averages, said in [`ESTIMATE`]: each side's hit points divided by what the other side
//! deals in a round, everyone standing to the end.

use std::collections::BTreeMap;

use rustpg_engine::defs::{CharacterDef, EquipSlot, ItemDef, Weapon, WeaponProperty};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::{Map, Zone, ZoneKind};
use rustpg_engine::refactor::RefKind;
use rustpg_engine::srd::encounter::{self, Rating};
use rustpg_engine::srd::{abilities::proficiency_bonus, dice::NoMods, Ability, Expr, StatAction, StatAttack, StatBlock};

use crate::search::Target;
use crate::workspace::Workspace;

/// How near (in tiles) placed foes must be to each other or to an encounter zone to be one fight with it.
pub const REACH: f32 = 6.0;

/// How the rounds are counted, for the page's help.
pub const ESTIMATE: &str = "Rounds are an estimate from averages: the foes' hit points divided by what the party deals in a round, and the party's by what the foes deal, \
rounded up, everyone standing to the end. A member of the party counts as a plain fighter of its level: 10 hit points and 7 more a level, armour class 15 (16 from level 5, 17 from 11, 18 from 17), \
one attack a round (two from level 5, three from 11, four from 17) for 1d8 and its ability modifier (+3, +4 from level 4, +5 from 8). A foe counts with the attacks of its action (its Multiattack), \
each by its chance to hit, and with an action that asks for a saving throw, which half the party fails; a breath that recharges or has few uses counts in one round of three, on one target. \
Spells, features of a class, bonus and legendary actions, areas, resistances and critical hits aren't counted.";

/// The average of a dice expression (0 for one that can't be read).
fn average(dice: &str) -> f32 {
    Expr::parse(dice).map_or(0.0, |e| {
        let (lo, hi) = e.range(&NoMods);
        (lo + hi) as f32 / 2.0
    })
}

/// The chance that an attack with `bonus` hits armour class `ac` (a 1 always misses, a 20 always hits).
pub fn hit_chance(bonus: i32, ac: i32) -> f32 {
    ((21 + bonus - ac) as f32 / 20.0).clamp(0.05, 0.95)
}

/// A blow of a creature's round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// The attack roll's bonus; `None`: no attack roll (a saving throw is in `mean` already).
    pub bonus: Option<i32>,
    /// Its damage when it hits and every saving throw fails.
    pub full: f32,
    /// Its damage when it hits, half the saving throws made.
    pub mean: f32,
    /// How often a round it is made.
    pub times: f32,
}

fn of_attack(a: &StatAttack) -> Blow {
    let base = average(&a.dice) + a.extra.iter().filter(|x| x.moved_ft == 0).map(|x| average(&x.dice)).sum::<f32>();
    let (mut full, mut mean) = (base, base);
    for r in a.on_hit.iter().filter(|r| !r.when_dropped && !r.with_advantage && r.moved_ft == 0) {
        let d = average(&r.dice);
        full += d;
        mean += d * if r.save.is_none() { 1.0 } else if r.half { 0.75 } else { 0.5 };
    }
    Blow { bonus: Some(a.bonus), full, mean, times: 1.0 }
}

fn of_action(a: &StatAction) -> Blow {
    let full = average(&a.dice) + a.extra.iter().map(|x| average(&x.dice)).sum::<f32>();
    Blow { bonus: None, full, mean: full * if a.no_save { 1.0 } else if a.half { 0.75 } else { 0.5 }, times: 1.0 }
}

/// Of `blows` the one that deals most.
fn hardest(blows: impl Iterator<Item = Blow>) -> Option<Blow> {
    blows.filter(|b| b.full > 0.0).max_by(|a, b| a.full.total_cmp(&b.full))
}

fn full_of(blows: &[Blow]) -> f32 {
    blows.iter().map(|b| b.full * b.times).sum()
}

/// What a creature with this block does in an average round (see [`ESTIMATE`]).
pub fn round_of(b: &StatBlock) -> Vec<Blow> {
    let limited = |a: &StatAction| a.recharge > 0 || a.per_day > 0;
    let own = |a: &&StatAction| !a.legendary_only && !a.bonus;
    let named = |names: &[String], n: &str| names.iter().any(|x| x.eq_ignore_ascii_case(n));
    let mut ways: Vec<Vec<Blow>> = Vec::new();
    if b.multiattack_of.is_empty() {
        ways.extend(hardest(b.attacks.iter().map(of_attack)).map(|x| vec![Blow { times: b.multiattack.max(1) as f32, ..x }]));
    } else {
        let mut numbers: Vec<u32> = b.multiattack_of.iter().map(|p| p.way).collect();
        numbers.sort_unstable();
        numbers.dedup();
        for way in numbers {
            let part = |p: &rustpg_engine::srd::MultiPart| {
                let attacks = b.attacks.iter().filter(|a| named(&p.attacks, &a.name)).map(of_attack);
                let actions = b.actions.iter().filter(|a| named(&p.actions, &a.name) && !limited(a)).map(of_action);
                hardest(attacks.chain(actions)).map(|x| Blow { times: p.times as f32, ..x })
            };
            ways.push(b.multiattack_of.iter().filter(|p| p.way == way).filter_map(part).collect());
        }
        ways.extend(hardest(b.attacks.iter().map(of_attack)).map(|x| vec![x]));
    }
    ways.extend(hardest(b.actions.iter().filter(own).filter(|a| !limited(a)).map(of_action)).map(|x| vec![x]));
    let mut round = ways.into_iter().max_by(|a, b| full_of(a).total_cmp(&full_of(b))).unwrap_or_default();
    // (A breath that recharges: in one round of three, in place of the rest.)
    if let Some(x) = hardest(b.actions.iter().filter(own).filter(|a| limited(a)).map(of_action)).filter(|x| x.full > full_of(&round)) {
        for r in &mut round {
            r.times *= 2.0 / 3.0;
        }
        round.push(Blow { times: 1.0 / 3.0, ..x });
    }
    round
}

/// A member of the party the estimate reckons with: (hit points, armour class, attack bonus, attacks a round, damage of a hit).
pub fn member(level: u32) -> (i32, i32, i32, u32, f32) {
    let l = level.clamp(1, 20);
    let tier = u32::from(l >= 5) + u32::from(l >= 11) + u32::from(l >= 17);
    let ability = 3 + i32::from(l >= 4) + i32::from(l >= 8);
    (10 + 7 * (l as i32 - 1), 15 + tier as i32, ability + proficiency_bonus(l), 1 + tier, 4.5 + ability as f32)
}

/// A creature as a fight counts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    pub character: String,
    pub name: String,
    pub xp: u32,
    pub hp: i32,
    pub ac: i32,
    pub round: Vec<Blow>,
}

impl Foe {
    /// Its damage in a round when everything hits.
    pub fn damage(&self) -> f32 {
        full_of(&self.round)
    }
}

/// A placed foe: where it stands, in tiles.
#[derive(Clone, Debug)]
struct Placed {
    uid: u32,
    label: String,
    at: (f32, f32),
    active: bool,
    foe: Foe,
}

/// The creatures of one fight, before a party is asked about.
#[derive(Clone, Debug)]
pub struct Group {
    pub map: String,
    /// The level the map says (0: none).
    map_level: u32,
    /// The encounter and spawner zones it is about (several that overlap; none: only placed foes).
    zones: Vec<Zone>,
    /// Foes placed by hand: beside the zones, or the whole of the fight.
    placed: Vec<Placed>,
    /// None of them is there when the map is first entered: an event brings them.
    pub hidden: bool,
}

/// Where a creature stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub map: String,
    pub count: u32,
    pub target: Target,
}

/// What the maps hold: read once, then asked about any party ([`Workspace::fights`]).
#[derive(Clone, Debug, Default)]
pub struct Survey {
    pub groups: Vec<Group>,
    /// By character: on which maps it stands (placed, in a spawner or an encounter: there at most so many).
    pub standing: BTreeMap<String, Vec<Standing>>,
    /// Maps that couldn't be read.
    pub unread: Vec<String>,
}

/// A fight against a party of one size.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub size: u32,
    pub xp: u32,
    pub rating: Rating,
    /// Who is in it: name, how many, the XP of each.
    pub foes: Vec<(String, u32, u32)>,
    /// The rounds until the foes are down.
    pub rounds: u32,
    /// The rounds the party lasts (`None`: the foes deal no damage).
    pub lasts: Option<u32>,
}

impl Measure {
    /// "2 Orc (100 XP each), 1 Orc Chief (450 XP)".
    pub fn foes_words(&self) -> String {
        let list: Vec<String> = self.foes.iter().map(|(name, n, xp)| format!("{n} {name} ({xp} XP{})", if *n > 1 { " each" } else { "" })).collect();
        if list.is_empty() { "nobody".into() } else { list.join(", ") }
    }

    /// Whether the estimate has the party down before the foes.
    pub fn lost(&self) -> bool {
        self.lasts.is_some_and(|l| l < self.rounds)
    }

    /// "4", or "4, party down in 3".
    pub fn rounds_words(&self) -> String {
        match self.lasts.filter(|_| self.lost()) {
            Some(l) => format!("{}, party down in {l}", self.rounds),
            None => self.rounds.to_string(),
        }
    }
}

/// One fight of the game for a party, and for a lone hero.
#[derive(Clone, Debug, PartialEq)]
pub struct Fight {
    pub map: String,
    /// "rat_den", "rat_den and 1 beside", "camp + guards", "Ogre at 491, 537".
    pub place: String,
    pub target: Target,
    pub hidden: bool,
    pub level: u32,
    /// Whether the map or the zone says that level (not the page, and not 1 for want of one).
    pub level_said: bool,
    pub party: Measure,
    pub alone: Measure,
}

/// A character that can fight, as the table of creatures shows it.
#[derive(Clone, Debug)]
pub struct Creature {
    pub foe: Foe,
    /// Its challenge as written, and as a number.
    pub cr: String,
    pub challenge: f32,
    /// It casts spells, which its damage doesn't count.
    pub casts: bool,
    pub standing: Vec<Standing>,
}

/// An item, as the table of items shows it.
#[derive(Clone, Debug)]
pub struct ItemRow {
    pub id: String,
    pub name: String,
    /// Its price in copper pieces; 0: none (its value in the shop's currency counts then).
    pub price_cp: u32,
    pub value: u32,
    pub weight: f32,
    /// A weapon's dice ("1d8"), and their average.
    pub damage: Option<(String, f32)>,
    /// What armour gives ("14", "11 + DEX", "+2"), and the number in it.
    pub ac: Option<(String, i32)>,
    pub rarity: Option<rustpg_engine::srd::magic_items::Rarity>,
}

/// The creatures a zone brings: each character and how many (at most, for one the game picks a group of).
fn spawns(z: &Zone) -> Vec<(String, u32)> {
    match &z.kind {
        ZoneKind::Encounter { monsters, .. } => monsters.iter().map(|m| (m.character.clone(), m.count)).collect(),
        ZoneKind::Spawner { character, count, .. } => vec![(character.clone(), *count)],
        _ => Vec::new(),
    }
}

/// The distance in tiles between a point and a zone's rectangle (0 inside it).
fn to_zone(p: (f32, f32), z: &Zone) -> f32 {
    let off = |v: f32, lo: u32, len: u32| (lo as f32 - v).max(v - (lo + len) as f32).max(0.0);
    off(p.0, z.x, z.w).hypot(off(p.1, z.y, z.h))
}

/// Which zones are one fight: those that overlap, one bringing the next. The number of the fight each belongs to, from 0.
fn overlapping(zones: &[&Zone]) -> Vec<usize> {
    let meet = |a: &Zone, b: &Zone| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
    let mut group = vec![usize::MAX; zones.len()];
    let mut next = 0;
    for first in 0..zones.len() {
        if group[first] != usize::MAX {
            continue;
        }
        group[first] = next;
        let mut look = vec![first];
        while let Some(i) = look.pop() {
            for j in 0..zones.len() {
                if group[j] == usize::MAX && meet(zones[i], zones[j]) {
                    group[j] = next;
                    look.push(j);
                }
            }
        }
        next += 1;
    }
    group
}

/// The placed foes shared out: to the fight of the nearest zone in reach (`of`: the fight each zone belongs to), else to those
/// near them, the nearest first. (Fights of placed ones alone are numbered on from the zones'.)
fn shared_out(zones: &[&Zone], of: &[usize], at: &[(f32, f32)]) -> Vec<usize> {
    let mut group = vec![usize::MAX; at.len()];
    let mut near: Vec<(f32, usize)> = at.iter().map(|p| zones.iter().zip(of).map(|(z, k)| (to_zone(*p, z), *k)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::INFINITY, 0))).collect();
    let mut next = of.iter().max().map_or(0, |k| k + 1);
    while let Some(i) = (0..at.len()).filter(|i| group[*i] == usize::MAX).min_by(|a, b| near[*a].0.total_cmp(&near[*b].0)) {
        // (Nobody left is near anything: the first of them begins a group of its own.)
        group[i] = if near[i].0 <= REACH { near[i].1 } else { next += 1; next - 1 };
        for j in (0..at.len()).filter(|j| group[*j] == usize::MAX) {
            let d = (at[i].0 - at[j].0).hypot(at[i].1 - at[j].1);
            if d < near[j].0 {
                near[j] = (d, group[i]);
            }
        }
    }
    group
}

impl Workspace {
    /// A character as a fight counts it: `placed` can have its own stat block and weapon.
    fn foe(&self, d: &CharacterDef, placed: Option<&EntityInstance>) -> Foe {
        // (A combatant without a stat block fights as the SRD's commoner; it gives no XP then.)
        let own = placed.and_then(|e| e.stats.as_ref()).or(d.stats.as_ref());
        let xp = own.map_or(0, |b| b.xp) + encounter::class_part(d);
        let mut b = own.cloned().unwrap_or_else(rustpg_engine::srd::commoner);
        if b.attacks.is_empty() {
            // (As the engine does: the weapon in its hand, else an unarmed strike.)
            let gear = placed.and_then(|e| e.equipment.as_ref()).unwrap_or(&d.equipment);
            let w = gear.item(EquipSlot::Weapon).and_then(|id| self.project.db.item(id)).and_then(|i| i.weapon.clone()).unwrap_or_else(Weapon::unarmed);
            let (str_m, dex_m) = (b.abilities.modifier(Ability::Str), b.abilities.modifier(Ability::Dex));
            let m = if w.ranged.is_some() || (w.has(WeaponProperty::Finesse) && dex_m > str_m) { dex_m } else { str_m };
            let dice = if m == 0 { w.damage_dice() } else { format!("{}{m:+}", w.damage_dice()) };
            b.attacks.push(StatAttack { bonus: proficiency_bonus(b.proficiency_level()) + m, dice, ..Default::default() });
        }
        Foe { character: d.id.clone(), name: if d.name.is_empty() { d.id.clone() } else { d.name.clone() }, xp, hp: b.hp.max(1), ac: b.ac, round: round_of(&b) }
    }

    /// Whether placed character `e` attacks the party when a new game begins (`runtime::factions`: its *Hostile* box, its
    /// faction's attitude to the hero's).
    fn attacks_at_first(&self, e: &EntityInstance, d: &CharacterDef) -> bool {
        let f = &self.project.config.factions;
        let faction = if e.faction.is_empty() { self.project.db.faction_of(&e.def) } else { e.faction.clone() };
        let known = !faction.is_empty() && f.get(&faction).is_some();
        let hero = self.project.db.faction_of(&self.project.config.player);
        d.combatant && rustpg_engine::factions::attacks_player(d.hostile, known.then(|| f.base_standing(&hero, &faction)))
    }

    fn survey_map(&self, map: &Map, out: &mut Survey) {
        let ts = rustpg_engine::project::TILE_SIZE as f32;
        let mut stands = |character: &str, count: u32, target: Target| {
            let at = out.standing.entry(character.to_string()).or_default();
            match at.iter_mut().find(|s| s.map == map.name) {
                Some(s) => s.count += count,
                None => at.push(Standing { map: map.name.clone(), count, target }),
            }
        };
        let mut placed: Vec<Placed> = Vec::new();
        for e in map.entities.iter().filter(|e| e.kind == EntityKind::Character) {
            let Some(d) = self.project.db.character(&e.def) else { continue };
            stands(&e.def, 1, Target::Entity(map.name.clone(), e.uid));
            if self.attacks_at_first(e, d) {
                let (at, foe) = ((e.x / ts, e.y / ts), self.foe(d, Some(e)));
                let label = format!("{} at {}, {}", if e.name.is_empty() { &foe.name } else { &e.name }, at.0 as i32, (at.1 - 0.01) as i32);
                placed.push(Placed { uid: e.uid, label, at, active: e.active, foe });
            }
        }
        let zones: Vec<&Zone> = map.zones.iter().filter(|z| spawns(z).iter().any(|(c, _)| self.project.db.character(c).is_some())).collect();
        for z in &zones {
            for (c, n) in spawns(z) {
                stands(&c, n, Target::Zone(map.name.clone(), z.uid));
            }
        }
        // (A spawner of peaceful characters, birds or villagers, is no fight.)
        let fights: Vec<&Zone> = zones
            .into_iter()
            .filter(|z| match &z.kind {
                ZoneKind::Spawner { character, .. } => self.project.db.character(character).is_some_and(|d| {
                    let e = EntityInstance::new(0, EntityKind::Character, character, 0.0, 0.0);
                    self.attacks_at_first(&e, d)
                }),
                _ => true,
            })
            .collect();
        let (there, hidden): (Vec<Placed>, Vec<Placed>) = placed.into_iter().partition(|p| p.active);
        for (list, zones, hidden) in [(there, fights, false), (hidden, Vec::new(), true)] {
            let of = overlapping(&zones);
            let at: Vec<(f32, f32)> = list.iter().map(|p| p.at).collect();
            let whose = shared_out(&zones, &of, &at);
            let n = of.iter().chain(&whose).max().map_or(0, |k| k + 1);
            let mut groups: Vec<Group> = (0..n).map(|_| Group { map: map.name.clone(), map_level: map.party_level, zones: Vec::new(), placed: Vec::new(), hidden }).collect();
            for (z, k) in zones.iter().zip(of) {
                groups[k].zones.push((*z).clone());
            }
            for (p, k) in list.into_iter().zip(whose) {
                groups[k].placed.push(p);
            }
            out.groups.extend(groups);
        }
    }

    /// Every map read for its fights, the open ones as they are now.
    pub fn balance_survey(&self) -> Survey {
        let mut out = Survey::default();
        for name in &self.maps {
            match self.open_maps().into_iter().find(|d| d.map.name == *name) {
                Some(d) => self.survey_map(&d.map, &mut out),
                None => match self.project.load_map(name) {
                    Ok(m) => self.survey_map(&m, &mut out),
                    Err(_) => out.unread.push(name.clone()),
                },
            }
        }
        out
    }

    fn measure(&self, g: &Group, size: u32, level: u32) -> Measure {
        let mut foes: Vec<Foe> = Vec::new();
        for z in &g.zones {
            // (An encounter's group is the one the Inspector's block names: the listed one, or the game's pick for this party.)
            let group = match &z.kind {
                ZoneKind::Encounter { .. } => self.facts_of(&g.map, g.map_level, z, Some(size), Some(level)).map(|f| f.group).unwrap_or_default(),
                _ => spawns(z).into_iter().flat_map(|(c, n)| std::iter::repeat_n(c, n as usize)).collect(),
            };
            foes.extend(group.iter().filter_map(|c| self.project.db.character(c)).map(|d| self.foe(d, None)));
        }
        foes.extend(g.placed.iter().map(|p| p.foe.clone()));
        let xp = foes.iter().map(|f| f.xp).sum();
        let mut said: Vec<(String, u32, u32)> = Vec::new();
        for f in &foes {
            match said.iter_mut().find(|(name, _, xp)| *name == f.name && *xp == f.xp) {
                Some(s) => s.1 += 1,
                None => said.push((f.name.clone(), 1, f.xp)),
            }
        }
        let (hp, ac, bonus, attacks, hit) = member(level);
        // (What it takes to bring them down: each one's hit points by the chance to hit it.)
        let needed: f32 = foes.iter().map(|f| f.hp as f32 / hit_chance(bonus, f.ac)).sum();
        let dealt: f32 = foes.iter().flat_map(|f| &f.round).map(|b| b.mean * b.times * b.bonus.map_or(1.0, |n| hit_chance(n, ac))).sum();
        let rounds = (needed / ((size * attacks) as f32 * hit)).ceil() as u32;
        let lasts = (dealt > 0.0).then(|| ((size as i32 * hp) as f32 / dealt).ceil() as u32);
        Measure { size, xp, rating: encounter::rate(xp, level, size), foes: said, rounds: rounds.max(1), lasts }
    }

    /// The fights of `survey` for a party of `size`, and for a lone hero, at `level` (none: the level each place says: its
    /// zone's, else its map's, else 1).
    pub fn fights(&self, survey: &Survey, size: u32, level: Option<u32>) -> Vec<Fight> {
        let size = size.clamp(1, 8);
        survey
            .groups
            .iter()
            .map(|g| {
                // (Zones of one fight that say different levels: the lowest.)
                let said = g.zones.iter().filter_map(|z| if let ZoneKind::Encounter { level, .. } = &z.kind { (*level > 0).then_some(*level) } else { None });
                let own = said.min().unwrap_or(g.map_level);
                let at = level.unwrap_or(own).clamp(1, 20);
                let beside = g.placed.len();
                let names = g.zones.iter().map(|z| z.name.as_str()).collect::<Vec<_>>().join(" + ");
                let (place, target) = match (g.zones.first(), g.placed.first()) {
                    (Some(z), _) => (if beside == 0 { names } else { format!("{names} and {beside} beside") }, Target::Zone(g.map.clone(), z.uid)),
                    (None, Some(p)) => (p.label.clone(), Target::Entity(g.map.clone(), p.uid)),
                    (None, None) => (String::new(), Target::Map(g.map.clone())),
                };
                Fight { map: g.map.clone(), place, target, hidden: g.hidden, level: at, level_said: level.is_none() && own > 0, party: self.measure(g, size, at), alone: self.measure(g, 1, at) }
            })
            .collect()
    }

    /// Every character that takes part in fights.
    pub fn creatures(&self, survey: &Survey) -> Vec<Creature> {
        let row = |d: &CharacterDef| {
            let b = d.stats.as_ref();
            let cr = b.map_or(String::new(), |b| b.cr.clone());
            Creature { foe: self.foe(d, None), challenge: encounter::parse_cr(&cr).unwrap_or(-1.0), cr, casts: b.is_some_and(|b| b.spellcasting.is_some()), standing: survey.standing.get(&d.id).cloned().unwrap_or_default() }
        };
        self.project.db.characters.iter().filter(|d| d.combatant).map(row).collect()
    }

    /// Every item.
    pub fn item_rows(&self) -> Vec<ItemRow> {
        self.project.db.items.iter().map(ItemRow::of).collect()
    }
}

impl ItemRow {
    fn of(d: &ItemDef) -> ItemRow {
        use rustpg_engine::defs::ArmorCategory as C;
        let ac = d.armor.as_ref().filter(|a| a.base_ac > 0).map(|a| {
            let text = match (a.category, a.dex_max) {
                (Some(C::Shield), _) => format!("+{}", a.base_ac),
                (_, None) => format!("{} + DEX", a.base_ac),
                (_, Some(0)) => a.base_ac.to_string(),
                (_, Some(n)) => format!("{} + DEX (at most {n})", a.base_ac),
            };
            (text, a.base_ac)
        });
        ItemRow {
            id: d.id.clone(),
            name: if d.name.is_empty() { d.id.clone() } else { d.name.clone() },
            price_cp: d.cost_cp,
            value: d.value,
            weight: d.weight,
            damage: d.weapon.as_ref().map(|w| (w.damage_dice(), average(&w.damage_dice()))),
            ac,
            rarity: d.magic.as_ref().map(|m| m.rarity),
        }
    }
}

impl Creature {
    /// Its definition.
    pub fn target(&self) -> Target {
        Target::Def(RefKind::Character, self.foe.character.clone())
    }
}

impl ItemRow {
    /// Its definition.
    pub fn target(&self) -> Target {
        Target::Def(RefKind::Item, self.id.clone())
    }

    /// "15 gp", "value 5" (of the shop's currency), "-" for one worth nothing.
    pub fn price(&self) -> String {
        match (self.price_cp, self.value) {
            (0, 0) => "-".into(),
            (0, v) => format!("value {v}"),
            (cp, _) => rustpg_engine::srd::equipment::format_cp(cp, ["gp", "sp", "cp"]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::map::Respawn;
    use rustpg_engine::srd::encounter::{Difficulty, EncounterEntry};
    use rustpg_engine::srd::MultiPart;

    fn rat() -> StatBlock {
        StatBlock { xp: 25, cr: "1/8".into(), hp: 7, ac: 13, attacks: vec![StatAttack { name: "Bite".into(), bonus: 5, dice: "1d4+3".into(), ..Default::default() }], ..Default::default() }
    }

    /// A scratch project with map `den` (level 2): an encounter of three rats at 2,2, a wolf 3 tiles from it, two rats
    /// together far away, a hidden one beside them, and a peaceful rat.
    fn den(tag: &str) -> Workspace {
        let dir = rustpg_engine::paths::test_scratch(&format!("balance-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir, crate::Gpu::No).unwrap();
        for (id, hostile, stats) in [("rat", true, rat()), ("wolf", true, StatBlock { xp: 50, hp: 11, ..rat() }), ("pet", false, rat())] {
            let mut d = CharacterDef::fresh(id);
            (d.name, d.stats, d.hostile, d.combatant) = (id.to_uppercase(), Some(stats), hostile, true);
            ws.project.db.characters.push(d);
        }
        ws.create_map("den", 40, 40, None).unwrap();
        let monsters = vec![EncounterEntry { character: "rat".into(), count: 3 }];
        ws.add_zone(ZoneKind::Encounter { monsters, difficulty: Difficulty::Fixed, respawn: Respawn::Never, level: 0 }, (2, 2, 4, 4)).unwrap();
        for (id, x, y) in [("wolf", 9, 3), ("rat", 30, 30), ("rat", 33, 30), ("rat", 31, 31), ("pet", 4, 4)] {
            ws.run_line(&format!("map.place character {id} {x} {y}")).unwrap();
        }
        let uid = ws.doc.as_ref().unwrap().map.entities.iter().rfind(|e| e.def == "rat").unwrap().uid;
        ws.doc.as_mut().unwrap().map.entities.iter_mut().find(|e| e.uid == uid).unwrap().active = false;
        let mut v = ws.map_settings_value().unwrap();
        v["party_level"] = 2.into();
        ws.set_map_settings_value(v).unwrap();
        ws
    }

    /// Placed foes near a zone are its fight, those near each other one of their own, hidden ones apart, peaceful ones none.
    #[test]
    fn foes_are_grouped_as_the_fights_they_would_be() {
        let ws = den("groups");
        let s = ws.balance_survey();
        let f: Vec<Fight> = ws.fights(&s, 4, None).into_iter().filter(|f| f.map == "den").collect();
        let said: Vec<(u32, bool, String)> = f.iter().map(|f| (f.party.xp, f.hidden, f.party.foes_words())).collect();
        assert_eq!(said, [(125, false, "3 RAT (25 XP each), 1 WOLF (50 XP)".into()), (50, false, "2 RAT (25 XP each)".into()), (25, true, "1 RAT (25 XP)".into())]);
        assert!(f[0].place.ends_with(" and 1 beside") && f[1].place == "RAT at 30, 30", "{} / {}", f[0].place, f[1].place);
        assert!(matches!(f[0].target, Target::Zone(..)) && matches!(f[1].target, Target::Entity(..)));
        // The map's level, and the page's when it says one.
        assert!(f.iter().all(|f| f.level == 2 && f.level_said));
        assert!(ws.fights(&s, 4, Some(5)).iter().all(|f| f.level == 5 && !f.level_said));
        // Four of level 2: Low up to 400. A lone hero: Low 100, Moderate 150.
        assert_eq!((f[0].party.rating, f[0].alone.rating, f[1].alone.rating), (Rating::Low, Rating::Moderate, Rating::Low));
        // Where they stand: the peaceful one too.
        assert_eq!(s.standing["rat"].iter().filter(|s| s.map == "den").map(|s| s.count).sum::<u32>(), 6);
        assert_eq!(s.standing["pet"].len(), 1);
    }

    /// A chain of foes within reach of each other is one fight, and the zone nearest takes them.
    #[test]
    fn reach_goes_from_one_to_the_next() {
        let zone = |uid, x, y| Zone { uid, name: uid.to_string(), x, y, w: 2, h: 2, kind: ZoneKind::Trigger, triggers: Vec::new(), loot: None, shape: Default::default() };
        let (a, b) = (zone(1, 0, 0), zone(2, 20, 0));
        // 5 from the first zone, 5 on from there; 3 from the second; alone; near the alone one.
        assert_eq!(shared_out(&[&a, &b], &[0, 1], &[(12.0, 1.0), (7.0, 1.0), (17.0, 1.0), (50.0, 50.0), (55.0, 50.0)]), [1, 0, 1, 2, 2]);
        assert_eq!(shared_out(&[&a], &[0], &[(12.0, 1.0), (7.0, 1.0), (14.9, 1.0)]), [0, 0, 0]);
        assert_eq!(shared_out(&[], &[], &[(0.0, 0.0), (20.0, 0.0), (6.0, 0.0)]), [0, 1, 0]);
        // Zones: those that overlap, one bringing the next; side by side they are two.
        let (c, d, e) = (zone(3, 1, 1), zone(4, 2, 2), zone(5, 4, 2));
        assert_eq!(overlapping(&[&a, &b, &d, &c, &e]), [0, 1, 0, 0, 2]);
        assert_eq!(shared_out(&[&a, &c, &b], &[0, 0, 1], &[(5.0, 1.0), (40.0, 0.0)]), [0, 2]);
    }

    /// The estimate, counted by hand.
    #[test]
    fn rounds_are_counted_as_the_help_says() {
        let ws = den("rounds");
        let f = ws.fights(&ws.balance_survey(), 4, Some(1)).into_iter().find(|f| f.place == "RAT at 30, 30").unwrap();
        // The party hits armour class 13 with +5: 13 in 20. Two rats of 7: 14 / 0.65 = 21.5; four hits of 7.5 are 30 a round.
        assert_eq!(f.party.rounds, 1);
        assert_eq!(f.alone.rounds, 3, "7.5 a round");
        // Each rat: +5 against 15 is 11 in 20, 5.5 a hit: 6.05 a round for the two; the party has 40, the hero 10.
        assert_eq!((f.party.lasts, f.alone.lasts), (Some(7), Some(2)));
        assert_eq!((f.party.rounds_words().as_str(), f.alone.rounds_words().as_str()), ("1", "3, party down in 2"));
        assert_eq!((hit_chance(5, 13), hit_chance(20, 5), hit_chance(-5, 30)), (0.65, 0.95, 0.05));
        assert_eq!((member(1), member(5)), ((10, 15, 5, 1, 7.5), (38, 16, 7, 2, 8.5)));
    }

    #[test]
    fn a_round_is_the_multiattack_and_a_breath_one_round_in_three() {
        let attack = |name: &str, dice: &str| StatAttack { name: name.into(), bonus: 4, dice: dice.into(), ..Default::default() };
        let mut b = StatBlock { attacks: vec![attack("Bite", "2d6"), attack("Claw", "1d4")], multiattack: 2, ..Default::default() };
        assert_eq!(full_of(&round_of(&b)), 14.0, "two of its best");
        b.multiattack_of = vec![MultiPart { times: 1, attacks: vec!["Bite".into()], ..Default::default() }, MultiPart { times: 2, attacks: vec!["claw".into()], ..Default::default() }];
        assert_eq!(full_of(&round_of(&b)), 12.0, "7 and twice 2.5");
        b.actions = vec![StatAction { name: "Fire Breath".into(), dice: "6d6".into(), half: true, recharge: 5, dc: 13, ..Default::default() }];
        let r = round_of(&b);
        assert!((full_of(&r) - (12.0 * 2.0 + 21.0) / 3.0).abs() < 0.001, "{r:?}");
        assert_eq!(r.last().unwrap().mean, 21.0 * 0.75);
    }

    #[test]
    fn creatures_and_items_have_their_numbers() {
        let mut ws = den("tables");
        ws.project.db.items.push(ItemDef { weapon: Some(Weapon::melee("1d8")), cost_cp: 1500, weight: 3.0, ..ItemDef::fresh("blade") });
        let c = ws.creatures(&ws.balance_survey());
        let rat = c.iter().find(|c| c.foe.character == "rat").unwrap();
        assert_eq!((rat.cr.as_str(), rat.challenge, rat.foe.xp, rat.foe.hp, rat.foe.ac, rat.foe.damage()), ("1/8", 0.125, 25, 7, 13, 5.5));
        assert_eq!(rat.standing.iter().filter(|s| s.map == "den").count(), 1);
        let i = ws.item_rows().into_iter().find(|i| i.id == "blade").unwrap();
        assert_eq!((i.price().as_str(), i.damage, i.ac, i.rarity), ("15 gp", Some(("1d8".to_string(), 4.5)), None, None));
    }
}
