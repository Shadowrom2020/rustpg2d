//! Doors in a monster's way (and in that of a party member the computer plays, who only opens them): an enemy that knows of a foe it has no way to, or only a much longer one, goes for the first shut door on the
//! shortest way. One with the wits for it (its Intelligence alone says so) opens a door that isn't locked, or that it has the key of (its
//! action), and strikes another locked one; a strong one strikes it ([`at_doors`]); the others leave doors alone. Only doors (`PropDef::door`), never a chest or another thing, and never a door that
//! leads out of the map. What a door withstands is its object statistics (`burning.rs`, `objects.rs`).

use super::walking::{diagonal_ok, distance_field};
use super::{rules, AttackSpec, Cover, Game, Side, TilePos, TurnAct, Who};
use crate::srd::objects::ObjectStats;
use crate::srd::statblock::Size;
use crate::srd::{Ability, StatBlock};

/// How far (steps) a way is looked for.
const WAY: i32 = 48;
/// A way round so many steps longer than the one through the door is walked instead.
const ROUND: i32 = 6;

/// What a creature does about a shut door that keeps it from its foes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtDoor {
    /// Opens it, or strikes it when it is locked and it hasn't the key.
    Opens,
    /// Strikes it, locked or not.
    Breaks,
    Leaves,
}

/// The Intelligence from which on a creature knows how a door is opened, whatever it is: a werewolf does, a wolf doesn't.
const WITS: i32 = 7;

/// What a creature with stat block `b` does at a door: opened by one with wits ([`WITS`]), broken down by a strong one (Strength 15 or
/// more), an undead, a construct and a fiend (a gnoll: Strength 14); nothing by a Tiny one, a swarm and all the others without wits.
fn at_doors(b: &StatBlock) -> AtDoor {
    let kind = b.creature_type.to_ascii_lowercase();
    let is = |k: &str| kind.starts_with(k);
    if b.abilities.score(Ability::Int) >= WITS {
        AtDoor::Opens
    } else if b.size == Size::Tiny || kind.contains("swarm") {
        AtDoor::Leaves
    } else if b.abilities.score(Ability::Str) >= 15 || is("undead") || is("construct") || is("fiend") {
        AtDoor::Breaks
    } else {
        AtDoor::Leaves
    }
}

/// Whether a creature with stat block `b` opens doors, in a fight and outside one, a foe or one of the party.
fn opens_doors(b: &StatBlock) -> bool {
    at_doors(b) == AtDoor::Opens
}

impl AttackSpec {
    /// Whether the hardest hit of it (no critical one) does an object with statistics `o` any harm, past its damage threshold.
    pub(in crate::runtime) fn can_harm_object(&self, o: &ObjectStats) -> bool {
        let most = |d: &str| crate::srd::Expr::parse(d).map_or(0, |e| e.range(&crate::srd::dice::NoMods).1 as i32);
        let parts: Vec<_> = std::iter::once((most(&self.dice), self.damage_type)).chain(self.extra.iter().filter(|x| x.moved_ft == 0).map(|x| (most(&x.dice), x.damage_type))).collect();
        !self.net && self.harms.is_empty() && o.taken(&parts) > 0
    }
}

/// A shut door on a creature's way.
pub(super) struct WayDoor {
    /// Its index among the map's entities.
    door: usize,
    tiles: Vec<TilePos>,
    /// Whether the creature opens it (else it strikes it).
    opens: bool,
    /// It is locked: opening it with the key takes the action.
    locked: bool,
}

impl Game {
    /// Whether `who` knows how a door is opened ([`opens_doors`]): the hero does (but in the shape of a beast whose mind it has too).
    pub(in crate::runtime) fn who_opens_doors(&self, who: Who) -> bool {
        self.who_block(who).is_none_or(|b| opens_doors(&b))
    }

    /// Whether `who` opens door `d` as it is: it isn't locked, or `who` carries its key.
    pub(in crate::runtime) fn door_opens_for(&self, who: Who, d: usize) -> bool {
        match self.who_index(who) {
            Some(i) => self.npc_may_open(i, d),
            None => self.active_lock(d).is_none_or(|l| !l.key.is_empty() && self.carried_count(who, &l.key) > 0),
        }
    }

