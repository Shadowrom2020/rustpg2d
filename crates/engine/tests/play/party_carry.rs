//! Each party member's own inventory (0.44): a member's bag and gear count for its own load against its own carrying
//! capacity (STR × 15 by its size), not the hero's; an item goes from member to member by script (`take_item_from`,
//! `give_item_to`, read back with `item_count(item, who)`, `carried_weight(who)`, `carrying_capacity(who)`) and in the
//! member window, whose right-hand panel shows another member's bag after a click on its name; a member over its
//! capacity drags its load (5 ft: it falls behind) while the hero walks on; saved and loaded.

use rustpg_engine::defs::ItemDef;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::Abilities;

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero at 3,6 (STR 10: 150 lb) and Kit, Lin and Max beside them (the definition `guard_f` without a
/// class: a stat block of STR 10, Medium, so 150 lb each, and nothing carried); the item `anvil` weighs 100 lb.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("carryroom", 20, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (20.0 * 32.0, 12.0 * 32.0), grass);
    for (name, x, y) in [("kit", 4, 7), ("lin", 4, 5), ("max", 2, 7)] {
        let uid = m.alloc_uid();
        let mut e = EntityInstance::new(uid, EntityKind::Character, "guard_f", x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
        e.name = name.into();
        m.entities.push(e);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/carryroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 4, place: (map: \"carryroom\", pos: ({hx:.1}, {hy:.1}), facing: Right), clock: (day: 1, hour: 12.0))");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = None;
        c.triggers.clear();
        c.equipment = Default::default();
        c.inventory.clear();
        let mut b = c.stats.clone().unwrap_or_else(rustpg_engine::srd::commoner);
        b.abilities = Abilities([10, 10, 10, 10, 10, 10]);
        b.size = rustpg_engine::srd::Size::Medium;
        c.stats = Some(b);
    }
    project.db.items.push(ItemDef { name: "Anvil".into(), weight: 100.0, max_stack: 5, ..ItemDef::fresh("anvil") });
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "carryroom" && !g.fading()), "the test room: {}", game.status());
    game.world.person.abilities = Abilities([10, 10, 10, 10, 10, 10]);
    game.world.person.ability_base = None;
    for name in ["kit", "lin", "max"] {
        game.console_command(&format!(r#"join_party("{name}")"#));
        assert!(until(&mut game, 30, |g| g.world.party.members.iter().any(|c| c.name == name)), "{name} joins: {}", game.status());
    }
    frames(&mut game, 4);
    game
}

/// A member's part of `loads=`: `30/150` or `300/150:dragging`.
fn load(game: &Game, name: &str) -> String {
    let all = field(game, "loads");
    all.split(',').find_map(|p| p.strip_prefix(&format!("{name}:"))).unwrap_or_else(|| panic!("no {name} in loads={all}")).to_string()
}

/// `compwin=` without Kit's alignment (`kit:N[…]`).
fn compwin(game: &Game) -> String {
    field(game, "compwin").replacen("kit:N[", "kit[", 1)
}

fn var(game: &Game, name: &str) -> i64 {
    game.world.story.vars.get(name).copied().unwrap_or(-99)
}

/// What scripts read about a member: (anvils carried, pounds, capacity).
fn read(game: &mut Game, who: &str) -> (i64, i64, i64) {
    game.console_command(&format!(r#"set_var("n", item_count("anvil", "{who}")); set_var("lb", carried_weight("{who}").to_int()); set_var("cap", carrying_capacity("{who}").to_int())"#));
    frames(game, 2);
    (var(game, "n"), var(game, "lb"), var(game, "cap"))
}

fn click(game: &mut Game, pos: Vec2) {
    press(game, pos, MouseButton::Left);
}

fn press(game: &mut Game, pos: Vec2, b: MouseButton) {
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// A member's tile from `companions=` (`"kit:9/9@5,6"`).
fn tile(game: &Game, name: &str) -> (i32, i32) {
    let all = game.status();
    let status = all.split(" companions=").nth(1).and_then(|c| c.split(" party=").next()).unwrap_or_default();
    let part = status.split(&format!("\"{name}:")).nth(1).and_then(|r| r.split('"').next()).unwrap_or_else(|| panic!("{name} in companions: {status}"));
    let at = part.rsplit('@').next().unwrap();
    let (x, y) = at.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

fn hero_tile(game: &Game) -> (i32, i32) {
    let t = field(game, "tile");
    let (x, y) = t.trim_matches(|c| c == '(' || c == ')').split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

fn apart(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

#[test]
fn each_member_carries_for_themselves() {
    if !crate::common::start("party_carry::each_member_carries_for_themselves", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_carry");
    let mut game = room(&tmp);
    let hero = field(&game, "load");
    assert_eq!(hero, "0/150", "the hero carries nothing: {}", game.status());
    assert_eq!(field(&game, "loads"), "kit:0/150,lin:0/150,max:0/150", "{}", game.status());
    assert_eq!(read(&mut game, "kit"), (0, 0, 150), "scripts read Kit");
    assert_eq!(read(&mut game, "player"), (0, 0, 150), "scripts read the hero");
    assert_eq!(read(&mut game, "nobody").0, -1, "no such member");

    // By script: two anvils to Kit (200 lb of her 150: dragging), the hero's load untouched.
    game.console_command(r#"give_item_to("kit", "anvil", 2)"#);
    frames(&mut game, 3);
    assert_eq!(load(&game, "kit"), "200/150:dragging", "{}", game.status());
    assert_eq!(field(&game, "load"), hero, "what Kit carries never counts for the hero");
    assert_eq!(read(&mut game, "kit"), (2, 200, 150));
    // Kit hands one to Lin: it leaves her load and arrives in his.
    game.console_command(r#"take_item_from("kit", "anvil", 1); give_item_to("lin", "anvil", 1)"#);
    frames(&mut game, 3);
    assert_eq!((load(&game, "kit"), load(&game, "lin")), ("100/150".to_string(), "100/150".to_string()), "{}", game.status());
    assert_eq!(read(&mut game, "lin"), (1, 100, 150));
    assert_eq!(read(&mut game, "kit").0, 1);

    // In Kit's window: Lin's name above the right-hand panel shows his bag there; a click on Kit's anvil only chooses it
    // (a double-click would use it, as in the hero's inventory), a right-click hands it to him.
    game.console_command(r#"open_companion("kit")"#);
    assert!(until(&mut game, 30, |g| compwin(g).starts_with("kit")), "Kit's window: {}", game.status());
    assert_eq!(compwin(&game), "kit[anvilx1]", "the hero's inventory on the right");
    let at = game.bag_tab_pos("lin").expect("Lin's name above the right-hand panel");
    assert!(game.bag_tab_pos("player").is_some() && game.bag_tab_pos("max").is_some() && game.bag_tab_pos("kit").is_none(), "the hero and the others, not Kit herself");
    click(&mut game, at);
    assert_eq!(compwin(&game), "kit[anvilx1]>lin[anvilx1]", "Lin's bag on the right: {}", game.status());
    let slot = game.slot_screen_pos("bag", 0).expect("Kit's first bag slot");
    click(&mut game, slot);
    frames(&mut game, 40);
    assert_eq!(compwin(&game), "kit[anvilx1]>lin[anvilx1]", "a click only chooses: {}", game.status());
    press(&mut game, slot, MouseButton::Right);
    assert_eq!(compwin(&game), "kit[]>lin[anvilx2]", "the anvil went to Lin: {}", game.status());
    assert_eq!((load(&game, "kit"), load(&game, "lin")), ("0/150".to_string(), "200/150:dragging".to_string()), "{}", game.status());
    assert_eq!(field(&game, "load"), hero, "nothing went through the hero's bag");
    assert!(game.world.hero.inventory.slots.iter().all(|s| s.is_none()), "the hero's bag stays empty");
    // Back: one from Lin's bag (right-hand panel) to Kit by a right-click (one item), then Lin's again.
    let slot = game.slot_screen_pos("player", 0).expect("Lin's first slot on the right");
    let b = MouseButton::Right;
    inject_mouse(Some(MouseInject { pos: slot, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(&mut game, 1);
    inject_mouse(None);
    frames(&mut game, 2);
    assert_eq!(compwin(&game), "kit[anvilx1]>lin[anvilx1]", "one back to Kit: {}", game.status());
    let slot = game.slot_screen_pos("bag", 0).unwrap();
    click(&mut game, slot);
    frames(&mut game, 40);
    assert_eq!(compwin(&game), "kit[anvilx1]>lin[anvilx1]", "a click only chooses: {}", game.status());
    press(&mut game, slot, MouseButton::Right);
    assert_eq!(compwin(&game), "kit[]>lin[anvilx2]", "{}", game.status());
    // The hero's inventory again.
    let at = game.bag_tab_pos("player").unwrap();
    click(&mut game, at);
    assert_eq!(compwin(&game), "kit[]", "{}", game.status());
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(&mut game, 1);
    inject(&[], &[]);
    frames(&mut game, 3);
    assert_eq!(compwin(&game), "-", "the window closed");
    assert_eq!(read(&mut game, "lin"), (2, 200, 150), "scripts see Lin's two anvils");
    assert_eq!(read(&mut game, "kit").0, 0);

    // Saved and loaded: each keeps what it carries, Lin still dragging.
    game.save_game("carry").expect("saved");
    game.load_game("carry").expect("the save loads");
    frames(&mut game, 2);
    assert!(until(&mut game, 300, |g| field(g, "map") == "carryroom" && !g.fading()), "loaded: {}", game.status());
    frames(&mut game, 4);
    game.world.person.abilities = Abilities([10, 10, 10, 10, 10, 10]);
    frames(&mut game, 2);
    assert_eq!(field(&game, "loads"), "kit:0/150,lin:200/150:dragging,max:0/150", "loaded: {}", game.status());
    assert_eq!(field(&game, "load"), hero, "the hero's load after the load");

    // The rule's effect: the hero walks off; Kit and Max keep up, Lin (dragging at 5 ft) falls behind and doesn't catch up.
    let lin_from = tile(&game, "lin");
    inject(&[KeyCode::Right], &[]);
    frames(&mut game, 50);
    inject(&[], &[]);
    frames(&mut game, 30);
    let (h, k, l) = (hero_tile(&game), tile(&game, "kit"), tile(&game, "lin"));
    assert!(apart(h, (3, 6)) >= 5, "the hero walked off ({h:?}): {}", game.status());
    assert!(apart(k, h) <= 3, "Kit keeps up: Kit {k:?}, hero {h:?}");
    assert!(apart(l, h) >= apart(k, h) + 3, "Lin falls behind: Lin {l:?} (from {lin_from:?}), Kit {k:?}, hero {h:?}");
    // (A sixth of the walking speed: in the four seconds he walks well under half the way the hero went in two and a half.)
    assert!(apart(l, lin_from) * 2 <= apart(h, (3, 6)) + 1, "Lin moved slowly: from {lin_from:?} to {l:?}, the hero to {h:?}");
    // Lighter again, he catches up.
    game.console_command(r#"take_item_from("lin", "anvil", 2)"#);
    assert!(until(&mut game, 200, |g| apart(tile(g, "lin"), hero_tile(g)) <= 3), "Lin follows again: {}", game.status());
    assert_eq!(load(&game, "lin"), "0/150");
}

/// A member's things are saved in its own record alone, stack by stack. Who leaves keeps what it carries, and brings it
/// along again.
#[test]
fn a_members_things_stay_its_own() {
    if !crate::common::start("party_carry::a_members_things_stay_its_own", 640, 360, 1.0 / 20.0) {
        return;
    }
    use rustpg_engine::inventory::ItemStack;
    use rustpg_engine::state::{Equipment, NpcItems};
    let tmp = Scratch::new("party_carry_own");
    let mut game = room(&tmp);
    // Kit: a backpack and arrows worn, a wand with two charges used, more anvils than one stack holds.
    let stack = |item: &str, count: u32, spent: u32| ItemStack { spent, ..ItemStack::new(item, count) };
    let worn = Equipment { back: Some(stack("small_backpack", 1, 0)), ammo: Some(stack("arrows", 7, 0)), ..Default::default() };
    let carried = vec![stack("anvil", 12, 0), stack("wand-of-magic-missiles", 1, 2)];
    let packed = NpcItems { equipment: worn.clone(), inventory: carried.clone() }.packed(&game.project);
    let c = game.world.party.members.iter_mut().find(|c| c.name == "kit").unwrap();
    (c.sheet.equipment, c.sheet.inventory) = packed;
    let kit = (c.map.clone(), c.uid);
    game.save_game("own").expect("saved");
    let again = |game: &mut Game, name: &str| {
        game.load_game(name).expect("the save loads");
        frames(game, 2);
        assert!(until(game, 300, |g| field(g, "map") == "carryroom" && !g.fading()), "loaded: {}", game.status());
        frames(game, 4);
    };
    let has = |game: &Game| {
        let c = game.world.party.members.iter().find(|c| c.name == "kit").expect("Kit is of the party");
        assert_eq!(c.sheet.equipment, worn, "what she wears");
        let mut bag: Vec<(String, u32, u32)> = c.sheet.inventory.slots.iter().flatten().map(|s| (s.item.clone(), s.count, s.spent)).collect();
        bag.sort();
        assert_eq!(bag, [("anvil".into(), 2, 0), ("anvil".into(), 5, 0), ("anvil".into(), 5, 0), ("wand-of-magic-missiles".into(), 1, 2)], "what she carries, in stacks");
        assert!(!game.world.maps.npc_items.get(&kit.0).is_some_and(|m| m.contains_key(&kit.1)), "nowhere twice");
    };
    again(&mut game, "own");
    has(&game);
    assert_eq!(field(&game, "memberbags"), "kit:4/30+small_backpack,lin:0/24,max:0/24", "{}", game.status());
    // She leaves with her things, and is back with them.
    game.console_command(r#"leave_party("kit")"#);
    assert!(until(&mut game, 30, |g| g.world.party.members.len() == 2), "she left: {}", game.status());
    let kept = &game.world.maps.npc_items[&kit.0][&kit.1];
    assert_eq!((&kept.equipment, &kept.inventory), (&worn, &carried), "her own things again");
    game.console_command(r#"join_party("kit")"#);
    assert!(until(&mut game, 30, |g| g.world.party.members.len() == 3), "she is back: {}", game.status());
    has(&game);
}

/// A member's window is the hero's inventory opened for it (0.45): a click selects and a double-click takes off, dragging
/// puts on (from the bag beside it too, with its own bag full), G drops one or all, a drag out of the window drops.
#[test]
fn a_members_window_does_what_the_heros_does() {
    if !crate::common::start("party_carry::a_members_window_does_what_the_heros_does", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_carry_window");
    let mut game = room(&tmp);
    let g = &mut game;
    let gear = |g: &Game| {
        let e = &g.world.party.members.iter().find(|c| c.name == "kit").unwrap().sheet.equipment;
        e.stacks().map(|s| s.item.clone()).collect::<Vec<_>>().join(",")
    };
    let index = |slot: rustpg_engine::defs::EquipSlot| rustpg_engine::defs::EquipSlot::ALL.iter().position(|s| *s == slot).unwrap();
    use rustpg_engine::defs::EquipSlot::{Offhand, Weapon};
    let drag = |g: &mut Game, from: Vec2, to: Vec2| {
        let b = MouseButton::Left;
        let step = |g: &mut Game, pos: Vec2, m: MouseInject| {
            inject_mouse(Some(MouseInject { pos, ..m }));
            frames(g, 1);
        };
        step(g, from, MouseInject { pressed: vec![b], down: vec![b], ..Default::default() });
        step(g, (from + to) / 2.0, MouseInject { down: vec![b], ..Default::default() });
        step(g, to, MouseInject { down: vec![b], ..Default::default() });
        step(g, to, MouseInject { released: vec![b], ..Default::default() });
        inject_mouse(None);
        frames(g, 2);
    };
    let key = |g: &mut Game, held: &[KeyCode], k: KeyCode| {
        let down: Vec<KeyCode> = held.iter().copied().chain([k]).collect();
        inject(&down, &[k]);
        frames(g, 1);
        inject(&[], &[]);
        frames(g, 2);
    };
    g.console_command(r#"give_item_to("kit", "dagger", 1); give_item("dagger", 1); give_item_to("kit", "anvil", 3)"#);
    frames(g, 3);
    g.console_command(r#"open_companion("kit")"#);
    assert!(until(g, 30, |g| compwin(g).starts_with("kit")), "Kit's window: {}", g.status());
    let at = |g: &Game, side: &str, i: usize| g.slot_screen_pos(side, i).unwrap_or_else(|| panic!("{side} {i}"));
    // Shift+Enter: the dagger into the left hand; a click only selects it, a double-click takes it off.
    key(g, &[KeyCode::LeftShift], KeyCode::Enter);
    assert_eq!((gear(g).as_str(), compwin(g).as_str()), ("dagger", "kit[anvilx3]"), "held in the left hand: {}", g.status());
    let left = at(g, "equip", index(Offhand));
    click(g, left);
    frames(g, 40);
    assert_eq!(gear(g), "dagger", "a click selects");
    click(g, left);
    click(g, left);
    assert_eq!((gear(g).as_str(), compwin(g).as_str()), ("", "kit[daggerx1,anvilx3]"), "a double-click takes it off");
    // Dragged onto the figure from the hero's bag, with every slot of Kit's full: worn, then swapped.
    let clubs = g.world.party.members.iter().find(|c| c.name == "kit").unwrap().sheet.inventory.slots.iter().filter(|s| s.is_none()).count();
    for c in g.world.party.members.iter_mut().filter(|c| c.name == "kit") {
        c.sheet.inventory.slots.iter_mut().filter(|s| s.is_none()).for_each(|s| *s = Some(rustpg_engine::inventory::ItemStack::new("club", 1)));
    }
    let (from, hand) = (at(g, "player", 0), at(g, "equip", index(Weapon)));
    drag(g, from, hand);
    assert_eq!(gear(g), "dagger", "put on past the full bag: {}", g.status());
    assert!(g.world.hero.inventory.is_empty(), "out of the hero's bag");
    g.console_command(r#"give_item("club", 1)"#);
    frames(g, 2);
    drag(g, from, hand);
    assert_eq!(gear(g), "club", "swapped: {}", g.status());
    assert_eq!(g.world.hero.inventory.count("dagger"), 1, "what she held goes where the club came from");
    // Taken off: her bag is full, the hero's isn't.
    click(g, hand);
    click(g, hand);
    assert_eq!(gear(g), "club", "no room in her bag: {}", g.status());
    let to = at(g, "player", 5);
    drag(g, hand, to);
    assert_eq!((gear(g).as_str(), g.world.hero.inventory.slots[5].as_ref().map(|s| s.item.as_str())), ("", Some("club")), "dragged into the hero's bag");
    // Shift+G drops one anvil, G the rest, a drag out of the window a club.
    let anvils = at(g, "bag", 1);
    click(g, anvils);
    let on_ground = |g: &Game, item: &str| g.world.maps.dropped.get("carryroom").map_or(0, |d| d.iter().filter(|d| d.item == item).map(|d| d.count).sum::<u32>());
    key(g, &[KeyCode::LeftShift], KeyCode::G);
    assert_eq!((on_ground(g, "anvil"), load(g, "kit").starts_with("200") || compwin(g).contains("anvilx2")), (1, true), "one dropped: {}", g.status());
    key(g, &[], KeyCode::G);
    assert_eq!(on_ground(g, "anvil"), 3, "the rest dropped: {}", g.status());
    let club = at(g, "bag", 2);
    drag(g, club, Vec2::new(4.0, 400.0));
    assert_eq!(on_ground(g, "club"), 1, "dragged out: {} ({clubs} clubs before)", g.status());
    assert!(compwin(g).starts_with("kit"), "the window stays open");
}

/// The labels under the equipment slots in every built-in language and in English, in the hero's window and in a member's:
/// whole, not small, between the slots' outer edges (a member's panel has its frame right beside them) and none on another.
#[test]
fn slot_labels_fit_in_both_windows_in_every_language() {
    if !crate::common::start("party_carry::slot_labels_fit_in_both_windows_in_every_language", 1280, 720, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_carry_labels");
    let mut game = room(&tmp);
    let g = &mut game;
    let check = |g: &mut Game, window: &str| {
        for code in std::iter::once("en").chain(rustpg_engine::lang::builtin_codes()) {
            g.set_language(code);
            frames(g, 1);
            let captions = g.slot_captions();
            let slots: Vec<Vec2> = (0..captions.len()).map(|k| g.slot_screen_pos("equip", k).expect("a slot of the figure")).collect();
            assert!(captions.len() >= 15, "{window}: {} labels", captions.len());
            let hand = rustpg_engine::lang::builtin_ui(code).remove("Right hand").unwrap_or("Right hand".into());
            assert!(captions.iter().any(|c| c.0 == hand), "{window}: in the language {code} ({hand})");
            // (A slot is 48 wide around its middle, a worn one 38: the columns' outer edges.)
            let left = slots.iter().take(8).map(|p| p.x).fold(f32::MAX, f32::min) - 24.0;
            let right = slots.iter().take(8).map(|p| p.x).fold(f32::MIN, f32::max) + 24.0;
            for (k, (label, c)) in captions.iter().enumerate() {
                let (from, to) = (c.at.x, c.at.x + c.width);
                let what = format!("{window}, {code}: {label:?} at {} px from {from:.0} to {to:.0}, room {:?}", c.size, c.room);
                assert_eq!(&c.text, label, "cut: {what}");
                assert!(c.size >= 10.0, "too small: {what}");
                assert!(from >= left - 0.5 && to <= right + 0.5, "past the slots' edges {left} to {right}: {what}");
                assert!(from >= c.room.0 - 0.5 && to <= c.room.1 + 0.5, "out of its room: {what}");
                for (j, other) in captions.iter().enumerate().skip(k + 1).filter(|(j, _)| (slots[*j].y - slots[k].y).abs() < 1.0) {
                    assert!(to <= other.1.at.x || other.1.at.x + other.1.width <= from, "{what} on {:?} ({j})", other.0);
                }
            }
        }
        g.set_language("en");
    };
    g.console_command(r#"open_companion("kit")"#);
    assert!(until(g, 30, |g| compwin(g).starts_with("kit")), "Kit's window: {}", g.status());
    check(g, "Kit's window");
    inject(&[KeyCode::Escape], &[KeyCode::Escape]);
    frames(g, 1);
    inject(&[KeyCode::I], &[KeyCode::I]);
    frames(g, 1);
    inject(&[], &[]);
    frames(g, 3);
    assert_eq!(compwin(g), "-", "Kit's window is closed: {}", g.status());
    assert_eq!(field(g, "window"), "character", "the hero's is open: {}", g.status());
    check(g, "the hero's window");
}
