//! Poisons, magical contagions, curses and traps by the SRD 5.2.1 (part 8), played in a test room
//! of grass on a scratch copy of the example: an injury poison applied as the turn's Bonus Action
//! and delivered by the next hit; Cackle Fever, Sewer Plague and Sight Rot from catching to their
//! end (saves after long rests, at dawn, ended by magic) and Cackle Fever's immunity; a cursed
//! item's curse binding its attunement until Remove Curse; traps by the hero's level, the darts'
//! three resets, and a fall without damage that leaves the hero standing.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::conditions::{self, Condition};
use rustpg_engine::srd::traps::TrapSpec;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The starter library's definitions file `name` (`defs/NAME.ron`) read as a list of `T`.
fn library<T: serde::de::DeserializeOwned>(name: &str) -> Vec<T> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/starter_library/defs/{name}.ron"));
    ron::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{name}.ron: {e}"))
}

/// A test room of grass (16 x 12) with `zones`, a giant rat named A at 4,6 when `rat` (armour class
/// 1, 5000 hit points); the hero at 3,6, a fighter of level 1 (Strength 30) with 1000 hit points;
/// the starter library's contagions, the cursed Berserker Axe, Remove Curse and Lesser Restoration
/// added to the example's.
fn room(tmp: &Scratch, rat: bool, zones: Vec<(&str, u32, u32, TrapSpec)>) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut m = Map::new("hazardroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    if rat {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "giant-rat", 4.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
        e.name = "A".into();
        m.entities.push(e);
    }
    for (name, x, y, trap) in zones {
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: name.into(), x, y, w: 1, h: 1, kind: ZoneKind::Trap { trap }, triggers: vec![], loot: None, shape: ZoneShape::Rectangle });
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/hazardroom.map")).unwrap();
    // (The axe's icon, from the library with it.)
    let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library");
    for icon in ["items/berserker-axe.png", "spells/remove-curse.png", "spells/greater-restoration.png", "spells/lesser-restoration.png"] {
        if !root.join("icons").join(icon).exists() {
            std::fs::copy(lib.join("icons").join(icon), root.join("icons").join(icon)).unwrap();
        }
    }
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.db.diseases = library("diseases");
    let items: Vec<rustpg_engine::defs::ItemDef> = library("items");
    project.db.items.extend(items.into_iter().filter(|i| i.id == "berserker-axe"));
    let spells: Vec<rustpg_engine::skills::SpellDef> = library("spells");
    project.db.spells.retain(|s| s.id != "lesser-restoration" && s.id != "greater-restoration");
    project.db.spells.extend(spells.into_iter().filter(|s| ["remove-curse", "lesser-restoration", "greater-restoration"].contains(&s.id.as_str())));
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.class = Some(HeroClass { class: "fighter".into(), subclass: "champion".into(), ..Default::default() });
    hero.level = 1;
    hero.stats = Some(StatBlock { abilities: Abilities([30, 14, 14, 8, 12, 10]), hp: 1000, ac: 10, speed_ft: 30, ..Default::default() });
    if let Some(s) = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").and_then(|c| c.stats.as_mut()) {
        s.hp = 5000;
        s.ac = 1;
    }
    let mut game = Game::new(project, StartOptions { map: Some("hazardroom".into()), pos: Some(vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "hazardroom"), "the test room: {}", field(&game, "map"));
    frames(&mut game, 30);
    for _ in 0..10 {
        if field(&game, "levelup") == "-" {
            break;
        }
        game.levelup_command("");
        frames(&mut game, 3);
    }
    game.world.person.own.max_hp = 1000;
    game.world.hero.hp = Some(1000);
    game
}

/// Whose turn it is, from `combat=` (`R:WHO:…`).
fn whose(game: &Game) -> String {
    field(game, "combat").split(':').nth(1).unwrap_or_default().to_string()
}

/// The hero's Constitution score (the saves against contagions: 1 fails them mostly, 30 never).
fn con(game: &mut Game, score: i32) {
    let mut a = game.world.person.abilities;
    a.0[2] = score;
    game.world.person.abilities = a;
    frames(game, 2);
}

/// A left click on tile (x, y), and the walk there done.
fn walk_to(game: &mut Game, x: i32, y: i32) {
    let pos = game.tile_to_screen(x as f32, y as f32);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    let there = format!("({x},{y})");
    assert!(until(game, 600, |g| field(g, "tile") == there && g.order_debug() == "none"), "the hero walks to {there}: at {} order={}", field(game, "tile"), game.order_debug());
    frames(game, 10);
}