    /// The shut doors of this map `who` would open or break to get at its foes.
    fn doors_it_passes(&self, who: Who) -> Vec<WayDoor> {
        // (The hero, played by the computer, has no block but in a beast's shape.)
        let does = self.who_block(who).map_or(AtDoor::Opens, |b| at_doors(&b));
        // (The party breaks nothing by itself.)
        let party = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| f.side == Side::Party);
        if does == AtDoor::Leaves || self.harmless(who) {
            return Vec::new();
        }
        let shut = self.shut_doors();
        if shut.is_empty() {
            return Vec::new();
        }
        let specs = self.plain_specs(who);
        let passes = |(door, tiles): (usize, Vec<TilePos>)| {
            let opens = does == AtDoor::Opens && self.door_opens_for(who, door);
            let breaks = || !party && self.object_of(door).is_some_and(|o| specs.iter().any(|s| s.can_harm_object(&o)));
            (opens || breaks()).then(|| WayDoor { locked: self.active_lock(door).is_some(), door, tiles, opens })
        };
        shut.into_iter().filter_map(passes).collect()
    }

    /// The first shut door on the shortest way of `who` to one of the tiles `foes`, when it is one it opens or breaks and there is no
    /// way without a door, or only one more than [`ROUND`] steps longer.
    pub(super) fn door_on_way(&self, who: Who, foes: &[TilePos]) -> Option<WayDoor> {
        let doors = self.doors_it_passes(who);
        if doors.is_empty() || foes.is_empty() {
            return None;
        }
        let fly = self.who_flies(who);
        let leaper = self.leaper(who, fly);
        let door_at = |t: &TilePos| doors.iter().position(|d| d.tiles.contains(t));
        let closed = |t: TilePos| self.closed_for(t, fly) && door_at(&t).is_none();
        let leaps = |t: TilePos| leaper.as_ref().map_or(Vec::new(), |l| self.leaps_onto(who, l, t));
        let field = distance_field(foes, WAY, closed, leaps);
        // (From the tile of its space that is nearest.)
        let space = self.start_space(who);
        let (n, mut at) = space.iter().copied().filter_map(|t| field.get(&t).map(|n| (*n, t))).min()?;
        let round = self.way_distances(who, foes, WAY);
        if space.iter().filter_map(|t| round.get(t)).min().is_some_and(|r| *r <= n + ROUND) {
            return None;
        }
        // Down the field, step by step, to the first door.
        while let Some(d) = field.get(&at).copied().filter(|d| *d > 0) {
            let steps = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
            let walked = steps.iter().map(|s| (at.0 + s.0, at.1 + s.1)).find(|t| field.get(t) == Some(&(d - 1)) && (t.0 == at.0 || t.1 == at.1 || diagonal_ok(closed((t.0, at.1)), closed((at.0, t.1)))));
            let jumped = || steps[..4].iter().flat_map(|s| (2..=RUN_AND_GAP).map(move |k| (at.0 + s.0 * k, at.1 + s.1 * k))).find(|t| field.get(t).is_some_and(|x| *x > 0 && leaps(*t).iter().any(|(from, k)| *from == at && x + k == d)));
            at = walked.or_else(jumped)?;
            if let Some(k) = door_at(&at) {
                return doors.into_iter().nth(k);
            }
        }
        None
    }

    /// A fighter's step at the shut door that keeps it from its foes `foes`: up to it, then it opens it (free, one a turn; a locked one
    /// with its key by its action) and may walk on, or, an enemy, strikes it with what is left of its action. Not while it can shoot at one from where it can go. True when it
    /// did something.
    pub(super) fn ai_door_step(&mut self, me: Who, foes: &[Who]) -> bool {
        let Some(c) = &self.fight else { return false };
        let turn = c.turn.clone();
        if turn.action && !turn.attacks_on() {
            return false;
        }
        let standing: Vec<Who> = foes.iter().copied().filter(|w| !c.fighter(*w).is_some_and(|f| f.down)).collect();
        let tiles: Vec<TilePos> = standing.iter().flat_map(|w| self.who_space(*w)).collect();
        let Some(way) = self.door_on_way(me, &tiles) else { return false };
        let specs = self.plain_specs(me);
        let shot = specs.iter().filter(|s| s.ranged).map(|s| s.range).max().unwrap_or(0).max(self.ai_spell_range(me));
        if shot > 0 {
            let n = self.space_n(me);
            let sees = |t: TilePos| standing.iter().any(|w| rules::space_dist(rules::space_anchor(t, n), n, self.space_anchor(*w), self.space_n(*w)) <= shot && self.cover_from(t, me, *w) != Cover::Total);
            if sees(self.who_tile(me)) || (!turn.ai_walked && self.reachable(me).keys().any(|t| sees(*t))) {
                return false;
            }
        }
        let near = way.tiles.iter().map(|t| self.dist_to(me, *t)).min().unwrap_or(i32::MAX);
        if way.opens && near <= 1 && !(if way.locked { turn.action } else { turn.interacted }) {
            self.opens_in_fight(me, way.door);
            return true;
        }
        let target = way.tiles[0];
        let harms = |s: &&AttackSpec| self.object_of(way.door).is_some_and(|o| s.can_harm_object(&o));
        // (Hand to hand rather than from afar.)
        let blade = specs.iter().filter(|s| !s.ranged).filter(harms).map(|s| s.reach.max(1)).max();
        let strikes = |g: &mut Self| !way.opens && g.act_ready(TurnAct::Attack).is_ok() && g.strike_object_with(target, true).is_ok();
        let at_it = turn.ai_walked || blade.is_none_or(|r| near <= r);
        let struck = at_it && strikes(self);
        if !struck && !turn.ai_walked && near > 1 && self.walks_to_door(me, &way.tiles) {
            return true;
        }
        if struck || (!at_it && strikes(self)) {
            // (Broken: it may walk on through it.)
            if self.object_broken(way.door) {
                self.rebuild_occupancy();
                if let Some(c) = &mut self.fight {
                    c.turn.ai_walked = false;
                }
            }
            return true;
        }
        // (It waits there: no walk the long way round.)
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
        }
        false
    }

    /// `me` walks as near the door on `tiles` as it gets this turn; false when it is there or can't come nearer.
    fn walks_to_door(&mut self, me: Who, tiles: &[TilePos]) -> bool {
        let (here, n) = (self.who_tile(me), self.space_n(me));
        let field = self.way_distances(me, tiles, WAY);
        let left = |t: &TilePos| {
            let beside = tiles.iter().any(|d| rules::space_dist(rules::space_anchor(*t, n), n, *d, 1) <= 1);
            if beside { 1 } else { field.get(t).copied().unwrap_or(200).max(2) }
        };
        let reach = self.reachable(me);
        let Some(to) = reach.iter().map(|(t, (cost, _))| (left(t), *cost, *t)).min().filter(|x| x.0 < left(&here)).map(|x| x.2) else { return false };
        let path = Self::path_to(&reach, here, to);
        if path.is_empty() {
            return false;
        }
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
        }
        self.walk(path);
        true
    }

    /// `me` opens door `d` in a fight (a locked one with its key: its action) and may walk on. It stays open: nobody shuts it behind them.
    fn opens_in_fight(&mut self, me: Who, d: usize) {
        self.faces_object(me, d);
        let locked = self.active_lock(d).is_some();
        if locked && self.in_party(me) {
            // (With its own key, as when the player does it: used up when the lock says so.)
            self.locks.hands = Some(me);
            self.unlock_and_open(d);
            self.locks.hands = None;
        } else {
            self.open_shut_door(d);
        }
        if let Some(c) = &mut self.fight {
            *(if locked { &mut c.turn.action } else { &mut c.turn.interacted }) = true;
            c.turn.unlocked = locked;
            c.turn.ai_walked = false;
        }
        self.door_moved(me, true);
    }
}

