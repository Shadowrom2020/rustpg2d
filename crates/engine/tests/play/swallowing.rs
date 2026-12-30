//! Being swallowed whole (SRD 5.2.1, the *Swallow* of the giant frog, the purple worm, the kraken…; `StatAction::swallow`,
//! `runtime/turns/swallow.rs`): who is swallowed, what it can do inside and who reaches it there, and the ways out. The blocks are
//! the starter library's own on the goblin `Gob`, whose attacks always hit and hardly hurt; the guard Dagny follows the hero.
//! Also the ghost that is gone while it possesses somebody.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, Size, StatBlock, Swallow};

use crate::chasms::hero_tile;
use crate::common::{example_copy, field, frames, until, Scratch};
use crate::failed_saves::{log, two_dice};
use crate::follow_ups::library;
use crate::multiattack::library_spells;
use crate::slots_and_sight::tile_of;
use crate::spell_pieces::npc_effects;

fn start(name: &str) -> bool {
    crate::common::start(&format!("swallowing::{name}"), 640, 360, 1.0 / 20.0)
}

/// The room: the hero (a wizard of level 11 with `spells`, 1000 hit points, AC 1) at `hero`, Dagny (of size `size`, 1000 hit points) at
/// `dagny`, `Gob` with the whole block of `id` at 12,6: first in the order, its bites always hit for 1, its Swallow always
/// takes; `tweak` changes it. A rat that hardly moves stands apart, so the fight goes on without Gob.
fn room(tmp: &Scratch, id: &str, hero: (i32, i32), dagny: (i32, i32), size: Size, spells: &[&str], tweak: impl Fn(&mut StatBlock)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("gullet", 24, 14);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (24.0 * 32.0, 14.0 * 32.0), grass);
    for (def, name, (x, y)) in [("guard_f", "dagny", dagny), ("goblin", "Gob", (12, 6)), ("giant-rat", "Rat", (9, 11))] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/gullet.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (hero.0 as f32 * 32.0 + 16.0, hero.1 as f32 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"gullet\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut p = Project::load(&root).expect("the example loads");
    p.config.creation.enabled = false;
    library_spells(&mut p);
    let from = library(id);
    for c in p.db.characters.iter_mut() {
        if c.id == "goblin" {
            let mut s = StatBlock { initiative: Some(60), hp: 5000, ac: 1, abilities: Abilities([1; 6]), legendary: Vec::new(), legendary_points: 0, ..from.clone() };
            for a in &mut s.attacks {
                (a.dice, a.bonus) = ("1".into(), 90);
                a.extra.clear();
            }
            s.actions.iter_mut().for_each(|a| a.dc = 99);
            tweak(&mut s);
            c.stats = Some(s);
        } else if c.id == "giant-rat" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.hp, s.speed_ft, s.initiative) = (300, 1, Some(-95));
        } else if c.id == "guard_f" {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            (s.hp, s.ac, s.size, s.initiative) = (1000, 1, size, Some(-90));
        }
    }
    p.db.reindex();
    let mut g = Game::new(p, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut g, 200, |g| field(g, "map") == "gullet" && !g.fading()), "the test room: {}", g.status());
    g.world.hero.class = Some(HeroClass { class: "wizard".into(), ..Default::default() });
    g.world.hero.more_classes.clear();
    g.world.hero.level = 11;
    g.world.person.abilities = Abilities([16, 1, 30, 20, 20, 20]);
    g.world.hero.slots_spent = [0; 9];
    g.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    g.world.hero.prepared = spells.iter().map(|s| s.to_string()).collect();
    g.world.person.own.max_hp = 1000;
    g.world.hero.hp = Some(1000);
    g.console_command(r#"give_item("component-pouch", 1)"#);
    g.console_command(r#"follow("dagny")"#);
    frames(&mut g, 3);
    assert!(field(&g, "companions").contains("dagny:"), "Dagny follows: {}", g.status());
    g.console_command("start_combat()");
    assert!(until(&mut g, 600, |g| field(g, "combat") != "off"), "a fight: {}", g.status());
    g.turn_command("fast on");
    g
}

/// The Swallow of a block.
fn of(s: &mut StatBlock) -> &mut Swallow {
    s.actions.iter_mut().find_map(|a| a.swallow.as_mut()).unwrap()
}

fn whose(g: &Game) -> String {
    field(g, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

/// Whose turn the player plays next is `who`'s: the others' turns are ended.
fn turn_of(g: &mut Game, who: &str) {
    for _ in 0..12 {
        assert!(until(g, 6000, |g| g.party_turn() && field(g, "react") == "-" || field(g, "combat") == "off"), "a turn the player plays: {} {}", g.status(), log(g));
        if whose(g) == who {
            return;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    panic!("no turn of {who}: {} {}", combat(g), log(g));
}

/// The status's `combat=…[…]` whole.
fn combat(g: &Game) -> String {
    let s = g.status();
    let at = s.find("combat=").unwrap();
    s[at..].split(" death_saves=").next().unwrap_or_default().to_string()
}

/// `who`'s entry of the turn order.
fn entry(g: &Game, who: &str) -> String {
    let c = combat(g);
    // (`Gobx`: out of the fight.)
    let name = |e: &str| e.trim_start_matches(['+', '-']).split(['!', '<', '>', '[', ':', '~', '^', '#']).next().is_some_and(|n| n == who || n.strip_suffix('x') == Some(who));
    c.split_once('[').and_then(|x| x.1.split(' ').find(|e| name(e))).unwrap_or_else(|| panic!("{who}: {c}")).to_string()
}

/// `who`'s entry says it is inside Gob.
fn inside(g: &Game, who: &str) -> bool {
    entry(g, who).contains("<Gob:")
}

/// The turns go on until `who` is inside Gob on a turn of `who`'s.
fn eaten(g: &mut Game, who: &str) {
    for _ in 0..8 {
        turn_of(g, who);
        if inside(g, who) {
            return;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    panic!("{who} isn't swallowed: {} {}", combat(g), log(g));
}

fn hero_has(g: &Game, id: &str) -> bool {
    g.world.hero.effects.iter().any(|a| a.condition.is_some_and(|c| c.id() == id))
}

/// Hit points of `who` in the turn order.
fn hp(g: &Game, who: &str) -> i32 {
    let e = entry(g, who);
    e.rsplit_once('/').and_then(|x| x.0.rsplit(':').next()?.parse().ok()).unwrap_or_else(|| panic!("{e}"))
}

/// How many figures are drawn: the poses made for one frame.
fn figures(g: &mut Game) -> u32 {
    let made = |g: &Game| field(g, "models").split('/').next().and_then(|n| n.parse::<u32>().ok()).unwrap();
    crate::common::see_every_frame();
    frames(g, 2);
    let before = made(g);
    frames(g, 1);
    made(g) - before
}

/// It stays where it is, if hungry.
fn slow(s: &mut StatBlock) {
    s.speed_ft = 1;
}

const FAR: (i32, i32) = (2, 2);
const NEAR: (i32, i32) = (11, 6);

#[test]
fn a_giant_frog_swallows_the_small_and_gives_them_up_after_its_next_turn() {
    if !start("a_giant_frog_swallows_the_small_and_gives_them_up_after_its_next_turn") {
        return;
    }
    let tmp = Scratch::new("swallow_frog");
    let mut game = room(&tmp, "giant-frog", (6, 6), NEAR, Size::Small, &[], slow);
    let g = &mut game;
    let before = figures(g);
    for _ in 0..4 {
        turn_of(g, "player");
        if inside(g, "dagny") {
            break;
        }
        g.turn_command("end");
        frames(g, 2);
    }
    assert!(inside(g, "dagny"), "{} {}", combat(g), log(g));
    // The hero comes to stand beside it.
    assert_eq!(g.turn_command("move 11 7"), "ok");
    assert!(until(g, 400, |g| hero_tile(g) == (11, 7)), "{}", field(g, "tile"));
    assert!(log(g).contains("Goblin Archer swallows Dagny"), "{}", log(g));
    let c = combat(g);
    assert!(!c.contains(">dagny"), "the grapple is over: {c}");
    assert!(figures(g) < before, "she isn't drawn: {before} figures, now {}", figures(g));
    assert_eq!(tile_of(g, "dagny"), (12, 6), "she is where it is");
    let (hp0, bites) = (hp(g, "dagny"), log(g).matches("(Bite)").count());
    // Its next turn: no Bite, though the hero stands beside it; its acid once, and she is out, prone, on a free tile beside it.
    g.turn_command("end");
    turn_of(g, "dagny");
    g.turn_command("end");
    turn_of(g, "player");
    let l = log(g);
    assert_eq!(l.matches("(Bite)").count(), bites, "its mouth is full: {l}");
    assert!(!inside(g, "dagny") && l.contains("Dagny is out of Goblin Archer") && l.contains("Dagny: inside Goblin Archer"), "{} {l}", combat(g));
    assert!((2..=8).contains(&(hp0 - hp(g, "dagny"))), "2d4: {hp0} -> {}", hp(g, "dagny"));
    assert!(npc_effects(g).contains("dagny:prone"), "{}", npc_effects(g));
    let (x, y) = tile_of(g, "dagny");
    assert!((x - 12).abs().max((y - 6).abs()) == 1 && (x, y) != (11, 7), "beside it: {x},{y}");
}

#[test]
fn a_giant_toad_keeps_its_catch_and_a_worm_carries_it_along() {
    if !start("a_giant_toad_keeps_its_catch_and_a_worm_carries_it_along") {
        return;
    }
    let tmp = Scratch::new("swallow_toad");
    let mut game = room(&tmp, "giant-toad", FAR, NEAR, Size::Medium, &[], |_| {});
    let g = &mut game;
    eaten(g, "dagny");
    let hp0 = hp(g, "dagny");
    for _ in 0..3 {
        g.turn_command("end");
        frames(g, 2);
        turn_of(g, "dagny");
        assert!(inside(g, "dagny"), "a toad keeps whom it has: {}", log(g));
    }
    assert!(hp(g, "dagny") <= hp0 - 9, "3d6 at the end of each of its turns: {hp0} -> {}", hp(g, "dagny"));
    let l = log(g);
    let at = l.rfind("Goblin Archer swallows Dagny").unwrap();
    assert!(!l[at..].contains("(Bite)"), "no Bite with somebody inside: {l}");
    // The worm comes for the hero with her in it.
    let tmp = Scratch::new("swallow_along");
    let mut game = room(&tmp, "purple-worm", FAR, NEAR, Size::Medium, &[], |_| {});
    let g = &mut game;
    eaten(g, "dagny");
    let (x, y) = tile_of(g, "dagny");
    assert!(x <= 8 && y <= 6, "at the hero's side, where the worm is: {x},{y} {}", log(g));
}

/// `RUSTPG_SWALLOW_SHOT=DIR` keeps the screen under `name`.
fn shot(g: &mut Game, name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_SWALLOW_SHOT") {
        crate::common::see_every_frame();
        frames(g, 40);
        crate::common::picture().export_png(&std::path::Path::new(&dir).join(name).to_string_lossy());
    }
}

/// The tile Gob stands on.
fn gob(g: &Game) -> (i32, i32) {
    crate::spell_pieces::foe_tile(g, "Gob")
}

#[test]
fn a_toad_with_its_mouth_full_goes_on_fighting() {
    if !start("a_toad_with_its_mouth_full_goes_on_fighting") {
        return;
    }
    // With its Bite alone: it goes for the next foe, strikes it unarmed (SRD 5.2.1: anyone can), and neither bites nor swallows.
    let tmp = Scratch::new("swallow_full");
    let mut game = room(&tmp, "giant-toad", FAR, NEAR, Size::Medium, &[], |_| {});
    let g = &mut game;
    eaten(g, "dagny");
    let (mut from, mut nearest) = (gob(g), 99);
    let far = |t: (i32, i32)| (t.0 - 2).abs().max((t.1 - 2).abs());
    assert!(far(from) > 3, "away from the hero: {from:?}");
    for k in 0..3 {
        g.turn_command("end");
        frames(g, 2);
        // (Through the hero's eyes: hers see nothing in there.)
        turn_of(g, "player");
        shot(g, &format!("toad-full-{k}.png"));
        turn_of(g, "dagny");
        let at = gob(g);
        if k == 0 {
            assert!(far(at) < far(from), "it comes for the hero on its next turn: {from:?} -> {at:?} {}", log(g));
        }
        assert_eq!(tile_of(g, "dagny"), at, "with her in it");
        (from, nearest) = (at, nearest.min(far(at)));
    }
    let l = log(g);
    let at = l.rfind("Goblin Archer swallows Dagny").unwrap();
    assert!(nearest <= 2 && !l[at..].contains("(Bite)"), "beside the hero, no Bite: {nearest} {l}");
    let strikes: Vec<&str> = l[at..].split(" | ").filter(|x| x.starts_with("Goblin Archer > ")).collect();
    assert!(!strikes.is_empty() && strikes.iter().all(|x| x.starts_with("Goblin Archer > Alex (Unarmed strike)")), "its unarmed strike at the hero alone: {l}");
    assert!(!l[..at].contains("(Unarmed strike)"), "not while it could bite: {l}");
    assert!(inside(g, "dagny") && !inside(g, "player") && l.matches("Goblin Archer swallows").count() == 1, "{} {l}", combat(g));
    // Afraid, it runs with her in it.
    let was = far(gob(g));
    g.console_command(r#"apply_condition("Gob", "frightened", 600)"#);
    g.turn_command("end");
    frames(g, 2);
    turn_of(g, "dagny");
    assert!(far(gob(g)) > was + 3 && inside(g, "dagny"), "{was} -> {:?} {}", gob(g), log(g));
    // With another attack: it uses that one, on the hero beside it.
    let tmp = Scratch::new("swallow_kick");
    let mut game = room(&tmp, "giant-toad", (13, 9), NEAR, Size::Medium, &[], |s| {
        let kick = rustpg_engine::srd::StatAttack { name: "Kick".into(), on_hit: Vec::new(), ..s.attacks[0].clone() };
        s.attacks.push(kick);
    });
    let g = &mut game;
    eaten(g, "dagny");
    let kicks = |g: &mut Game| log(g).matches("Goblin Archer > Alex (Kick)").count();
    let before = kicks(g);
    g.turn_command("end");
    frames(g, 2);
    turn_of(g, "dagny");
    let l = log(g);
    let at = l.rfind("Goblin Archer swallows Dagny").unwrap();
    assert!(kicks(g) > before && !l[at..].contains("(Bite)") && !l.contains("(Unarmed strike)"), "{l}");
    assert!(inside(g, "dagny") && !inside(g, "player"), "{}", combat(g));
}

#[test]
fn a_full_toads_unarmed_strike_hits_by_its_strength() {
    if !start("a_full_toads_unarmed_strike_hits_by_its_strength") {
        return;
    }
    // Strength 15 and Proficiency Bonus 2: +4 to hit, 1 + 2 bludgeoning damage.
    let tmp = Scratch::new("swallow_strike");
    let toad = |s: &mut StatBlock| s.abilities = library("giant-toad").abilities;
    let mut game = room(&tmp, "giant-toad", (13, 9), NEAR, Size::Medium, &[], toad);
    let g = &mut game;
    eaten(g, "dagny");
    let mut said = Vec::new();
    for _ in 0..6 {
        g.turn_command("end");
        frames(g, 2);
        turn_of(g, "dagny");
        let l = log(g);
        said = l.split(" | ").filter(|x| x.starts_with("Goblin Archer > Alex (Unarmed strike)")).map(str::to_string).collect();
        if said.iter().any(|x| x.ends_with("hit, 3")) {
            break;
        }
    }
    assert!(said.iter().all(|x| x.contains("+4")) && said.iter().any(|x| x.ends_with("hit, 3")), "{said:?} {}", log(g));
    assert!(inside(g, "dagny"), "{}", combat(g));
    // One that can do nothing strikes nobody.
    let before = log(g).matches("(Unarmed strike)").count();
    g.console_command(r#"apply_condition("Gob", "incapacitated", 600)"#);
    g.turn_command("end");
    frames(g, 2);
    turn_of(g, "dagny");
    assert_eq!(log(g).matches("(Unarmed strike)").count(), before, "{}", log(g));
}

#[test]
fn one_inside_fights_the_worm_alone_and_is_thrown_up_when_it_hurts_enough() {
    if !start("one_inside_fights_the_worm_alone_and_is_thrown_up_when_it_hurts_enough") {
        return;
    }
    for dc in [99, -10] {
        let tmp = Scratch::new("swallow_worm");
        let mut game = room(&tmp, "purple-worm", NEAR, FAR, Size::Medium, &["fire-bolt", "magic-missile"], |s| {
            slow(s);
            assert_eq!((of(s).holds, of(s).throws_up_at, of(s).save_dc), (3, 30, 21));
            (of(s).throws_up_at, of(s).save_dc) = (15, dc);
        });
        let g = &mut game;
        eaten(g, "player");
        assert!(hero_has(g, "blinded") && hero_has(g, "restrained") && !hero_has(g, "grappled"), "{}", combat(g));
        // Nowhere to go, nobody else to reach.
        assert_ne!(g.turn_command("move 9 6"), "ok");
        assert_eq!(g.turn_command("attack Rat strike"), "Out of reach: inside a creature");
        assert_eq!(g.turn_command("cast fire-bolt Rat"), "Out of reach: inside a creature");
        let (mut small, mut large) = (0, 0);
        for _ in 0..12 {
            let was = hp(g, "Gob");
            assert_eq!(g.turn_command("cast fire-bolt Gob"), "ok", "{}", log(g));
            frames(g, 4);
            let dealt = was - hp(g, "Gob");
            let shot = log(g).split(" | ").filter(|l| l.starts_with("Alex > Goblin Archer (Fire Bolt)")).last().unwrap_or_default().to_string();
            assert!(two_dice(&shot), "Blinded and Restrained: Disadvantage: {shot}");
            assert!(inside(g, "player"), "not before the turn is over");
            g.turn_command("end");
            assert!(until(g, 400, |g| whose(g) != "player"), "{}", log(g));
            if dealt >= 15 {
                large += 1;
                if dc == 99 {
                    assert!(!inside(g, "player") && log(g).contains("throws up whom it swallowed"), "{dealt}: {}", log(g));
                    assert!(hero_has(g, "prone") && !hero_has(g, "blinded") && !hero_has(g, "restrained"), "{}", log(g));
                    break;
                }
            } else {
                small += 1;
            }
            assert!(inside(g, "player"), "{dealt} damage, DC {dc}: {}", log(g));
            turn_of(g, "player");
        }
        assert!(large > 0 && (dc == 99 || small > 0), "{small} {large}: {}", log(g));
    }
}

#[test]
fn a_dead_worm_lets_everyone_out() {
    if !start("a_dead_worm_lets_everyone_out") {
        return;
    }
    let tmp = Scratch::new("swallow_dead");
    let mut game = room(&tmp, "purple-worm", NEAR, (11, 7), Size::Medium, &["fire-bolt"], |s| {
        slow(s);
        // (One fire bolt, before it thinks of flight.)
        (s.hp, of(s).throws_up_at) = (3, 0);
    });
    let g = &mut game;
    eaten(g, "dagny");
    eaten(g, "player");
    assert!(inside(g, "dagny"), "both of them: {}", combat(g));
    for _ in 0..12 {
        if hp(g, "Gob") == 0 {
            break;
        }
        turn_of(g, "player");
        assert_eq!(g.turn_command("cast fire-bolt Gob"), "ok", "{}", log(g));
        frames(g, 10);
        if inside(g, "player") {
            g.turn_command("end");
            frames(g, 2);
        }
    }
    let l = log(g);
    assert!(!inside(g, "player") && !inside(g, "dagny") && l.contains("Dagny is out of Goblin Archer") && l.contains("Alex is out of Goblin Archer"), "{} {l}", combat(g));
    assert!(hero_has(g, "prone") && npc_effects(g).contains("dagny:prone"), "{}", npc_effects(g));
    let (a, b) = (tile_of(g, "dagny"), hero_tile(g));
    assert!(a != b, "each on a tile of its own: {a:?} {b:?}");
}

#[test]
fn nothing_from_outside_reaches_one_inside() {
    if !start("nothing_from_outside_reaches_one_inside") {
        return;
    }
    let tmp = Scratch::new("swallow_outside");
    let mut game = room(&tmp, "purple-worm", FAR, NEAR, Size::Medium, &["fireball", "haste", "greater-invisibility"], |s| {
        slow(s);
        of(s).damage.clear();
    });
    let g = &mut game;
    eaten(g, "dagny");
    turn_of(g, "player");
    let (d, w) = (hp(g, "dagny"), hp(g, "Gob"));
    assert_eq!(g.turn_command("cast haste dagny"), "Out of reach: inside a creature");
    assert_eq!(g.turn_command("cast fireball Gob"), "ok", "{}", log(g));
    frames(g, 6);
    assert!(hp(g, "Gob") < w, "{}", log(g));
    assert_eq!(hp(g, "dagny"), d, "Total Cover: {}", log(g));
    assert!(!log(g).contains("Dagny: DEX"), "nor does she save: {}", log(g));
}

#[test]
fn whoever_drops_inside_rolls_its_death_saves_there() {
    if !start("whoever_drops_inside_rolls_its_death_saves_there") {
        return;
    }
    let tmp = Scratch::new("swallow_dying");
    let mut game = room(&tmp, "purple-worm", NEAR, FAR, Size::Medium, &[], slow);
    let g = &mut game;
    eaten(g, "player");
    g.world.hero.hp = Some(1);
    g.turn_command("end");
    turn_of(g, "dagny");
    // The acid at the start of the worm's turn.
    g.turn_command("end");
    assert!(until(g, 6000, |g| g.world.hero.hp == Some(0)), "{}", log(g));
    assert!(inside(g, "player") && field(g, "death_saves").contains("player:"), "{} {}", field(g, "death_saves"), log(g));
    // Its next acid, or its own rolls: dead in there within a few rounds, unless a 20 or a third success comes first.
    let saves = |g: &Game| field(g, "death_saves");
    let first = saves(g);
    assert!(until(g, 6000, |g| saves(g) != first || (g.party_turn() && whose(g) == "dagny")), "{}", log(g));
    turn_of(g, "dagny");
    assert_ne!(saves(g), first, "{}", log(g));
}

#[test]
fn a_teleport_gets_out_and_so_does_the_end_of_the_fight() {
    if !start("a_teleport_gets_out_and_so_does_the_end_of_the_fight") {
        return;
    }
    let tmp = Scratch::new("swallow_teleport");
    let mut game = room(&tmp, "purple-worm", NEAR, FAR, Size::Medium, &["dimension-door", "misty-step", "cure-wounds"], slow);
    let g = &mut game;
    eaten(g, "player");
    // A spell on oneself works in there.
    let was = g.world.hero.hp.unwrap();
    assert_eq!(g.turn_command("cast cure-wounds player"), "ok", "{}", log(g));
    frames(g, 4);
    assert!(g.world.hero.hp.unwrap() > was, "{}", log(g));
    g.turn_command("end");
    eaten(g, "player");
    // Blinded in there: Misty Step goes only to "an unoccupied space you can see".
    let spent = g.world.hero.slots_spent;
    assert_eq!(g.turn_command("cast misty-step 9 6"), "You can't see them", "{}", log(g));
    assert!(inside(g, "player") && g.world.hero.slots_spent == spent, "nothing is paid: {}", combat(g));
    g.console_command(r#"remove_condition("player", "blinded")"#);
    frames(g, 2);
    assert_eq!(g.turn_command("cast misty-step 9 6"), "ok", "{}", log(g));
    assert_eq!((inside(g, "player"), hero_tile(g)), (false, (9, 6)), "{}", log(g));
    g.turn_command("end");
    eaten(g, "player");
    assert_eq!(g.turn_command("cast dimension-door 5 10"), "ok", "{}", log(g));
    frames(g, 6);
    assert_eq!((inside(g, "player"), hero_tile(g)), (false, (5, 10)), "{}", log(g));
    assert!(hero_has(g, "prone") && !hero_has(g, "blinded") && !hero_has(g, "restrained"), "{}", log(g));
    let tmp = Scratch::new("swallow_over");
    let mut game = room(&tmp, "purple-worm", NEAR, FAR, Size::Medium, &[], slow);
    let g = &mut game;
    eaten(g, "player");
    g.console_command(r#"set_faction("Gob", "humans"); set_faction("Rat", "humans")"#);
    assert!(until(g, 200, |g| field(g, "combat") == "off"), "{}", g.status());
    assert!(!hero_has(g, "blinded") && !hero_has(g, "restrained") && g.world.hero.effects.iter().all(|a| a.buff.is_none()), "{:?}", g.world.hero.effects);
    assert_ne!(hero_tile(g), (12, 6), "beside it");
}

#[test]
fn a_ghost_is_gone_while_it_possesses_somebody() {
    if !start("a_ghost_is_gone_while_it_possesses_somebody") {
        return;
    }
    let tmp = Scratch::new("swallow_ghost");
    let mut game = room(&tmp, "ghost", NEAR, (11, 8), Size::Medium, &["fire-bolt"], |s| {
        s.actions.retain(|a| a.name == "Possession");
        s.spellcasting = None;
        assert!(s.actions[0].vanishes);
        // (Long enough to look at.)
        s.actions[0].rounds = 3;
    });
    let g = &mut game;
    assert!(until(g, 3000, |g| hero_has(g, "incapacitated")), "{}", log(g));
    turn_of(g, "dagny");
    assert!(log(g).contains("Goblin Archer disappears"), "{}", log(g));
    assert_eq!(g.turn_command("attack Gob strike"), "Out of reach: not in this world", "{} {}", combat(g), log(g));
    for _ in 0..5 {
        if hero_has(g, "incapacitated") {
            g.turn_command("end");
            frames(g, 2);
            turn_of(g, "dagny");
        }
    }
    let l = log(g);
    assert!(l.contains("Goblin Archer is back"), "{:?} {} {l}", g.world.hero.effects, npc_effects(g));
}