/// The status's `traps=[…]` whole (its entries are separated by spaces).
fn traps(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" traps=[").map(|i| i + " traps=[".len()).unwrap_or(status.len());
    status[at..].split(']').next().unwrap_or_default().to_string()
}

#[test]
fn an_injury_poison_is_a_bonus_action_and_poisons_the_next_hit() {
    if !crate::common::start("hazards::an_injury_poison_is_a_bonus_action_and_poisons_the_next_hit", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hazards-poison");
    let mut game = room(&tmp, true, vec![]);
    game.console_command("give dagger");
    game.console_command("give poison-basic-vial");
    game.console_command("give poison-basic-vial");
    assert!(until(&mut game, 300, |g| g.world.item_count("poison-basic-vial") == 2 && g.world.item_count("dagger") == 1), "{}", field(&game, "inv"));
    assert_eq!(game.item_command("equip", "dagger"), "ok");
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    // (The rat's turns played by its AI until the hero's comes.)
    for _ in 0..3000 {
        if whose(&game) == "player" && game.turn_command("specs") != "not the player's turn" {
            break;
        }
        frames(&mut game, 1);
    }
    assert_eq!(whose(&game), "player", "the hero's turn");
    frames(&mut game, 5);

    // The vial: the turn's Bonus Action, said in the fight's log; a second one that turn is refused.
    assert_eq!(game.turn_command("use poison-basic-vial"), "ok");
    frames(&mut game, 3);
    let log = game.turn_command("log 5");
    assert!(log.contains("Basic Poison (Bonus action)"), "the log: {log}");
    assert_eq!(field(&game, "coating"), "poison-basic-vial>dagger:60s");
    game.turn_command("use poison-basic-vial");
    frames(&mut game, 3);
    assert_eq!(game.world.item_count("poison-basic-vial"), 1, "no second Bonus Action: the vial stays");

    // The attack in the same turn: the hit delivers the dose (Basic Poison: no save, 1d4).
    assert_eq!(game.turn_command("attack A"), "ok");
    for _ in 0..400 {
        if game.turn_command("log 6").contains(": Basic Poison, ") {
            break;
        }
        frames(&mut game, 1);
    }
    let log = game.turn_command("log 6");
    assert!(log.contains(": Basic Poison, "), "the poison on the hit: {log}");
    assert_eq!(field(&game, "coating"), "-", "the dose is spent");

    // `defeat_enemies()` on the hero's turn: the fight ends at once, as when the last foe falls to a hit.
    for _ in 0..400 {
        if whose(&game) == "player" && game.turn_command("specs") != "not the player's turn" {
            break;
        }
        frames(&mut game, 1);
    }
    assert_eq!(whose(&game), "player", "the hero's turn: {}", field(&game, "combat"));
    game.console_command("defeat_enemies()");
    // (The console hands the action to the runner: it runs on the next frame. The fight ends on that
    // frame, not when the turn ends or the *Defeat* triggers the defeats queue have run.)
    assert!(until(&mut game, 10, |g| field(g, "enemies") == "0"), "the foes defeated: {}", field(&game, "enemies"));
    assert_eq!(field(&game, "combat"), "off", "the fight is over at once");
}

#[test]
fn contagions_run_their_course_and_end() {
    if !crate::common::start("hazards::contagions_run_their_course_and_end", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hazards-contagions");
    let mut game = room(&tmp, false, vec![]);
    // Cackle Fever: caught by a failed DC 13 save (Constitution 1), its effects after 1d4 days.
    con(&mut game, 1);
    for _ in 0..60 {
        if field(&game, "diseases").starts_with("cackle_fever:onset@") {
            break;
        }
        game.console_command(r#"infect("cackle_fever")"#);
        frames(&mut game, 3);
    }
    let onset: f64 = field(&game, "diseases").trim_start_matches("cackle_fever:onset@").parse().expect("Cackle Fever incubates");
    assert!((24.0..=96.0).contains(&onset), "1d4 days: {onset} hours");
    assert!(!game.hud_badges().iter().any(|b| b == "CTG"), "no badge while it incubates: {:?}", game.hud_badges());
    game.world.advance_hours(onset as f32 + 0.5);
    assert!(until(&mut game, 60, |g| field(g, "diseases") == "cackle_fever:sick:13/0/-0"), "sick: {}", field(&game, "diseases"));
    assert_eq!(conditions::exhaustion(&game.world.hero.effects), 1, "the fever's Exhaustion level");
    // (The HUD shows it as a badge beside the conditions' once it shows.)
    assert!(game.hud_badges().iter().any(|b| b == "CTG"), "the contagion's badge: {:?}", game.hud_badges());
    // Fought off: three successful saves after long rests (Constitution 30), then immune for a year.
    con(&mut game, 30);
    for n in 1..=2 {
        // (A long rest at most once in 24 hours, SRD 5.2.1.)
        game.world.advance_hours(16.0);
        game.console_command("long_rest()");
        let want = format!("cackle_fever:sick:13/{n}/-0");
        assert!(until(&mut game, 400, |g| field(g, "diseases") == want), "after rest {n}: {}", field(&game, "diseases"));
        assert_eq!(conditions::exhaustion(&game.world.hero.effects), 1, "rests don't take the fever's exhaustion");
    }
    game.world.advance_hours(16.0);
    game.console_command("long_rest()");
    assert!(until(&mut game, 400, |g| field(g, "diseases") == "-"), "three successes end it: {}", field(&game, "diseases"));
    assert!(game.world.hero.immune_until.contains_key("cackle_fever"), "immune afterwards");
    assert!(!game.hud_badges().iter().any(|b| b == "CTG"), "its badge goes with it: {:?}", game.hud_badges());
    con(&mut game, 1);
    for _ in 0..10 {
        game.console_command(r#"infect("cackle_fever")"#);
        frames(&mut game, 3);
    }
    assert_eq!(field(&game, "diseases"), "-", "not caught again within the year");
    game.world.advance_hours(16.0);
    game.console_command("long_rest()");
    assert!(until(&mut game, 400, |g| conditions::exhaustion(&g.world.hero.effects) == 0), "the exhaustion goes with a rest once it ended");

    // Sewer Plague: its saves come daily at dawn; a success takes its exhaustion level and ends it.
    for _ in 0..60 {
        if field(&game, "diseases").starts_with("sewer_plague:onset@") {
            break;
        }
        game.console_command(r#"infect("sewer_plague")"#);
        frames(&mut game, 3);
    }
    let onset: f64 = field(&game, "diseases").trim_start_matches("sewer_plague:onset@").parse().expect("Sewer Plague incubates");
    game.world.advance_hours(onset as f32 + 0.5);
    assert!(until(&mut game, 60, |g| field(g, "diseases") == "sewer_plague:sick:11/0/-0"), "sick: {}", field(&game, "diseases"));
    assert_eq!(conditions::exhaustion(&game.world.hero.effects), 1);
    con(&mut game, 30);
    game.world.advance_hours(24.0);
    assert!(until(&mut game, 60, |g| field(g, "diseases") == "-"), "the save at dawn ends it: {}", field(&game, "diseases"));
    assert_eq!(conditions::exhaustion(&game.world.hero.effects), 0, "its level taken by the success");

    // Sight Rot: blinded at once until magic that ends blindness ends the contagion.
    con(&mut game, 1);
    for _ in 0..60 {
        if field(&game, "diseases").starts_with("sight_rot:sick") {
            break;
        }
        game.console_command(r#"infect("sight_rot")"#);
        frames(&mut game, 3);
    }
    assert_eq!(field(&game, "diseases"), "sight_rot:sick:15/0/-0");
    assert!(conditions::has(&game.world.hero.effects, Condition::Blinded), "blinded");
    con(&mut game, 30);
    game.world.advance_hours(16.0);
    game.console_command("long_rest()");
    frames(&mut game, 60);
    assert_eq!(field(&game, "diseases"), "sight_rot:sick:15/0/-0", "no saves end it");
    assert_eq!(game.cast_out_of_fight("lesser-restoration", None, true), Ok(()));
    assert!(until(&mut game, 60, |g| field(g, "diseases") == "-"), "Lesser Restoration ends it: {}", field(&game, "diseases"));
    assert!(!conditions::has(&game.world.hero.effects, Condition::Blinded), "and the blindness");
}

#[test]
fn remove_curse_ends_a_curse_and_a_cursed_attunement() {
    if !crate::common::start("hazards::remove_curse_ends_a_curse_and_a_cursed_attunement", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hazards-curses");
    let mut game = room(&tmp, false, vec![]);
    game.console_command("give berserker-axe");
    assert!(until(&mut game, 300, |g| g.world.item_count("berserker-axe") == 1), "{}", field(&game, "inv"));
    // Attuning to the cursed axe curses the hero, and the curse holds the attunement.
    assert_eq!(game.item_command("attune", "berserker-axe"), "ok");
    frames(&mut game, 3);
    assert_eq!(field(&game, "curses"), "berserker-axe");
    // (The sheet names the curse; the HUD's badge stays short.)
    assert!(game.sheet_conditions().iter().any(|c| c == "Cursed: Berserker Axe"), "the sheet's conditions: {:?}", game.sheet_conditions());
    assert!(game.hud_badges().iter().any(|b| b == "CUR"), "the HUD's badge: {:?}", game.hud_badges());
    assert_eq!(game.item_command("unattune", "berserker-axe"), "not attuned", "a curse binds the hero to it");
    assert_eq!(field(&game, "attuned"), "berserker-axe");
    // Remove Curse ends the curse and the attunement with it.
    assert_eq!(game.cast_out_of_fight("remove-curse", None, true), Ok(()));
    frames(&mut game, 5);
    assert_eq!(field(&game, "curses"), "-");
    assert_eq!(field(&game, "attuned"), "-");
    // A script's curse, a script's attunement; Greater Restoration ends every curse too.
    game.console_command(r#"curse("player", "hexed")"#);
    game.console_command(r#"attune("berserker-axe")"#);
    frames(&mut game, 5);
    assert_eq!(field(&game, "curses"), "hexed,berserker-axe");
    game.console_command(r#"end_attunement("berserker-axe")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "attuned"), "berserker-axe", "a script can't end it either");
    assert_eq!(game.cast_out_of_fight("greater-restoration", None, true), Ok(()));
    frames(&mut game, 5);
    assert_eq!((field(&game, "curses"), field(&game, "attuned")), ("-".to_string(), "-".to_string()));
    // remove_curse() as a script.
    game.console_command(r#"curse("player", "hexed")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "curses"), "hexed");
    game.console_command(r#"remove_curse("player")"#);
    frames(&mut game, 3);
    assert_eq!(field(&game, "curses"), "-");
}

#[test]
fn traps_follow_the_heros_level_and_a_harmless_fall_leaves_the_hero_standing() {
    if !crate::common::start("hazards::traps_follow_the_heros_level_and_a_harmless_fall_leaves_the_hero_standing", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("hazards-traps");
    let hide = |mut t: TrapSpec| {
        t.detect_dc = 40;
        t
    };
    let step = TrapSpec { fall_ft: 5, detect_dc: 40, ..Default::default() };
    let pit = hide(TrapSpec::preset("hidden_pit").unwrap());
    let darts = hide(TrapSpec::preset("poison_darts").unwrap());
    let mut game = room(&tmp, false, vec![("step", 5, 6, step), ("pit", 8, 3, pit), ("darts", 11, 9, darts)]);
    game.world.hero.level = 5;
    frames(&mut game, 2);
    // A 5 ft drop: no damage, so no prone (SRD 5.2.1, *Falling*).
    walk_to(&mut game, 5, 6);
    assert_eq!(field(&game, "fall"), "5ft:0");
    assert!(!conditions::has(&game.world.hero.effects, Condition::Prone), "a harmless fall leaves the hero standing");
    // The hidden pit at level 5: 30 ft (its table), 3d6 and prone.
    walk_to(&mut game, 8, 4);
    let pos = game.tile_to_screen(8.0, 3.0);
    inject_mouse(Some(MouseInject { pos, pressed: vec![MouseButton::Left], down: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![MouseButton::Left], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    // (Prone for a moment on landing: looked at as the fall happens.)
    assert!(until(&mut game, 300, |g| field(g, "fall") != "5ft:0"), "the pit: {}", field(&game, "fall"));
    assert!(conditions::has(&game.world.hero.effects, Condition::Prone), "prone after a fall that hurt");
    let fall = field(&game, "fall");
    let dmg: i32 = fall.strip_prefix("30ft:").and_then(|d| d.parse().ok()).unwrap_or_else(|| panic!("a 30 ft fall at level 5: {fall}"));
    assert!((3..=18).contains(&dmg), "3d6: {dmg}");
    frames(&mut game, 60);
    // The darts: they spring three times in all (reset at the next turn while fewer), the fourth
    // step finds them spent.
    walk_to(&mut game, 10, 9);
    for n in 1..=3 {
        let before = game.world.hero.hp.unwrap_or(0);
        walk_to(&mut game, 11, 9);
        let hurt = before - game.world.hero.hp.unwrap_or(0);
        eprintln!("[hazards] darts {n}: -{hurt} ({})", traps(&game));
        walk_to(&mut game, 10, 9);
        let want = if n < 3 { "found" } else { "sprung" };
        assert!(traps(&game).contains(&format!("darts:{want}@")), "after {n}: {}", traps(&game));
    }
    let before = game.world.hero.hp;
    walk_to(&mut game, 11, 9);
    assert_eq!(game.world.hero.hp, before, "spent after three times");
}
