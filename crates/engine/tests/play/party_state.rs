//! A party member's own state is the hero's kind (0.44, `runtime/member_state.rs`): on a scratch copy of the example in
//! a test room, the hero and Fenwick (the example's gnome wizard, level 1: one d6 hit die, CON +2) joined. A hurt member
//! doesn't heal by waiting; in the short rest's window he spends his own hit die, a long rest brings his hit points and
//! the die back. His conditions (poisoned, exhaustion), temporary hit points and his weapon's poison stay with him through
//! a map change and through saving and loading, and the poison's minutes still run out. With food and water counting he
//! gets hungry and thirsty on his own, and eats and drinks from his own bag, not the hero's.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{field, frames, until, Scratch};

/// The test room `stateroom`: the hero at 3,6, a fighter of level 1, and Fenwick (`party_wizard`, with two rations and a
/// waterskin in his bag) joined beside him. The clock stands still; `food` turns the survival rule *Food and water* on.
fn room(tmp: &Scratch, food: bool) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("stateroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_wizard", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "fen".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/stateroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, flags: [], vars: {{}}, entities: {{}}, fired: [], current_map: \"stateroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    project.config.rules.food_water = food;
    project.config.rules.forced_march = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard") {
        c.triggers.clear();
        c.inventory = vec![ItemStack::new("rations-1-day", 2), ItemStack::new("waterskin", 1), ItemStack::new("poison-basic-vial", 1), ItemStack::new("dagger", 1)];
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "stateroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 1;
    game.world.hero_own.max_hp = 30;
    game.world.hero.hp = Some(30);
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
    game
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

/// Fenwick's saved record.
fn fen(game: &Game) -> &rustpg_engine::state::Companion {
    game.world.companions.iter().find(|c| c.name == "fen").expect("Fenwick is a member")
}

/// Fenwick's entry of `companions=` (`fen:HP/MAX…@X,Y`).
fn fen_said(game: &Game) -> String {
    let c = field(game, "companions");
    c.split('"').find(|s| s.starts_with("fen:")).unwrap_or_default().to_string()
}

fn fen_hp(game: &Game) -> i32 {
    fen_said(game).strip_prefix("fen:").and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).unwrap_or(-1)
}

/// Fenwick's conditions as `npc_effects=` says them.
fn fen_effects(game: &Game) -> String {
    let s = game.status();
    let at = s.find(" npc_effects=[").expect("npc_effects=");
    let list = &s[at + 14..];
    let list = &list[..list.find(']').unwrap_or(list.len())];
    list.split("\", \"").map(|e| e.trim_matches('"')).find(|e| e.starts_with("fen:")).unwrap_or_default().to_string()
}

/// The toasts shown now (`toasts=…`, to the end of the status).
fn toasts(game: &Game) -> String {
    let s = game.status();
    s[s.find(" toasts=").unwrap_or(0)..].to_string()
}

