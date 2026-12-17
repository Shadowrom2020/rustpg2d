//! A character's look, worked out for the character workshop: the colour features of its
//! model and of the pieces it wears, the slots that model can wear a piece in and what fits,
//! what choosing another model does.

use rustpg_engine::defs::{Appearance, ColorFeature, Database, NO_PART};
use rustpg_engine::state::Sex;

/// The colour features of a look: its model's, then those of the pieces it wears (a feature
/// counts once; the first colours offered for it are its swatches).
pub fn look_features(db: &Database, a: &Appearance) -> Vec<ColorFeature> {
    let mut out: Vec<ColorFeature> = db.model(&a.model).map(|m| m.features.clone()).unwrap_or_default();
    for id in rustpg_engine::render::model::parts_of(db, &a.model, a, &Default::default()) {
        for f in db.model(&id).map_or(&[][..], |m| &m.features[..]) {
            match out.iter_mut().find(|o| o.name == f.name) {
                Some(o) if o.colors.is_empty() => o.colors = f.colors.clone(),
                Some(_) => {}
                None => out.push(f.clone()),
            }
        }
    }
    out
}

/// A slot a model can wear a piece in.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceSlot {
    pub slot: String,
    /// The pieces that fit the model: (model id, what it is called).
    pub pieces: Vec<(String, String)>,
    /// The model's own piece of that slot.
    pub own: Option<String>,
}

impl PieceSlot {
    /// "hair_style" -> "Hair style".
    pub fn label(&self) -> String {
        let mut c = self.slot.replace('_', " ");
        if let Some(f) = c.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        c
    }

    /// What choosing nothing shows: the model's own piece.
    pub fn own_label(&self) -> String {
        match self.own.as_ref().and_then(|o| self.pieces.iter().find(|p| p.0 == *o)) {
            Some((_, l)) => format!("The model's own ({l})"),
            None => "The model's own (none)".to_string(),
        }
    }

    /// What a look's choice for this slot is called.
    pub fn chosen_label(&self, chosen: Option<&str>) -> String {
        match chosen {
            None => self.own_label(),
            Some(NO_PART) => "None".to_string(),
            Some(c) => self.pieces.iter().find(|p| p.0 == c).map_or_else(|| c.to_string(), |p| p.1.clone()),
        }
    }
}

/// The slots model `body` can wear a piece in, by name.
pub fn piece_slots(db: &Database, body: &str) -> Vec<PieceSlot> {
    let mut slots: Vec<PieceSlot> = Vec::new();
    for m in &db.models {
        let Some(p) = m.part.as_ref().filter(|p| p.fits.is_empty() || p.fits.iter().any(|f| f == body)) else { continue };
        let label = if p.style.is_empty() { m.label().to_string() } else { p.label() };
        match slots.iter_mut().find(|s| s.slot == p.slot) {
            Some(s) => s.pieces.push((m.id.clone(), label)),
            None => slots.push(PieceSlot { slot: p.slot.clone(), pieces: vec![(m.id.clone(), label)], own: None }),
        }
    }
    let own: Vec<&String> = db.model(body).map_or(Vec::new(), |b| b.parts.iter().collect());
    for s in &mut slots {
        s.own = s.pieces.iter().find(|(id, _)| own.contains(&id)).map(|(id, _)| id.clone());
    }
    slots.sort_by(|a, b| a.slot.cmp(&b.slot));
    slots
}

/// Another model for a look: its colours and pieces go (the other model has other features
/// and wears other pieces). The same model again changes nothing.
pub fn set_model(a: &mut Appearance, model: &str) {
    if a.model != model {
        a.colors.clear();
        a.parts.clear();
    }
    a.model = model.to_string();
}

/// A piece for a slot: `None` = the model's own, `Some(NO_PART)` = none, else a piece's id.
pub fn set_piece(a: &mut Appearance, slot: &str, piece: Option<&str>) {
    match piece {
        Some(p) => a.parts.insert(slot.to_string(), p.to_string()),
        None => a.parts.remove(slot),
    };
}