/// The longest way of one jump with its run-up, in tiles ([`Game::leaps_onto`]).
const RUN_AND_GAP: i32 = 12;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srd::{Abilities, DamageType};

    fn block(kind: &str, size: Size, str_: i32, int: i32) -> StatBlock {
        StatBlock { creature_type: kind.into(), size, abilities: Abilities([str_, 10, 10, int, 10, 10]), ..Default::default() }
    }

    #[test]
    fn who_opens_and_who_breaks_a_door() {
        use AtDoor::*;
        for (what, kind, size, str_, int, does) in [
            ("a goblin", "fey (goblinoid)", Size::Small, 8, 10, Opens),
            ("an ogre", "giant", Size::Large, 19, 5, Breaks),
            ("a gnoll", "fiend", Size::Medium, 14, 6, Breaks),
            ("a dretch", "fiend (demon)", Size::Small, 12, 5, Breaks),
            ("one with just wit enough", "giant", Size::Large, 18, 7, Opens),
            ("a werewolf", "monstrosity (lycanthrope)", Size::Medium, 16, 10, Opens),
            ("a wolf", "beast", Size::Medium, 14, 3, Leaves),
            ("a bear", "beast", Size::Large, 19, 2, Breaks),
            ("a clever beast", "Beast (dinosaur)", Size::Medium, 10, 8, Opens),
            ("a zombie", "undead", Size::Medium, 13, 3, Breaks),
            ("a skeleton", "undead", Size::Medium, 10, 6, Breaks),
            ("a small construct", "construct", Size::Small, 6, 1, Breaks),
            ("an ooze", "ooze", Size::Large, 14, 6, Leaves),
            ("a treant", "plant", Size::Huge, 23, 12, Opens),
            ("a strong plant", "plant", Size::Large, 18, 5, Breaks),
            ("an imp", "fiend (devil)", Size::Tiny, 6, 11, Opens),
            ("a strong Tiny one", "fiend", Size::Tiny, 20, 6, Leaves),
            ("rats", "swarm of tiny beasts", Size::Medium, 18, 6, Leaves),
            ("crawling claws", "swarm of tiny undead", Size::Medium, 14, 5, Leaves),
        ] {
            assert_eq!(at_doors(&block(kind, size, str_, int)), does, "{what}");
        }
    }

    /// Whoever in the example has a daily routine or walks rounds, and has the wits, opens the doors on the way (without a stat block: a
    /// commoner's).
    #[test]
    fn the_examples_people_open_the_doors_on_their_daily_ways() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
        let project = crate::project::Project::load(&root).expect("the example loads");
        assert!(opens_doors(&crate::srd::commoner()));
        let (mut n, mut shut_in) = (0, Vec::new());
        for name in project.list_maps() {
            let map = project.load_map(&name).expect("its maps load");
            for e in map.entities.iter().filter(|e| !e.schedule.is_empty() || e.patrol.is_some()) {
                let block = e.stats.clone().or_else(|| project.db.character(&e.def).and_then(|c| c.stats.clone())).unwrap_or_else(crate::srd::commoner);
                n += 1;
                if !opens_doors(&block) {
                    shut_in.push((name.clone(), e.def.clone(), block.creature_type.clone(), block.abilities.score(Ability::Int)));
                }
            }
        }
        assert!(n > 20, "{n} people with a routine");
        assert!(shut_in.iter().all(|x| x.2.to_ascii_lowercase().starts_with("beast")), "{shut_in:?}");
        eprintln!("{n} with a routine; who opens no door: {shut_in:?}");
    }

    #[test]
    fn only_a_blow_past_its_threshold_harms_a_door() {
        let door = ObjectStats { threshold: 5, ..Default::default() };
        let blow = |dice: &str, t: DamageType| AttackSpec { dice: dice.into(), damage_type: Some(t), ..Default::default() };
        assert!(blow("1d4+1", DamageType::Slashing).can_harm_object(&door));
        assert!(!blow("1d4", DamageType::Slashing).can_harm_object(&door));
        assert!(!blow("4d8", DamageType::Poison).can_harm_object(&door), "poison does nothing to things");
        assert!(!AttackSpec { net: true, ..blow("2d6", DamageType::Slashing) }.can_harm_object(&door));
    }
}
