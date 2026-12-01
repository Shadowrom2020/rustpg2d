//! What a map needs loaded before its first frame: the 3D models of its characters (with the
//! pieces they wear and the items they hold), its props in every state, the items lying on it,
//! its scenery, the player and the party. The game loads those side by side when it enters the
//! map (`render::model::Models::need`) and the rest of the project's models beside the frame;
//! anything missed here is loaded when it is first asked for, so this list only has to be good,
//! not complete.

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

    /// What map `map` shows: its characters, props, items and scenery.
    pub(crate) fn map(&mut self, db: &Database, map: &Map) {
        for e in map.entities.iter().filter(|e| e.active) {
            match e.kind {
                EntityKind::Character => {
                    if let Some(d) = db.character(&e.def) {
                        self.look(db, e.appearance.as_ref().unwrap_or(&d.appearance), e.equipment.as_ref().unwrap_or(&d.equipment));
                    }
                }
                EntityKind::Prop => self.prop(db, &e.def),
                EntityKind::Item => self.item(db, &e.def),
            }
        }
        for p in &map.decor_defs {
            self.prop(db, p);
        }
    }

    pub(crate) fn into_list(self) -> Vec<Need> {
        self.list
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
        chest.states.push(PropState { name: "open".into(), sprite: crate::defs::SpriteRef::new("s", 1), solid: false, light: None, model: "chest_open".into(), hours: None });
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
    }
}
