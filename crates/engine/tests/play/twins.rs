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
    room_with(tmp, race, ring_for, |_| {})
}

/// [`room`] with what `more` puts on its map.
fn room_with(tmp: &Scratch, race: &str, ring_for: &[&str], more: impl FnOnce(&mut Map)) -> Room {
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
    more(&mut m);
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
    w.hero.equipment = Default::default();
    let limits = w.hero.inventory.limits();
    w.hero.inventory = Default::default();
    w.hero.inventory.set_limits(limits);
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
    let mut bag: Vec<String> = if hero { w.hero.inventory.slots.iter().flatten().map(|s| format!("{}x{}", s.item, s.count)).collect() } else { entry(game, "npcs", "fen:").rsplit('|').next().unwrap_or_default().split(',').map(str::to_string).collect() };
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
    let (gear, stacks): (&rustpg_engine::state::Equipment, Vec<&ItemStack>) = if hero { (&w.hero.equipment, w.hero.inventory.slots.iter().flatten().collect()) } else {
        let n = w.npc_items.values().flat_map(|m| m.values()).next().expect("Fenwick's things");
        (&n.equipment, n.inventory.iter().collect())
    };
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
        // (Differs: a member can't put ammunition on by using it.)
        let differs: &[_] = if item == "arrows" { &[("said", "used", "refused: Nothing happens"), ("worn", "arrows", ""), ("ammunition", "arrowsx3", "-"), ("bag", "", "arrowsx3"), ("slots", "6/30", "7/30")] } else { &[] };
        bags(g, &format!("{item} put on"), said, differs);
    }

    // ---- a pack unpacked, a potion
    give(g, "scholars-pack", 1);
    let said = each(g, 3, |g, _| g.item_command("use", "scholars-pack"));
    bags(g, "a pack unpacked", said, &[("worn", "arrows", ""), ("ammunition", "arrowsx3", "-"), ("bag", "", "arrowsx3"), ("slots", "13/30", "14/30")]);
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
    bags(g, "a potion drunk", Default::default(), &[("worn", "arrows", ""), ("ammunition", "arrowsx3", "-"), ("bag", "", "arrowsx3"), ("slots", "13/30", "14/30")]);

    // ---- more than an ammunition stack, a stack of a kind
    give(g, "arrows", 60);
    let said = each(g, 5, |g, _| g.item_command("use", "arrows"));
    bags(g, "sixty more arrows", said, &[("said", "used", "refused: Nothing happens"), ("worn", "arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13", "arrowsx63")]);
    give(g, "bow", 1);
    let said = each(g, 6, |g, _| g.item_command("use", "bow"));
    bags(g, "a bow for the staff", said, &[("worn", "arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13", "arrowsx63")]);

    // ---- a full backpack stays on (differs: a script takes a member's off, its bag then holds more than it has slots)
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
    bags(g, "a full backpack kept on", said, &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx63,small_backpackx2"), ("slots", "29/30", "30/24")]);
    g.console_command("take_item_from(\"player\", \"club\", 40); take_item_from(\"fen\", \"club\", 40)");
    frames(g, 3);
    bags(g, "the clubs gone", Default::default(), &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx63,small_backpackx2"), ("slots", "16/30", "17/24")]);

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
    // (The charges used go with it.)
    assert_eq!((before[5].1.as_str(), hero[5].1.as_str(), fen[5].1.as_str()), ("wand-of-magic-missiles:4", "", "wand-of-magic-missiles:4"), "(before, the hero's, Fenwick's)");
    g.console_command("take_item_from(\"fen\", \"wand-of-magic-missiles\", 1)");
    frames(g, 3);
    bags(g, "things handed over", Default::default(), &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx63,small_backpackx2"), ("slots", "16/30", "17/24")]);

    // ---- too much to carry
    give(g, "chest", 4);
    bags(g, "a hundred pounds more", Default::default(), &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx63,small_backpackx2"), ("slots", "17/30", "18/24")]);
    give(g, "chest", 9);
    bags(g, "too much", Default::default(), &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx50", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx63,small_backpackx2"), ("slots", "18/30", "19/24")]);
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
    bags(g, "an arrow shot", Default::default(), &[("worn", "small_backpack,arrows", ""), ("ammunition", "arrowsx49", "-"), ("bag", "arrowsx13,small_backpackx1", "arrowsx62,small_backpackx2"), ("slots", "16/30", "17/24")]);
}
