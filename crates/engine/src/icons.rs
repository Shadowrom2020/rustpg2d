//! Icons on their definitions: an item's, a spell's, an achievement's icon, a character's portraits
//! and a vehicle's picture are each one picture file of the project, named by the definition
//! (0.42; until then a sheet and a frame). Their default place is `icons/<kind>/<id>.png`
//! ([`place`]); a weapon's shot is a picture of its own (`Ranged.projectile`, drawn pointing
//! right), the example's in `icons/shots/`. The game packs them all into one texture when a
//! project loads ([`crate::render::icons`]). (The window's and the app's icon is [`crate::icon`].)

use crate::defs::Database;
use crate::project::ProjectConfig;
use crate::refactor::RefKind;

/// The folder of every icon's default place.
pub const DIR: &str = "icons";

/// The largest icon, in pixels each way (the example's are 32 x 32, portraits 64 x 64).
pub const MAX_SIDE: u32 = 64;

/// The side of a new blank icon ([`blank_png`]).
pub const NEW_SIDE: u32 = 32;

/// The folder under [`DIR`] of the icons of `kind`'s definitions (None: that kind has none).
pub fn folder(kind: RefKind) -> Option<&'static str> {
    Some(match kind {
        RefKind::Item => "items",
        RefKind::Spell => "spells",
        RefKind::Achievement => "achievements",
        RefKind::Character => "portraits",
        RefKind::Vehicle => "vehicles",
        _ => return None,
    })
}

/// The kinds of definitions that show an icon of their own (a character's is its portrait, a
/// vehicle's its picture on the world map).
pub const KINDS: [RefKind; 5] = [RefKind::Item, RefKind::Spell, RefKind::Achievement, RefKind::Character, RefKind::Vehicle];

/// The default place of the icon of `kind` `id`: `icons/<kind>/<id>.png` (None: no icon).
pub fn place(kind: RefKind, id: &str) -> Option<String> {
    folder(kind).map(|f| format!("{DIR}/{f}/{id}.png"))
}

/// The default place of character `id`'s portrait for `mood`.
pub fn mood_place(id: &str, mood: &str) -> String {
    format!("{DIR}/portraits/{id}_{mood}.png")
}

/// The icon file definition `kind` `id` names ("" = none; None: no such definition, or a kind
/// without icons). A character's is its portrait.
pub fn of<'a>(db: &'a Database, kind: RefKind, id: &str) -> Option<&'a String> {
    match kind {
        RefKind::Item => db.item(id).map(|d| &d.icon),
        RefKind::Spell => db.spell(id).map(|d| &d.icon),
        RefKind::Achievement => db.achievements.iter().find(|d| d.id == id).map(|d| &d.icon),
        RefKind::Character => db.character(id).map(|d| &d.portrait),
        RefKind::Vehicle => db.vehicle(id).map(|d| &d.picture),
        _ => None,
    }
}

/// [`of`], to change.
pub fn of_mut<'a>(db: &'a mut Database, kind: RefKind, id: &str) -> Option<&'a mut String> {
    match kind {
        RefKind::Item => db.items.iter_mut().find(|d| d.id == id).map(|d| &mut d.icon),
        RefKind::Spell => db.spells.iter_mut().find(|d| d.id == id).map(|d| &mut d.icon),
        RefKind::Achievement => db.achievements.iter_mut().find(|d| d.id == id).map(|d| &mut d.icon),
        RefKind::Character => db.characters.iter_mut().find(|d| d.id == id).map(|d| &mut d.portrait),
        RefKind::Vehicle => db.vehicles.iter_mut().find(|d| d.id == id).map(|d| &mut d.picture),
        _ => None,
    }
}

/// Every icon file the definitions name, with what names it: (the file, the kind, the id). Also
/// the characters' moods' portraits and the weapons' shots (an item's or a character's: named
/// by its definition). Empty names are left out.
pub fn named(db: &Database) -> Vec<(String, RefKind, String)> {
    let mut out = Vec::new();
    let mut add = |f: &String, k: RefKind, id: &String| {
        if !f.is_empty() {
            out.push((f.clone(), k, id.clone()));
        }
    };
    for d in &db.items {
        add(&d.icon, RefKind::Item, &d.id);
        if let Some(r) = d.weapon.as_ref().and_then(|w| w.ranged.as_ref()) {
            add(&r.projectile, RefKind::Item, &d.id);
        }
    }
    for d in &db.spells {
        add(&d.icon, RefKind::Spell, &d.id);
    }
    for d in &db.achievements {
        add(&d.icon, RefKind::Achievement, &d.id);
    }
    for d in &db.characters {
        add(&d.portrait, RefKind::Character, &d.id);
        for m in d.moods.values() {
            add(m, RefKind::Character, &d.id);
        }
        if let Some(r) = d.weapon.as_ref().and_then(|w| w.ranged.as_ref()) {
            add(&r.projectile, RefKind::Character, &d.id);
        }
    }
    for d in &db.vehicles {
        add(&d.picture, RefKind::Vehicle, &d.id);
    }
    out
}

