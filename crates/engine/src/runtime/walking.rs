//! Walking alone (0.44, design point 13): outside fights the keys and the clicks walk the whole party (the hero ahead,
//! the members following), or one of the party alone: a member, or the hero while the members wait. The one walked
//! alone moves as the hero does ([`Game::update_player`] over [`Game::walker_body`]: its own speed and load, doors
//! opened on a click's way) and is the one who acts ([`Game::actor`]): E and right-clicks (talking, doors, chests,
//! corpses and what lies on the ground: into its own bag), the zones, traps and drops it walks into, the camera, the
//! light and the darkvision the scene is seen with. It does everything the hero does in the world: it climbs ladders
//! and walls, jumps pits and chasms by its own Strength, sits and lies on furniture, gathers with its own tool into its
//! own bag, plants its own seeds, fishes with its own rod, opens locks with its own key or thieves' tools and rolls the
//! checks of what it does itself (`checks.rs`: a dialog's checks stay the leader's). Everyone else holds where they
//! stand (a member's *stay* post is left as it was). A left click on a party row walks that one alone (on the one
//! walked alone: the whole party again), a right click opens its window; *Walk as a party* (R) brings the whole party
//! back, *Walk alone: next* (Z) steps through the party. A map change ends it (the whole party arrives), so does a
//! member walked alone going down, dying or leaving; a fight is fought by turns and leaves it as it was. Not saved.

use gfx::prelude::*;

use super::input::{self, Act};
use super::turns::Who;
use super::{Body, Game, Mover};
use crate::inventory::{Inventory, ItemStack};
use crate::lang::tr_ui;
use crate::path::TilePos;

/// Who the keys and the clicks walk outside fights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Walking {
    /// The whole party: the hero walks, the members follow.
    #[default]
    Party,
    /// The hero alone: the members wait where they are.
    Hero,
    /// A party member alone (its runtime uid): the hero and the others wait.
    Member(u32),
}

