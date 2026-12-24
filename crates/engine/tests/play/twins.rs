//! The hero and a party member are the same kind of character (0.45, *A firm base*): on a scratch copy of the example in
//! a test room, the hero is made the twin of Fenwick (the example's wizard, level 1, here of no race): the same class,
//! ability scores, spells, gear and bag. Both then do the same things one after the other, with the same dice, and what
//! `status` and the saved record say of the two is compared after each: damage and healing, temporary hit points, a
//! condition, spells and their slots, concentration, a coated weapon, a short and a long rest, a contagion, a cursed item,
//! experience and a level. Where the two still differ the test says how (`differs`): a change of the code that brings them
//! together changes the line here.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::diseases::{Course, DiseaseDef};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};
use rustpg_engine::srd::dice;

use crate::common::{field, frames, until, Scratch};

/// What one of the two is called: the hero, Fenwick.
const TWINS: [&str; 2] = ["player", "fen"];

struct Room {
    game: Game,
    /// The stones whose use exposes whoever uses them to the contagion, and cures them of it.
    sick: u32,
    well: u32,
}

/// The test room `twinroom`: the hero at 3,6 and Fenwick at 5,6, joined; two sticks of the example's as the stones. The
/// clock stands still. Both are of `race` ("" = none); the ring is for `ring_for`
/// (`attune_by`; empty = anyone).
fn room(tmp: &Scratch, race: &str, ring_for: &[&str]) -> Room {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    dice::seed(5);
    let mut project = Project::load(&root).expect("the example loads");
    let mut m = Map::new("twinroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_wizard", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "fen".into();
    m.entities.push(e);
    let mut stone = |x: f32, action: Action| {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard", x * 32.0 + 16.0, 2.0 * 32.0 + 31.0);
        e.triggers = vec![Trigger { on: TriggerOn::Interact, conditions: vec![], actions: vec![action], once: false }];
        m.entities.push(e);
        uid
    };
    let sick = stone(10.0, Action::ExposeDisease { disease: "test_plague".into(), save: true });
    let well = stone(12.0, Action::CureDisease { disease: "test_plague".into() });
    rustpg_engine::map::io::save(&m, &root.join("maps/twinroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"twinroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    project.config.rules.food_water = false;
    project.config.rules.forced_march = false;
    project.db.diseases.push(DiseaseDef { id: "test_plague".into(), name: "Test Plague".into(), dc: 30, exhaustion: 1, max_hp_loss: "2".into(), course: Course::Exhaustion, ..Default::default() });
    // A venom without a save, all damage, and a ring that needs attunement and is cursed.
    let mut venom = project.db.item("poison-basic-vial").expect("Basic Poison").clone();
    venom.id = "test-venom".into();
    let p = venom.poison.as_mut().expect("a poison");
    (p.dc, p.damage) = (0, "4".into());
    project.db.items.push(venom);
    let mut ring = project.db.item("ring-of-protection").expect("the Ring of Protection").clone();
    ring.id = "test-ring".into();
    let magic = ring.magic.as_mut().expect("a magic item");
    magic.cursed = true;
    magic.attune_by = ring_for.iter().map(|w| w.to_string()).collect();
    project.db.items.push(ring);
    let bag = || vec![ItemStack::new("component-pouch", 1), ItemStack::new("dagger", 1), ItemStack::new("potion", 2), ItemStack::new("poison-basic-vial", 1), ItemStack::new("test-ring", 1)];
    let mut twin = None;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard") {
        c.race = race.into();
        c.triggers.clear();
        c.inventory = bag();
        c.equipment = Default::default();
        twin = Some(c.clone());
    }
    let twin = twin.expect("Fenwick's definition");
    let stats = twin.stats.expect("his stat block");
    let class: HeroClass = twin.class.expect("his class");
    project.db.reindex();
    // (What he is proficient in: his stat block's, his class's.)
    let c = project.db.class(&class.class).expect("the wizard");
    let mut proficiencies: std::collections::BTreeSet<String> = stats.proficiencies.iter().chain(&c.proficiencies).cloned().collect();
    proficiencies.extend(c.saves.iter().map(|s| format!("save:{s}")));
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "twinroom" && !g.fading()), "the test room: {}", game.status());
    // The hero: what Fenwick's definition says.
    let w = &mut game.world;
    w.abilities = stats.abilities;
    w.proficiencies = proficiencies;
    w.hero.level = 1;
    w.player_race = race.into();
    w.levelups.clear();
    w.equipment = Default::default();
    w.inventory = Default::default();
    w.spells = class.picks["cantrips"].iter().chain(&class.picks["spells"]).cloned().collect();
    w.hero.class = Some(class);
    for s in bag() {
        w.give_item(&s.item, s.count);
    }
    game.console_command(r#"join_party("fen")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "fen")), "Fenwick joins: {}", game.status());
    frames(&mut game, 4);
    for _ in 0..6 {
        if field(&game, "dialog") != "true" {
            break;
        }
        press(&mut game, KeyCode::E);
        frames(&mut game, 10);
    }
    assert_eq!(field(&game, "dialog"), "false", "the joining line is closed: {}", game.status());
    let max: i32 = sheet(&game, "player").iter().find(|x| x.0 == "max").unwrap().1.parse().unwrap();
    game.world.player_hp = Some(max);
    let w = &mut game.world;
    for s in ["expeditious-retreat", "false-life"] {
        w.spells.insert(s.into());
        w.companions[0].spells.push(s.into());
    }
    w.companions[0].sheet.prepared = vec!["expeditious-retreat".into(), "false-life".into()];
    w.hero.prepared = w.companions[0].sheet.prepared.clone();
    Room { game, sick, well }
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// The quoted entry of the list `key` in the status that begins with `start` ("" = none).
fn entry(game: &Game, key: &str, start: &str) -> String {
    let s = game.status();
    let Some(at) = s.find(&format!(" {key}=[")) else { return String::new() };
    let list = &s[at + key.len() + 3..];
    let list = &list[..list.find("] ").unwrap_or(list.len())];
    list.split('"').find(|e| e.starts_with(start)).unwrap_or_default().to_string()
}

/// `who`'s sheet as the status and the saved record say it, a value a name.
fn sheet(game: &Game, who: &str) -> Vec<(&'static str, String)> {
    let hero = who == "player";
    // (Seconds run on between the two: `poisoned 28s` is `poisoned`, a coating's minute its poison.)
    let still = |t: &str| t.split('+').map(|e| e.split([' ', ':']).next().unwrap_or_default().to_string()).collect::<Vec<_>>().join("+");
    let member = entry(game, "companions", "fen:");
    let after = |k: &str| member.split_once(k).map(|x| x.1.split([':', '@']).next().unwrap_or_default().to_string());
    let (hp, max) = if hero {
        let s = field(game, "sheet");
        let hp = s.split('|').find_map(|p| p.strip_prefix("hp:")).unwrap_or_else(|| panic!("hp in {s}")).to_string();
        let (a, b) = hp.split_once('/').unwrap();
        (a.to_string(), b.to_string())
    } else {
        let mut n = member.split([':', '/']).skip(1);
        (n.next().unwrap_or_default().to_string(), n.next().unwrap_or_default().split('@').next().unwrap_or_default().to_string())
    };
    let effects = if hero {
        let s = game.status();
        let at = s.find(" effects=[").expect("effects=") + 10;
        s[at..at + s[at..].find(']').unwrap()].split("\", \"").map(|e| still(e.trim_matches('"'))).collect::<Vec<_>>().join("+")
    } else {
        entry(game, "npc_effects", "fen:").strip_prefix("fen:").map(still).unwrap_or_default()
    };
    let coating = if hero { field(game, "coating") } else { field(game, "membercoating").strip_prefix("fen:").unwrap_or("-").to_string() };
    let diseases = if hero { field(game, "diseases") } else { field(game, "memberdiseases").strip_prefix("fen[").and_then(|d| d.strip_suffix(']')).unwrap_or("-").to_string() };
    let slots = if hero { field(game, "slots") } else { member.split_once(":slots=").map(|x| x.1.split('@').next().unwrap_or_default().to_string()).unwrap_or_default() };
    let conc = if hero { field(game, "concentration").split(':').next().unwrap_or_default().to_string() } else { after(":conc=").unwrap_or("-".into()) };
    let hd = if hero { field(game, "hit_dice") } else { after(":hd=").unwrap_or_default() };
    let temp = if hero { field(game, "temp_hp") } else { after(":temp=").unwrap_or("0".into()) };
    let resources: Vec<String> = field(game, "resources").split(',').filter_map(|r| r.strip_prefix(&format!("{who}:")).map(str::to_string)).collect();
    let level = game.world.levelups.iter().filter(|p| (p.who == "player") == hero).count();
    let w = &game.world;
    let c = w.companions.iter().find(|c| c.name == "fen").expect("Fenwick is a member");
    let mut bag: Vec<String> = if hero { w.inventory.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect() } else { entry(game, "npcs", "fen:").rsplit('|').next().unwrap_or_default().split(',').map(str::to_string).collect() };
    bag.sort();
    let (lv, xp, rolls, attuned) = if hero { (w.hero.level, w.hero.xp, &w.hero.hp_rolls, &w.hero.attuned) } else { (c.sheet.level.max(1), c.sheet.xp, &c.sheet.hp_rolls, &c.sheet.attuned) };
    vec![
        ("hp", hp),
        ("max", max),
        ("temp", temp),
        ("effects", effects),
        ("coating", coating.split(':').next().unwrap_or_default().to_string()),
        ("diseases", diseases),
        ("slots", slots),
        ("concentration", conc),
        ("hit dice", hd),
        ("resources", resources.join(",")),
        ("level", lv.to_string()),
        ("xp", xp.to_string()),
        ("hp rolls", format!("{rolls:?}")),
        ("choices waiting", level.to_string()),
        ("attuned", attuned.join(",")),
        ("bag", bag.join(",")),
    ]
}

/// Each twin in turn walks alone and does `act` with the dice of `seed`; what it answers.
fn each(game: &mut Game, seed: u64, mut act: impl FnMut(&mut Game, &str) -> String) -> [String; 2] {
    TWINS.map(|who| {
        game.walk_alone(who).unwrap_or_else(|e| panic!("{who} walks alone: {e}"));
        frames(game, 2);
        dice::seed(seed);
        let said = act(game, who);
        frames(game, 3);
        said
    })
}

/// Checks what the two answered and what their sheets say: the same, but for `differs` (name of the value, the hero's,
/// Fenwick's), which are just so.
#[track_caller]
fn compare(game: &Game, after: &str, said: [String; 2], differs: &[(&str, &str, &str)]) {
    let (a, b) = (sheet(game, "player"), sheet(game, "fen"));
    eprintln!("[twins] {after}: {said:?} {:?}", a.iter().map(|x| format!("{}={}", x.0, x.1)).collect::<Vec<_>>().join(" "));
    let mut found: Vec<(&str, &str, &str)> = Vec::new();
    if said[0] != said[1] {
        found.push(("said", &said[0], &said[1]));
    }
    found.extend(a.iter().zip(&b).filter(|(a, b)| a.1 != b.1).map(|(a, b)| (a.0, a.1.as_str(), b.1.as_str())));
    assert_eq!(found, differs, "after {after}: (value, the hero's, Fenwick's)");
}

/// Uses the stone `uid`, as whoever walks.
fn stone(game: &mut Game, uid: u32) -> String {
    let ran = game.raise(&TriggerOn::Interact, EventOwner::Entity(uid));
    frames(game, 10);
    ran.to_string()
}

fn cast(game: &mut Game, spell: &str) -> String {
    format!("{:?}", game.cast_out_of_fight(spell, None, false))
}

/// `who` attunes to the test ring (`on`) or ends it: the hero by the command, Fenwick by T in his window.
fn ring(g: &mut Game, who: &str, on: bool) -> String {
    if who == "player" {
        return g.item_command(if on { "attune" } else { "unattune" }, "test-ring");
    }
    g.console_command("open_companion(\"fen\")");
    assert!(until(g, 30, |g| field(g, "compwin").starts_with("fen")), "his window: {}", field(g, "compwin"));
    // (Bag, the right-hand panel, gear; there 13 down: the ring.)
    press(g, KeyCode::Tab);
    press(g, KeyCode::Tab);
    for _ in 0..13 {
        press(g, KeyCode::Down);
    }
    press(g, KeyCode::T);
    press(g, KeyCode::Escape);
    String::new()
}

#[test]
fn the_hero_and_a_member_do_the_same_things() {
    if !crate::common::start("twins::the_hero_and_a_member_do_the_same_things", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("twins");
    let Room { mut game, sick, well } = room(&tmp, "", &[]);
    let g = &mut game;
    frames(g, 5);
    compare(g, "the start", Default::default(), &[]);

    // ---- damage and healing
    let venom = |g: &mut Game, who: &str| {
        g.console_command(&format!("poison(\"{who}\", \"test-venom\")"));
        frames(g, 30);
        String::new()
    };
    let said = each(g, 1, venom);
    compare(g, "four points of damage", said, &[]);
    let said = each(g, 2, |g, who| {
        let _ = g.item_command("use", "potion");
        frames(g, 2);
        // (Whom it heals: whoever drinks it.)
        let aim = field(g, "aim");
        for _ in 0..4 {
            if field(g, "aim") == format!("heal:{who}") {
                break;
            }
            press(g, KeyCode::Down);
        }
        dice::seed(2);
        press(g, KeyCode::Enter);
        frames(g, 30);
        aim
    });
    compare(g, "a potion", said, &[("said", "heal:player", "heal:fen")]);

    // ---- temporary hit points, spells and slots, concentration
    let said = each(g, 3, |g, _| cast(g, "false-life"));
    compare(g, "False Life", said, &[]);
    let said = each(g, 4, venom);
    compare(g, "damage on temporary hit points", said, &[]);
    let said = each(g, 5, |g, _| cast(g, "expeditious-retreat"));
    compare(g, "Expeditious Retreat", said, &[]);
    let said = each(g, 6, |g, _| cast(g, "false-life"));
    compare(g, "a spell without a slot", said, &[]);
    let said = each(g, 7, |g, _| cast(g, "mage-armor"));
    compare(g, "a spell not prepared", said, &[]);

    // ---- a condition, a coated weapon
    let said = each(g, 8, |g, who| {
        g.console_command(&format!("apply_condition(\"{who}\", \"poisoned\", 60)"));
        frames(g, 3);
        String::new()
    });
    compare(g, "poisoned", said, &[]);
    let said = each(g, 9, |g, who| {
        g.console_command(&format!("equip(\"{who}\", \"dagger\")"));
        frames(g, 3);
        g.item_command("use", "poison-basic-vial")
    });
    compare(g, "a coated dagger", said, &[]);

    // ---- rests
    g.walk_alone("party").expect("the party walks");
    for who in TWINS {
        // (Twice: the last temporary hit points go first.)
        for _ in 0..2 {
            g.console_command(&format!("poison(\"{who}\", \"test-venom\")"));
            frames(g, 30);
        }
    }
    g.console_command("short_rest()");
    assert!(until(g, 10, |g| field(g, "rest").ends_with(">player")), "the rest's window: {}", field(g, "rest"));
    for key in [None, Some(KeyCode::Down)] {
        if let Some(k) = key {
            press(g, k);
        }
        dice::seed(10);
        press(g, KeyCode::Enter);
    }
    press(g, KeyCode::Escape);
    assert!(until(g, 20, |g| field(g, "rest").starts_with("closed")), "the rest ends: {}", field(g, "rest"));
    // (Both get a slot back by Arcane Recovery; until 0.45 a wizard of the party got none.)
    compare(g, "a short rest", Default::default(), &[]);
    each(g, 11, |g, who| {
        g.console_command(&format!("apply_condition(\"{who}\", \"exhaustion\", 0, #{{ level: 2 }})"));
        frames(g, 3);
        String::new()
    });
    each(g, 12, venom);
    g.console_command("long_rest()");
    frames(g, 200);
    compare(g, "a long rest", Default::default(), &[]);

    // ---- a contagion
    let said = each(g, 13, |g, _| stone(g, sick));
    compare(g, "a contagion caught", said, &[]);
    g.world.advance_hours(25.0);
    frames(g, 5);
    compare(g, "a day with it", Default::default(), &[]);
    let said = each(g, 14, |g, _| stone(g, well));
    compare(g, "its cure", said, &[]);

    // ---- a cursed ring, attuned to
    each(g, 15, |g, who| {
        g.console_command(&format!("equip(\"{who}\", \"test-ring\")"));
        frames(g, 3);
        ring(g, who, true)
    });
    // (The ring curses whoever attunes; until 0.45 the hero alone.)
    compare(g, "attuned to a cursed ring", Default::default(), &[]);
    assert_eq!(g.world.hero.attuned, ["test-ring"], "attuned");
    each(g, 16, |g, who| ring(g, who, false));
    // (Its curse holds both to it.)
    compare(g, "ending it while the curse holds", Default::default(), &[]);
    assert_eq!(g.world.hero.attuned, ["test-ring"], "still attuned");
    each(g, 17, |g, who| {
        g.console_command(&format!("remove_curse(\"{who}\")"));
        String::new()
    });
    compare(g, "the curse lifted", Default::default(), &[]);
    assert!(g.world.hero.attuned.is_empty(), "the attunement ends with the curse");

    // ---- experience, shared: 300 each, a level
    g.console_command("give_xp(600)");
    frames(g, 5);
    compare(g, "a level", Default::default(), &[]);
}

/// An item only a race attunes to (`attune_by`): both elves may, both without a race may not.
#[test]
fn an_item_for_one_race_asks_for_the_race_of_whoever_attunes() {
    if !crate::common::start("twins::an_item_for_one_race_asks_for_the_race_of_whoever_attunes", 640, 360, 1.0 / 20.0) {
        return;
    }
    for (race, attuned) in [("elf", "test-ring"), ("", "")] {
        let tmp = Scratch::new("twinrace");
        let Room { mut game, .. } = room(&tmp, race, &["elf"]);
        let g = &mut game;
        frames(g, 5);
        each(g, 1, |g, who| {
            g.console_command(&format!("equip(\"{who}\", \"test-ring\")"));
            frames(g, 3);
            ring(g, who, true);
            String::new()
        });
        for who in TWINS {
            let has = sheet(g, who).into_iter().find(|x| x.0 == "attuned").unwrap().1;
            assert_eq!(has, attuned, "{who} of race '{race}'");
        }
    }
}
