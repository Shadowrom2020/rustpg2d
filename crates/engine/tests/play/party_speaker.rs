//! Whoever speaks (0.44, `runtime/speaker.rs`, `events/speaker.rs`): an event is read as the one who set it off. On a
//! scratch copy of the example in a test room, the hero (a chaotic evil fighter) and Fenwick, the example's gnome wizard
//! (`party_wizard`, neutral good, two daggers in his bag), joined. Fenwick walked alone talks to a sage: the sage's
//! `HasItem`, `Class` and `Alignment` conditions read Fenwick, `TakeItem` / `GiveItem` take from and give into his bag,
//! a script's `has_item`, `give_item` and `speaker()` mean him, the question says `{speaker}` as his name and the
//! dialog box names him as the one who answers; the hero talking reads the hero; a member made leader speaks when the
//! whole party walks. Fenwick walked into a zone sets its event off as himself. Trading, he buys into and sells out of
//! his own bag with the party's purse (a click on the list's title passes the trading to the hero); he crafts from his
//! own bag and tools; the party camps with the bedroll in his bag; his spellbook's unprepared spells say "Not
//! prepared"; unpacking his Scholar's Pack is one message.

use rustpg_engine::alignment::Alignment;
use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton, Vec2};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};

use crate::common::{field, frames, until, Scratch};

/// The script the sage's and the zone's events run: what `has_item`, `speaker()` and `give_item` mean there.
const SCRIPT: &str = r#"
fn speaker_test() {
    set_var("s_has", if has_item("dagger") { 1 } else { 0 });
    set_var("s_fen", if speaker() == "fen" { 1 } else { 0 });
    give_item("bread", 1);
}

fn speaker_zone() {
    set_var("z_fen", if speaker() == "fen" { 1 } else { 0 });
}
"#;

fn feet(x: f32, y: f32) -> (f32, f32) {
    (x * 32.0 + 16.0, y * 32.0 + 31.0)
}

/// An `If` setting variable `var` to 1 when `cond` holds, else to 0.
fn test(cond: Cond, var: &str) -> Action {
    let set = |v| vec![Action::SetVar { name: var.into(), op: VarOp::Set, value: v }];
    Action::If { conditions: vec![Condition { cond, negate: false }], then: set(1), otherwise: set(0) }
}

