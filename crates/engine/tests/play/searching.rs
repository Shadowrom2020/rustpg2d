//! What the hero finds by looking and what a spell shows (`runtime/checks.rs`'s search, `runtime/detect.rs`): the Search of the
//! action bar rolls Perception, passes a minute and finds the secret of the zone stood in when the roll reaches it, nothing
//! elsewhere; Detect Magic, Detect Poison and Disease and Detect Evil and Good mark what they sense within thirty feet and
//! nothing else, as long as they last.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::{Zone, ZoneKind, ZoneShape};
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};
use crate::testroom::{self, ask, list, put, run, FOE, FRIEND};

/// The room: the hero, a wizard, at 6,6; the zone *nook* (3 x 3 at 1,1) whose secret, a hidden lever *hoard* at 2,1, a search
/// of 15 finds; round the hero a cloak of magic at 8,6, an apple at 8,8, a vial of poison at 4,8, a chest *magic* holding a
/// ring at 9,4, one *plain* holding an apple at 4,4, *Anna* with a ring in her bag at 6,9, *Bones*, undead, at 10,8; another
/// cloak out of reach at 20,6.
fn room(tmp: &Scratch) -> Game {
    let mut game = testroom::open(
        tmp,
        "searchroom",
        26,
        (6, 6),
        |m| {
            let hoard = put(m, EntityKind::Prop, "lever", "hoard", 2, 1);
            m.entities.iter_mut().find(|e| e.uid == hoard).unwrap().active = false;
            let uid = m.alloc_uid();
            let found = Trigger { conditions: vec![Condition { cond: Cond::SearchRoll { dc: 15 }, negate: false }], actions: vec![Action::SetActive { target: "hoard".into(), active: true }, Action::SetState { target: "hoard".into(), state: "on".into() }], once: true, ..Trigger::new(TriggerOn::Search) };
            m.zones.push(Zone { uid, name: "nook".into(), x: 1, y: 1, w: 3, h: 3, kind: ZoneKind::Trigger, triggers: vec![found], loot: None, shape: ZoneShape::default() });
            for (item, x, y) in [("cloak-of-invisibility", 8, 6), ("apple", 8, 8), ("t_venom", 4, 8), ("cloak-of-invisibility", 20, 6)] {
                put(m, EntityKind::Item, item, "", x, y);
            }
            put(m, EntityKind::Prop, "t_magic_chest", "magic", 9, 4);
            put(m, EntityKind::Prop, "t_plain_chest", "plain", 4, 4);
            put(m, EntityKind::Character, FRIEND, "Anna", 6, 9);
            put(m, EntityKind::Character, "t_bones", "Bones", 10, 8);
        },
        |p| {
            p.config.day_minutes = 0.0;
            // (A poison of its own name, whatever the example's are.)
            let mut venom = p.db.items.iter().find(|i| i.poison.is_some()).expect("the example has a poison").clone();
            venom.id = "t_venom".into();
            venom.magic = None;
            p.db.items.push(venom);
            for (id, item) in [("t_magic_chest", "ring-of-protection"), ("t_plain_chest", "apple")] {
                let mut c = p.db.prop("chest").unwrap().clone();
                c.id = id.into();
                c.container.as_mut().unwrap().items = vec![ItemStack::new(item, 1)];
                p.db.props.push(c);
            }
            let mut bones = p.db.character(FRIEND).unwrap().clone();
            (bones.id, bones.name) = ("t_bones".into(), "Bones".into());
            bones.stats.as_mut().unwrap().creature_type = "Undead".into();
            p.db.characters.push(bones);
            // (Her bag alone tells her apart from the others.)
            let anna = p.db.characters.iter_mut().find(|c| c.id == FRIEND).unwrap();
            anna.inventory = vec![ItemStack::new("ring-of-protection", 1)];
            assert_ne!(FOE, FRIEND);
        },
    );
    let g = &mut game;
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), level: 5, ..Default::default() });
    g.world.hero.level = 5;
    testroom::take_levels(g);
    testroom::hit_points(g, 60, 60);
    game
}

fn active(g: &Game, name: &str) -> bool {
    list(g, "props").iter().any(|p| p.contains(name))
}