/// One of the offered colours for every colour feature that offers some, picked by `seed`.
pub fn random_colors(a: &mut Appearance, db: &Database, seed: u64) {
    let mut s = seed | 1;
    for f in look_features(db, a).iter().filter(|f| !f.colors.is_empty()) {
        // (xorshift: any spread will do.)
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        a.colors.insert(f.name.clone(), f.colors[(s % f.colors.len() as u64) as usize]);
    }
}

/// The items that can be worn or held in `slot`: (id, name), by name. A second ring is a ring;
/// the left hand takes a light melee weapon too (a second weapon: `hands::left_hand_refusal`).
pub fn items_for(db: &Database, slot: rustpg_engine::defs::EquipSlot) -> Vec<(String, String)> {
    use rustpg_engine::defs::EquipSlot;
    let fits = if slot == EquipSlot::Ring2 { EquipSlot::Ring } else { slot };
    let second = |d: &rustpg_engine::defs::ItemDef| slot == EquipSlot::Offhand && d.equip_slot() == Some(EquipSlot::Weapon) && rustpg_engine::hands::left_hand_refusal(d).is_none();
    let mut v: Vec<(String, String)> = db.items.iter().filter(|d| d.equip_slot() == Some(fits) || second(d)).map(|d| (d.id.clone(), if d.name.is_empty() { d.id.clone() } else { d.name.clone() })).collect();
    v.sort_by_key(|a| a.1.to_lowercase());
    v
}

/// Puts an item into a slot of what a character wears and holds (`None`: nothing there).
pub fn wear(eq: &mut rustpg_engine::state::Equipment, slot: rustpg_engine::defs::EquipSlot, item: Option<&str>) {
    *eq.slot_mut(slot) = item.map(|i| rustpg_engine::inventory::ItemStack::new(i, 1));
}

/// The models a character can be shown as: figures, not the pieces figures wear nor the rig
/// templates; (id, name).
pub fn figures(db: &Database) -> Vec<(String, String)> {
    db.models.iter().filter(|m| m.part.is_none() && !m.id.starts_with("rig_")).map(|m| (m.id.clone(), m.label().to_string())).collect()
}

/// The race body a figure is made on, with its race and sex: the body itself, or the body whose
/// file it shares (the guard is made on `hero_strong`'s, the villager on `hero`'s). The races are
/// asked in their order (a goliath body shares a human build's file: the human's comes first).
pub fn body_of<'a>(db: &'a Database, model: &str) -> Option<(&'a rustpg_engine::races::RaceDef, Sex, &'a str)> {
    let file = db.model(model).map(|m| m.file.as_str()).filter(|f| !f.is_empty());
    let same_file = |b: &str| file.is_some_and(|f| db.model(b).is_some_and(|m| m.file == f));
    // (The body itself before another of the same file: a goliath's is its own.)
    for on in [&(|b: &str| b == model) as &dyn Fn(&str) -> bool, &same_file] {
        for r in &db.races {
            for sex in [Sex::Male, Sex::Female] {
                if let Some(b) = r.bodies(sex).iter().find(|b| on(b)) {
                    return Some((r, sex, b.as_str()));
                }
            }
        }
    }
    None
}

