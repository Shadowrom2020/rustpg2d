//! What a map needs loaded before its first frame: the 3D models of its characters (with the
//! pieces they wear and the items they hold), its props in every state, the items lying on it,
//! its scenery, the player and the party. The game loads those side by side when it enters the
//! map (`render::model::Models::need`) and the rest of the project's models beside the frame;
//! anything missed here is loaded when it is first asked for, so this list only has to be good,
//! not complete. Once the models loaded hold more than a budget, a map entered lets go of those
//! neither it nor the map before shows, in the update after it was entered (`Game::let_go_of_left_maps`).

use crate::defs::{Appearance, Database};
use crate::entity::EntityKind;
use crate::map::Map;
use crate::render::model::{parts_of, Gear, Need};
use crate::state::Equipment;

/// An ordered list of needs without repeats.
#[derive(Default)]
pub(crate) struct Needs {
    list: Vec<Need>,
    seen: std::collections::HashSet<Need>,
}

impl Needs {
    fn add(&mut self, n: Need) {
        if self.seen.insert(n.clone()) {
            self.list.push(n);
        }
    }

    fn model(&mut self, id: &str) {
        if !id.is_empty() {
            self.add(Need::Model(id.to_string()));
        }
    }

    fn item(&mut self, db: &Database, id: &str) {
        if let Some(m) = db.item(id).and_then(|d| d.model.as_ref()) {
            self.add(Need::Item(m.file.clone()));
        }
    }

    /// A figure: its model, the pieces it shows and the items it holds or wears.
    pub(crate) fn look(&mut self, db: &Database, a: &Appearance, eq: &Equipment) {
        self.model(&a.model);
        let gear = Gear::of(eq, "", None);
        for p in parts_of(db, &a.model, a, &gear) {
            self.model(&p);
        }
        for i in gear.weapon.iter().chain(&gear.offhand).chain(&gear.back).chain(&gear.worn) {
            self.item(db, i);
        }
    }

    /// A prop in every state it can show.
    fn prop(&mut self, db: &Database, id: &str) {
        let Some(p) = db.prop(id) else { return };
        for k in 0..=p.states.len() {
            self.model(&p.model_at(k));
        }
    }

    /// A prop standing at (`x`, `y`): a building's model there ([`crate::building::place_id`]), else [`Needs::prop`].
    fn prop_at(&mut self, db: &Database, id: &str, x: f32, y: f32) {
        match db.prop(id) {
            Some(p) if p.building.is_some() && p.model.is_empty() && p.states.is_empty() => self.model(&crate::building::place_id(id, gfx::math::vec2(x, y))),
            _ => self.prop(db, id),
        }
    }

    /// The scenery of map `map`.
    fn decor(&mut self, db: &Database, map: &Map) {
        // (Each building where it stands; anything else once.)
        let places: Vec<bool> = map.decor_defs.iter().map(|id| db.prop(id).is_some_and(|p| p.building.is_some() && p.model.is_empty() && p.states.is_empty())).collect();
        for (id, _) in map.decor_defs.iter().zip(&places).filter(|(_, b)| !**b) {
            self.prop(db, id);
        }
        for d in map.decor.iter().filter(|d| places.get(d.def as usize) == Some(&true)) {
            self.prop_at(db, &map.decor_defs[d.def as usize], d.x as f32, d.y as f32);
        }
    }

    /// What map `map` shows: its characters, props, items and scenery.
    pub(crate) fn map(&mut self, db: &Database, map: &Map) {
        self.map_with(db, map, false);
        self.spawned(db, map);
    }

    /// [`Needs::map`]; `inactive_too`: also what its inactive things show (the editor draws them).
    fn map_with(&mut self, db: &Database, map: &Map, inactive_too: bool) {
        for e in map.entities.iter().filter(|e| e.active || inactive_too) {
            match e.kind {
                EntityKind::Character => {
                    if let Some(d) = db.character(&e.def) {
                        self.look(db, e.appearance.as_ref().unwrap_or(&d.appearance), e.equipment.as_ref().unwrap_or(&d.equipment));
                    }
                    // (The tool it works with is in its hands.)
                    if let Some(a) = &e.activity {
                        self.item(db, &a.tool);
                    }
                }
                EntityKind::Prop => self.prop_at(db, &e.def, e.x, e.y),
                EntityKind::Item => self.item(db, &e.def),
            }
        }
        self.decor(db, map);
    }

    /// The creatures the spawners and encounters of map `map` can place when it is entered (in the
    /// game; not on the map itself: a frame that met one first loaded it there and then).
    fn spawned(&mut self, db: &Database, map: &Map) {
        for z in &map.zones {
            match &z.kind {
                crate::map::ZoneKind::Spawner { character, .. } => self.character(db, character),
                crate::map::ZoneKind::Encounter { monsters, .. } => {
                    for m in monsters {
                        self.character(db, &m.character);
                    }
                }
                _ => {}
            }
        }
    }

    /// A character of definition `id` as its definition shows it.
    fn character(&mut self, db: &Database, id: &str) {
        if let Some(d) = db.character(id) {
            self.look(db, &d.appearance, &d.equipment);
        }
    }

    pub(crate) fn into_list(self) -> Vec<Need> {
        self.list
    }
}