impl Game {
    /// The party member the keys and clicks walk now (its entity index): the one walked alone, or while the whole party
    /// walks the member who leads it (`formation.rs`: the hero follows then); none while the hero walks or leads, and
    /// none in a fight (the turns move everyone).
    pub(super) fn walked(&self) -> Option<usize> {
        let uid = match self.walking {
            Walking::Member(uid) => uid,
            Walking::Party => return self.leading_member(),
            Walking::Hero => return None,
        };
        if self.fight.is_some() {
            return None;
        }
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// Who acts now: in a fight the one whose turn the player plays ([`Game::acting`]); outside fights the one the keys
    /// walk (a member walked alone, or leading the party's walk: [`Game::walked`]), else the hero. Its spells, class
    /// features and bag are the action bar's Cast, Class and Use lists and the character window's Sheet and Spells tabs
    /// (0.44: every member is a character of its own; the hero leads). A member's own window uses that member's items.
    pub(super) fn actor(&self) -> Who {
        if self.fight.is_some() {
            return self.acting();
        }
        self.walked().map_or(Who::Player, |i| Who::Npc(self.loaded.entities[i].uid))
    }

    /// A message about what the one who acts did: `you` for the hero ("You pick the lock."), else `named` with the
    /// member's name for `{}` ("{} picks the lock."), both in the player's language.
    pub(super) fn actor_said(&self, you: &str, named: &str) -> String {
        self.said_of(self.actor(), you, named)
    }

    /// [`Game::actor_said`] for `who`.
    pub(super) fn said_of(&self, who: Who, you: &str, named: &str) -> String {
        match who {
            Who::Player => crate::lang::tr_ui(you).into_owned(),
            w => crate::lang::tr_ui(named).replacen("{}", &self.who_name(w), 1),
        }
    }

    /// The darkvision (feet) of the one the keys walk: a member walked alone or leading sees the dark with its own, and the
    /// scene's darkness and the checks by sight follow it; else (in fights too) the hero's.
    pub(super) fn actor_darkvision(&self) -> u32 {
        match self.walked() {
            Some(i) => self.darkvision_of(Who::Npc(self.loaded.entities[i].uid)),
            None => self.darkvision_ft(),
        }
    }

    /// Whether the members hold where they stand: one of the party walks alone (the hero too), outside fights.
    pub(super) fn walking_alone(&self) -> bool {
        self.walking != Walking::Party && self.fight.is_none()
    }

    /// The body the keys and clicks move: the member walked alone, else the hero.
    pub(super) fn walked_body(&self) -> &Body {
        match self.walked() {
            Some(i) => &self.loaded.entities[i].body,
            None => &self.player,
        }
    }

    pub(super) fn walked_body_mut(&mut self) -> &mut Body {
        match self.walked() {
            Some(i) => &mut self.loaded.entities[i].body,
            None => &mut self.player,
        }
    }

    /// The tile the walked one's feet stand on.
    pub(super) fn walked_tile(&self) -> TilePos {
        self.tile_of(self.walked_body().pos)
    }

    /// How the walked one moves through the world ([`Mover::Walked`] for a member).
    pub(super) fn walked_mover(&self) -> Mover {
        self.walked().map_or(Mover::Player, |i| Mover::Walked(self.loaded.entities[i].uid))
    }

    /// The walked one's speed (pixels a second, before running or sneaking): the hero's with its race, conditions and
    /// load; a member's by its own speed in feet (its load and conditions counted) against the hero's 30 ft.
    pub(super) fn walked_speed(&self) -> f32 {
        match self.walked() {
            Some(i) => self.player.speed * self.who_speed(Who::Npc(self.loaded.entities[i].uid)) as f32 / 30.0,
            None => self.player.speed * self.speed_factor(),
        }
    }

    /// The walker the keys move ([`super::routes::Walker`]: a member walked alone, else the hero), whose hop a jump is.
    pub(super) fn walked_walker(&self) -> super::routes::Walker {
        self.walked().map_or(super::routes::Walker::Player, |i| self.entity_walker(i))
    }

    /// Walks `w` from now on: the old one stops (its click's walk too), the members' following starts afresh, and the
    /// zones are the new one's (those it stands in don't fire). Said in a toast.
    pub(super) fn set_walking(&mut self, w: Walking) {
        if self.walking == w {
            return;
        }
        self.order = None;
        self.bump = None;
        self.chasms.leap = None;
        self.walked_body_mut().moving = false;
        // (A member who sat or lay down gets up: the party walks on, `furniture.rs`.)
        if let Some(i) = self.walked().filter(|&i| self.loaded.entities[i].npc_seat.is_some()) {
            self.npc_stand_up(i);
        }
        self.walking = w;
        for i in 0..self.loaded.entities.len() {
            self.forget_follow(i);
        }
        self.zones_inside = self.zones_at(self.walked_body().pos);
        let said = match w {
            Walking::Party => tr_ui("The whole party walks.").into_owned(),
            Walking::Hero => tr_ui("{} walks alone.").replacen("{}", &self.hero_name(), 1),
            Walking::Member(uid) => {
                let name = self.loaded.entities.iter().position(|e| e.uid == uid).map(|i| self.display_name(i)).unwrap_or_default();
                tr_ui("{} walks alone.").replacen("{}", &name, 1)
            }
        };
        self.ui.toast(said);
    }

    /// The hero's name as the HUD shows it ("Hero" without one).
    fn hero_name(&self) -> String {
        if self.world.player_name.trim().is_empty() {
            tr_ui("Hero").into_owned()
        } else {
            self.world.player_name.trim().to_string()
        }
    }

    /// Whether member `i` can be walked alone (or lead the party's walk): a member of the party (no summoned creature),
    /// here, on its feet.
    pub(super) fn walkable(&self, i: usize) -> bool {
        let e = &self.loaded.entities[i];
        e.active && e.hp > 0 && e.companion.as_ref().is_some_and(|l| !l.map.is_empty() && l.down.is_none())
    }

    /// Walks `target` alone: "player" (or "hero") the hero, else a party member here by name (as scripts name it, or
    /// as the HUD shows it); "party" (or "") the whole party. Err says why not.
    pub fn walk_alone(&mut self, target: &str) -> Result<(), String> {
        let t = target.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("party") {
            self.set_walking(Walking::Party);
            return Ok(());
        }
        if t.eq_ignore_ascii_case("player") || t.eq_ignore_ascii_case("hero") {
            self.set_walking(Walking::Hero);
            return Ok(());
        }
        let Some(i) = (0..self.loaded.entities.len()).find(|&i| self.loaded.entities[i].companion.is_some() && self.loaded.entities[i].active && (self.loaded.entities[i].name.eq_ignore_ascii_case(t) || self.display_name(i).eq_ignore_ascii_case(t))) else {
            return Err(format!("'{t}' is no party member here"));
        };
        if !self.walkable(i) {
            return Err(format!("'{t}' can't walk now (down, or summoned)"));
        }
        self.set_walking(Walking::Member(self.loaded.entities[i].uid));
        Ok(())
    }

    /// The party's order for stepping through it ([`Act::NextMember`]): the members who can walk, then the hero.
    fn walk_turns(&self) -> Vec<Walking> {
        let mut out: Vec<Walking> = (0..self.loaded.entities.len()).filter(|&i| self.walkable(i)).map(|i| Walking::Member(self.loaded.entities[i].uid)).collect();
        out.push(Walking::Hero);
        out
    }

    /// The keys outside fights: *Walk as a party* brings the whole party back, *Walk alone: next* walks the next of the
    /// party alone (from the whole party: the first member). True = a key was used.
    pub(super) fn update_walking_keys(&mut self, allowed: bool) -> bool {
        if !allowed || self.fight.is_some() || self.world.companions.is_empty() {
            return false;
        }
        if input::act_pressed(Act::WholeParty) {
            self.set_walking(Walking::Party);
            return true;
        }
        if input::act_pressed(Act::NextMember) {
            let cycle = self.walk_turns();
            let next = match cycle.iter().position(|w| *w == self.walking) {
                Some(k) => cycle[(k + 1) % cycle.len()],
                None => cycle[0],
            };
            self.set_walking(next);
            return true;
        }
        false
    }

    /// A left click on a party row (`who`: None = the hero's): that one walks alone; on the one walked alone already, the
    /// whole party walks again. A summoned creature's row opens its window instead; a member who is down says so.
    pub(super) fn row_walk(&mut self, who: Option<usize>) {
        let want = match who {
            None => Walking::Hero,
            Some(i) => {
                let e = &self.loaded.entities[i];
                if e.companion.as_ref().is_some_and(|l| l.map.is_empty()) {
                    self.open_companion_window(i);
                    return;
                }
                if !self.walkable(i) {
                    let name = self.display_name(i);
                    self.ui.toast(tr_ui("{} is out cold. Heal them to get them back up.").replacen("{}", &name, 1));
                    return;
                }
                Walking::Member(e.uid)
            }
        };
        self.set_walking(if self.walking == want { Walking::Party } else { want });
    }

    /// Whether the party row of `who` (None = the hero) is the one walked alone (it is highlighted).
    pub(super) fn row_walked(&self, who: Option<usize>) -> bool {
        match (who, self.walking) {
            (None, Walking::Hero) => true,
            (Some(i), Walking::Member(uid)) => self.loaded.entities[i].uid == uid,
            _ => false,
        }
    }

    /// Once a frame: a script's request (`walk_alone`, `walk_together`) is taken; a member walked alone that went down,
    /// died, left the party or isn't here any more gives the walk back to the whole party (in a fight too).
    pub(super) fn check_walked(&mut self) {
        if let Some(r) = self.world.walk_request.take() {
            if let Err(e) = self.walk_alone(&r) {
                eprintln!("[script] walk_alone: {e}");
            }
        }
        let Walking::Member(uid) = self.walking else { return };
        let here = self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some());
        if here.is_none_or(|i| !self.walkable(i)) {
            self.set_walking(Walking::Party);
        }
    }

