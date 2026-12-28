//! Homes and furniture: maps the player owns (`WorldState.maps.homes`, `set_home`), furniture items
//! (`ItemDef::furniture`) placed there as props (`WorldState.maps.furniture`, uids from
//! [`FURNITURE_UID_BASE`]) and picked up again. E on placed furniture asks first: use it (a
//! bed, a chair, a chest) or pick it up.

use gfx::prelude::*;

use super::occupancy::Occupancy;
use super::{Game, RtEntity};
use crate::entity::{EntityInstance, EntityKind, Facing};
use crate::events::runner::ActionCtx;
use crate::events::Action;
use crate::map::ZoneKind;
use crate::state::{DROPPED_UID_BASE, FURNITURE_UID_BASE};

/// The variable the furniture question answers into.
const FURNITURE_ANSWER: &str = "_furniture_answer";

/// The furniture question waiting for its answer.
#[derive(Clone, Copy, Debug)]
pub(super) struct FurnitureAsk {
    pub(super) uid: u32,
    /// Asked "Use / Pick up / Leave it" (else "Pick up / Leave it").
    pub(super) usable: bool,
}

fn ui(text: &str) -> String {
    crate::lang::tr_ui(text).into_owned()
}

impl Game {
    /// Whether `uid` is a piece of furniture the player placed.
    pub(super) fn is_placed_furniture(uid: u32) -> bool {
        (FURNITURE_UID_BASE..DROPPED_UID_BASE).contains(&uid)
    }

    /// The furniture placed on `map` as placed props: entering the map adds them to its entities,
    /// so they work like props placed in the editor (a chest's contents, states, triggers).
    pub(super) fn furniture_instances(&self, map: &str) -> Vec<EntityInstance> {
        self.world.maps.furniture.get(map).into_iter().flatten().map(|f| EntityInstance::new(f.uid, EntityKind::Prop, &f.prop, f.x, f.y)).collect()
    }

    /// Using furniture item `item`: placed on the free tile in front in a home of the player's.
    /// `None` when the item isn't furniture, else whether it stands there now (why not is said).
    pub(super) fn place_furniture(&mut self, who: super::who::Who, item: &str) -> Option<bool> {
        let prop = self.project.db.item(item).map(|d| d.furniture.clone()).filter(|p| !p.is_empty())?;
        let map = self.loaded.map.name.clone();
        if !self.world.maps.homes.contains(&map) {
            self.ui.toast("Furniture goes in your home.".into());
            return Some(false);
        }
        if self.project.db.prop(&prop).is_none() {
            crate::say!(Game, "furniture item '{item}' places the unknown prop '{prop}'");
            self.ui.toast("Nothing happens.".into());
            return Some(false);
        }
        let ts = self.ts();
        let Some((at, facing)) = self.body(who).map(|b| (b.pos, b.facing)) else { return Some(false) };
        let (dx, dy) = facing.dir();
        // (The tile next to the one stood on, wherever on that the feet are: a script's `place()` puts them on its lower
        // edge, from where nine tenths of a tile up is still the same tile.)
        let (tx, ty) = self.tile_of(at);
        let tile = (tx + dx as i32, ty + dy as i32);
        let mut pos = self.tile_spot(tile);
        // Furniture wider (or deeper) than a tile reaches away from whoever places it, not over them.
        let r = self.footprint(&self.new_rt_entity(EntityKind::Prop, &prop, 0, "", pos, Facing::Down, true));
        pos += match facing {
            Facing::Right => vec2((r.w - ts).max(0.0) / 2.0, 0.0),
            Facing::Left => vec2(-(r.w - ts).max(0.0) / 2.0, 0.0),
            Facing::Down => vec2(0.0, (r.h - ts).max(0.0)),
            Facing::Up => Vec2::ZERO,
        };
        let rt = self.new_rt_entity(EntityKind::Prop, &prop, 0, "", pos, Facing::Down, true);
        if !self.room_for(&rt) {
            self.ui.toast("There's no room there.".into());
            return Some(false);
        }
        if self.bag_take(who, item, 1) == 0 {
            return Some(false);
        }
        let uid = self.world.add_furniture(&map, &prop, item, pos.x, pos.y);
        let inst = EntityInstance::new(uid, EntityKind::Prop, &prop, pos.x, pos.y);
        let rt = self.build_placed(&map, &inst);
        self.loaded.map.entities.push(inst);
        self.loaded.index_placed();
        let name = self.project.db.prop(&prop).map_or(prop.clone(), |d| d.name.clone());
        self.loaded.entities.push(rt);
        let i = self.loaded.entities.len() - 1;
        self.occupy(i);
        self.audio.play(&self.project.config.sfx.pickup);
        self.ui.toast(crate::lang::tr_ui(&format!("Placed the {name}.")).into_owned());
        Some(true)
    }

    /// The ground a piece of furniture takes: its hitbox, or for a flat prop drawn as a picture (a
    /// rug) its picture.
    fn footprint(&self, e: &RtEntity) -> Rect {
        let Some(d) = self.project.db.prop(&e.def).filter(|d| e.flat && !d.texture.is_empty()) else { return e.body.rect() };
        let size = self.assets.texture_size(&d.texture, self.ts());
        // (2 px in: rugs side by side may touch.)
        Rect::new(e.body.pos.x - size.x / 2.0 + 2.0, e.body.pos.y - size.y + 2.0, size.x - 4.0, size.y - 4.0)
    }

