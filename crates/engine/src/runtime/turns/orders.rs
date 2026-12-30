//! What a spell makes of a creature's turn: the one word of Command, Bestow Curse's faltering, Calm Emotions' indifference; and what a
//! rust monster makes of its armor.

use super::{Game, Who};
use crate::defs::EquipSlot;
use crate::grid::TilePos;
use crate::srd::conditions::{self, Buff, CommandWord, Condition, ConditionSpec};

/// The source of being out of the world between two turns (`Buff::Blinks`).
const BLINK: &str = "act:blink";

impl Game {
    /// The word `who` was told (`Buff::Commanded`) and who told it.
    fn told(&self, who: Who) -> Option<(CommandWord, String)> {
        conditions::buffs(self.who_conditions(who)).find_map(|b| if let Buff::Commanded { word, mark } = b { Some((*word, mark.clone())) } else { None })
    }

    /// `who`'s turn starts and it was told a word it needn't get up for (SRD 5.2.1, *Command*): it drops what it holds, falls prone or
    /// halts, and the turn is over (true).
    pub(super) fn commanded_at_once(&mut self, who: Who) -> bool {
        let Some((word, _)) = self.told(who).filter(|t| matches!(t.0, CommandWord::Drop | CommandWord::Grovel | CommandWord::Halt)) else { return false };
        self.follows(who, word);
        match word {
            CommandWord::Drop => self.drops_all(who),
            CommandWord::Grovel => {
                if let Some(l) = self.who_conditions_mut(who) {
                    conditions::apply_from(l, &ConditionSpec::new(Condition::Prone, 0.0), "");
                }
            }
            _ => {}
        }
        if let Some(c) = &mut self.fight {
            (c.turn.moved, c.turn.action, c.turn.bonus, c.turn.attacks_left) = (c.turn.speed, true, true, 0);
        }
        self.next_turn();
        true
    }

    /// Told to approach or to flee: its walk begins, by the shortest way to within 5 feet of whoever told it, or as far away as it gets
    /// with a dash. The turn is over with the walk (`Turn::told`), but for one that approached and is still farther off.
    pub(super) fn commanded_walk(&mut self, who: Who) {
        let Some((word, mark)) = self.told(who) else { return };
        self.follows(who, word);
        let Some(by) = self.who_of_tag(&mark).filter(|b| *b != who) else { return };
        let flees = word == CommandWord::Flee;
        if flees {
            let speed = self.who_speed_now(who);
            if let Some(c) = &mut self.fight {
                c.turn.dash(speed);
            }
        }
        let (here, n) = (self.who_tile(who), self.space_n(who));
        let (at, wide) = (self.space_anchor(by), self.space_n(by));
        let far = |t: crate::grid::TilePos| crate::srd::combat::space_dist(crate::srd::combat::space_anchor(t, n), n, at, wide);
        let reach = self.reachable(who);
        let goal = reach.iter().map(|(t, (cost, _))| (*t, *cost)).min_by_key(|(t, cost)| (if flees { -far(*t) } else { far(*t).max(1) }, *cost, *t)).map_or(here, |x| x.0);
        let path = Self::path_to(&reach, here, goal);
        let over = flees || far(goal) <= 1;
        if let Some(c) = &mut self.fight {
            c.turn.ai_walked = true;
            c.turn.told = true;
            if over {
                (c.turn.action, c.turn.bonus, c.turn.attacks_left) = (true, true, 0);
                c.turn.multi.clear();
            } else {
                c.turn.told = false;
            }
            // (The way it was told, not a jump the player is asked about.)
            c.walking = path;
        }
    }