    /// `walking=` for status (and `walking()` for scripts): "party" while the whole party walks, "player" the hero alone,
    /// else the name of the member walked alone (as scripts name it).
    pub(super) fn walking_status(&self) -> String {
        match self.walking {
            Walking::Party => "party".into(),
            Walking::Hero => "player".into(),
            Walking::Member(uid) => self.loaded.entities.iter().find(|e| e.uid == uid).map_or_else(|| "party".into(), |e| if e.name.is_empty() { e.def.clone() } else { e.name.clone() }),
        }
    }

    /// What a member walked alone picks up or takes out of a chest or off a corpse goes into its own bag: `stack`, what
    /// fits; returns how many didn't. Said in a toast.
    pub(super) fn member_takes(&mut self, i: usize, stack: ItemStack) -> u32 {
        let (item, count) = (stack.item.clone(), stack.count);
        let mut bag = self.member_bag(i);
        let left = bag.add_stack(stack);
        if left < count {
            self.set_member_bag(i, &bag);
            self.say_taken(i, &[(item.clone(), count - left)]);
        }
        if left > 0 {
            let name = self.display_name(i);
            self.ui.toast(tr_ui("{}'s bag is full.").replacen("{}", &name, 1));
        }
        left
    }

    /// A member walked alone opened a chest or a corpse (`uid`): everything in it that fits goes into the member's own
    /// bag (a dead member's body stays: it is carried, not packed). Returns how many items it took.
    pub(super) fn member_loots(&mut self, i: usize, uid: u32) -> u32 {
        if self.container_inv(uid).is_none() {
            return 0;
        }
        let map = self.loaded.map.name.clone();
        let mut bag = self.member_bag(i);
        let mut taken: Vec<(String, u32)> = Vec::new();
        let mut full = false;
        if let Some(chest) = self.world.containers.get_mut(&map).and_then(|m| m.get_mut(&uid)) {
            for k in 0..chest.slots.len() {
                let Some(s) = chest.slots[k].clone() else { continue };
                if crate::state::body_of(&s.item).is_some() {
                    continue;
                }
                let moved = Inventory::transfer(chest, k, &mut bag, None);
                full |= moved < s.count;
                if moved > 0 {
                    match taken.iter_mut().find(|t| t.0 == s.item) {
                        Some(t) => t.1 += moved,
                        None => taken.push((s.item.clone(), moved)),
                    }
                }
            }
        }
        let n = taken.iter().map(|t| t.1).sum();
        if n > 0 {
            self.set_member_bag(i, &bag);
            self.audio.play(&self.project.config.sfx.pickup);
            self.say_taken(i, &taken);
        }
        if full {
            let name = self.display_name(i);
            self.ui.toast(tr_ui("{}'s bag is full.").replacen("{}", &name, 1));
        }
        n
    }