/// The builds the races' bodies come in besides their first ([`RaceDef::builds`]), each once.
///
/// [`RaceDef::builds`]: rustpg_engine::races::RaceDef::builds
pub fn builds(db: &Database) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in db.races.iter().flat_map(|r| r.builds()) {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

/// A figure (a race's body, or one made on it such as the villager or the guard) in another build
/// of its race: that race's body of `build` ("" = its first, the slim or sturdy one), wearing the
/// figure's own pieces by their styles, so each comes in the build's cut (a race's body brings its
/// own). `None`: the figure is made on no race's body, or its race has no body of that build.
/// (What its model has besides, such as bone scales, stays the figure's.)
pub fn in_build(db: &Database, model: &str, build: &str) -> Option<Appearance> {
    let (race, sex, _) = body_of(db, model)?;
    let body = if build.is_empty() { race.bodies(sex).first().map(String::as_str)? } else { race.body_of_build(sex, build)? };
    let mut a = Appearance { model: body.to_string(), ..Default::default() };
    if model != body && !db.races.iter().any(|r| r.bodies_male.iter().chain(&r.bodies_female).any(|b| b == model)) {
        for id in db.model(model).map_or(&[][..], |m| &m.parts[..]) {
            let Some(p) = db.model(id).and_then(|m| m.part.as_ref()) else { continue };
            if !p.style.is_empty() {
                a.parts.insert(p.slot.clone(), p.style.clone());
            } else if p.fits.is_empty() || p.fits.iter().any(|f| f == body) {
                a.parts.insert(p.slot.clone(), id.clone());
            }
        }
    }
    Some(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg_engine::project::Project;

    fn example() -> Database {
        Project::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project")).unwrap().db
    }

    #[test]
    fn a_looks_slots_and_features_come_from_its_model_and_pieces() {
        let db = example();
        // A character of the example with a figure that wears pieces.
        let c = db.characters.iter().find(|c| !piece_slots(&db, &c.appearance.model).is_empty()).expect("the example has a figure that wears pieces");
        let slots = piece_slots(&db, &c.appearance.model);
        assert!(slots.windows(2).all(|w| w[0].slot < w[1].slot), "by name");
        for s in &slots {
            assert!(!s.pieces.is_empty());
            // Every piece fits this body and is of this slot.
            for (id, label) in &s.pieces {
                let part = db.model(id).and_then(|m| m.part.as_ref()).unwrap();
                assert!(part.slot == s.slot && (part.fits.is_empty() || part.fits.contains(&c.appearance.model)) && !label.is_empty());
            }
            assert_eq!(s.chosen_label(Some(NO_PART)), "None");
            assert!(s.chosen_label(None).starts_with("The model's own"));
            assert_eq!(s.chosen_label(Some(&s.pieces[0].0)), s.pieces[0].1);
        }
        // A piece chosen brings its colour features; each feature is there once.
        let mut a = c.appearance.clone();
        let base = look_features(&db, &a);
        for s in &slots {
            for (id, _) in &s.pieces {
                set_piece(&mut a, &s.slot, Some(id));
                let with = look_features(&db, &a);
                let mut names: Vec<&str> = with.iter().map(|f| f.name.as_str()).collect();
                let n = names.len();
                names.sort();
                names.dedup();
                assert_eq!(names.len(), n, "{id}: a feature twice");
                assert!(with.len() >= db.model(&a.model).map_or(0, |m| m.features.len()));
            }
            set_piece(&mut a, &s.slot, None);
        }
        assert_eq!(look_features(&db, &a), base);
        // Figures are offered as models, pieces and rig templates are not.
        let figs = figures(&db);
        assert!(figs.iter().any(|(id, _)| *id == c.appearance.model));
        assert!(figs.iter().all(|(id, _)| db.model(id).is_some_and(|m| m.part.is_none())));
    }

    #[test]
    fn slots_offer_the_items_that_fit_them() {
        use rustpg_engine::defs::EquipSlot;
        let db = example();
        let weapons = items_for(&db, EquipSlot::Weapon);
        assert!(weapons.len() > 3 && weapons.iter().all(|(id, _)| db.item(id).is_some_and(|d| d.weapon.is_some())));
        assert!(weapons.windows(2).all(|w| w[0].1.to_lowercase() <= w[1].1.to_lowercase()), "by name");
        assert!(items_for(&db, EquipSlot::Head).iter().all(|(id, _)| db.item(id).unwrap().equip_slot() == Some(EquipSlot::Head)));
        assert_eq!(items_for(&db, EquipSlot::Ring2), items_for(&db, EquipSlot::Ring));
        // The left hand: shields and lights, and a second weapon when it is a light melee one.
        let left = items_for(&db, EquipSlot::Offhand);
        assert!(left.iter().any(|(id, _)| id == "wooden_shield") && left.iter().any(|(id, _)| id == "dagger"));
        assert!(!left.iter().any(|(id, _)| id == "iron_sword" || id == "greataxe" || id == "bow"));
        let mut eq = rustpg_engine::state::Equipment::default();
        wear(&mut eq, EquipSlot::Weapon, Some(&weapons[0].0));
        assert_eq!(eq.item(EquipSlot::Weapon), Some(weapons[0].0.as_str()));
        wear(&mut eq, EquipSlot::Weapon, None);
        assert!(eq.is_empty());
    }

    #[test]
    fn another_model_drops_the_colours_and_pieces_of_the_old_one() {
        let db = example();
        let figs = figures(&db);
        let mut a = Appearance { model: figs[0].0.clone(), ..Default::default() };
        a.colors.insert("hair".into(), [1, 2, 3]);
        a.parts.insert("hair".into(), NO_PART.into());
        let same = a.clone();
        set_model(&mut a, &figs[0].0);
        assert_eq!(a, same, "the same model again keeps them");
        set_model(&mut a, &figs[1].0);
        assert!(a.colors.is_empty() && a.parts.is_empty() && a.model == figs[1].0);
        // Random colours are offered ones, and the same for the same seed.
        let c = db.characters.iter().find(|c| look_features(&db, &c.appearance).iter().any(|f| f.colors.len() > 1)).expect("a figure with colours to choose");
        let (mut x, mut y) = (c.appearance.clone(), c.appearance.clone());
        random_colors(&mut x, &db, 7);
        random_colors(&mut y, &db, 7);
        assert_eq!(x, y);
        for f in look_features(&db, &x).iter().filter(|f| !f.colors.is_empty()) {
            assert!(f.colors.contains(&x.colors[&f.name]));
        }
    }

    #[test]
    fn a_figure_comes_in_each_build_of_its_race() {
        let db = example();
        assert_eq!(builds(&db), vec!["strong", "heavy"]);
        // A race's body: the race's body of that build, its own pieces with it.
        assert_eq!(body_of(&db, "hero_strong").map(|(r, s, b)| (r.id.as_str(), s, b)), Some(("human", Sex::Male, "hero_strong")));
        assert_eq!(in_build(&db, "hero", "strong"), Some(Appearance { model: "hero_strong".into(), ..Default::default() }));
        assert_eq!(in_build(&db, "heroine_heavy", "").map(|a| a.model), Some("heroine".into()));
        // A figure made on a body (the wizard on hero's file, the guard on hero_strong's): the
        // build's body wearing the figure's pieces by style.
        assert_eq!(body_of(&db, "guard").map(|(r, _, b)| (r.id.as_str(), b)), Some(("human", "hero_strong")));
        let wizard = in_build(&db, "wizard", "heavy").expect("the wizard in the heavy build");
        assert_eq!(wizard.model, "hero_heavy");
        assert_eq!(wizard.parts.get("outfit").map(String::as_str), Some("robe"));
        assert_eq!(wizard.parts.get("headwear").map(String::as_str), Some("wizard_hat"));
        let guard = in_build(&db, "guard", "").expect("the guard in the first build");
        assert_eq!((guard.model.as_str(), guard.parts.get("outfit").map(String::as_str)), ("hero", Some("tabard")));
        // Each piece resolves to the build's own cut.
        let worn = rustpg_engine::render::model::parts_of(&db, &wizard.model, &wizard, &Default::default());
        assert!(worn.iter().any(|p| p == "human_m_heavy_robe"), "{worn:?}");
        // A race without the build, a figure on no race's body: none.
        assert_eq!(in_build(&db, "goliath", "strong"), None);
        assert_eq!(in_build(&db, "troll", "strong"), None);
        assert_eq!(in_build(&db, "skeleton", ""), None);
    }
}