/// Every icon file the definitions and the settings name (the player's portrait), each once, in
/// order of their names.
pub fn files(db: &Database, config: &ProjectConfig) -> Vec<String> {
    let mut all: std::collections::BTreeSet<String> = named(db).into_iter().map(|(f, ..)| f).collect();
    if !config.player_portrait.is_empty() {
        all.insert(config.player_portrait.clone());
    }
    all.into_iter().collect()
}

/// Calls `f` with every icon file name the definitions hold (empty ones too), to change them
/// (a file moved, a library's file that came under another name).
pub fn for_each_mut(db: &mut Database, f: &mut dyn FnMut(&mut String)) {
    for d in &mut db.items {
        f(&mut d.icon);
        if let Some(r) = d.weapon.as_mut().and_then(|w| w.ranged.as_mut()) {
            f(&mut r.projectile);
        }
    }
    for d in &mut db.spells {
        f(&mut d.icon);
    }
    for d in &mut db.achievements {
        f(&mut d.icon);
    }
    for d in &mut db.characters {
        f(&mut d.portrait);
        d.moods.values_mut().for_each(&mut *f);
        if let Some(r) = d.weapon.as_mut().and_then(|w| w.ranged.as_mut()) {
            f(&mut r.projectile);
        }
    }
    for d in &mut db.vehicles {
        f(&mut d.picture);
    }
}

/// The icon files definition `kind` `id` names (its icon, its moods' portraits, its weapon's
/// shot): what goes with it into the library.
pub fn files_of(db: &Database, kind: RefKind, id: &str) -> Vec<String> {
    named(db).into_iter().filter(|(_, k, i)| *k == kind && i == id).map(|(f, ..)| f).collect()
}

/// A blank (clear) picture of `w` x `h` pixels as a PNG file's bytes: a new icon to draw on.
pub fn blank_png(w: u32, h: u32) -> Vec<u8> {
    crate::imageio::Rgba::new(w, h).encode().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_have_their_default_places() {
        assert_eq!(place(RefKind::Item, "sword").as_deref(), Some("icons/items/sword.png"));
        assert_eq!(place(RefKind::Character, "mira").as_deref(), Some("icons/portraits/mira.png"));
        assert_eq!(place(RefKind::Prop, "chest"), None);
        assert_eq!(mood_place("mira", "worried"), "icons/portraits/mira_worried.png");
        let png = blank_png(32, 32);
        let img = crate::imageio::Rgba::decode(&png).unwrap();
        assert_eq!((img.w, img.h, img.px.iter().all(|&b| b == 0)), (32, 32, true));
    }

    #[test]
    fn every_icon_is_found_and_changed() {
        let mut db = Database::default();
        let mut bow = crate::defs::ItemDef { icon: "icons/items/bow.png".into(), ..crate::defs::ItemDef::fresh("bow") };
        bow.weapon = Some(crate::defs::Weapon::ranged(1, 0.5, crate::defs::Ranged { projectile: "icons/shots/arrow.png".into(), speed: 100.0, range: 6.0, ammo: String::new(), long_range: 0.0 }));
        db.items.push(bow);
        db.spells.push(crate::skills::SpellDef::new("zap", "Zap", "", "icons/spells/zap.png"));
        let mut config = ProjectConfig::new("t");
        config.player_portrait = "icons/portraits/player.png".into();
        assert_eq!(files(&db, &config), ["icons/items/bow.png", "icons/portraits/player.png", "icons/shots/arrow.png", "icons/spells/zap.png"]);
        assert_eq!(files_of(&db, RefKind::Item, "bow"), ["icons/items/bow.png", "icons/shots/arrow.png"]);
        for_each_mut(&mut db, &mut |f| *f = f.replace("icons/", "art/"));
        assert_eq!(of(&db, RefKind::Spell, "zap").map(String::as_str), Some("art/spells/zap.png"));
        *of_mut(&mut db, RefKind::Item, "bow").unwrap() = String::new();
        assert_eq!(named(&db).len(), 2);
    }
}
