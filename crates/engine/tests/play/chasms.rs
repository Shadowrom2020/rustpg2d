//! Chasms (0.43, part 2: the rules), on a scratch copy of the example in a test room of grass with
//! four chasms across it, west to east: a shallow one (10 ft, two tiles wide), a deadly one (seven
//! tiles wide, too wide for any jump), and beyond it one with a water floor (20 ft). Giant rats
//! (not hostile and standing still here, so no fight starts; hit points enough for every fall) are pushed toward the
//! edges: the catch-the-edge save against a DC nobody misses leaves one Prone on the rim, against
//! one nobody makes it falls (falling damage by the depth, 1d6 for 10 ft, at the bottom), the
//! deadly chasm takes one without a corpse, and one at the bottom climbs out by itself outside a
//! fight (it climbs). The hero (Strength 30) falls in, stays at the bottom through a save and its loading,
//! climbs out to the rim it fell from; a click on the far side of the narrow chasm offers the
//! jump (`chasm_menu=`), which lands across; one over the wide chasm says "Too far to jump.";
//! flying (*Fly*), the hero walks across it. After the load the climb is offered again (beside the hero),
//! *Stay* holds and E offers it again; a lava floor burns at the landing and every round after.
//! On a rim tile the chasm's outline reaches into, a bystander and a rat stand at the rim's height;
//! the bystander (no combatant) is never pushed or dropped in.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::*;
use rustpg_engine::ground::ChasmFloor;
use rustpg_engine::map::{Map, Respawn, Zone, ZoneKind};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// A click of `button` at screen point `pos`, then the pointer resting there.
fn click(game: &mut Game, pos: Vec2, button: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![button], down: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// `chasm=`'s last event (`last=…`).
fn last(game: &Game) -> String {
    let s = game.status();
    let at = s.find(" chasm=").expect("chasm=");
    s[at..].split(" last=").nth(1).unwrap_or_default().split(' ').next().unwrap_or_default().to_string()
}

/// The hero's tile from `tile=(X,Y)`.
fn hero_tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let v: Vec<i32> = t.trim_matches(|c| c == '(' || c == ')').split(',').map(|n| n.parse().unwrap()).collect();
    (v[0], v[1])
}

/// The room: 30 x 12 tiles of grass, the shallow chasm on columns 8 and 9, the deadly one on 14
/// to 20, the water one on 24 and 25 (each the whole height); giant rats A at (7, 3), B at (13, 3);
/// the hero at (4, 8).
fn room(tmp: &Scratch) -> Game {
    room_with(tmp, &[])
}

/// [`room`] with more characters (name, definition, tile): each on a rim tile west of the shallow
/// chasm that the chasm's outline reaches into (its lower right quarter and a bit: under half the
/// tile, so the tile is ground, but the cell under the feet is the chasm's).
fn room_with(tmp: &Scratch, extra: &[(&str, &str, i32, i32)]) -> Game {
    room_made(tmp, extra, (4, 8), |_| {})
}