/// The test room `speakroom` (18 x 12 tiles of grass): the hero at 3,6, Fenwick at 5,6, the sage (a villager whose
/// talk is the event above) at 8,4, the merchant `trader` at 8,8 and the zone `nook` (2 x 2 tiles) at 13,2. Returns the
/// game and the sage's uid; Fenwick walks alone.
fn room(tmp: &Scratch) -> (Game, u32) {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    std::fs::write(root.join("scripts/speaker_test.rhai"), SCRIPT).unwrap();
    let mut m = Map::new("speakroom", 18, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (18.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let (x, y) = feet(5.0, 6.0);
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_wizard", x, y);
    e.name = "fen".into();
    m.entities.push(e);
    let sage = m.alloc_uid();
    let (x, y) = feet(8.0, 4.0);
    let mut e = EntityInstance::new(sage, EntityKind::Character, "villager", x, y);
    e.name = "sage".into();
    let good = Cond::Alignment { law: vec![], morality: vec![rustpg_engine::alignment::Morality::Good] };
    e.triggers = vec![Trigger {
        on: TriggerOn::Interact,
        conditions: vec![],
        actions: vec![
            test(Cond::HasItem { item: "dagger".into(), count: 1 }, "has"),
            test(Cond::Class { class: "wizard".into(), op: rustpg_engine::events::CmpOp::Ge, level: 1 }, "wiz"),
            test(good, "good"),
            Action::TakeItem { item: "dagger".into(), count: 1 },
            Action::GiveItem { item: "apple".into(), count: 1 },
            Action::RunScript { function: "speaker_test".into() },
            Action::Choice { speaker: "Sage".into(), text: "Well met, {speaker}.".into(), options: vec!["Yes".into(), "No".into()], var: "ans".into(), shown_if: vec![] },
        ],
        once: false,
    }];
    m.entities.push(e);
    let trader = m.alloc_uid();
    let (x, y) = feet(8.0, 8.0);
    let mut e = EntityInstance::new(trader, EntityKind::Character, "merchant_f", x, y);
    e.name = "trader".into();
    m.entities.push(e);
    let zone = m.alloc_uid();
    let enter = Trigger { on: TriggerOn::Enter, conditions: vec![], actions: vec![test(Cond::HasItem { item: "dagger".into(), count: 1 }, "z_has"), Action::RunScript { function: "speaker_zone".into() }], once: false };
    m.zones.push(Zone { uid: zone, name: "nook".into(), x: 13, y: 2, w: 2, h: 2, kind: ZoneKind::Trigger, triggers: vec![enter], loot: None, shape: ZoneShape::default() });
    rustpg_engine::map::io::save(&m, &root.join("maps/speakroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"speakroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard" || c.id == "villager") {
        c.triggers.clear();
    }
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard") {
        c.inventory = vec![ItemStack::new("scholars-pack", 1), ItemStack::new("dagger", 2), ItemStack::new("component-pouch", 1), ItemStack::new("spellbook", 1)];
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "speakroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "fighter".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.alignment = Alignment::ChaoticEvil;
    game.console_command(r#"join_party("fen")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "fen")), "Fenwick joins: {}", game.status());
    frames(&mut game, 4);
    close_dialogs(&mut game);
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(&mut game, 3);
    assert_eq!(field(&game, "actor"), "fen", "Fenwick acts: {}", game.status());
    (game, sage)
}

fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 2);
}

fn click_at(game: &mut Game, pos: Vec2) {
    let b = MouseButton::Left;
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// Reads every open dialog away (E completes a line, E again closes it or picks the first answer).
fn close_dialogs(game: &mut Game) {
    for _ in 0..10 {
        if field(game, "dialog") != "true" {
            break;
        }
        press(game, KeyCode::E);
        frames(game, 10);
    }
    assert_eq!(field(game, "dialog"), "false", "the dialogs are closed: {}", game.status());
}

/// How many of `item` Fenwick carries (the script's `item_count(item, "fen")`).
fn fen_has(game: &mut Game, item: &str) -> i64 {
    game.console_command(&format!(r#"set_var("n", item_count("{item}", "fen"))"#));
    frames(game, 2);
    game.world.var("n")
}

/// The toasts shown now (`toasts=…`, to the end of the status).
fn toasts(game: &Game) -> String {
    let s = game.status();
    s[s.find(" toasts=").unwrap_or(0)..].to_string()
}

/// An open window's status (`NAME=Some("…")`, spaces and all), "" when it is closed.
fn window(game: &Game, name: &str) -> String {
    let s = game.status();
    let Some(at) = s.find(&format!(" {name}=Some(\"")) else { return String::new() };
    let rest = &s[at + name.len() + 8..];
    rest[..rest.find("\")").unwrap_or(rest.len())].to_string()
}

/// The open list of the action bar (`bar=…:open=ENTRY[rows]`).
fn bar_list(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" bar=").expect("bar=");
    let rest = &status[at + 5..];
    rest[..rest.find("] ").map_or(rest.len(), |k| k + 1)].to_string()
}

/// The sage's talk: as Fenwick it reads Fenwick and gives into his bag; as the hero, the hero; a member made leader
/// speaks when the whole party walks.
#[test]
fn a_dialog_reads_whoever_speaks() {
    if !crate::common::start("party_speaker::a_dialog_reads_whoever_speaks", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_speaker_talk");
    let (mut game, sage) = room(&tmp);

    // Fenwick talks: his daggers, his class, his alignment.
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(sage)), "the sage's talk runs");
    assert!(until(&mut game, 60, |g| field(g, "dialog") == "true"), "the question is asked: {}", game.status());
    frames(&mut game, 50);
    let w = &game.world;
    assert_eq!((w.var("has"), w.var("wiz"), w.var("good")), (1, 1, 1), "the conditions read Fenwick: {}", game.status());
    assert_eq!((w.var("s_has"), w.var("s_fen")), (1, 1), "the script's has_item() and speaker() mean him");
    assert!(game.status().contains("dialog_text=\"Well met, Fen.\""), "{{speaker}} is his name: {}", game.status());
    assert_eq!(field(&game, "dialog_by"), "Fen", "the box says who answers: {}", game.status());
    close_dialogs(&mut game);
    assert_eq!(fen_has(&mut game, "dagger"), 1, "a dagger was taken from his bag");
    assert_eq!(fen_has(&mut game, "apple"), 1, "the apple went into his bag");
    assert_eq!(fen_has(&mut game, "bread"), 1, "the script's bread too");
    assert_eq!(game.world.item_count("apple") + game.world.item_count("bread"), 0, "not into the hero's: {}", field(&game, "inv"));
    assert_eq!(field(&game, "dialog_by"), "-", "nobody answers with the box closed");

    // The hero talks: the hero's (two daggers, a chaotic evil fighter).
    game.world.give_item("dagger", 2);
    game.walk_alone("player").expect("the hero walks alone");
    frames(&mut game, 3);
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(sage)), "the sage's talk runs");
    assert!(until(&mut game, 60, |g| field(g, "dialog") == "true"), "the question is asked: {}", game.status());
    frames(&mut game, 50);
    let w = &game.world;
    assert_eq!((w.var("has"), w.var("wiz"), w.var("good")), (1, 0, 0), "the conditions read the hero: {}", game.status());
    assert_eq!((w.var("s_has"), w.var("s_fen")), (1, 0), "the script means the hero");
    let name = game.world.player_name.clone();
    assert!(game.status().contains(&format!("dialog_text=\"Well met, {name}.\"")), "{{speaker}} is the hero's name: {}", game.status());
    assert_eq!(field(&game, "dialog_by"), "-", "no name before the answers for the hero");
    close_dialogs(&mut game);
    assert_eq!(game.world.item_count("dagger"), 1, "a dagger of the hero's was taken");
    assert_eq!((game.world.item_count("apple"), game.world.item_count("bread")), (1, 1), "the hero got the apple and the bread");
    assert_eq!(fen_has(&mut game, "dagger"), 1, "Fenwick's dagger stays");

    // Fenwick made leader, the whole party walking: he speaks.
    game.console_command(r#"set_leader("fen")"#);
    game.walk_alone("party").expect("the party walks");
    frames(&mut game, 3);
    assert_eq!(field(&game, "actor"), "fen", "the leader acts: {}", game.status());
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(sage)), "the sage's talk runs");
    assert!(until(&mut game, 60, |g| field(g, "dialog") == "true"), "the question is asked: {}", game.status());
    frames(&mut game, 50);
    assert_eq!((game.world.var("wiz"), game.world.var("s_fen")), (1, 1), "the leader speaks: {}", game.status());
    assert_eq!(field(&game, "dialog_by"), "Fen");
    close_dialogs(&mut game);
}

