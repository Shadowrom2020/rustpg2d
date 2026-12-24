//! Who somebody is in the running game (0.45, *A firm base*): [`Who`], a runtime uid, the hero's being the reserved
//! [`HERO_UID`]; and the list of everybody and everything on the map, [`Entities`], with the hero's entity in it.
//!
//! What is asked by who (`who_pos`, `body`, `who_index`…) finds the hero as it finds a party member or a goblin. What
//! goes through the list (`for e in &self.loaded.entities`, an index `i`) goes through everybody else: the hero stands
//! apart in it, since nearly every such loop asks about the others (whom the hero may talk to, who is hostile to them, what
//! is saved with the map), the occupancy lists the others by index, and the hero stays when the map changes. A loop about
//! everybody says so: [`Entities::everyone`].

use super::entity::{Body, RtEntity};

/// The hero's uid: beyond every uid of placed things (counted up from 1) and of what the game makes (`COMPANION_UID_BASE`,
/// `SPAWN_UID_BASE`…). In no map and no save, and no script sees it: they say `player`.
pub(super) const HERO_UID: u32 = u32::MAX;

/// Somebody: the hero, a party member, anyone else on the map, by runtime uid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Who(u32);

impl Who {
    /// The hero.
    pub(super) const HERO: Who = Who(HERO_UID);

    /// Whoever has the runtime uid `uid`.
    pub(super) fn of(uid: u32) -> Who {
        Who(uid)
    }

    pub(super) fn is_hero(self) -> bool {
        self == Who::HERO
    }

    /// The runtime uid of anyone but the hero: for the rules in which the hero really differs, and for what keeps `None`
    /// as the hero (events, saves).
    pub(super) fn npc(self) -> Option<u32> {
        (!self.is_hero()).then_some(self.0)
    }

    /// The runtime uid ([`HERO_UID`] for the hero).
    pub(super) fn uid(self) -> u32 {
        self.0
    }
}

/// Everybody and everything on the map, the hero apart from the others (see the module's text): as a list it is the others,
/// in their order.
pub(super) struct Entities {
    /// The hero's entity: its body, what shows over it, its fall. What a save keeps of the hero (hit points, conditions, what
    /// is carried, the look) is `WorldState`'s, the fields for it here stay unused.
    pub(super) hero: RtEntity,
    others: Vec<RtEntity>,
}

impl Entities {
    pub(super) fn new(hero: RtEntity, others: Vec<RtEntity>) -> Self {
        Entities { hero, others }
    }

    /// The hero's entity, to be taken over to the next map's list (a bare one stays).
    pub(super) fn take_hero(&mut self) -> RtEntity {
        let bare = RtEntity::bare(HERO_UID, crate::entity::EntityKind::Character, self.hero.body.clone());
        std::mem::replace(&mut self.hero, bare)
    }

    /// `who`'s entity, the hero's too.
    pub(super) fn who(&self, who: Who) -> Option<&RtEntity> {
        if who.is_hero() {
            return Some(&self.hero);
        }
        self.others.iter().find(|e| e.uid == who.0)
    }

    /// [`Entities::who`], to change it.
    pub(super) fn who_mut(&mut self, who: Who) -> Option<&mut RtEntity> {
        if who.is_hero() {
            return Some(&mut self.hero);
        }
        self.others.iter_mut().find(|e| e.uid == who.0)
    }

    /// Everybody: the hero first, then the others in their order.
    pub(super) fn everyone(&self) -> impl Iterator<Item = &RtEntity> {
        std::iter::once(&self.hero).chain(&self.others)
    }

    /// [`Entities::everyone`], to change them.
    pub(super) fn everyone_mut(&mut self) -> impl Iterator<Item = &mut RtEntity> {
        std::iter::once(&mut self.hero).chain(&mut self.others)
    }
}

impl std::ops::Deref for Entities {
    type Target = Vec<RtEntity>;
    fn deref(&self) -> &Vec<RtEntity> {
        &self.others
    }
}

impl std::ops::DerefMut for Entities {
    fn deref_mut(&mut self) -> &mut Vec<RtEntity> {
        &mut self.others
    }
}

impl<'a> IntoIterator for &'a Entities {
    type Item = &'a RtEntity;
    type IntoIter = std::slice::Iter<'a, RtEntity>;
    fn into_iter(self) -> Self::IntoIter {
        self.others.iter()
    }
}

impl<'a> IntoIterator for &'a mut Entities {
    type Item = &'a mut RtEntity;
    type IntoIter = std::slice::IterMut<'a, RtEntity>;
    fn into_iter(self) -> Self::IntoIter {
        self.others.iter_mut()
    }
}

impl super::Game {
    /// The hero's body: where they stand, which way they face, how they walk.
    pub(super) fn player(&self) -> &Body {
        &self.loaded.entities.hero.body
    }

    pub(super) fn player_mut(&mut self) -> &mut Body {
        &mut self.loaded.entities.hero.body
    }

    /// `who`'s body (None: nobody here by that uid).
    pub(super) fn body(&self, who: Who) -> Option<&Body> {
        self.loaded.entities.who(who).map(|e| &e.body)
    }

    /// [`Game::body`](super::Game::body), to change it.
    pub(super) fn body_mut(&mut self, who: Who) -> Option<&mut Body> {
        self.loaded.entities.who_mut(who).map(|e| &mut e.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{EntityKind, Facing};
    use gfx::prelude::vec2;

    fn someone(uid: u32, x: f32) -> RtEntity {
        RtEntity::bare(uid, EntityKind::Character, Body::at(vec2(x, 0.0), Facing::Down, vec2(24.0, 16.0), 50.0))
    }

    /// The hero is found by who, first among everyone, and no part of the list the loops and indices go through; taken
    /// over to another map's list it is the same entity.
    #[test]
    fn the_hero_is_asked_by_who_and_stands_apart_in_the_list() {
        let mut list = Entities::new(someone(HERO_UID, 1.0), vec![someone(7, 2.0), someone(9, 3.0)]);
        assert_eq!(list.who(Who::HERO).unwrap().body.pos.x, 1.0);
        assert_eq!(list.who(Who::of(9)).unwrap().body.pos.x, 3.0);
        assert!(list.who(Who::of(8)).is_none());
        assert_eq!(list.everyone().map(|e| e.uid).collect::<Vec<_>>(), [HERO_UID, 7, 9]);
        assert_eq!((list.len(), list[0].uid, list.iter().position(|e| e.uid == HERO_UID)), (2, 7, None));
        list.who_mut(Who::HERO).unwrap().body.pos.x = 5.0;
        let next = Entities::new(list.take_hero(), vec![someone(1, 8.0)]);
        assert_eq!((next.hero.body.pos.x, next.hero.uid, next.len()), (5.0, HERO_UID, 1));
    }

    #[test]
    fn who_is_a_uid() {
        assert_eq!((Who::HERO.npc(), Who::of(3).npc()), (None, Some(3)));
        assert!(Who::of(HERO_UID).is_hero() && !Who::of(3).is_hero());
        assert_eq!((Who::HERO.uid(), Who::of(3).uid()), (HERO_UID, 3));
    }
}