/// A hurt member stays hurt while it waits; in the short rest's window it spends its own hit die (its row, the hero's
/// dice untouched), and a long rest gives it full hit points and the die back.
#[test]
fn a_member_heals_by_its_hit_dice_and_rests_only() {
    if !crate::common::start("party_state::a_member_heals_by_its_hit_dice_and_rests_only", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_state_rest");
    let mut game = room(&tmp, false);
    assert!(fen_said(&game).contains(":hd=1/1"), "one d6 for his level: {}", fen_said(&game));
    game.console_command(r#"heal_character("fen", -5)"#);
    frames(&mut game, 3);
    let hurt = fen_hp(&game);
    assert!(hurt > 0 && hurt < 8, "Fenwick is hurt: {}", fen_said(&game));
    // Twenty seconds without an enemy near: no hit point comes back by itself.
    frames(&mut game, 400);
    assert_eq!(fen_hp(&game), hurt, "no hit points by waiting: {}", fen_said(&game));

    // The window: the hero's row first, Fenwick's below it; Enter on his spends his die (1d6+2).
    game.console_command("short_rest()");
    assert!(until(&mut game, 10, |g| field(g, "rest").starts_with("short:")), "the window opens: {}", field(&game, "rest"));
    assert!(field(&game, "rest").ends_with(">player"), "the hero's row first: {}", field(&game, "rest"));
    press(&mut game, KeyCode::Down);
    assert!(field(&game, "rest").ends_with(">fen"), "Fenwick's row below: {}", field(&game, "rest"));
    let hero_dice = field(&game, "hit_dice");
    press(&mut game, KeyCode::Enter);
    assert!(fen_said(&game).contains(":hd=0/1"), "his die is spent: {}", fen_said(&game));
    assert!(fen_hp(&game) >= (hurt + 3).min(8), "it healed him by 1d6+2: {} from {hurt}", fen_said(&game));
    assert!(game.world.rolls.last().is_some_and(|r| r.label.starts_with("Fen")), "his roll is in the log: {:?}", game.world.rolls.last().map(|r| r.label.clone()));
    assert_eq!(field(&game, "hit_dice"), hero_dice, "the hero's dice stay");
    // (None left: another Enter spends nothing.)
    let now = fen_hp(&game);
    press(&mut game, KeyCode::Enter);
    assert_eq!(fen_hp(&game), now, "no die left");
    press(&mut game, KeyCode::Escape);
    assert!(until(&mut game, 10, |g| field(g, "rest").starts_with("closed")), "the rest ends: {}", field(&game, "rest"));
    assert!(fen_said(&game).contains(":hd=0/1"), "still spent after the short rest: {}", fen_said(&game));

    // A long rest: full hit points, the die back.
    game.console_command(r#"heal_character("fen", -2)"#);
    frames(&mut game, 3);
    game.console_command("long_rest()");
    assert!(until(&mut game, 600, |g| fen_said(g).contains(":hd=1/1") && fen_hp(g) == 8 && !g.fading()), "after a long rest: {}", fen_said(&game));
    assert!(fen(&game).sheet.hit_dice_spent.is_empty(), "the record says so too: {:?}", fen(&game).sheet.hit_dice_spent);
}

/// Poisoned for half a minute, with two levels of exhaustion, five temporary hit points and a coated weapon, Fenwick
/// keeps it all through a map change and through saving and loading; the poison's half minute still runs out, a long rest
/// takes a level of exhaustion and the temporary hit points.
#[test]
fn a_members_conditions_and_temporary_hit_points_are_kept() {
    if !crate::common::start("party_state::a_members_conditions_and_temporary_hit_points_are_kept", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_state_kept");
    let mut game = room(&tmp, false);
    game.console_command(r#"apply_condition("fen", "poisoned", 30)"#);
    game.console_command(r#"apply_condition("fen", "exhaustion", 0, #{ level: 2 })"#);
    frames(&mut game, 3);
    let k = game.world.companions.iter().position(|c| c.name == "fen").expect("Fenwick");
    game.world.companions[k].sheet.temp_hp = 5;
    // (A dagger of his own bag in his hand, coated with his own vial, walked alone.)
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(&mut game, 3);
    assert_eq!(game.item_command("use", "dagger"), "used");
    frames(&mut game, 3);
    assert_eq!(game.item_command("use", "poison-basic-vial"), "used");
    frames(&mut game, 3);
    game.walk_alone("party").expect("the party walks");
    frames(&mut game, 3);
    let effects = fen_effects(&game);
    assert!(effects.contains("poisoned") && effects.contains("exhaustion"), "poisoned and exhausted: {effects}");
    assert!(fen_said(&game).contains(":temp=5"), "five temporary hit points: {}", fen_said(&game));
    let coated = field(&game, "membercoating");
    assert!(coated.starts_with("fen:poison-basic-vial"), "his weapon is coated: {coated}");

    // Into the village and back: all of it still his.
    game.console_command("teleport village start");
    assert!(until(&mut game, 400, |g| field(g, "map") == "village" && !g.fading() && !fen_said(g).is_empty()), "in the village: {}", field(&game, "map"));
    frames(&mut game, 5);
    let effects = fen_effects(&game);
    assert!(effects.contains("poisoned") && effects.contains("exhaustion"), "kept through the map change: {effects}");
    assert!(fen_said(&game).contains(":temp=5"), "the temporary hit points too: {}", fen_said(&game));
    assert!(field(&game, "membercoating").starts_with("fen:poison-basic-vial"), "and the poison: {}", field(&game, "membercoating"));

    // Saved and loaded.
    game.save_game("kept").expect("saved");
    game.load_game("kept").expect("the save loads");
    assert!(until(&mut game, 400, |g| field(g, "map") == "village" && !g.fading() && !fen_said(g).is_empty()), "loaded: {}", game.status());
    frames(&mut game, 5);
    let effects = fen_effects(&game);
    assert!(effects.contains("poisoned") && effects.contains("exhaustion"), "kept through saving and loading: {effects}");
    assert!(fen_said(&game).contains(":temp=5"), "the temporary hit points too: {}", fen_said(&game));
    assert!(field(&game, "membercoating").starts_with("fen:poison-basic-vial"), "and the poison: {}", field(&game, "membercoating"));

    // The poison's half minute runs out (it ran on before the map change too).
    assert!(until(&mut game, 700, |g| !fen_effects(g).contains("poisoned")), "the poisoning ends: {}", fen_effects(&game));
    assert!(fen_effects(&game).contains("exhaustion"), "the exhaustion stays: {}", fen_effects(&game));

    // A long rest: one level of exhaustion less, the temporary hit points gone.
    assert!(fen_effects(&game).contains("exhaustion2"), "two levels before the rest: {}", fen_effects(&game));
    game.console_command("long_rest()");
    assert!(until(&mut game, 600, |g| !fen_said(g).contains(":temp=") && fen_effects(g).contains("exhaustion1") && !g.fading()), "after a long rest: {} {}", fen_said(&game), fen_effects(&game));
}

/// A member's hit points are its record's alone (0.45): hurt, and lying at 0, it stays so through a map change and through
/// saving and loading, also when its classes give it more than its definition's stat block says (until 0.45 the
/// difference was healed each time a map was entered: one lying at 0 stood up).
#[test]
fn a_hurt_member_is_not_healed_by_a_map_change() {
    if !crate::common::start("party_state::a_hurt_member_is_not_healed_by_a_map_change", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_state_hurt");
    let mut game = room(&tmp, false);
    let first = fen_said(&game);
    game.console_command(r#"give_xp(900, "fen")"#);
    frames(&mut game, 5);
    // (His choices wait for another day.)
    game.world.levelups.clear();
    press(&mut game, KeyCode::Escape);
    let max = |g: &Game| fen_said(g).split(['/', ':', '@']).nth(2).and_then(|n| n.parse::<i32>().ok()).unwrap_or(-1);
    assert!(max(&game) > 14, "three levels' hit points: {first}, then {}", fen_said(&game));
    game.world.companions[0].sheet.hp = Some(5);
    frames(&mut game, 2);
    let full = max(&game);
    game.console_command("teleport village start");
    assert!(until(&mut game, 400, |g| field(g, "map") == "village" && !g.fading() && !fen_said(g).is_empty()), "in the village: {}", game.status());
    frames(&mut game, 5);
    assert_eq!((fen_hp(&game), max(&game)), (5, full), "after the map change: {}", fen_said(&game));
    for (hp, down) in [(5, false), (0, true)] {
        game.world.companions[0].sheet.hp = Some(hp);
        if down {
            game.world.companions[0].down = Some([176.0, 223.0]);
        }
        frames(&mut game, 2);
        game.save_game("hurt").expect("saved");
        game.load_game("hurt").expect("the save loads");
        frames(&mut game, 5);
        assert!(until(&mut game, 400, |g| !g.fading() && !fen_said(g).is_empty()), "loaded: {}", game.status());
        assert_eq!((fen_hp(&game), max(&game), fen_said(&game).contains(":down")), (hp, full, down), "after loading: {}", fen_said(&game));
        assert_eq!(fen(&game).sheet.hp, Some(hp), "in the record");
    }
}

/// Who joins the party brings the conditions it is in along: they stand on the character itself while it is no member, in
/// its record alone while it is one (0.45). Who leaves on its own map is made anew there, without them.
#[test]
fn conditions_come_along_with_who_joins() {
    if !crate::common::start("party_state::conditions_come_along_with_who_joins", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_state_leaves");
    let mut game = room(&tmp, false);
    game.console_command(r#"apply_condition("fen", "poisoned", 600)"#);
    assert!(until(&mut game, 60, |g| fen_effects(g).contains("poisoned")), "poisoned as a member: {}", game.status());
    game.console_command(r#"leave_party("fen")"#);
    assert!(until(&mut game, 60, |g| g.world.companions.is_empty()), "he left: {}", game.status());
    assert_eq!(fen_effects(&game), "", "made anew: {}", game.status());
    game.console_command(r#"apply_condition("fen", "poisoned", 600)"#);
    assert!(until(&mut game, 60, |g| fen_effects(g).contains("poisoned")), "poisoned as no member: {}", game.status());
    game.console_command(r#"join_party("fen")"#);
    assert!(until(&mut game, 60, |g| !g.world.companions.is_empty()), "he is back: {}", game.status());
    assert!(fen_effects(&game).contains("poisoned"), "still poisoned after joining: {}", field(&game, "effects"));
    assert_eq!(fen(&game).sheet.effects.len(), 1, "once, in his record: {:?}", fen(&game).sheet.effects);
}

/// With food and water counting, Fenwick's day ends on its own: without eating and drinking he goes hungry and thirsty
/// (a level of exhaustion), eats a ration from his own bag (the hero's stays) and the sheet shows his.
#[test]
fn a_member_eats_and_drinks_from_its_own_bag() {
    if !crate::common::start("party_state::a_member_eats_and_drinks_from_its_own_bag", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_state_food");
    let mut game = room(&tmp, true);
    game.world.give_item("rations-1-day", 1);
    frames(&mut game, 3);
    // (The day he joined counts as eaten.)
    assert!(fen(&game).sheet.survival.day.is_some() && fen(&game).sheet.survival.food >= 1.0, "his day started fed: {:?}", fen(&game).sheet.survival);
    // That day ends: fed. The next one passes without food or water.
    game.world.advance_hours(24.0);
    frames(&mut game, 3);
    assert!(fen_effects(&game).is_empty() || !fen_effects(&game).contains("exhaustion"), "the joining day was fed: {}", fen_effects(&game));
    game.world.advance_hours(24.0);
    assert!(until(&mut game, 10, |g| toasts(g).to_lowercase().contains("fen goes hungry")), "he goes hungry: {}", toasts(&game));
    assert!(toasts(&game).contains("is parched"), "and thirsty: {}", toasts(&game));
    assert!(fen_effects(&game).contains("exhaustion"), "thirst brings exhaustion: {}", fen_effects(&game));
    assert_eq!(fen(&game).sheet.survival.unfed, 1.0, "a day unfed: {:?}", fen(&game).sheet.survival);

    // Walked alone he eats a ration and drinks his waterskin: his own bag, his own day.
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(&mut game, 3);
    assert_eq!(game.item_command("use", "rations-1-day"), "used");
    frames(&mut game, 5);
    assert_eq!(game.item_command("use", "waterskin"), "used");
    frames(&mut game, 5);
    let s = fen(&game).sheet.survival.clone();
    assert!(s.food >= 1.0 && s.water >= 0.5, "he ate and drank: {s:?}");
    assert_eq!(game.world.hero.survival.food, 0.0, "the hero ate nothing: {:?}", game.world.hero.survival);
    assert_eq!(game.world.item_count("rations-1-day"), 1, "the hero's ration stays");
    let bag = field(&game, "npcs");
    assert!(bag.contains("waterskin_empty"), "the empty waterskin is in his bag: {bag}");
    assert!(field(&game, "membersurvival").contains("fen:food:1.00"), "status: {}", game.status());
}
