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
    /// The stones whose scripts give whoever uses them Heroic Inspiration and attune that one to the test ring; the flag
    /// `done` says whether it worked.
    bless: u32,
    bind: u32,
}

/// The test room `twinroom`: the hero at 3,6 and Fenwick at 5,6, joined; two sticks of the example's as the stones. The
/// clock stands still. Both are of `race` ("" = none); the ring is for `ring_for`
/// (`attune_by`; empty = anyone).
fn room(tmp: &Scratch, race: &str, ring_for: &[&str]) -> Room {
    room_with(tmp, race, ring_for, |_| {})
}

/// [`room`] with what `more` puts on its map.
fn room_with(tmp: &Scratch, race: &str, ring_for: &[&str], more: impl FnOnce(&mut Map)) -> Room {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    dice::seed(5);
    let script = "fn twin_bless() { set_flag(\"done\", give_heroic_inspiration()); }\nfn twin_bind() { set_flag(\"done\", attune(\"test-ring\")); }\n";
    std::fs::write(root.join("scripts/twins.rhai"), script).unwrap();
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
    let bless = stone(13.0, Action::RunScript { function: "twin_bless".into() });
    let bind = stone(14.0, Action::RunScript { function: "twin_bind".into() });
    more(&mut m);
    rustpg_engine::map::io::save(&m, &root.join("maps/twinroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"twinroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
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
    // A wand whose spell always goes wrong: a club comes out instead.
    let mut wand = project.db.item("wand-of-magic-missiles").expect("the Wand of Magic Missiles").clone();
    wand.id = "test-wand".into();
    let magic = wand.magic.as_mut().expect("a magic item");
    (magic.attunement, magic.attune_by) = (false, Vec::new());
    for sp in &mut magic.spells {
        (sp.spell, sp.check) = ("false-life".into(), "athletics".into());
    }
    magic.mishaps = vec![rustpg_engine::srd::magic_items::Mishap { weight: 1, item: "club".into(), ..Default::default() }];
    project.db.items.push(wand);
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
    w.person.abilities = stats.abilities;
    w.person.proficiencies = proficiencies;
    w.hero.level = 1;
    w.person.race = race.into();
    w.party.levelups.clear();
    w.hero.equipment = Default::default();
    let limits = w.hero.inventory.limits();
    w.hero.inventory = Default::default();
    w.hero.inventory.set_limits(limits);
    w.hero.spells = class.picks["cantrips"].iter().chain(&class.picks["spells"]).cloned().collect();
    w.hero.class = Some(class);
    for s in bag() {
        w.give_item(&s.item, s.count);
    }
    game.console_command(r#"join_party("fen")"#);
    assert!(until(&mut game, 30, |g| g.world.party.members.iter().any(|c| c.name == "fen")), "Fenwick joins: {}", game.status());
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
    game.world.hero.hp = Some(max);
    let w = &mut game.world;
    for s in ["expeditious-retreat", "false-life"] {
        w.hero.spells.insert(s.into());
        w.party.members[0].sheet.spells.insert(s.into());
    }
    w.party.members[0].sheet.prepared = vec!["expeditious-retreat".into(), "false-life".into()];
    w.hero.prepared = w.party.members[0].sheet.prepared.clone();
    // (A new hero and one who joins may still choose them all; this hero comes out of a save written by hand.)
    w.hero.prepare_swaps = w.party.members[0].sheet.prepare_swaps;
    Room { game, sick, well, bless, bind }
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
    // (By their sides only the hero's say it.)
    let hd = if hero { field(game, "hit_dice").split(':').next().unwrap_or_default().to_string() } else { after(":hd=").unwrap_or_default() };
    let temp = if hero { field(game, "temp_hp") } else { after(":temp=").unwrap_or("0".into()) };
    let resources: Vec<String> = field(game, "resources").split(',').filter_map(|r| r.strip_prefix(&format!("{who}:")).map(str::to_string)).collect();
    let level = game.world.party.levelups.iter().filter(|p| (p.who == "player") == hero).count();
    let w = &game.world;
    let c = w.party.members.iter().find(|c| c.name == "fen").expect("Fenwick is a member");
    let mut bag: Vec<String> = if hero { w.hero.inventory.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect() } else { entry(game, "npcs", "fen:").rsplit('|').next().unwrap_or_default().split(',').map(str::to_string).collect() };
    bag.sort();
    let of = if hero { &w.hero } else { &c.sheet };
    let (lv, xp, rolls, attuned) = if hero { (w.hero.level, w.hero.xp, &w.hero.hp_rolls, &w.hero.attuned) } else { (c.sheet.level.max(1), c.sheet.xp, &c.sheet.hp_rolls, &c.sheet.attuned) };
    vec![
        ("hp", hp),
        ("max", max),
        ("temp", temp),
        ("effects", effects),
        ("coating", coating.split(':').next().unwrap_or_default().to_string()),
        ("diseases", diseases),
        ("slots", if slots.is_empty() { "-".into() } else { slots }),
        ("concentration", conc),
        ("hit dice", hd),
        ("resources", resources.join(",")),
        ("level", lv.to_string()),
        ("xp", xp.to_string()),
        ("hp rolls", format!("{rolls:?}")),
        ("choices waiting", level.to_string()),
        ("attuned", attuned.join(",")),
        ("prepared", format!("{:?}+{}", of.prepared, of.prepare_swaps)),
        ("masteries", format!("{:?}+{}", of.masteries, of.mastery_changes)),
        ("inspiration", of.inspiration.to_string()),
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
    compare_by(sheet, game, after, said, differs);
}

/// [`compare`] of what `of` says of the two.
#[track_caller]
fn compare_by(of: fn(&Game, &str) -> Vec<(&'static str, String)>, game: &Game, after: &str, said: [String; 2], differs: &[(&str, &str, &str)]) {
    let (a, b) = (of(game, "player"), of(game, "fen"));
    eprintln!("[twins] {after}: {said:?} {:?}", a.iter().map(|x| format!("{}={}", x.0, x.1)).collect::<Vec<_>>().join(" "));
    let mut found: Vec<(&str, String, String)> = Vec::new();
    if said[0] != said[1] {
        found.push(("said", said[0].clone(), said[1].clone()));
    }
    // (Of a list only what the other's lacks.)
    let only = |a: &str, b: &str| a.split(',').filter(|e| !b.split(',').any(|o| o == *e)).collect::<Vec<_>>().join(",");
    found.extend(a.iter().zip(&b).filter(|(a, b)| a.1 != b.1).map(|(a, b)| (a.0, only(&a.1, &b.1), only(&b.1, &a.1))));
    let found: Vec<(&str, &str, &str)> = found.iter().map(|f| (f.0, f.1.as_str(), f.2.as_str())).collect();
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
    // (Bag, the right-hand panel, gear: from the clothing down to the row under the figure, along it to the ring.)
    press(g, KeyCode::Tab);
    press(g, KeyCode::Tab);
    for _ in 0..3 {
        press(g, KeyCode::Down);
    }
    for _ in 0..5 {
        press(g, KeyCode::Right);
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
    let Room { mut game, sick, well, .. } = room(&tmp, "", &[]);
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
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
    // (Hurt twice: the last temporary hit points go first; each time the save for Expeditious Retreat, on the same dice.)
    for seed in [12, 13] {
        let said = each(g, seed, venom);
        compare(g, "hurt while concentrating", said, &[]);
    }
    g.walk_alone("party").expect("the party walks");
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
    let said = each(g, 12, |g, _| cast(g, "expeditious-retreat"));
    compare(g, "concentrating before the rest", said, &[]);
    assert!(g.world.hero.concentration.is_some(), "the spell holds: {}", field(g, "concentration"));
    g.console_command("long_rest()");
    frames(g, 200);
    // (The spell ends with the rest, for both; until 0.45 a member's stayed listed.)
    compare(g, "a long rest", Default::default(), &[]);
    assert!(g.world.hero.concentration.is_none() && g.world.hero.hit_dice_spent.is_empty(), "rested: {:?}", g.world.hero);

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
        // (What the test asks the engine for itself, the dice above all, is this game's.)
        let _in = game.put_in_place();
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

/// The rules of a class and of things used, which until 0.45 the hero and a member had apart: prepared spells changed as
/// often as the class allows, Weapon Mastery's choices, Heroic Inspiration, attuning by a script, a mishap's gift,
/// saving throws against conditions, what a class makes immune to, furniture placed and picked up, a chest opened and
/// locked again with its key.
#[test]
fn the_hero_and_a_member_keep_the_same_rules() {
    if !crate::common::start("twins::the_hero_and_a_member_keep_the_same_rules", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("twinrules");
    let Room { mut game, bless, bind, .. } = room_with(&tmp, "", &["cleric"], |m| {
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "locked_chest", 8.0 * 32.0 + 16.0, 8.0 * 32.0 + 31.0));
    });
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    let g = &mut game;
    let lock = g.project.db.props.iter_mut().find(|p| p.id == "locked_chest").and_then(|p| p.lock.as_mut()).expect("its lock");
    (lock.key, lock.relock) = ("bronze_key".into(), true);
    frames(g, 5);
    let both = |g: &mut Game, change: &dyn Fn(&mut rustpg_engine::character::CharacterState)| {
        change(&mut g.world.hero);
        change(&mut g.world.party.members[0].sheet);
        frames(g, 3);
    };
    let script = |g: &mut Game, line: &str| {
        g.console_command(line);
        frames(g, 3);
    };

    // (One long rest a day.)
    let night = |g: &mut Game| {
        g.world.advance_hours(24.0);
        script(g, "long_rest()");
        frames(g, 200);
    };

    // ---- prepared spells: a wizard's all after a long rest, a sorcerer's one at a level
    both(g, &|s| s.prepare_swaps = 0);
    let said = each(g, 1, |g, _| g.prepare_command("unprepare", "false-life"));
    assert_eq!(said[0], "You can change your prepared spells after a long rest");
    compare(g, "no change left", said, &[]);
    night(g);
    let said = each(g, 2, |g, _| g.prepare_command("unprepare", "false-life"));
    assert_eq!(said[0], "ok");
    compare(g, "one taken off after a long rest", said, &[]);
    let class_at = |g: &mut Game, id: &str, level: u32| {
        g.console_command(&format!("set_class(\"player\", \"{id}\", {level}); set_class(\"fen\", \"{id}\", {level})"));
        frames(g, 3);
        // (Their choices are left open.)
        g.world.party.levelups.clear();
        press(g, KeyCode::Escape);
        frames(g, 3);
    };
    let class = |g: &mut Game, id: &str| class_at(g, id, 0);
    class(g, "sorcerer");
    both(g, &|s| s.prepare_swaps = 0);
    night(g);
    let said = each(g, 3, |g, _| g.prepare_command("unprepare", "expeditious-retreat"));
    assert_eq!(said[0], "You can change a prepared spell when you gain a level");
    compare(g, "a sorcerer's after a long rest", said, &[]);

    // ---- Weapon Mastery: a fighter's three kinds, one changed after a long rest
    class(g, "fighter");
    for (n, act) in ["choose dagger", "choose club", "choose quarterstaff", "choose sickle", "drop club"].into_iter().enumerate() {
        let said = each(g, 4, |g, _| g.mastery_command(act));
        compare(g, act, said.clone(), &[]);
        assert_eq!(said[0].starts_with("ok"), n < 3, "{act}: {said:?}");
    }
    night(g);
    let said = each(g, 5, |g, _| g.mastery_command("drop club"));
    assert!(said[0].starts_with("ok"), "{said:?}");
    compare(g, "a kind given up after a long rest", said, &[]);

    // ---- Heroic Inspiration: given by whoever sets the event off, once
    for given in [true, false] {
        let said = each(g, 6, |g, _| {
            let ran = stone(g, bless);
            format!("{ran} {}", g.world.flag("done"))
        });
        assert_eq!(said[0], format!("true {given}"), "a second one is not given");
        compare(g, "Heroic Inspiration", said, &[]);
        assert!(g.world.hero.inspiration);
    }

    // ---- an item for clerics: the class taken second counts
    let attunes = |g: &mut Game| each(g, 6, |g, who| {
        g.console_command(&format!("equip(\"{who}\", \"test-ring\")"));
        frames(g, 3);
        ring(g, who, true);
        String::new()
    });
    let said = attunes(g);
    compare(g, "a fighter and the cleric's ring", said, &[]);
    // (A script's attune() asks the same.)
    let said = each(g, 6, |g, _| format!("{} {}", stone(g, bind), g.world.flag("done")));
    assert_eq!(said[0], "true false");
    compare(g, "the same by a script", said, &[]);
    assert!(g.world.hero.attuned.is_empty(), "not for a fighter");
    both(g, &|s| s.more_classes = vec![HeroClass { class: "cleric".into(), level: 1, ..Default::default() }]);
    let said = each(g, 6, |g, _| format!("{} {}", stone(g, bind), g.world.flag("done")));
    assert_eq!(said[0], "true true");
    compare(g, "a fighter who took a level of cleric", said, &[]);
    assert_eq!(g.world.hero.attuned, ["test-ring"]);

    // ---- conditions: a saving throw with the class's proficiency, what a class makes immune to
    for seed in 1..=8 {
        let said = each(g, seed, |g, who| {
            script(g, &format!("apply_condition(\"{who}\", \"poisoned\", 0, #{{ save: \"con\", dc: 12 }})"));
            String::new()
        });
        compare(g, "a saving throw against a condition", said, &[]);
        script(g, "remove_condition(\"player\", \"poisoned\"); remove_condition(\"fen\", \"poisoned\")");
    }
    class_at(g, "paladin", 10);
    let said = each(g, 6, |g, who| {
        script(g, &format!("apply_condition(\"{who}\", \"frightened\", 0)"));
        String::new()
    });
    compare(g, "a paladin of level 10 is not frightened", said, &[]);
    assert!(g.world.hero.effects.iter().all(|a| a.condition.is_none()), "{:?}", g.world.hero.effects);
    // (Back at level 1 for what follows.)
    class_at(g, "fighter", 1);

    // ---- a wand's mishap: a club for whoever used it
    both(g, &|s| {
        s.more_classes.clear();
        s.equipment = Default::default();
    });
    class(g, "wizard");
    script(g, "give_item_to(\"player\", \"test-wand\", 1); give_item_to(\"fen\", \"test-wand\", 1)");
    let said = [1, 2, 3, 4, 5, 6].into_iter().find_map(|seed| {
        let said = each(g, seed, |g, _| g.item_command("use", "test-wand"));
        compare(g, "the wand", said.clone(), &[]);
        g.world.hero.inventory.count("club").checked_sub(1).map(|_| said)
    });
    assert!(said.is_some(), "a check failed: {:?}", g.world.hero.inventory);

    // ---- furniture in a home, a chest's key
    g.world.maps.homes.insert("twinroom".into());
    script(g, "give_item_to(\"player\", \"furn_chair\", 1); give_item_to(\"fen\", \"furn_chair\", 1)");
    let stand = |g: &mut Game, who: &str, x: i32, y: i32, to: &str| {
        g.console_command(&format!("place(\"{who}\", {x}, {y})"));
        frames(g, 3);
        g.console_command(&format!("face(\"{who}\", \"{to}\")"));
        frames(g, 3);
    };
    let said = each(g, 7, |g, who| {
        stand(g, who, if who == "player" { 3 } else { 12 }, 10, "right");
        g.item_command("use", "furn_chair")
    });
    assert_eq!(said[0], "used");
    compare(g, "a chair placed", said, &[]);
    assert_eq!(g.world.maps.furniture["twinroom"].len(), 2, "{}", field(g, "furniture"));
    let said = each(g, 7, |g, _| {
        press(g, KeyCode::E);
        frames(g, 60);
        // (Use, Pick up, Leave it.)
        press(g, KeyCode::Down);
        press(g, KeyCode::E);
        frames(g, 20);
        g.world.maps.furniture.get("twinroom").map_or(0, Vec::len).to_string()
    });
    assert_eq!(said, ["1", "0"], "each picks its chair up: {}", field(g, "talk"));
    compare(g, "a chair picked up", Default::default(), &[]);
    assert_eq!(g.world.hero.inventory.count("furn_chair"), 1);
    script(g, "give_item_to(\"player\", \"bronze_key\", 1); give_item_to(\"fen\", \"bronze_key\", 1)");
    // (The room's lock is the chest's alone.)
    let chest = |g: &Game| g.world.maps.entities["twinroom"].values().any(|e| e.unlocked);
    let mut seen = Vec::new();
    let said = each(g, 8, |g, who| {
        stand(g, "player", 3, 10, "down");
        stand(g, "fen", 5, 10, "down");
        stand(g, who, 8, 9, "up");
        let mut out = String::new();
        for opens in [true, false] {
            out += &g.item_command("use", "bronze_key");
            frames(g, 10);
            // (Unlocking opens the chest's window; locked again there is none to close: Esc would open the menu.)
            if opens {
                press(g, KeyCode::Escape);
            }
            frames(g, 5);
            seen.push(chest(g));
        }
        out
    });
    assert_eq!(said[0], "usedused");
    compare(g, "a chest opened and locked again", said, &[]);
    assert_eq!(seen, [true, false, true, false], "opened and locked by both");
}

/// What `who` wears, holds and carries, as the status says it: its gear, its bag (sorted; the slots used and how many
/// there are), its load, the charges used of what it carries.
fn things(game: &Game, who: &str) -> Vec<(&'static str, String)> {
    let hero = who == "player";
    let w = &game.world;
    let worn = if hero {
        let s = game.status();
        let at = s.find(" equip=[").expect("equip=") + 8;
        s[at..at + s[at..].find(']').unwrap()].split(", ").map(|e| e.trim_matches('"').to_string()).filter(|e| e != "-").collect::<Vec<_>>()
    } else {
        entry(game, "npcs", "fen:").strip_prefix("fen:").and_then(|e| e.split('|').next()).unwrap_or_default().split(',').filter(|e| !e.is_empty()).map(str::to_string).collect()
    };
    let ammo = |a: &Option<ItemStack>| a.as_ref().map_or("-".to_string(), |s| format!("{}x{}", s.item, s.count));
    let of = if hero { &w.hero } else { &w.party.members[0].sheet };
    let (gear, stacks): (_, Vec<&ItemStack>) = (&of.equipment, of.inventory.slots.iter().flatten().collect());
    // (A stack a line or all of an item in one: counted together.)
    let mut bag = std::collections::BTreeMap::new();
    for s in &stacks {
        *bag.entry(s.item.clone()).or_insert(0) += s.count;
    }
    let spent: Vec<String> = gear.stacks().chain(stacks).filter(|s| s.spent > 0).map(|s| format!("{}:{}", s.item, s.spent)).collect();
    let slots = if hero { field(game, "bag") } else { field(game, "memberbags").trim_start_matches("fen:").split('+').next().unwrap_or_default().to_string() };
    let load = if hero { field(game, "load") } else { field(game, "loads").trim_start_matches("fen:").to_string() };
    vec![("worn", worn.join(",")), ("ammunition", ammo(&gear.ammo)), ("bag", bag.iter().map(|(i, n)| format!("{i}x{n}")).collect::<Vec<_>>().join(",")), ("slots", slots), ("load", load), ("charges used", spent.join(","))]
}

/// A click of `b` at `pos`.
fn click(game: &mut Game, pos: rustpg_engine::gfx::prelude::Vec2, b: rustpg_engine::gfx::prelude::MouseButton) {
    use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// Where `item` lies in the open window's pane `side` ("player", "bag").
fn slot_of(game: &Game, side: &str, item: &str) -> usize {
    if side == "player" {
        return game.world.hero.inventory.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.item == item)).unwrap_or_else(|| panic!("no {item} in the hero's bag"));
    }
    let win = field(game, "compwin");
    let list = win.split('[').nth(1).unwrap_or_default().split(']').next().unwrap_or_default().to_string();
    list.split(',').position(|e| e.rsplit_once('x').is_some_and(|x| x.0 == item)).unwrap_or_else(|| panic!("no {item} in {win}"))
}

/// The bag and the gear: both pick up, put on armor, a weapon, a backpack and ammunition, shoot, drink, unpack a pack,
/// hand something to the other, and carry too much.
#[test]
fn the_hero_and_a_member_carry_and_wear_the_same_things() {
    use rustpg_engine::gfx::prelude::MouseButton;
    if !crate::common::start("twins::the_hero_and_a_member_carry_and_wear_the_same_things", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("twinbags");
    let Room { mut game, .. } = room_with(&tmp, "", &[], |m| {
        for x in [3.0, 5.0] {
            let uid = m.alloc_uid();
            let mut e = EntityInstance::new(uid, EntityKind::Item, "wheat", x * 32.0 + 16.0, 9.0 * 32.0 + 20.0);
            e.count = 4;
            m.entities.push(e);
        }
        for (name, y) in [("Gob", 10.0), ("Gub", 2.0)] {
            let uid = m.alloc_uid();
            let mut e = EntityInstance::new(uid, EntityKind::Character, "goblin", 13.0 * 32.0 + 16.0, y * 32.0 + 31.0);
            (e.name, e.active) = (name.into(), false);
            m.entities.push(e);
        }
    });
    // (What the test asks the engine for itself, the dice above all, is this game's.)
    let _in = game.put_in_place();
    let g = &mut game;
    frames(g, 5);
    let give = |g: &mut Game, item: &str, n: u32| {
        g.console_command(&format!("give_item_to(\"player\", \"{item}\", {n}); give_item_to(\"fen\", \"{item}\", {n})"));
        frames(g, 3);
    };
    let bags = |g: &Game, after: &str, said: [String; 2], differs: &[(&str, &str, &str)]| compare_by(things, g, after, said, differs);
    each(g, 1, |g, who| {
        g.console_command(&format!("equip(\"{who}\", \"dagger\")"));
        frames(g, 3);
        String::new()
    });
    bags(g, "the start", Default::default(), &[]);

    // ---- picked up, put on by using it
    each(g, 1, |g, who| {
        let x = if who == "player" { 3.0 } else { 5.0 };
        let at = g.tile_to_screen(x, 9.0);
        click(g, at, MouseButton::Right);
        frames(g, 60);
        String::new()
    });
    bags(g, "four sheaves of wheat picked up", Default::default(), &[]);
    assert!(things(g, "player")[2].1.contains("wheatx4"), "picked up: {:?}", things(g, "player"));
    for item in ["padded-armor", "small_backpack", "wool_cloak", "quarterstaff", "arrows"] {
        give(g, item, if item == "arrows" { 3 } else { 1 });
        let said = each(g, 2, |g, _| g.item_command("use", item));
        bags(g, &format!("{item} put on"), said, &[]);
    }

    // ---- a pack unpacked, a potion
    give(g, "scholars-pack", 1);
    let said = each(g, 3, |g, _| g.item_command("use", "scholars-pack"));
    bags(g, "a pack unpacked", said, &[]);
    each(g, 4, |g, who| {
        let _ = g.item_command("use", "potion");
        frames(g, 2);
        for _ in 0..4 {
            if field(g, "aim") == format!("heal:{who}") {
                break;
            }
            press(g, KeyCode::Down);
        }
        press(g, KeyCode::Enter);
        frames(g, 30);
        String::new()
    });
    bags(g, "a potion drunk", Default::default(), &[]);

    // ---- more than an ammunition stack, a stack of a kind
    give(g, "arrows", 60);
    let said = each(g, 5, |g, _| g.item_command("use", "arrows"));
    bags(g, "sixty more arrows", said, &[]);
    give(g, "bow", 1);
    let said = each(g, 6, |g, _| g.item_command("use", "bow"));
    bags(g, "a bow for the staff", said, &[]);

    // ---- a full backpack stays on
    let said = each(g, 7, |g, who| {
        for _ in 0..40 {
            let slots = things(g, who)[3].1.clone();
            let (a, b) = slots.split_once('/').unwrap();
            if a.parse::<u32>().unwrap() + 1 >= b.parse().unwrap() {
                break;
            }
            g.console_command(&format!("give_item_to(\"{who}\", \"club\", 1)"));
            frames(g, 2);
        }
        g.console_command(&format!("unequip(\"{who}\", \"back\")"));
        frames(g, 3);
        g.status().contains("Make room first").to_string()
    });
    bags(g, "a full backpack kept on", said, &[]);
    g.console_command("take_item_from(\"player\", \"club\", 40); take_item_from(\"fen\", \"club\", 40)");
    frames(g, 3);
    bags(g, "the clubs gone", Default::default(), &[]);

    // ---- handed to the other, with the charges used of a wand
    g.walk_alone("party").expect("the party walks");
    g.console_command("give_item(\"wand-of-magic-missiles\", 1)");
    frames(g, 2);
    g.console_command("set_item_charges(\"wand-of-magic-missiles\", 3)");
    frames(g, 2);
    let before = things(g, "player");
    g.console_command("open_companion(\"fen\")");
    assert!(until(g, 30, |g| field(g, "compwin").starts_with("fen")), "his window: {}", field(g, "compwin"));
    for (side, item) in [("player", "wand-of-magic-missiles"), ("bag", "wheat"), ("player", "wheat")] {
        let at = g.slot_screen_pos(side, slot_of(g, side, item)).expect("its slot");
        click(g, at, MouseButton::Right);
    }
    press(g, KeyCode::Escape);
    let (hero, fen) = (things(g, "player"), things(g, "fen"));
    assert!(!hero[2].1.contains("wand-of") && fen[2].1.contains("wand-of-magic-missilesx1"), "the wand is Fenwick's: {fen:?}");
    assert!(hero[2].1.contains("wheatx4") && fen[2].1.contains("wheatx4"), "a sheaf each way: {hero:?} {fen:?}");
    // (The charges used go with it, and stay used when the window is opened again and something is moved in it.)
    g.console_command("open_companion(\"fen\")");
    assert!(until(g, 30, |g| field(g, "compwin").starts_with("fen")), "his window again: {}", field(g, "compwin"));
    for side in ["bag", "player"] {
        let at = g.slot_screen_pos(side, slot_of(g, side, "wheat")).expect("its slot");
        click(g, at, MouseButton::Right);
    }
    press(g, KeyCode::Escape);
    let (hero, fen) = (things(g, "player"), things(g, "fen"));
    assert_eq!((before[5].1.as_str(), hero[5].1.as_str(), fen[5].1.as_str()), ("wand-of-magic-missiles:4", "", "wand-of-magic-missiles:4"), "(before, the hero's, Fenwick's)");
    g.console_command("take_item_from(\"fen\", \"wand-of-magic-missiles\", 1)");
    frames(g, 3);
    bags(g, "things handed over", Default::default(), &[]);

    // ---- too much to carry
    give(g, "chest", 4);
    bags(g, "a hundred pounds more", Default::default(), &[]);
    give(g, "chest", 9);
    bags(g, "too much", Default::default(), &[]);
    assert!(things(g, "player")[4].1.contains(':'), "over the capacity: {:?}", things(g, "player"));
    g.console_command("take_item_from(\"player\", \"chest\", 13); take_item_from(\"fen\", \"chest\", 13)");
    frames(g, 3);

    // ---- shots in a fight
    g.console_command("set_active(\"Gob\", true); set_active(\"Gub\", true)");
    frames(g, 3);
    g.console_command("start_combat()");
    assert!(until(g, 600, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    g.turn_command("fast on");
    let mut shot = std::collections::BTreeSet::new();
    for _ in 0..12 {
        assert!(until(g, 6000, |g| g.party_turn()), "a turn the player plays: {}", g.status());
        let who = if field(g, "combat").split(':').nth(1) == Some("fen") { "fen" } else { "player" };
        if shot.insert(who) {
            assert_eq!(g.turn_command(if who == "fen" { "attack Gub strike" } else { "attack Gob strike" }), "ok", "{who} shoots: {}", g.turn_command("log 4"));
            assert!(until(g, 400, |g| g.party_turn()), "the shot lands: {}", g.turn_command("log 4"));
            frames(g, 6);
        }
        if shot.len() == 2 {
            break;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    bags(g, "an arrow shot", Default::default(), &[]);
}
