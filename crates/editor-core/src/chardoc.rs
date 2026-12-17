//! A character as one document: besides its look, what its rules are (a stat block or a
//! class), how its day goes (schedules and routes, which are given where it is placed), what
//! it says (its events, the definition's and those of each placed one), what it sells and what
//! it drops. The character workshop shows these as sections with links to where each is
//! changed: the form's section below, or the map where it stands.

use rustpg_engine::defs::CharacterDef;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::Trigger;
use rustpg_engine::map::Map;

use crate::words::count_of;
use crate::Workspace;

/// One of the character's placed ones: where it stands and what is set there of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    pub map: String,
    pub uid: u32,
    /// Its name on the map ("" = the definition's).
    pub name: String,
    pub tile: (i32, i32),
    /// Its events (in words: "When talked to: 3 actions").
    pub events: Vec<String>,
    /// Its day: the schedule's stops, a patrol route's points, what it is seen doing.
    pub schedule: usize,
    pub patrol: usize,
    pub activity: String,
    /// What it has of its own instead of the definition's: a shop, loot, a stat block.
    pub own_shop: bool,
    pub own_loot: bool,
    pub own_stats: bool,
}

/// The character's sections, each a few lines of words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterDoc {
    pub rules: Vec<String>,
    /// Its own events (the definition's), in words.
    pub talk: Vec<String>,
    pub shop: Vec<String>,
    pub loot: Vec<String>,
    pub placed: Vec<Placed>,
}

/// What a trigger does, in words.
fn event_words(t: &Trigger) -> String {
    let none = |_: rustpg_engine::refactor::RefKind, _: &str| None;
    let when = crate::events::trigger_summary(&serde_json::to_value(&t.on).unwrap_or_default(), &none);
    format!("When {when}: {}", count_of(t.actions.len(), "action"))
}

fn placed_of(map: &Map, id: &str, ts: f32, out: &mut Vec<Placed>) {
    for e in map.entities.iter().filter(|e| e.kind == EntityKind::Character && e.def == id) {
        out.push(Placed {
            map: map.name.clone(),
            uid: e.uid,
            name: e.name.clone(),
            tile: ((e.x / ts).floor() as i32, ((e.y - 1.0) / ts).floor() as i32),
            events: e.triggers.iter().map(event_words).collect(),
            schedule: e.schedule.len(),
            patrol: e.patrol.as_ref().map_or(0, |p| p.points.len()),
            activity: e.activity.as_ref().map_or(String::new(), |a| format!("{:?}", a.kind).to_lowercase()),
            own_shop: e.shop.is_some(),
            own_loot: e.loot.is_some(),
            own_stats: e.stats.is_some(),
        });
    }
}

impl CharacterDoc {
    fn of_def(c: &CharacterDef) -> CharacterDoc {
        let mut d = CharacterDoc::default();
        match (&c.stats, &c.class) {
            (Some(s), _) => {
                let what = if s.template.is_empty() { "a stat block of its own".to_string() } else { format!("the stat block {}", s.template) };
                d.rules.push(format!("Plays by {what}: {} hit points, armour class {}{}", s.hp, s.ac, if s.cr.is_empty() { String::new() } else { format!(", challenge {}", s.cr) }));
            }
            (None, Some(class)) => d.rules.push(format!("A {} of level {}{}", class.class, c.level.max(1), if class.subclass.is_empty() { String::new() } else { format!(" ({})", class.subclass) })),
            (None, None) if c.combatant => d.rules.push("No stat block or class: fights as the SRD's commoner".to_string()),
            (None, None) => d.rules.push("No stat block or class: a bystander".to_string()),
        }
        d.rules.push(format!("{}{}", if c.hostile { "Hostile to the player" } else { "Not hostile" }, if c.faction.is_empty() { String::new() } else { format!(", of the faction {}", c.faction) }));
        d.talk = c.triggers.iter().map(event_words).collect();
        if let Some(s) = &c.shop {
            d.shop.push(format!("{}: {}", if s.title.is_empty() { "A shop" } else { s.title.as_str() }, count_of(s.items.len(), "thing")));
        }
        d.loot = c.loot.iter().map(|l| format!("{} x{}-{} ({:.0} %)", l.item, l.min, l.max.max(l.min), l.chance)).collect();
        d
    }

    /// The script's line: `rules=N talk=N shop=yes|no loot=N placed=[MAP#UID@X,Y:events:schedule …]`.
    pub fn line(&self) -> String {
        let placed: Vec<String> = self.placed.iter().map(|p| format!("{}#{}@{},{}:{}:{}", p.map, p.uid, p.tile.0, p.tile.1, p.events.len(), p.schedule)).collect();
        format!("rules={} talk={} shop={} loot={} placed=[{}]", self.rules.len(), self.talk.len(), if self.shop.is_empty() { "no" } else { "yes" }, self.loot.len(), placed.join(" "))
    }
}