/// The 3D models (and item models) map `map` shows, in the order it lists them: its characters
/// with the pieces they wear and the items they hold, its props in every state, its items and
/// scenery; `inactive_too`: also its inactive things (the editor shows them). What an editor asks
/// for before drawing a map ([`crate::render::model::Models::need`]); the game's list for a map it
/// enters, without the party.
pub fn map_needs(db: &Database, map: &Map, inactive_too: bool) -> Vec<Need> {
    let mut needs = Needs::default();
    needs.map_with(db, map, inactive_too);
    needs.into_list()
}

/// The 3D models (and item models) a figure of look `a` shows with `gear`: its model, the pieces
/// it wears, the items it holds and wears, a prop it carries (a picture of it asks for them first).
pub fn look_needs(db: &Database, a: &Appearance, gear: &Gear) -> Vec<Need> {
    let mut needs = Needs::default();
    needs.model(&a.model);
    for p in parts_of(db, &a.model, a, gear) {
        needs.model(&p);
    }
    for i in gear.weapon.iter().chain(&gear.offhand).chain(&gear.back).chain(&gear.worn) {
        needs.item(db, i);
    }
    // (A prop carried in the arms.)
    needs.prop(db, &gear.carrying);
    needs.into_list()
}

impl super::Game {
    /// What the map entered shows now (its characters with the party among them as they stand,
    /// its props in every state, its items and scenery) and the hero.
    fn shown_needs(&self) -> Vec<Need> {
        let db = &self.project.db;
        let mut needs = Needs::default();
        for e in &self.loaded.entities {
            match e.kind {
                EntityKind::Character => needs.look(db, &e.person.appearance, self.gear_of(e)),
                EntityKind::Prop => needs.prop_at(db, &e.def, e.body.pos.x, e.body.pos.y),
                EntityKind::Item => needs.item(db, &e.def),
            }
        }
        needs.decor(db, &self.loaded.map);
        if let Some(a) = self.player_appearance() {
            needs.look(db, &a, &self.world.hero.equipment);
        }
        needs.into_list()
    }

    /// In the update after a map was entered: lets go of the 3D models no map but those left before the last
    /// one needed, once they hold more than the budget (`render::model::Models::let_go`). Said as
    /// `[perf] let_go …` with `RUSTPG_PERF`.
    pub(super) fn let_go_of_left_maps(&mut self) {
        let now = self.shown_needs();
        let t0 = crate::sys::now_secs();
        let Some(gone) = self.assets.models.let_go(&self.project.db, &now) else { return };
        // (The freed pages go back to the system beside the frame: 5 to 10 ms in a debug build.)
        let _ = std::thread::Builder::new().name("rustpg-give-back".into()).spawn(crate::sys::give_back_memory);
        if crate::perf::on() {
            crate::perf::say(&format!("let_go map={} models={} items={} mb={:.0} kept_mb={:.0} ms={:.1}", self.loaded.map.name, gone.models, gone.items, gone.mb, gone.kept_mb, (crate::sys::now_secs() - t0) * 1000.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{CharacterDef, ItemDef, ItemModel, ModelDef, PropDef, PropState};
    use crate::entity::EntityInstance;

    #[test]
    fn a_map_needs_its_figures_with_their_gear_its_props_in_every_state_and_its_items() {
        let mut db = Database::default();
        db.models.push(ModelDef::new("body", "models/body.glb"));
        db.items.push(ItemDef { model: Some(ItemModel::new("models/sword.glb")), ..ItemDef::fresh("sword") });
        db.items.push(ItemDef { model: Some(ItemModel::new("models/coin.glb")), ..ItemDef::fresh("coin") });
        let mut guard = CharacterDef::fresh("guard");
        guard.appearance.model = "body".into();
        guard.equipment.weapon = Some(crate::inventory::ItemStack::new("sword", 1));
        db.characters.push(guard);
        let mut chest = PropDef::fresh("chest");
        chest.model = "chest_closed".into();
        chest.states.push(PropState { name: "open".into(), texture: crate::defs::TextureRef::new("s", 1), solid: false, light: None, model: "chest_open".into(), hours: None });
        db.props.push(chest);
        let mut map = Map::new("m", 4, 4);
        let at = |kind, def: &str| EntityInstance::new(1, kind, def, 0.0, 0.0);
        map.entities.push(at(EntityKind::Character, "guard"));
        map.entities.push(at(EntityKind::Prop, "chest"));
        map.entities.push(at(EntityKind::Item, "coin"));
        map.entities.push(EntityInstance { active: false, ..at(EntityKind::Item, "sword") });
        let mut needs = Needs::default();
        needs.map(&db, &map);
        let list = needs.into_list();
        let model = |s: &str| Need::Model(s.into());
        let item = |s: &str| Need::Item(s.into());
        assert_eq!(list, vec![model("body"), item("models/sword.glb"), model("chest_closed"), model("chest_open"), item("models/coin.glb")]);
        // The editor's: the same, and what inactive things show too (it draws them).
        db.items.push(ItemDef { model: Some(ItemModel::new("models/lamp.glb")), ..ItemDef::fresh("lamp") });
        map.entities.push(EntityInstance { active: false, ..at(EntityKind::Item, "lamp") });
        assert_eq!(map_needs(&db, &map, false), list);
        assert_eq!(map_needs(&db, &map, true), [list.clone(), vec![item("models/lamp.glb")]].concat());
        // A figure's picture: its model and what it holds.
        let gear = Gear { weapon: Some("sword".into()), ..Gear::default() };
        assert_eq!(look_needs(&db, &db.character("guard").unwrap().appearance, &gear), vec![model("body"), item("models/sword.glb")]);
    }
}