/// Fenwick walked alone into a zone sets its event off as himself.
#[test]
fn a_zone_entered_by_a_member_reads_the_member() {
    if !crate::common::start("party_speaker::a_zone_entered_by_a_member_reads_the_member", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_speaker_zone");
    let (mut game, _) = room(&tmp);
    let pos = game.tile_to_screen(13.0, 2.0);
    click_at(&mut game, pos);
    assert!(until(&mut game, 300, |g| g.world.var("z_fen") == 1), "Fenwick enters the nook as himself: {}", game.status());
    assert_eq!(game.world.var("z_has"), 1, "its HasItem reads his daggers (the hero has none)");
}

/// Trading, crafting and camping by Fenwick: his bag and the party's purse.
#[test]
fn a_member_trades_crafts_and_camps_from_its_own_bag() {
    if !crate::common::start("party_speaker::a_member_trades_crafts_and_camps_from_its_own_bag", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_speaker_shop");
    let (mut game, _) = room(&tmp);
    game.give_cp(1000);

    // The shop opens on Fenwick's bag.
    game.console_command(r#"open_shop("trader")"#);
    assert!(until(&mut game, 30, |g| field(g, "shop") != "None"), "the shop opens: {}", game.status());
    assert!(window(&game, "shop").contains(" bag=fen "), "on Fenwick's bag: {}", window(&game, "shop"));
    // Buying the first row (the apple): into his bag, out of the purse.
    let money = game.money_cp();
    let pos = game.shop_button_pos("buy", 0).expect("a row to buy");
    click_at(&mut game, pos);
    frames(&mut game, 3);
    assert!(game.money_cp() < money, "paid from the party's purse: {} of {money}", game.money_cp());
    assert_eq!(fen_has(&mut game, "apple"), 1, "the apple is in his bag: {}", game.status());
    assert_eq!(game.world.item_count("apple"), 0, "not in the hero's");
    // Selling his first row: out of his bag, into the purse.
    let money = game.money_cp();
    let daggers = fen_has(&mut game, "dagger");
    let apples = fen_has(&mut game, "apple");
    let pos = game.shop_button_pos("sell", 0).expect("a row to sell");
    click_at(&mut game, pos);
    frames(&mut game, 3);
    assert!(game.money_cp() > money, "the purse gets the price: {} of {money}", game.money_cp());
    assert!(fen_has(&mut game, "dagger") + fen_has(&mut game, "apple") < daggers + apples || fen_has(&mut game, "scholars-pack") == 0, "one of his things is sold: {}", game.status());
    // The list's title passes the trading to the hero.
    let pos = game.shop_bag_pos().expect("the list's title");
    click_at(&mut game, pos);
    assert!(window(&game, "shop").contains(" bag=player "), "the hero trades now: {}", window(&game, "shop"));
    press(&mut game, KeyCode::Escape);
    assert!(until(&mut game, 20, |g| field(g, "shop") == "None"), "the shop closes");

    // Crafting: the hero's herbs and mortar don't count for him; his own do.
    game.world.give_item("herb", 2);
    game.world.give_item("mortar", 1);
    game.console_command(r#"open_crafting("alchemy")"#);
    assert!(until(&mut game, 30, |g| field(g, "crafting") != "None"), "the crafting window opens: {}", game.status());
    let crafting = window(&game, "crafting");
    assert!(crafting.contains("brew_potion(missing)") && crafting.contains("by=fen"), "Fenwick crafts, without herbs: {}", game.status());
    press(&mut game, KeyCode::Escape);
    game.console_command(r#"give_item_to("fen", "herb", 2)"#);
    game.console_command(r#"give_item_to("fen", "mortar", 1)"#);
    frames(&mut game, 3);
    game.console_command(r#"open_crafting("alchemy")"#);
    assert!(until(&mut game, 30, |g| field(g, "crafting") != "None"), "the crafting window opens: {}", game.status());
    let crafting = window(&game, "crafting");
    assert!(crafting.contains(" brew_potion ") || crafting.contains("[brew_potion "), "his herbs and mortar count: {crafting}");
    let k = crafting.split('[').nth(1).unwrap_or_default().split(']').next().unwrap_or_default().split(' ').position(|r| r == "brew_potion").unwrap_or_else(|| panic!("brew_potion offered: {crafting}"));
    let potions = fen_has(&mut game, "potion");
    let pos = game.crafting_button_pos(k).expect("the Make button");
    click_at(&mut game, pos);
    frames(&mut game, 3);
    assert_eq!(fen_has(&mut game, "potion"), potions + 1, "the potion is his: {}", game.status());
    assert_eq!(fen_has(&mut game, "herb"), 0, "his herbs went");
    assert_eq!(game.world.item_count("herb"), 2, "the hero's stay");
    press(&mut game, KeyCode::Escape);
    frames(&mut game, 3);

    // Camp: no bedroll anywhere, then one in Fenwick's bag.
    assert!(game.bar_pick_entry("rest"), "the bar has Rest: {}", field(&game, "bar"));
    assert!(bar_list(&game).contains("Make camp!You need a bedroll"), "no bedroll: {}", bar_list(&game));
    press(&mut game, KeyCode::Escape);
    game.console_command(r#"give_item_to("fen", "bedroll", 1)"#);
    frames(&mut game, 3);
    assert!(game.bar_pick_entry("rest"), "the bar has Rest: {}", field(&game, "bar"));
    let list = bar_list(&game);
    assert!(list.contains("Make camp") && !list.contains("You need a bedroll"), "his bedroll counts: {list}");
}

/// His spellbook's unprepared spells say "Not prepared"; unpacking his Scholar's Pack is one message.
#[test]
fn a_member_says_not_prepared_and_unpacks_in_one_message() {
    if !crate::common::start("party_speaker::a_member_says_not_prepared_and_unpacks_in_one_message", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_speaker_book");
    let (mut game, _) = room(&tmp);
    assert!(game.bar_pick_entry("cast"), "the bar has Cast: {}", field(&game, "bar"));
    let list = bar_list(&game);
    assert!(list.contains("!Not prepared") && !list.contains("No spell slot left"), "unprepared spells say so: {list}");
    press(&mut game, KeyCode::Escape);

    game.console_command(r#"open_companion("fen")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("fen")), "his window opens: {}", game.status());
    press(&mut game, KeyCode::Enter);
    assert!(until(&mut game, 60, |g| !field(g, "compwin").contains("scholars-pack")), "the pack is unpacked: {}", field(&game, "compwin"));
    let said = toasts(&game);
    assert!(said.contains("Fen unpacks the Scholar's Pack: ") && said.contains(" items."), "one message: {said}");
    assert!(!said.contains("Fen takes"), "no message an item: {said}");
}