/// With the character creator off: what of the player character makes the hero at a new game
/// (the hero's tab and its *Rules* card say it).
pub const PLAYER_TAKEN: &str = "Taken for the hero: its Race, its Class with subclass and choices, its Level, and of its Stat block the ability scores (final: the race adds nothing on top), hit points (the maximum at the start; levels add to it), speed, darkvision and senses, proficiencies, languages, resistances, immunities and condition immunities; its equipment and carried items. From then on it is an ordinary SRD hero.";

/// With the character creator off: what of the player character's stat block the hero ignores.
pub const PLAYER_LEFT_OUT: &str = "Ignored for the hero: the Stat block's armour class (the worn gear and the class give it), attacks, multiattack, challenge and XP, actions, legendary actions, spellcasting, size and other speeds; and the class's starting equipment (the equipment here is the hero's).";

impl Workspace {
    /// Character `id` as one document: its rules, its own events, its shop and loot, and each
    /// placed one of it on every map (the open maps as they are being worked on, the others
    /// from their files) with what it has of its own there.
    pub fn character_doc(&self, id: &str) -> Option<CharacterDoc> {
        let c = self.project.db.character(id)?;
        let mut d = CharacterDoc::of_def(c);
        // (The player's class, level and stat block are read from here only with the character
        // creator off: said either way.)
        if self.project.config.player == id {
            let creator = self.project.config.creation.enabled;
            let has = c.class.is_some() || c.stats.is_some();
            d.rules.insert(
                0,
                match (creator, has) {
                    (true, true) => "The player's character: the character creator is on, so its Race, Class, Level and Stat block here aren't used for the player; the creator gives them (or a Set class action on the player)".to_string(),
                    (true, false) => "The player's character: a class comes from the character creator, or from a Set class action (on the player)".to_string(),
                    (false, true) => format!("The player's character: the character creator is off, so a new game makes the hero from here. {PLAYER_TAKEN} {PLAYER_LEFT_OUT}"),
                    (false, false) => format!("The player's character: the character creator is off, so a new game makes the hero from here; without a Class and a Stat block it is a plain level 1 hero (the Rules page's scores). {PLAYER_TAKEN}"),
                },
            );
        }
        let ts = self.ts();
        let open = self.open_maps();
        for name in &self.maps {
            match open.iter().find(|doc| doc.map.name == *name) {
                Some(doc) => placed_of(&doc.map, id, ts, &mut d.placed),
                None => {
                    if let Ok(map) = self.project.load_map(name) {
                        placed_of(&map, id, ts, &mut d.placed);
                    }
                }
            }
        }
        Some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_is_told_with_its_rules_talk_shop_loot_and_places() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // (Changed below in memory only: nothing is saved.)
        let mut ws = Workspace::new(root.join("example_project"), crate::Gpu::No).unwrap();
        // Someone placed on the example's maps with a shop of their own definition.
        let (id, def) = ws.project.db.characters.iter().find(|c| c.shop.is_some()).map(|c| (c.id.clone(), c.clone())).expect("a shopkeeper");
        let d = ws.character_doc(&id).unwrap();
        assert!(d.rules.len() == 2 && d.shop.len() == 1, "{d:?}");
        assert_eq!(d.talk.len(), def.triggers.len());
        assert!(!d.placed.is_empty(), "{id} stands somewhere: {d:?}");
        assert!(d.line().starts_with(&format!("rules=2 talk={} shop=yes", def.triggers.len())), "{}", d.line());
        // Every placed character of the village is told on the doc of its definition.
        let village = ws.project.load_map("village").unwrap();
        let e = village.entities.iter().find(|e| e.kind == EntityKind::Character && !e.triggers.is_empty()).expect("someone who talks");
        let d = ws.character_doc(&e.def).unwrap();
        let p = d.placed.iter().find(|p| p.map == "village" && p.uid == e.uid).expect("placed there");
        assert_eq!(p.events.len(), e.triggers.len());
        assert!(p.events.iter().all(|w| w.starts_with("When ")), "{:?}", p.events);
        assert!(ws.character_doc("nobody").is_none());
        // The player's character says where the player's class comes from (not from its form).
        let hero = ws.character_doc(&ws.project.config.player).unwrap();
        assert!(hero.rules[0].starts_with("The player's character") && hero.rules[0].contains("Set class"), "{:?}", hero.rules);
        // With the creator off, a class on the hero is the hero's at a new game.
        ws.project.config.creation.enabled = false;
        let player = ws.project.config.player.clone();
        ws.project.db.characters.iter_mut().find(|c| c.id == player).unwrap().class = Some(rustpg_engine::classes::HeroClass { class: "wizard".into(), ..Default::default() });
        let hero = ws.character_doc(&player).unwrap();
        assert!(hero.rules[0].contains("creator is off") && hero.rules[0].contains(PLAYER_TAKEN) && hero.rules[0].contains(PLAYER_LEFT_OUT), "{:?}", hero.rules);
        assert!(PLAYER_LEFT_OUT.contains("armour class") && PLAYER_TAKEN.contains("hit points"));
        // On, it isn't used: the creator gives it.
        ws.project.config.creation.enabled = true;
        let hero = ws.character_doc(&player).unwrap();
        assert!(hero.rules[0].contains("aren't used for the player"), "{:?}", hero.rules);
    }
}