    /// Whether furniture `rt` fits where it stands: on the map, on walkable tiles away from
    /// doors and arrival points, clear of solid decorations (a flat piece at its feet). A flat piece (a rug) may lie under
    /// the player and other things, but not on another flat piece; anything else needs the
    /// player and other entities out of the way, flat ones excepted (a table goes on a rug).
    fn room_for(&self, rt: &RtEntity) -> bool {
        let ts = self.ts();
        let r = self.footprint(rt);
        let mut tiles: Vec<_> = Occupancy::covered(r, ts).collect();
        tiles.push(self.tile_of(rt.body.pos));
        let doorway = |x: i32, y: i32| {
            self.loaded.map.zones.iter().any(|z| matches!(z.kind, ZoneKind::Portal { .. } | ZoneKind::Spawn | ZoneKind::Transition { .. }) && z.has_tile(x, y))
        };
        // (A rug's picture may reach under a table decoration; where it lies has to be clear.)
        if tiles.iter().any(|&(x, y)| self.tile_solid(x, y) || doorway(x, y)) || self.decor_blocks(if rt.flat { rt.body.rect() } else { r }) {
            return false;
        }
        let others = self.loaded.entities.iter().filter(|e| e.active && e.flat == rt.flat);
        if rt.flat {
            return !others.into_iter().any(|e| self.footprint(e).overlaps(&r));
        }
        let player = Rect::new(self.player().pos.x - self.player().hitbox.x / 2.0, self.player().pos.y - self.player().hitbox.y, self.player().hitbox.x, self.player().hitbox.y);
        // (Pieces side by side, or a table right below one's feet, touch: only what reaches into another is in its way.)
        let r = Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0);
        !r.overlaps(&player) && !others.into_iter().any(|e| e.body.rect().overlaps(&r))
    }

    /// E on placed furniture `i`: asks whether to use it or pick it up. Returns false when it
    /// isn't placed furniture, or when the answer was *Use* (the ordinary interaction follows).
    pub(super) fn ask_furniture(&mut self, i: usize) -> bool {
        let uid = self.loaded.entities[i].uid;
        if !Self::is_placed_furniture(uid) || self.furniture.used.take() == Some(uid) {
            return false;
        }
        if self.events.runner.busy() || self.ui.dialog_open() {
            return true;
        }
        let Some(d) = self.project.db.prop(&self.loaded.entities[i].def) else { return false };
        let usable = d.use_spot.is_some() || d.container.is_some() || !d.triggers.is_empty();
        let ask = if usable {
            Action::Choice { speaker: String::new(), text: d.name.clone(), options: vec![ui("Use"), ui("Pick up"), ui("Leave it")], var: FURNITURE_ANSWER.into(), shown_if: Vec::new() }
        } else {
            Action::Choice { speaker: String::new(), text: ui(&format!("Pick up the {}?", d.name)), options: vec![ui("Pick up"), ui("Leave it")], var: FURNITURE_ANSWER.into(), shown_if: Vec::new() }
        };
        self.world.set_var(FURNITURE_ANSWER, -1);
        self.events.runner.push(&[ask], &ActionCtx { owner: Some(uid), ..Default::default() });
        self.furniture.ask = Some(FurnitureAsk { uid, usable });
        true
    }

    /// Acts on the furniture question once it is answered.
    pub(super) fn furniture_answered(&mut self) {
        let Some(ask) = self.furniture.ask else { return };
        if self.events.runner.busy() || self.ui.dialog_open() {
            return;
        }
        self.furniture.ask = None;
        let answer = self.world.var(FURNITURE_ANSWER);
        self.world.story.vars.remove(FURNITURE_ANSWER);
        let Some(i) = self.loaded.entities.iter().position(|e| e.active && e.uid == ask.uid) else { return };
        match (ask.usable, answer) {
            (true, 0) => {
                self.furniture.used = Some(ask.uid);
                self.interact_entity(i);
                self.furniture.used = None;
            }
            (true, 1) | (false, 0) => self.pick_up_furniture(i),
            _ => {}
        }
    }

    /// Picks placed furniture `i` up again: the item it was made from goes to the one who acts.
    fn pick_up_furniture(&mut self, i: usize) {
        let map = self.loaded.map.name.clone();
        let uid = self.loaded.entities[i].uid;
        if self.world.maps.containers.get(&map).and_then(|m| m.get(&uid)).is_some_and(|inv| !inv.is_empty()) {
            self.ui.toast("Empty it first.".into());
            return;
        }
        if self.furniture.seat.as_ref().is_some_and(|s| s.uid == uid) || self.furniture_taken(uid) {
            self.ui.toast("Someone is using it.".into());
            return;
        }
        let Some(item) = self.world.maps.furniture.get(&map).and_then(|l| l.iter().find(|f| f.uid == uid)).map(|f| f.item.clone()) else { return };
        if self.bag_slots(self.actor()).is_some_and(|b| b.space_for(&item) == 0) {
            self.ui.toast("Inventory full".into());
            return;
        }
        self.world.remove_furniture(&map, uid);
        self.loaded.map.entities.retain(|e| e.uid != uid);
        self.loaded.index_placed();
        self.loaded.entities[i].active = false;
        self.actor_gets(&item, 1);
    }

    /// For `status()`: the player's homes.
    pub(super) fn homes_status(&self) -> Vec<String> {
        self.world.maps.homes.iter().cloned().collect()
    }

    /// For `status()`: placed furniture as map:prop@x,y (tiles).
    pub(super) fn furniture_status(&self) -> Vec<String> {
        let ts = self.ts();
        let mut out = Vec::new();
        for (map, list) in &self.world.maps.furniture {
            for f in list {
                let (x, y) = crate::grid::feet_tile(vec2(f.x, f.y), ts);
                out.push(format!("{map}:{}@{x},{y}", f.prop));
            }
        }
        out
    }
}