    /// "Kit takes Rope, Arrow x20."
    fn say_taken(&mut self, i: usize, taken: &[(String, u32)]) {
        let list: Vec<String> = taken
            .iter()
            .map(|(item, n)| {
                let name = self.project.db.item(item).map_or(item.clone(), |d| crate::lang::tr(&d.name).to_string());
                if *n > 1 { format!("{name} x{n}") } else { name }
            })
            .collect();
        let who = self.display_name(i);
        self.ui.toast(tr_ui("{} takes {}.").replacen("{}", &who, 1).replacen("{}", &list.join(", "), 1));
    }

    /// A member walked alone walked into drop zone `uid` (a pit, a ledge) and couldn't jump it ([`Game::enter_drop`]): it falls, takes
    /// the fall's damage and lies prone a moment; it lands past the gap when there is ground there, on the spawn the
    /// drop names on this map, or where it is; a drop to another map takes the whole party there. True = it fell.
    pub(super) fn member_drop(&mut self, i: usize, uid: u32) -> bool {
        use crate::map::ZoneKind;
        let Some(z) = self.loaded.map.zones.iter().find(|z| z.uid == uid) else { return false };
        let ZoneKind::Drop { height_ft, target_map, target_spawn } = z.kind.clone() else { return false };
        let who = Who::Npc(self.loaded.entities[i].uid);
        if self.who_flies(who) {
            return false;
        }
        let ts = self.ts();
        let dice = super::movement::fall_dice(height_ft);
        let dmg = if dice.is_empty() { 0 } else { self.world.roll_dice(&dice).map_or(0, |r| r.total as i32) };
        self.moves.last_fall = Some((height_ft, dmg));
        let name = self.display_name(i);
        self.ui.toast(tr_ui("{} falls {}.").replacen("{}", &name, 1).replacen("{}", &crate::lang::feet(height_ft as f32), 1));
        self.order = None;
        if !target_map.is_empty() && target_map != self.loaded.map.name {
            if dmg > 0 {
                self.damage_entity(i, dmg);
            }
            self.transition(&target_map, super::Arrival::Spawn(target_spawn));
            return true;
        }
        // Where it lands: the spawn named on this map, else the ground past the gap it walked into.
        let at = self.loaded.entities[i].body.pos;
        let spawn = (!target_spawn.is_empty())
            .then(|| self.loaded.map.zones.iter().filter(|z| matches!(z.kind, ZoneKind::Spawn) && z.name == target_spawn).map(|z| z.arrival_point(ts)).min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at))))
            .flatten();
        let past = || {
            let here = crate::grid::feet_tile(at, ts);
            let d = self.loaded.entities[i].body.facing.dir();
            let step = if d.0.abs() >= d.1.abs() { (d.0.signum() as i32, 0) } else { (0, d.1.signum() as i32) };
            let is_drop = |t: (i32, i32)| self.loaded.occupancy.has(t.0, t.1, super::occupancy::OCC_DROP);
            let edge = (0..3).map(|k| (here.0 + step.0 * k, here.1 + step.1 * k)).find(|t| is_drop(*t))?;
            let (n, land) = super::movement::gap_along(edge, step, self.loaded.map.width.max(self.loaded.map.height) as i32, is_drop);
            (n > 0 && self.loaded.map.in_bounds(land.0, land.1) && !self.tile_solid(land.0, land.1)).then(|| crate::grid::feet_spot(land, ts))
        };
        if let Some(p) = spawn.or_else(past) {
            let body = self.loaded.entities[i].body.clone();
            let spot = self.free_spot(&body, p, Mover::Walked(self.loaded.entities[i].uid));
            self.loaded.entities[i].body.pos = spot;
            self.loaded.entities[i].body.moving = false;
            self.occupy(i);
            self.zones_inside = self.zones_at(spot);
        }
        if dmg > 0 {
            self.damage_entity(i, dmg);
            // (SRD 5.2.1, *Falling*: prone on landing unless the fall did no damage.)
            if self.loaded.entities.get(i).is_some_and(|e| e.hp > 0) {
                self.apply_entity_effect(i, &crate::srd::conditions::ConditionSpec::new(crate::srd::Condition::Prone, super::movement::FALL_PRONE));
            }
        }
        true
    }

    /// The camera's point when nothing moved it: the member walked alone, else `None` (the hero).
    pub(super) fn walked_focus(&self) -> Option<Vec2> {
        self.walked().map(|i| {
            let p = self.loaded.entities[i].body.pos;
            vec2(p.x, p.y - 8.0)
        })
    }
}