/// [`room_with`] with the hero on tile `start` and the map changed by `tweak` before it is saved.
fn room_made(tmp: &Scratch, extra: &[(&str, &str, i32, i32)], start: (i32, i32), tweak: impl FnOnce(&mut Map)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(7);
    let mut project = Project::load(&root).expect("the example loads");
    let grass = project.db.materials.iter().find(|m| m.id == "grass").expect("grass").clone();
    for (id, depth, floor, deadly) in [("t_shallow", 64.0, ChasmFloor::Dark, false), ("t_deadly", 640.0, ChasmFloor::Dark, true), ("t_water", 128.0, ChasmFloor::Water, false), ("t_lava", 200.0, ChasmFloor::Lava, false)] {
        project.db.materials.push(rustpg_engine::ground::MaterialDef { id: id.into(), name: id.into(), depth, floor, deadly, ..grass.clone() });
    }
    let mut m = Map::new("chasmroom", 30, 12);
    let g = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (30.0 * 32.0, 12.0 * 32.0), g);
    for (id, x0, w) in [("t_shallow", 8.0, 2.0), ("t_deadly", 14.0, 7.0), ("t_water", 24.0, 2.0), ("t_lava", 28.0, 1.0)] {
        let v = m.material_value(id).unwrap();
        m.ground.paint_rect((x0 * 32.0, 0.0), ((x0 + w) * 32.0, 12.0 * 32.0), v);
    }
    let shallow = m.material_value("t_shallow").unwrap();
    for &(_, _, x, y) in extra {
        m.ground.paint_rect(((x as f32 + 0.25) * 32.0, (y as f32 + 0.5) * 32.0), ((x + 1) as f32 * 32.0, (y + 1) as f32 * 32.0), shallow);
    }
    for (name, def, x, y) in [("A", "giant-rat", 7, 3), ("B", "giant-rat", 13, 3)].into_iter().chain(extra.iter().copied()) {
        let uid = m.alloc_uid();
        let mut rat = EntityInstance::new(uid, EntityKind::Character, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        rat.name = name.into();
        m.entities.push(rat);
    }
    tweak(&mut m);
    rustpg_engine::map::io::save(&m, &root.join("maps/chasmroom.map")).unwrap();
    project.config.creation.enabled = false;
    let player = project.config.player.clone();
    let hero = project.db.characters.iter_mut().find(|c| c.id == player).expect("the player character");
    hero.stats = Some(StatBlock { abilities: Abilities([30, 14, 14, 8, 12, 10]), hp: 1000, ac: 10, speed_ft: 30, ..Default::default() });
    let rat = project.db.characters.iter_mut().find(|c| c.id == "giant-rat").expect("the giant rat");
    rat.hostile = false;
    rat.behavior = rustpg_engine::defs::Behavior::Static;
    rat.stats.as_mut().expect("the rat's stat block").hp = 5000;
    let mut game = Game::new(project, StartOptions { map: Some("chasmroom".into()), pos: Some(vec2(start.0 as f32 * 32.0 + 16.0, start.1 as f32 * 32.0 + 16.0)), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "chasmroom"), "the test room: {}", game.status());
    frames(&mut game, 30);
    game.world.hero_own.max_hp = 1000;
    game.world.player_hp = Some(1000);
    assert_eq!(game.chasm_command("at 8 3"), "64/Dark/false/12 chasm=- last=-");
    assert_eq!(game.chasm_command("at 7 3"), "- chasm=- last=-");
    game
}