    /// The word is heeded: said, and gone.
    fn follows(&mut self, who: Who, word: CommandWord) {
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui(word.name())));
        if let Some(l) = self.who_conditions_mut(who) {
            l.retain(|a| !matches!(a.buff, Some(Buff::Commanded { .. })));
        }
    }

    /// `who` lets go of the weapon in each hand (told to drop it): they land beside it.
    fn drops_all(&mut self, who: Who) {
        let mut dropped = false;
        for left in [false, true] {
            let held = |g: &Game, s: &super::AttackSpec| s.offhand == left && !s.spell && g.thrown_item(who, s).is_some_and(|id| g.project.db.item(&id).is_some_and(|d| d.weapon.is_some()));
            let spec = self.attack_specs(who).into_iter().find(|s| held(self, s)).or_else(|| left.then(|| super::AttackSpec { offhand: true, ..Default::default() }).filter(|s| held(self, s)));
            if let Some(spec) = spec {
                self.leaves_hand(who, (self.space_anchor(who), self.space_n(who)), &spec, "drop");
                dropped = true;
            }
        }
        if !dropped {
            let name = self.who_name(who);
            self.fight_log(format!("{name}: {}", crate::lang::tr_ui("holds nothing to drop")));
        }
    }

    /// A curse that makes `who` falter (`Buff::Falters`: Bestow Curse): the save at the start of its turn; failed, it takes the Dodge
    /// action.
    pub(super) fn falters(&mut self, who: Who) {
        let Some((ability, dc, source)) = self.who_conditions(who).iter().find_map(|a| if let Some(Buff::Falters { ability, dc }) = &a.buff { Some((*ability, *dc, a.source.clone())) } else { None }) else { return };
        self.resolving.magic_save = true;
        let rec = self.who_check(who, ability.id(), dc, true);
        self.resolving.magic_save = false;
        let line = format!("{}: {}, {}", self.who_name(who), self.source_name(&source), Self::save_said(ability, rec.as_ref(), dc));
        self.fight_log(line);
        if rec.is_some_and(|r| r.success == Some(true)) {
            return;
        }
        let Some(c) = &mut self.fight else { return };
        (c.turn.action, c.turn.attacks_left) = (true, 0);
        c.turn.multi.clear();
        if let Some(f) = c.fighter_mut(who) {
            f.dodging = true;
        }
        let name = self.who_name(who);
        self.fight_log(format!("{name}: {}", crate::lang::tr_ui("can only dodge")));
    }

    /// Whether `who` doesn't care about its foes now (Calm Emotions).
    pub(super) fn indifferent(&self, who: Who) -> bool {
        conditions::buffs(self.who_conditions(who)).any(|b| *b == Buff::Indifferent)
    }

    /// Whether `who` is out of the world for the others (`Buff::Apart`: Etherealness, Maze).
    pub(in crate::runtime) fn apart(&self, who: Who) -> bool {
        conditions::apart(self.who_conditions(who))
    }

    /// Whoever was out of the world and is back (Banishment, Maze, Blink) stands in the space it left, or, when somebody stands there
    /// by now, in the nearest one that is free.
    pub(in crate::runtime) fn back_in_the_world(&mut self) {
        let Some(c) = &self.fight else { return };
        let now: Vec<Who> = c.order.iter().filter(|f| !f.out).map(|f| f.who).filter(|w| self.apart(*w)).collect();
        if now.is_empty() && c.away.is_empty() {
            return;
        }
        let was = self.fight.as_mut().map(|c| std::mem::replace(&mut c.away, now.clone())).unwrap_or_default();
        for who in was.into_iter().filter(|w| !now.contains(w)) {
            let taken: Vec<TilePos> = self.fighter_tiles(who).into_iter().map(|x| x.2).collect();
            if !self.who_space(who).iter().any(|t| taken.contains(t)) || self.in_chasm(who) || self.fight.as_ref().and_then(|c| c.fighter(who)).is_none_or(|f| f.out) {
                continue;
            }
            let (at, n, fly) = (self.who_tile(who), self.space_n(who), self.who_flies(who));
            let fits = |t: TilePos| self.space_for(t, n, fly).is_some_and(|(space, _)| !space.iter().any(|p| taken.contains(p)));
            let ring = |r: i32| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dy| (dx, dy))).filter(move |d| d.0.abs().max(d.1.abs()) == r);
            let to = (1..=8).find_map(|r| ring(r).map(|d| (at.0 + d.0, at.1 + d.1)).filter(|t| fits(*t)).min_by_key(|t| (t.0 - at.0).pow(2) + (t.1 - at.1).pow(2)));
            if let Some(t) = to {
                self.stand_at(who, t);
            }
        }
    }

    /// Puts `who` on tile `t` at once, without a walk.
    fn stand_at(&mut self, who: Who, t: TilePos) {
        let pos = crate::grid::feet_spot(t, self.ts());
        match self.who_index(who) {
            None => {
                let p = self.player_mut();
                (p.pos, p.move_target, p.moving) = (pos, None, false);
            }
            Some(i) => {
                let e = &mut self.loaded.entities[i];
                (e.body.pos, e.body.move_target) = (pos, None);
                self.occupy(i);
            }
        }
    }

    /// Whether `who` can neither attack nor cast in the shape it is in (`Buff::Harmless`: Gaseous Form).
    pub(in crate::runtime) fn harmless(&self, who: Who) -> bool {
        conditions::buffs(self.who_conditions(who)).any(|b| *b == Buff::Harmless)
    }

    /// `who`'s turn is over: whoever blinks (`Buff::Blinks`) is out of the world until its next turn on 4 or more of a d6.
    pub(super) fn blinks(&mut self, who: Who) {
        let Some(source) = self.who_conditions(who).iter().find(|a| a.buff == Some(Buff::Blinks)).map(|a| a.source.clone()) else { return };
        let n = crate::srd::dice::Expr::parse("1d6").map_or(0, |e| e.roll(&crate::srd::dice::NoMods).total);
        let (name, spell) = (self.who_name(who), self.source_name(&source));
        let away = n >= 4;
        self.fight_log(format!("{name}: {} d6 {n}{}", crate::lang::tr(&spell), if away { format!(", {}", crate::lang::tr_ui("out of the world")) } else { String::new() }));
        let tag = self.who_tag(who);
        if let Some(l) = self.who_conditions_mut(who).filter(|_| away) {
            // (A source of its own: it ends at the start of the next turn, the spell goes on.)
            conditions::apply_counted(l, &ConditionSpec::boon(Buff::Apart, conditions::LastsUntil::TargetStart.secs(1)), BLINK, &tag);
        }
    }

    /// Mending on `who` (`SpellPart::Mend`): what rust ate off one thing of its metal gear is back, worn first, then carried; else the
    /// damaged or broken prop nearest to it, within two tiles, is whole again ([`Game::mend_object`]).
    pub(super) fn mends(&mut self, who: Who) {
        let rusty: Vec<String> = self.carried_all(who).into_iter().filter(|id| self.rusty(id)).collect();
        let mended = self.all_stacks_mut(who).into_iter().find(|s| s.spent > 0 && rusty.contains(&s.item)).map(|s| {
            s.spent = 0;
            s.item.clone()
        });
        let name = match mended {
            Some(id) => {
                self.things_changed(who);
                self.project.db.item(&id).map_or(id.clone(), |d| d.name.clone())
            }
            None => {
                let (here, ts) = (self.who_pos(who), self.ts());
                let near = (0..self.loaded.entities.len()).filter(|i| self.mendable(*i)).map(|i| (self.loaded.entities[i].body.pos.distance(here), i)).filter(|x| x.0 <= 2.5 * ts).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, i)) = near else {
                    self.ui.toast(crate::lang::tr_ui("Nothing to mend here").into_owned());
                    return;
                };
                if !self.mend_object(i) {
                    self.ui.toast(crate::lang::tr_ui("Something is in the way.").into_owned());
                    return;
                }
                self.entity_display_name(self.loaded.entities[i].uid).unwrap_or_default()
            }
        };
        self.ui.toast(crate::lang::tr_ui("Mended: {}").replacen("{}", &crate::lang::tr(&name), 1));
    }

    /// `hurt` took damage: whoever of its side sees that is indifferent no longer.
    pub(super) fn witnessed(&mut self, hurt: Who) {
        let Some(c) = &self.fight else { return };
        let side = c.fighter(hurt).map(|f| f.side);
        let see: Vec<Who> = c.order.iter().filter(|f| Some(f.side) == side && f.who != hurt && !f.out).map(|f| f.who).filter(|w| self.who_conditions(*w).iter().any(|a| a.ally_hurt_ends)).collect();
        for w in see {
            if !self.can_see(w, hurt) {
                continue;
            }
            let over = self.who_conditions(w).iter().find(|a| a.ally_hurt_ends).map(|a| a.source.clone()).unwrap_or_default();
            if let Some(l) = self.who_conditions_mut(w) {
                l.retain(|a| !a.ally_hurt_ends);
            }
            let line = format!("{}: {} {}", self.who_name(w), self.source_name(&over), crate::lang::tr_ui("ends"));
            self.fight_log(line);
        }
    }

    /// The mode the computer casts spell `d` in at `target`: the word of a Command that serves `side` best, else the first. Away with one
    /// that stands beside a badly hurt friend or the caster itself, on the ground with one that is held or has a friend beside it, else it lets go of its
    /// weapon, else it halts.
    pub(super) fn ai_mode(&self, me: Who, d: &crate::skills::SpellDef, target: Who) -> usize {
        if let Some(k) = self.ai_hexed_ability(d, target) {
            return k;
        }
        let word_of = |k: usize| d.in_mode(k).parts.iter().find_map(|p| if let crate::skills::SpellPart::Buff { buff: Buff::Commanded { word, .. }, .. } = p { Some(*word) } else { None });
        if word_of(0).is_none() {
            return 0;
        }
        let Some(c) = &self.fight else { return 0 };
        let side = c.fighter(me).map(|f| f.side);
        let beside: Vec<Who> = c.order.iter().filter(|f| Some(f.side) == side && !f.out && !f.down && self.who_dist(f.who, target) <= 1).map(|f| f.who).collect();
        let hurt = |w: Who| {
            let (hp, max) = self.who_hp(w);
            hp * 3 < max
        };
        let armed = self.attack_specs(target).first().is_some_and(|s| !s.spell && self.thrown_item(target, s).is_some_and(|id| self.project.db.item(&id).is_some_and(|i| i.weapon.is_some())));
        // (Whom something holds can't be sent away.)
        let goes = crate::srd::conditions::rules(self.who_conditions(target)).speed > 0.0;
        let want = if goes && (beside.contains(&me) || beside.iter().any(|w| hurt(*w))) {
            CommandWord::Flee
        } else if !beside.is_empty() {
            CommandWord::Grovel
        } else if armed {
            CommandWord::Drop
        } else {
            CommandWord::Halt
        };
        (0..d.modes().len()).find(|k| word_of(*k) == Some(want)).unwrap_or(0)
    }

    /// Whether rust can eat at the item `id`: a plain piece of metal, no magic one.
    fn rusty(&self, id: &str) -> bool {
        self.project.db.item(id).is_some_and(|d| super::throwing::is_metal(d) && d.magic.is_none() && d.max_charges() == 0)
    }

    /// How much rust took of what `who` wears or holds in `slot` (`ItemStack::spent` of a thing without charges).
    fn rust_on(&self, who: Who, slot: EquipSlot) -> i32 {
        self.gear(who).and_then(|g| g.get(slot)).filter(|s| s.spent > 0 && self.rusty(&s.item)).map_or(0, |s| s.spent as i32)
    }

    /// What rust took off the armor class of the armor `who` wears.
    pub(super) fn corroded_armor(&self, who: Who) -> i32 {
        self.rust_on(who, EquipSlot::Body)
    }

    /// What rust takes off an attack roll of `who` made with `spec`.
    pub(super) fn corroded_weapon(&self, who: Who, spec: &super::AttackSpec) -> i32 {
        let slot = if spec.offhand { EquipSlot::Offhand } else { EquipSlot::Weapon };
        if spec.spell || self.rust_on(who, slot) == 0 || self.thrown_item(who, spec).as_deref() != self.worn(who, slot) {
            return 0;
        }
        self.rust_on(who, slot)
    }

    /// The slot of what a rust monster eats at on `who`: the armor, else the weapon in hand.
    pub(super) fn rusts_at(&self, who: Who) -> Option<EquipSlot> {
        [EquipSlot::Body, EquipSlot::Weapon].into_iter().find(|s| self.worn(who, *s).is_some_and(|id| self.rusty(id)))
    }

    /// The antennae got at it (`StatAction::rusts`): 1 more off what the object gives; armor that gives no more than 10, a weapon 5
    /// worse, is gone.
    pub(super) fn rust_eats(&mut self, who: Who) {
        let Some(slot) = self.rusts_at(who) else { return };
        let Some(id) = self.worn(who, slot).map(str::to_string) else { return };
        let (what, ac) = self.project.db.item(&id).map_or((id.clone(), 10), |d| (crate::lang::tr(&d.name), d.armor.as_ref().map_or(10, |a| a.base_ac)));
        let Some(Some(s)) = self.worn_mut(who, slot) else { return };
        s.spent += 1;
        let lost = s.spent as i32;
        let gone = if slot == EquipSlot::Body { ac - lost <= 10 } else { lost >= 5 };
        if gone {
            if let Some(x) = self.worn_mut(who, slot) {
                *x = None;
            }
        }
        self.things_changed(who);
        let name = self.who_name(who);
        let line = if gone { crate::lang::tr_ui("{}: the {} falls to rust").into_owned() } else { format!("{} -{lost}", crate::lang::tr_ui("{}: the {} rusts,")) };
        self.fight_log(line.replacen("{}", &name, 1).replacen("{}", &what, 1));
    }

    /// `attacker` hit `who` with an attack roll: a rust monster's Reflexive Antennae (`StatAction::when_hit`).
    pub(super) fn reflexes(&mut self, attacker: Who, who: Who) {
        let free = self.fight.as_ref().and_then(|c| c.fighter(who)).is_some_and(|f| self.may_react(f) && !f.down && !f.out) && conditions::can_act(self.who_conditions(who));
        let Some(a) = self.who_block(who).filter(|_| free).and_then(|b| b.actions.iter().find(|a| a.when_hit).cloned()) else { return };
        if self.who_dist(who, attacker) > (a.range_ft / 5).max(1) as i32 || !self.action_takes(who, &a, attacker) {
            return;
        }
        if let Some(f) = self.fight.as_mut().and_then(|c| c.fighter_mut(who)) {
            f.reacted = true;
        }
        let held = std::mem::take(&mut self.resolving);
        self.use_action(who, &a, super::casting::CastAt::On(attacker));
        self.resolving = held;
    }

    /// Whether `who` is in water: the ground under it is a lake's, a river's, the sea's.
    pub(in crate::runtime) fn in_water(&self, who: Who) -> bool {
        self.water_at(self.who_tile(who))
    }

    /// Whether the ground of tile (`x`, `y`) is a lake's, a river's, the sea's.
    pub(in crate::runtime) fn water_at(&self, (x, y): TilePos) -> bool {
        let per = (crate::project::TILE_SIZE / crate::ground::CELL) as i32;
        let m = &self.loaded.map;
        m.material_of(m.ground.get(x * per + per / 2, y * per + per / 2)).and_then(|id| self.project.db.material(id)).is_some_and(|d| d.map_kind() == crate::ground::MapKind::Water)
    }
}