#[test]
fn a_search_finds_a_secret_where_it_is_and_when_it_rolls_enough() {
    if !crate::common::start("searching::a_search_finds_a_secret_where_it_is_and_when_it_rolls_enough", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("searching");
    let mut game = room(&tmp);
    let g = &mut game;
    let secret = |g: &Game| active(g, "@2,1");
    assert_eq!((field(g, "search").as_str(), ask(g, "search_roll()").as_str(), secret(g)), ("-", "-1", false));
    // Far from it, however good the roll: nothing, and a minute is gone.
    g.world.person.abilities = Abilities([10, 10, 10, 10, 60, 10]);
    let hour = g.world.clock.hour;
    assert!(g.bar_pick_entry("search"), "{}", field(g, "bar"));
    frames(g, 5);
    assert!((g.world.clock.hour - hour - 1.0 / 60.0).abs() < 1e-3, "a minute: {hour} {}", g.world.clock.hour);
    assert!(ask(g, "search_roll()").parse::<i64>().unwrap() >= 26, "{}", field(g, "search"));
    assert!(g.status().contains("You find nothing.") && !secret(g), "{}", field(g, "toasts"));
    // In its zone with a roll that can't reach it (Wisdom 1: at most 15 on a twenty less five).
    run(g, r#"place("player", 2, 3)"#, 5);
    g.world.person.abilities = Abilities([10, 10, 10, 10, 1, 10]);
    g.world.person.proficiencies.clear();
    for _ in 0..3 {
        assert!(g.bar_pick_entry("search"));
        frames(g, 5);
        let rolled: i64 = ask(g, "search_roll()").parse().unwrap();
        assert_eq!(secret(g), rolled >= 15, "rolled {rolled}");
        if secret(g) {
            return;
        }
    }
    // And with one that does: there it is, and it stays.
    g.world.person.abilities = Abilities([10, 10, 10, 10, 60, 10]);
    assert!(g.bar_pick_entry("search"));
    assert!(until(g, 20, secret), "found: {} {:?}", field(g, "search"), list(g, "props"));
    assert_eq!(field(g, "search"), ask(g, "search_roll()"));
}

#[test]
fn detection_spells_mark_what_they_sense_within_thirty_feet() {
    if !crate::common::start("searching::detection_spells_mark_what_they_sense_within_thirty_feet", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("detecting");
    let mut game = room(&tmp);
    let g = &mut game;
    // What `detect=` names, in its own order.
    let marks = |g: &Game| {
        let d = field(g, "detect");
        let mut v: Vec<String> = d.trim_matches(['[', ']']).split("),").flat_map(|s| s.split_inclusive(',')).collect::<String>().split(',').map(Into::into).collect();
        // (`def@x,y`: the x and y put together again.)
        v = v.chunks(2).map(|c| c.join(",")).collect();
        v.sort();
        v
    };
    assert_eq!(field(g, "detect"), "-", "no spell yet");
    // (`cast_spell` free: without a slot; one concentration ends the other.)
    for (spell, sensed) in [
        ("detect-magic", vec!["cloak-of-invisibility@8,6", "t_friend@6,9", "t_magic_chest@9,4"]),
        ("detect-poison-and-disease", vec!["t_venom@4,8"]),
        ("detect-evil-and-good", vec!["t_bones@10,8"]),
    ] {
        run(g, &format!(r#"cast_spell("{spell}", "", true)"#), 20);
        assert!(until(g, 60, |g| field(g, "detect") != "-"), "{spell}: {} {}", field(g, "toasts"), g.status());
        frames(g, 10);
        assert_eq!(marks(g), sensed, "{spell}");
    }
    // Looked for again with magic: what is picked up is gone from it, what one walks up to comes into it.
    run(g, r#"cast_spell("detect-magic", "", true)"#, 30);
    run(g, r#"place("player", 16, 6)"#, 5);
    assert_eq!(marks(g), ["cloak-of-invisibility@20,6"]);
    // Ten minutes, then it is over.
    run(g, "pass_time(1)", 10);
    assert!(until(g, 60, |g| field(g, "detect") == "-"), "{}", field(g, "effects"));
}