#[test]
fn falls_saves_climbing_and_jumps() {
    if !crate::common::start("chasms::falls_saves_climbing_and_jumps", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("chasms");
    let mut game = room(&tmp);

    // Pushed toward the shallow chasm against DC 0: the save is made, A lies Prone on the rim.
    let said = game.chasm_command("push A 1 0 1 dc 0");
    eprintln!("[chasms] {said}");
    assert!(said.starts_with("moved 0 chasm=- last=caught:"), "{said}");
    assert!(last(&game).ends_with(":dc0"), "{}", last(&game));
    // Against DC 40: it falls, 10 ft: 1d6 bludgeoning, and lies at the bottom below its rim.
    let said = game.chasm_command("push A 1 0 1 dc 40");
    eprintln!("[chasms] {said}");
    assert!(said.contains("@8,3<7,3"), "A at the bottom below (7, 3): {said}");
    let dmg: i32 = last(&game).rsplit(':').next().unwrap().parse().unwrap();
    assert!(last(&game).contains(":10ft:") && (1..=6).contains(&dmg), "1d6 for 10 ft: {}", last(&game));
    // Outside a fight it tries to climb out every six seconds: a giant rat has a climbing speed
    // (SRD 5.2.1), so it needs no roll (`dc0`).
    assert!(until(&mut game, 20 * 60, |g| last(g).starts_with("climbed:")), "A climbs out: {}", field(&game, "chasm"));
    assert_eq!(last(&game).rsplit(':').next(), Some("dc0"));
    assert_eq!(field(&game, "chasm"), "-");

    // The deadly chasm: B is lost, no corpse.
    let said = game.chasm_command("push B 1 0 1 dc 40");
    eprintln!("[chasms] {said}");
    assert!(last(&game).starts_with("lost:"), "{said}");
    frames(&mut game, 5);
    assert_eq!(field(&game, "corpses"), "-", "no corpse of B");

    // The hero into the water chasm: 20 ft, 2d6 (halved by a DC 15 Athletics check).
    let said = game.chasm_command("fall player 24 8");
    eprintln!("[chasms] {said}");
    assert!(said.contains("player@24,8<4,8") && last(&game).contains(":20ft:"), "{said}");
    let dmg: i32 = last(&game).rsplit(':').next().unwrap().parse().unwrap();
    assert!((0..=12).contains(&dmg), "{}", last(&game));
    assert_eq!(game.world.player_hp, Some(1000 - dmg));
    // Out of a fight the hero is offered the climb at once; stays down through a save and its loading.
    assert_eq!(field(&game, "chasm_menu"), "climb:dc10>climb", "20 ft: DC 10");
    game.save_game("chasm").expect("saved");
    // (The file is written beside the game.)
    for _ in 0..100 {
        frames(&mut game, 1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    game.chasm_command("climb");
    assert_eq!(field(&game, "chasm"), "-", "climbed out: {}", last(&game));
    game.load_game("chasm").expect("loaded");
    // (The map is read on a thread: up to 30 s of real time.)
    let began = std::time::Instant::now();
    while (game.fading() || field(&game, "map") != "chasmroom") && began.elapsed().as_secs() < 30 {
        frames(&mut game, 1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(field(&game, "map"), "chasmroom", "the save is back: {}", game.status());
    frames(&mut game, 10);
    assert_eq!(field(&game, "chasm"), "player@24,8<4,8", "at the bottom after loading");
    // The climb is offered again after the load, beside the hero (not over it).
    assert!(until(&mut game, 60, |g| field(g, "chasm_menu") == "climb:dc10>climb"), "offered after loading: {}", field(&game, "chasm_menu"));
    let stay = game.chasm_choice_pos("stay").expect("the stay row");
    let hero = game.tile_to_screen(24.0, 8.0);
    assert!((stay.x - hero.x).abs() > 40.0 || (stay.y - hero.y).abs() > 40.0, "the menu beside the hero: {stay} {hero}");
    // *Stay* holds: not offered again by itself; E at the bottom offers it again.
    click(&mut game, stay, MouseButton::Left);
    frames(&mut game, 20);
    assert_eq!(field(&game, "chasm_menu"), "-", "stayed");
    rustpg_engine::runtime::input::inject(&[KeyCode::E], &[KeyCode::E]);
    frames(&mut game, 1);
    rustpg_engine::runtime::input::inject(&[], &[]);
    frames(&mut game, 2);
    assert_eq!(field(&game, "chasm_menu"), "climb:dc10>climb", "E offers the climb again");
    let stay = game.chasm_choice_pos("stay").expect("the stay row");
    click(&mut game, stay, MouseButton::Left);
    // Strength 30: the climb (DC 10) succeeds; the hero stands on the rim again.
    let said = game.chasm_command("climb");
    eprintln!("[chasms] {said}");
    assert!(said.starts_with("climbed chasm=- last=climbed:player:dc10"), "{said}");
    assert_eq!(hero_tile(&game), (4, 8));

    // Into the lava (31 ft): the fall, then the lava burns at the landing and again every six seconds
    // outside a fight while the hero stays down there (*Stay*: the world runs on).
    let said = game.chasm_command("fall player 28 8");
    eprintln!("[chasms] {said}");
    assert!(last(&game).starts_with("lava:player:"), "burnt at the landing: {said}");
    assert!(until(&mut game, 20, |g| field(g, "chasm_menu") == "climb:dc15>climb"), "31 ft: DC 15: {}", field(&game, "chasm_menu"));
    let stay = game.chasm_choice_pos("stay").expect("the stay row");
    click(&mut game, stay, MouseButton::Left);
    let hp = game.world.player_hp.unwrap();
    assert!(until(&mut game, 20 * 8, |g| g.world.player_hp.unwrap() < hp), "burnt again within a round: {} {}", hp, last(&game));
    assert!(last(&game).starts_with("lava:player:"), "{}", last(&game));
    assert_eq!(field(&game, "chasm_menu"), "-", "*Stay* holds while the lava burns");
    // (Strength 30 against DC 15: a 1-4 on the die slips.)
    assert!((0..20).any(|_| game.chasm_command("climb").starts_with("climbed")), "out of the lava: {}", last(&game));
    assert_eq!(hero_tile(&game), (4, 8));
    game.world.player_hp = Some(1000);

    // A click across the narrow chasm offers the jump (10 ft; 30 with the run-up); it lands across.
    frames(&mut game, 30);
    let p = game.tile_to_screen(11.0, 8.0);
    click(&mut game, p, MouseButton::Right);
    assert_eq!(field(&game, "chasm_menu"), "jump:10ft@10,8>jump");
    let p = game.chasm_choice_pos("jump").expect("the jump row");
    click(&mut game, p, MouseButton::Left);
    assert!(until(&mut game, 400, |g| hero_tile(g) == (11, 8)), "across: {} {}", field(&game, "tile"), last(&game));
    assert!(last(&game).starts_with("jump:player:"), "{}", last(&game));

    // The deadly chasm is 35 ft: too far, nothing offered (the far side up the screen, clear of the minimap).
    frames(&mut game, 30);
    let p = game.tile_to_screen(21.0, 3.0);
    click(&mut game, p, MouseButton::Right);
    assert_eq!(field(&game, "chasm_menu"), "-");
    assert!(game.status().contains("Too far to jump."), "{}", field(&game, "toasts"));
    frames(&mut game, 20);
    assert_eq!(hero_tile(&game), (11, 8), "the hero stays");

    // Flying, the hero crosses it on foot.
    game.console_command(r#"cast_spell("fly", "player", true)"#);
    frames(&mut game, 10);
    let p = game.tile_to_screen(21.0, 3.0);
    click(&mut game, p, MouseButton::Right);
    assert!(until(&mut game, 600, |g| hero_tile(g) == (21, 3)), "flown across: {} {}", field(&game, "tile"), field(&game, "effects"));
    assert_eq!(field(&game, "chasm"), "-", "still up");
}

/// A bystander (the example's priest: no combatant, no hit points) and a giant rat, each on a rim
/// tile the shallow chasm's outline reaches into: both are drawn at the rim's height and neither
/// falls. The bystander is never pushed or dropped in (`chasm push` / `chasm fall` say why), so no
/// fall hurts or kills it and the hero gains no experience by it.
#[test]
fn bystanders_and_the_rim() {
    if !crate::common::start("chasms::bystanders_and_the_rim", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("chasms-rim");
    let mut game = room_with(&tmp, &[("P", "priest", 7, 6), ("C", "giant-rat", 7, 10)]);
    // (The rim tiles are ground: under half their cells are the chasm's.)
    assert_eq!(game.chasm_command("at 7 6"), "- chasm=- last=-");
    assert_eq!(game.chasm_command("at 7 10"), "- chasm=- last=-");
    frames(&mut game, 20);
    for who in ["P", "C"] {
        assert_eq!(game.chasm_command(&format!("lift {who}")), "lift 0.0 chasm=- last=-", "{who} stands at the rim's height");
    }
    let xp = field(&game, "xp");
    // Pushed toward the chasm, dropped into it: a bystander is neither.
    for line in ["push P 1 0 1 dc 40", "fall P 8 6"] {
        let said = game.chasm_command(line);
        eprintln!("[chasms] {line}: {said}");
        assert_eq!(said, "P is a bystander chasm=- last=-", "{line}");
    }
    frames(&mut game, 40);
    assert_eq!(field(&game, "chasm"), "-", "nobody fell");
    assert_eq!(game.chasm_command("lift P"), "lift 0.0 chasm=- last=-");
    assert_eq!(field(&game, "corpses"), "-", "nobody died");
    assert_eq!(field(&game, "xp"), xp, "no experience");
    // The rat is no bystander: pushed over the edge against DC 40 it falls (10 ft) and is drawn down there.
    let said = game.chasm_command("push C 1 0 1 dc 40");
    eprintln!("[chasms] {said}");
    assert!(said.contains("C@8,10<7,10"), "{said}");
    assert_eq!(game.chasm_command("lift C").split(' ').take(2).collect::<Vec<_>>(), ["lift", "-64.0"]);
}

/// A bridge over a chasm without any collision paint (the starter library's long plank bridge, a
/// prop walked on: `PropDef::walk_on`, an arch): a ravine of the shallow chasm three rows deep
/// (rows 5 to 7) from column 10 to the deadly chasm, the bridge over columns 10 to 12 from row 4 to
/// row 8 (a row of bank at each end). Its tiles are no chasm (`chasm at`); a right-click on the far
/// bank walks the hero over it and back (no jump offered, nobody falls, `deck=` above the ground on
/// the way); a rat pushed along it stays on it, pushed off its side it falls.
#[test]
fn a_bridge_carries_walkers_over_a_chasm() {
    if !crate::common::start("chasms::a_bridge_carries_walkers_over_a_chasm", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("chasms-bridge");
    let mut game = room_made(&tmp, &[], (11, 2), |m| {
        let v = m.material_value("t_shallow").unwrap();
        m.ground.paint_rect((10.0 * 32.0, 5.0 * 32.0), (14.0 * 32.0, 8.0 * 32.0), v);
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Prop, "bridge_span_long", 11.5 * 32.0, 9.0 * 32.0));
        let uid = m.alloc_uid();
        let mut rat = EntityInstance::new(uid, EntityKind::Character, "giant-rat", 10.0 * 32.0 + 16.0, 3.0 * 32.0 + 31.0);
        rat.name = "R".into();
        m.entities.push(rat);
    });
    // (No paint: every tile of the map is Auto.)
    for (x, y) in [(10, 5), (11, 6), (12, 7)] {
        assert_eq!(game.chasm_command(&format!("at {x} {y}")), "- chasm=- last=-", "({x}, {y}) is bridged");
    }
    assert!(game.chasm_command("at 13 6").starts_with("64/Dark/"), "beside the bridge the chasm goes on");
    // Over to the south bank and back, by right-clicks: walked, never jumped, nobody falls.
    for (to, by) in [((11, 10), (11, 6)), ((11, 2), (11, 6))] {
        frames(&mut game, 10);
        let p = game.tile_to_screen(to.0 as f32, to.1 as f32);
        click(&mut game, p, MouseButton::Right);
        assert_eq!(field(&game, "chasm_menu"), "-", "no jump offered on the way to {to:?}");
        let (high, over) = (std::cell::Cell::new(0.0f32), std::cell::Cell::new(false));
        let arrived = until(&mut game, 600, |g| {
            high.set(high.get().max(field(g, "deck").split('/').next().and_then(|h| h.parse().ok()).unwrap_or(0.0)));
            over.set(over.get() || hero_tile(g) == by);
            assert_eq!(field(g, "chasm"), "-", "nobody falls: {}", last(g));
            hero_tile(g) == to && g.order_debug() == "none"
        });
        let (high, over) = (high.get(), over.get());
        assert!(arrived && over, "over the bridge to {to:?}: at {} ({})", field(&game, "tile"), last(&game));
        assert!(high > 4.0, "up on the arch on the way to {to:?}: {high}");
    }
    // Pushed along the bridge (south, three tiles): onto it and along it, no fall.
    let said = game.chasm_command("push R 0 1 3 dc 40");
    eprintln!("[chasms] {said}");
    assert!(said.starts_with("moved 3 chasm=-"), "{said}");
    // Pushed off its west side into the chasm at column 9: it falls.
    let said = game.chasm_command("push R -1 0 1 dc 40");
    eprintln!("[chasms] {said}");
    assert!(said.contains("R@9,6<10,6"), "{said}");
}

/// A spawner's zone over the shallow chasm (columns 8 and 9) and a column of grass beside it
/// (10): its characters appear only on the grass, none in the chasm (no one falls, all six are
/// there).
#[test]
fn spawns_keep_out_of_chasms() {
    if !crate::common::start("chasms::spawns_keep_out_of_chasms", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("chasms-spawns");
    let mut game = room_made(&tmp, &[], (4, 8), |m| {
        let uid = m.alloc_uid();
        let kind = ZoneKind::Spawner { character: "giant-rat".into(), count: 6, respawn: Respawn::OnEnter };
        m.zones.push(Zone { uid, name: "pit".into(), x: 8, y: 0, w: 3, h: 12, kind, triggers: vec![], loot: None, shape: Default::default() });
    });
    frames(&mut game, 40);
    assert!(game.spawner_status().starts_with("pit 6/6"), "all six spawned: {}", game.spawner_status());
    assert_eq!(field(&game, "chasm"), "-", "nobody in the chasm: {}", last(&game));
    assert_eq!(last(&game), "-", "nobody fell");
}
