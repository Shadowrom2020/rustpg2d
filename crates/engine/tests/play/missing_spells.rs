//! The spells the starter library lacked until 0.46 (Mending, the utility cantrips, illusions, divinations, Geas, Maze, Wish...), each
//! cast on a scratch copy of the example, whose spells are the library's: outside fights by the hero with the place clicked where the
//! spell asks for one (`aim`) and the answers picked in the dialog, in a fight at a tile, with the save each allows. What a spell does
//! by a script is looked at in the world: a torch lit, a door shut, a lock closed, a corpse asked.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::EntityKind;
use rustpg_engine::events::{Action, Trigger, TriggerOn, VarOp};
use rustpg_engine::gfx::prelude::{vec2, KeyCode};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::Game;
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{field, frames, until, Scratch};
use crate::spell_pieces::{innate, log, my_turn, next_turn, npc_effects, room, room_with};
use crate::testroom::{ask, click, list, open, press, point, put, run, FOE, FRIEND};

fn start(name: &str) -> bool {
    crate::common::start(&format!("missing_spells::{name}"), 960, 540, 1.0 / 20.0)
}

/// A room of grass, 30 tiles wide, the hero at 6,6: a `class` of level 20 who knows `spells`, every ability 20.
fn meadow(tmp: &Scratch, class: &str, spells: &[&str], map: impl FnOnce(&mut Map)) -> Game {
    let mut g = open(tmp, "spellmeadow", 30, (6, 6), map, |_| {});
    g.world.hero.class = Some(HeroClass { class: class.into(), ..Default::default() });
    g.world.hero.more_classes.clear();
    g.world.hero.level = 20;
    g.world.person.abilities = Abilities([20; 6]);
    g.world.hero.slots_spent = [0; 9];
    g.world.hero.spells = spells.iter().map(|s| s.to_string()).collect();
    g.world.hero.prepared = spells.iter().map(|s| s.to_string()).collect();
    g.world.person.own.max_hp = 500;
    g.world.hero.hp = Some(500);
    run(&mut g, r#"give_item("component-pouch", 1)"#, 5);
    g
}

/// The hero casts `spell` as from the Spells tab.
fn cast(g: &mut Game, spell: &str) {
    g.world.hero.slots_spent = [0; 9];
    assert!(g.cast_spell(spell), "{spell}: {}", g.status().split(" toasts=").nth(1).unwrap_or_default());
}

/// The place an aimed spell asks for: a click on tile `x`, `y`.
fn at(g: &mut Game, x: f32, y: f32) {
    frames(g, 6);
    let p = g.tile_to_screen(x + 0.5, y + 0.5);
    click(g, p);
    // (The pointer goes away: resting on a dialog's row it would pick that one.)
    point(g, vec2(2.0, 2.0));
    frames(g, 10);
}

/// What the open dialog says, whole (it may hold quotes itself).
fn said_now(g: &Game) -> String {
    let status = g.status();
    let at = status.find(" dialog_text=\"").map_or(status.len(), |k| k + 14);
    let (mut out, mut esc) = (String::new(), false);
    for c in status[at..].chars() {
        match c {
            '\\' if !esc => esc = true,
            '"' if !esc => break,
            c => {
                out.push(c);
                esc = false;
            }
        }
    }
    out
}

/// The lines said until nothing is said any more or a choice stands open, each read and closed.
fn heard(g: &mut Game) -> Vec<String> {
    let mut lines = Vec::new();
    for _ in 0..200 {
        if field(g, "dialog") != "true" || !g.status().contains(" dialog_options=[]") {
            break;
        }
        let t = said_now(g);
        if !t.is_empty() && lines.last() != Some(&t) {
            lines.push(t);
        }
        press(g, KeyCode::E);
        frames(g, 3);
    }
    lines
}

/// Picks the answer `k` of the choice that stands open.
fn answer(g: &mut Game, k: usize) {
    assert!(until(g, 200, |g| field(g, "dialog") == "true" && !g.status().contains(" dialog_options=[]")), "a choice: {}", said_now(g));
    // (The text types itself out first.)
    frames(g, 60);
    for _ in 0..k {
        press(g, KeyCode::Down);
    }
    press(g, KeyCode::E);
    frames(g, 6);
}

/// The state of the prop nearest to tile `x`, `y`.
fn state(g: &mut Game, x: i32, y: i32) -> String {
    ask(g, &format!(r#"near({x}.5, {y}.5, 2).filter(|t| t.kind == "prop")[0].state"#))
}

fn locked(g: &mut Game, x: i32, y: i32) -> String {
    ask(g, &format!(r#"near({x}.5, {y}.5, 2).filter(|t| t.kind == "prop")[0].locked"#))
}

/// The hero's boons and conditions, each with where it comes from.
fn hero_has(g: &Game) -> String {
    g.world.hero.effects.iter().map(|a| format!("{}:{:?}:{:?}", a.source, a.condition, a.buff)).collect::<Vec<_>>().join(" ")
}

#[test]
fn mending_makes_rusted_mail_and_a_broken_crate_whole() {
    if !start("mending_makes_rusted_mail_and_a_broken_crate_whole") {
        return;
    }
    let tmp = Scratch::new("ms_mending");
    let mut game = meadow(&tmp, "wizard", &["mending"], |m| {
        put(m, EntityKind::Prop, "crate", "Box", 7, 6);
    });
    let g = &mut game;
    let mut sword = ItemStack::new("sword", 1);
    sword.spent = 3;
    *g.world.hero.equipment.slot_mut(rustpg_engine::defs::EquipSlot::Weapon) = Some(sword);
    let worn = |g: &Game| g.world.hero.equipment.get(rustpg_engine::defs::EquipSlot::Weapon).map(|s| s.spent);
    frames(g, 3);
    let now = field(g, "clock");
    cast(g, "mending");
    frames(g, 10);
    assert!(worn(g).unwrap() < 3, "the rust is off: {:?}", worn(g));
    assert_ne!(field(g, "clock"), String::new(), "{now}");
    for _ in 0..4 {
        g.cast_spell("mending");
        frames(g, 5);
    }
    assert_eq!(worn(g), Some(0));
}

#[test]
fn cantrips_light_and_snuff_what_burns_and_shut_what_is_open() {
    if !start("cantrips_light_and_snuff_what_burns_and_shut_what_is_open") {
        return;
    }
    let tmp = Scratch::new("ms_cantrips");
    let mut game = meadow(&tmp, "druid", &["druidcraft", "elementalism", "thaumaturgy", "prestidigitation"], |m| {
        put(m, EntityKind::Prop, "candle_stand", "Candles", 8, 6);
        put(m, EntityKind::Prop, "room_door", "Door", 6, 9);
    });
    let g = &mut game;
    let lit = state(g, 8, 6);
    // Druidcraft, *Fire Play*: the candle out, then lit again.
    cast(g, "druidcraft");
    frames(g, 3);
    assert!(g.bar_pick_row(1), "{}", field(g, "bar"));
    at(g, 8.0, 6.0);
    assert_eq!(state(g, 8, 6), "out", "it was {lit}");
    // Elementalism, *Beckon Fire*: only lights.
    for _ in 0..2 {
        cast(g, "elementalism");
        frames(g, 3);
        assert!(g.bar_pick_row(1));
        at(g, 8.0, 6.0);
        assert_eq!(state(g, 8, 6), lit);
    }
    // Prestidigitation reaches 10 feet: the candle two tiles off.
    cast(g, "prestidigitation");
    at(g, 8.0, 6.0);
    assert_eq!(state(g, 8, 6), "out");
    assert!(heard(g).is_empty());
    // Thaumaturgy, *Invisible Hand*: the door flies open; Elementalism's breeze shuts it.
    let shut = state(g, 6, 9);
    cast(g, "thaumaturgy");
    frames(g, 3);
    assert!(g.bar_pick_row(1));
    at(g, 6.0, 9.0);
    assert_eq!(state(g, 6, 9), "open", "it was {shut}");
    cast(g, "elementalism");
    frames(g, 3);
    assert!(g.bar_pick_row(0));
    at(g, 6.0, 9.0);
    assert_eq!(state(g, 6, 9), shut);
    // *Booming Voice*: advantage on Intimidation.
    cast(g, "thaumaturgy");
    frames(g, 3);
    assert!(g.bar_pick_row(0));
    frames(g, 5);
    assert!(hero_has(g).contains("thaumaturgy"), "{}", hero_has(g));
    // Druidcraft, *Weather Sensor*.
    cast(g, "druidcraft");
    frames(g, 3);
    assert!(g.bar_pick_row(0));
    frames(g, 5);
    assert_eq!(heard(g).len(), 1);
}

#[test]
fn a_hand_and_a_servant_work_from_afar_and_a_lock_holds() {
    if !start("a_hand_and_a_servant_work_from_afar_and_a_lock_holds") {
        return;
    }
    let tmp = Scratch::new("ms_hands");
    let mut game = meadow(&tmp, "wizard", &["mage-hand", "unseen-servant", "arcane-lock", "knock"], |m| {
        put(m, EntityKind::Prop, "lever", "Lever", 10, 6);
        // (What a lever does is its event.)
        let pulled = Action::SetVar { name: "pulled".into(), op: VarOp::Add, value: 1 };
        m.entities.last_mut().unwrap().triggers = vec![Trigger { actions: vec![pulled], ..Trigger::new(TriggerOn::Interact) }];
        put(m, EntityKind::Prop, "room_door", "Door", 6, 7);
        m.entities.last_mut().unwrap().lock = Some(Default::default());
        put(m, EntityKind::Prop, "room_door", "Plain door", 5, 6);
    });
    let g = &mut game;
    cast(g, "mage-hand");
    at(g, 10.0, 6.0);
    assert_eq!(ask(g, r#"get_var("pulled")"#), "1");
    cast(g, "unseen-servant");
    at(g, 10.0, 6.0);
    assert_eq!(ask(g, r#"get_var("pulled")"#), "2");
    // Out of its 30 feet: nothing, and it says so.
    cast(g, "mage-hand");
    at(g, 14.0, 6.0);
    assert_eq!(heard(g), ["That is too far away for the spell."]);
    // Arcane Lock: the door unlocked before is locked again.
    run(g, r#"give_item("diamond-dust", 2); set_locked("Door", false)"#, 5);
    assert_eq!(locked(g, 6, 7), "false");
    cast(g, "arcane-lock");
    at(g, 6.0, 7.0);
    assert_eq!(heard(g), Vec::<String>::new());
    assert_eq!(locked(g, 6, 7), "true");
    assert_eq!(ask(g, r#"item_count("diamond-dust")"#), "1");
    // A second time it does nothing and the dust stays.
    cast(g, "arcane-lock");
    at(g, 6.0, 7.0);
    assert_eq!(heard(g), ["It is locked already."]);
    // A door without a lock has nothing the spell could hold.
    cast(g, "arcane-lock");
    at(g, 5.0, 6.0);
    assert_eq!(heard(g), ["It has no lock for the spell to hold."]);
    assert_eq!(ask(g, r#"item_count("diamond-dust")"#), "1");
}

#[test]
fn water_from_nowhere_fills_skins_and_quenches_fires() {
    if !start("water_from_nowhere_fills_skins_and_quenches_fires") {
        return;
    }
    let tmp = Scratch::new("ms_water");
    let mut game = meadow(&tmp, "cleric", &["create-or-destroy-water", "control-weather"], |m| {
        put(m, EntityKind::Prop, "brazier", "Brazier", 9, 6);
        put(m, EntityKind::Prop, "candle_stand", "Candles", 10, 7);
    });
    let g = &mut game;
    run(g, r#"give_item("waterskin_empty", 3)"#, 5);
    cast(g, "create-or-destroy-water");
    frames(g, 3);
    assert!(g.bar_pick_row(0));
    frames(g, 10);
    heard(g);
    assert_eq!(ask(g, r#"item_count("waterskin") + "/" + item_count("waterskin_empty")"#), "3/0");
    assert_ne!(state(g, 9, 6), "out");
    cast(g, "create-or-destroy-water");
    frames(g, 3);
    assert!(g.bar_pick_row(1));
    at(g, 9.0, 6.0);
    assert_eq!((state(g, 9, 6), state(g, 10, 7)), ("out".into(), "out".into()));
    // Control Weather: snow.
    cast(g, "control-weather");
    answer(g, 3);
    frames(g, 10);
    assert_eq!(ask(g, r#"weather() + get_var("magic_pick")"#), "snow3");
}

#[test]
fn beasts_plants_and_the_dead_answer() {
    if !start("beasts_plants_and_the_dead_answer") {
        return;
    }
    let tmp = Scratch::new("ms_speak");
    let mut game = meadow(&tmp, "druid", &["speak-with-animals", "speak-with-plants", "speak-with-dead", "locate-animals-or-plants", "commune-with-nature"], |m| {
        put(m, EntityKind::Prop, "herb_bush", "Bush", 8, 8);
        put(m, EntityKind::Character, FRIEND, "Friend", 7, 6);
        put(m, EntityKind::Character, FOE, "Foe", 26, 6);
    });
    let g = &mut game;
    // Speak with Plants: they know who walks over their roots.
    cast(g, "speak-with-plants");
    frames(g, 5);
    let said = heard(g).join(" ");
    assert!(said.contains("mean harm") && said.contains("to the"), "{said}");
    // Locate Animals or Plants: the kinds near, and the way to the one picked.
    cast(g, "locate-animals-or-plants");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains(':') && (said.contains("steps away") || said.contains("right here")), "{said}");
    // Commune with Nature.
    cast(g, "commune-with-nature");
    frames(g, 5);
    assert!(heard(g)[0].starts_with("The land speaks"));
    // Speak with Dead: five questions, then never again for ten days.
    run(g, r#"place("Foe", 8, 6)"#, 2);
    run(g, "damage_area(8.5, 6.9, 1.5, 9999)", 60);
    if field(g, "combat") != "off" {
        run(g, "end_combat()", 30);
    }
    assert_eq!(ask(g, r#"near(player_x(), player_y(), 2.8).filter(|t| t.kind == "corpse").len()"#), "1", "{} {}", field(g, "corpses"), ask(g, r#"near(player_x(), player_y(), 9).map(|t| t.kind + t.title + t.alive)"#));
    cast(g, "speak-with-dead");
    let mut said = Vec::new();
    for k in [0, 1, 2, 3, 3] {
        answer(g, k);
        said.push(heard(g).join(" "));
    }
    assert!(said.iter().all(|s| !s.is_empty()), "{said:?}");
    assert!(said[4].contains("answered enough"), "{said:?}");
    cast(g, "speak-with-dead");
    assert!(until(g, 200, |g| field(g, "dialog") == "true"), "{}", g.status());
    assert_eq!(heard(g), ["It has said what it had to say."]);
}

#[test]
fn the_gods_answer_a_question_a_day() {
    if !start("the_gods_answer_a_question_a_day") {
        return;
    }
    let tmp = Scratch::new("ms_gods");
    let mut game = meadow(&tmp, "cleric", &["augury", "divination", "commune", "contact-other-plane"], |m| {
        put(m, EntityKind::Character, FOE, "Foe", 26, 6);
    });
    let g = &mut game;
    run(g, r#"give_item("incense", 9)"#, 5);
    // One foe, a hale hero: weal.
    cast(g, "augury");
    frames(g, 5);
    assert_eq!(heard(g), ["The omen: weal. Go on, it will be worth it."]);
    g.world.hero.hp = Some(10);
    // (The next day: they answer for certain again.)
    run(g, "pass_time(24)", 5);
    cast(g, "augury");
    frames(g, 5);
    let said = heard(g).join(" ");
    assert!(said.contains("woe") || said.contains("nobody answers"), "{said}");
    g.world.hero.hp = Some(500);
    // Divination: one question; Commune: three.
    cast(g, "divination");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("Yes. Foe") || said.contains("Yes."), "{said}");
    frames(g, 20);
    assert_eq!(field(g, "dialog"), "false", "one question only");
    assert_eq!(ask(g, r#"item_count("incense")"#), "6");
    cast(g, "commune");
    for k in [1, 2, 3] {
        answer(g, k);
        assert_eq!(heard(g).len(), 1);
    }
    frames(g, 20);
    assert_eq!(field(g, "dialog"), "false");
    // Contact Other Plane: an Intelligence save of 15, five questions or 6d6 and a mind that gives way.
    g.world.person.abilities = Abilities([20, 20, 20, 1, 20, 20]);
    g.world.hero.class = Some(HeroClass { class: "cleric".into(), ..Default::default() });
    let mut broken = false;
    for _ in 0..12 {
        g.world.hero.slots_spent = [0; 9];
        g.world.hero.hp = Some(500);
        cast(g, "contact-other-plane");
        frames(g, 8);
        if g.status().contains(" dialog_options=[]") {
            assert!(heard(g)[0].contains("your mind gives way"));
            frames(g, 5);
            assert!(hero_has(g).contains("Incapacitated"), "{}", hero_has(g));
            assert!(g.world.hero.hp.unwrap() < 500);
            broken = true;
            break;
        }
        answer(g, 4);
        frames(g, 5);
    }
    assert!(broken, "with Intelligence 1 the save fails in the end");
}

#[test]
fn eyes_and_words_go_far() {
    if !start("eyes_and_words_go_far") {
        return;
    }
    let tmp = Scratch::new("ms_eyes");
    let mut game = meadow(&tmp, "wizard", &["clairvoyance", "arcane-eye", "scrying", "locate-creature", "locate-object", "detect-thoughts", "sending"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 9, 6);
        put(m, EntityKind::Prop, "chest", "Chest", 20, 6);
    });
    let g = &mut game;
    // Locate Object and Locate Creature.
    cast(g, "locate-object");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("steps away"), "{said}");
    cast(g, "locate-creature");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("Friend") && said.contains("steps away"), "{said}");
    // Detect Thoughts: read a mind.
    cast(g, "detect-thoughts");
    frames(g, 3);
    assert!(g.bar_pick_row(1));
    at(g, 9.0, 6.0);
    let said = heard(g).join(" ");
    assert!(said.contains("stranger") || said.contains("no thought in words"), "{said}");
    // Clairvoyance: the camera goes there and comes back.
    cast(g, "clairvoyance");
    at(g, 9.0, 4.0);
    assert!(until(g, 400, |g| field(g, "busy") == "false"));
    // Arcane Eye goes on as long as its caster concentrates.
    cast(g, "arcane-eye");
    at(g, 9.0, 4.0);
    assert!(until(g, 400, |g| field(g, "busy") == "false"));
    let eye = ask(g, r#"get_var("magic_eye_x") + " " + get_var("magic_eye_y") + " " + concentrating()"#);
    assert!(eye.split(' ').next().unwrap().parse::<f32>().unwrap() > 7.0, "{eye}");
    press(g, KeyCode::Escape);
    frames(g, 5);
    // Scrying: whom, and the picture. (Its Wisdom is 1: a save of -5 never keeps the eye out.)
    let scry = |g: &mut Game| {
        cast(g, "scrying");
        answer(g, 0);
        frames(g, 5);
        let said = heard(g).join(" ");
        assert!(until(g, 400, |g| field(g, "busy") == "false"));
        said
    };
    assert_eq!(scry(g), "");
    // A caster with no Intelligence to speak of: it keeps the eye out sooner or later, and for the day.
    g.world.person.abilities = Abilities([1; 6]);
    let kept = (0..30).find(|_| scry(g).contains("kept you out"));
    assert!(kept.is_some());
    assert!(scry(g).contains("today at least"));
    run(g, "pass_time(25)", 5);
    assert!(!scry(g).contains("today at least"));
    g.world.person.abilities = Abilities([20; 6]);
    // Sending with nobody waiting; with one who does, they come.
    cast(g, "sending");
    frames(g, 5);
    assert!(heard(g)[0].contains("Nobody who waits"));
}

#[test]
fn a_hut_a_rope_and_a_mansion_give_rest() {
    if !start("a_hut_a_rope_and_a_mansion_give_rest") {
        return;
    }
    let tmp = Scratch::new("ms_rest");
    let mut game = meadow(&tmp, "wizard", &["tiny-hut", "rope-trick", "magnificent-mansion", "fabricate"], |_| {});
    let g = &mut game;
    let hours = |g: &Game| (g.world.clock.day as f32) * 24.0 + g.world.clock.hour;
    let t0 = hours(g);
    cast(g, "rope-trick");
    frames(g, 5);
    heard(g);
    // (The short rest's window opens; left, the hour goes by.)
    frames(g, 5);
    assert!(field(g, "rest").starts_with("short"), "{}", field(g, "rest"));
    press(g, KeyCode::Escape);
    assert!(until(g, 600, |g| hours(g) > t0 + 0.9 && field(g, "busy") == "false"), "a short rest: {}", g.status());
    let t1 = hours(g);
    g.world.hero.hp = Some(100);
    cast(g, "tiny-hut");
    frames(g, 5);
    heard(g);
    assert!(until(g, 900, |g| hours(g) > t1 + 7.0 && field(g, "busy") == "false"), "a long rest: {t1} {}", hours(g));
    frames(g, 20);
    assert!(g.world.hero.hp.unwrap_or(500) >= 500);
    // Fabricate: the smelter's recipes without a smelter.
    g.world.hero.slots_spent = [0; 9];
    cast(g, "fabricate");
    answer(g, 1);
    frames(g, 5);
    assert_ne!(field(g, "crafting"), "-", "{}", g.status());
}

#[test]
fn shapes_of_mist_and_ether_and_their_end() {
    if !start("shapes_of_mist_and_ether_and_their_end") {
        return;
    }
    let tmp = Scratch::new("ms_ether");
    let mut game = meadow(&tmp, "wizard", &["etherealness", "gaseous-form", "blink", "disguise-self", "alter-self", "glibness", "floating-disk"], |m| {
        put(m, EntityKind::Character, FOE, "Foe", 20, 6);
    });
    let g = &mut game;
    // Etherealness: a foe three tiles off sees nobody; cast again it ends, for free.
    cast(g, "etherealness");
    frames(g, 5);
    run(g, r#"place("Foe", 9, 6)"#, 80);
    assert_eq!(field(g, "combat"), "off", "nobody notices them");
    let spent = g.world.hero.slots_spent;
    run(g, r##"for t in near(player_x(), player_y(), 0) { if t.hostile { heal_character(t.target, -9999); } }"##, 5);
    assert!(g.cast_spell("etherealness"));
    frames(g, 5);
    assert_eq!(g.world.hero.slots_spent, spent, "stepping back is free");
    assert!(!hero_has(g).contains("Apart"), "{}", hero_has(g));
    // Gaseous Form ends the same way.
    cast(g, "gaseous-form");
    frames(g, 5);
    assert!(hero_has(g).contains("gaseous-form"), "{}", hero_has(g));
    let spent = g.world.hero.slots_spent;
    assert!(g.cast_spell("gaseous-form"));
    frames(g, 5);
    assert_eq!(g.world.hero.slots_spent, spent);
    // Glibness: a Charisma check never rolls under 15.
    cast(g, "glibness");
    frames(g, 5);
    g.world.person.abilities = Abilities([10; 6]);
    for _ in 0..12 {
        assert_eq!(ask(g, r#"check("persuasion", 15)"#), "true");
    }
    // Floating Disk: 500 pounds more to carry.
    let before = ask(g, "carrying_capacity()").parse::<f32>().unwrap_or(0.0);
    cast(g, "floating-disk");
    frames(g, 5);
    let after = ask(g, "carrying_capacity()").parse::<f32>().unwrap_or(0.0);
    assert!((after - before - 500.0).abs() < 1.0, "{before} {after}");
}

#[test]
fn the_mind_gives_way_in_a_fight() {
    if !start("the_mind_gives_way_in_a_fight") {
        return;
    }
    let tmp = Scratch::new("ms_minds");
    let mut game = room(&tmp, "wizard", 20, &["phantasmal-force", "modify-memory", "maze", "resilient-sphere", "geas"], 200);
    let g = &mut game;
    my_turn(g);
    // Phantasmal Force: 2d8 at the start of each of its turns, until an Investigation check sees through it.
    assert_eq!(g.turn_command("cast phantasmal-force Gob"), "ok");
    frames(g, 5);
    assert!(npc_effects(g).contains("phantasmal-force"), "{}", npc_effects(g));
    let hp = |g: &mut Game| ask(g, r#"hp_of("Gob")"#).parse::<i32>().unwrap();
    let before = hp(g);
    next_turn(g);
    let after = hp(g);
    assert!(after < before, "the phantasm bites: {before} {after}");
    // Maze: no save; it is away, no blow reaches it, and it sits its turn out.
    assert_eq!(g.turn_command("cast maze Gob"), "ok", "{}", g.turn_command("log 10"));
    frames(g, 5);
    assert!(npc_effects(g).contains("maze"), "{}", npc_effects(g));
    assert_ne!(g.turn_command("cast phantasmal-force Gob"), "ok", "nothing reaches it there");
    next_turn(g);
    // Modify Memory: charmed and incapacitated until hurt.
    assert_eq!(g.turn_command("cast modify-memory RatA"), "ok", "{}", g.turn_command("log 10"));
    frames(g, 5);
    assert!(npc_effects(g).contains("incapacitated"), "{}", npc_effects(g));
    // Geas takes a minute to cast: not in a fight.
    next_turn(g);
    assert_ne!(g.turn_command("cast geas RatA"), "ok");
    // Resilient Sphere on an unwilling rat: a Dexterity save.
    assert_eq!(g.turn_command("cast resilient-sphere RatB"), "ok", "{}", g.turn_command("log 10"));
    frames(g, 5);
    assert!(npc_effects(g).contains("resilient-sphere"), "{}", npc_effects(g));
}

#[test]
fn a_hand_reaches_a_lever_and_an_illusion_hides_in_a_fight() {
    if !start("a_hand_reaches_a_lever_and_an_illusion_hides_in_a_fight") {
        return;
    }
    let tmp = Scratch::new("ms_fighthand");
    let mut game = room(&tmp, "wizard", 20, &["blink", "silent-image", "alter-self", "mage-hand", "minor-illusion"], 200);
    let g = &mut game;
    my_turn(g);
    let spent = |g: &Game| g.world.hero.slots_spent[0];
    // Silent Image: something stands there that eyes don't go through.
    let props = |g: &mut Game| g.status().matches("silent-image").count();
    assert_eq!(g.turn_command("cast silent-image 8 6"), "ok");
    frames(g, 5);
    assert_eq!(spent(g), 1);
    assert!(props(g) > 0, "{}", g.status());
    // A script spell with a range is aimed at a tile: the hand finds nothing on the grass, and says so.
    next_turn(g);
    assert_eq!(g.turn_command("cast mage-hand 6 8"), "ok");
    frames(g, 10);
    assert_eq!(heard(g), ["The hand finds nothing there that it could use."]);
    // Alter Self, *Natural Weapons*: 1d6 of the spellcasting ability.
    next_turn(g);
    assert_eq!(g.turn_command("cast alter-self mode natural_weapons"), "ok", "{}", g.turn_command("log 5"));
    frames(g, 5);
    let specs = g.turn_command("specs");
    assert!(specs.contains("1d6+5"), "claws with Intelligence 20: {specs}");
}

#[test]
fn blink_takes_the_caster_out_of_reach_and_back() {
    if !start("blink_takes_the_caster_out_of_reach_and_back") {
        return;
    }
    let tmp = Scratch::new("ms_blink");
    let mut game = room(&tmp, "wizard", 20, &["blink"], 200);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast blink"), "ok");
    let mut away = 0;
    for _ in 0..12 {
        assert_eq!(g.turn_command("end"), "ok");
        frames(g, 2);
        away += hero_has(g).contains("Apart") as u32;
        my_turn(g);
        // Back at the start of the caster's own turn.
        assert!(!hero_has(g).contains("Apart"), "{}", hero_has(g));
    }
    assert!((2..=10).contains(&away), "half of the rounds away: {away}");
}

#[test]
fn a_wish_heals_and_wards_and_makes() {
    if !start("a_wish_heals_and_wards_and_makes") {
        return;
    }
    let tmp = Scratch::new("ms_wish");
    let mut game = meadow(&tmp, "wizard", &["wish"], |_| {});
    let g = &mut game;
    let wish = |g: &mut Game, k: usize| {
        cast(g, "wish");
        frames(g, 3);
        assert!(g.bar_pick_row(k), "{}", field(g, "bar"));
        frames(g, 5);
    };
    // Instant Health.
    g.world.hero.hp = Some(7);
    wish(g, 1);
    assert!(g.world.hero.hp.unwrap_or(500) >= 500);
    // Resistance: Fire, for good.
    wish(g, 4);
    assert!(hero_has(g).contains("wish"), "{}", hero_has(g));
    run(g, "pass_time(2000)", 10);
    assert!(hero_has(g).contains("wish"), "it stays: {}", hero_has(g));
    // Object Creation: diamonds.
    wish(g, 10);
    answer(g, 1);
    frames(g, 10);
    assert_eq!(ask(g, r#"item_count("diamond")"#), "10");
    // Another spell: Control Weather, its own choice after.
    wish(g, 0);
    answer(g, 4);
    answer(g, 1);
    frames(g, 10);
    assert_eq!(ask(g, "weather()"), "rain");
}

#[test]
fn a_shape_is_taken_and_given() {
    if !start("a_shape_is_taken_and_given") {
        return;
    }
    let tmp = Scratch::new("ms_shapes");
    let mut game = room(&tmp, "wizard", 20, &["shapechange", "true-polymorph"], 200);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast shapechange"), "ok", "{}", g.turn_command("log 5"));
    frames(g, 5);
    // (Which shape: the window's list, no construct and no undead in it.)
    let rows = g.turn_command("menu");
    assert!(rows.starts_with("shape") && !rows.to_lowercase().contains("skeleton"), "{rows}");
    assert_eq!(g.turn_command("pick 0"), "ok");
    frames(g, 5);
    assert!(g.world.hero.shape.is_some(), "{}", g.status());
}

#[test]
fn an_invocation_and_a_trait_cast_them_too() {
    if !start("an_invocation_and_a_trait_cast_them_too") {
        return;
    }
    // A tiefling's Thaumaturgy (a cantrip with modes, cast by the species' own action) in a fight: the mode is asked first.
    let tmp = Scratch::new("ms_traits");
    let mut game = room(&tmp, "fighter", 5, &[], 200);
    let g = &mut game;
    g.world.person.race = "tiefling".into();
    frames(g, 3);
    my_turn(g);
    assert_eq!(g.turn_command("class otherworldly-presence mode 0"), "ok", "{}", g.turn_command("log 5"));
    frames(g, 5);
    assert!(hero_has(g).contains("thaumaturgy"), "{}", hero_has(g));
}

#[test]
fn a_monster_casts_modify_memory_on_the_hero() {
    if !start("a_monster_casts_modify_memory_on_the_hero") {
        return;
    }
    // (The rats have it as an ancient green dragon does, and a save nobody makes.)
    let tmp = Scratch::new("ms_monster");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, |p| {
        for c in p.db.characters.iter_mut().filter(|c| c.id == "giant-rat") {
            let s = c.stats.get_or_insert_with(StatBlock::default);
            let list = s.spellcasting.get_or_insert_with(Default::default);
            list.spells = vec![innate("modify-memory", 5, 1), innate("geas", 5, 1), innate("major-image", 3, 1), innate("zone-of-truth", 2, 1)];
            list.dc = 40;
        }
    });
    let g = &mut game;
    my_turn(g);
    for _ in 0..4 {
        if hero_has(g).contains("modify-memory") {
            break;
        }
        next_turn(g);
    }
    assert!(hero_has(g).contains("modify-memory"), "{} | {} | {} | {}", log(g), hero_has(g), field(g, "foes"), field(g, "combat"));
    let l = log(g);
    // Geas takes a minute, a picture and a zone of truth hurt nobody: no monster casts them in a fight.
    assert!(l.contains("Modify Memory") && !["Geas", "Major Image", "Zone of Truth"].iter().any(|s| l.contains(s)), "{l}");
    // Its one cast spent, it comes near and bites (a Geas it can't cast here kept it away once).
    for _ in 0..3 {
        next_turn(g);
    }
    assert!(log(g).contains("(Bite)"), "{}", log(g));
}

#[test]
fn a_message_and_a_double_talk_from_afar() {
    if !start("a_message_and_a_double_talk_from_afar") {
        return;
    }
    let tmp = Scratch::new("ms_message");
    let mut game = meadow(&tmp, "wizard", &["message", "project-image"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 20, 6);
        let greeted = Action::SetVar { name: "greeted".into(), op: VarOp::Add, value: 1 };
        m.entities.last_mut().unwrap().triggers = vec![Trigger { actions: vec![greeted], ..Trigger::new(TriggerOn::Interact) }];
        put(m, EntityKind::Character, "baker", "Baker", 9, 8);
    });
    let g = &mut game;
    let greeted = |g: &mut Game| ask(g, r#"get_var("greeted")"#);
    cast(g, "message");
    at(g, 20.0, 6.0);
    frames(g, 10);
    assert_eq!(greeted(g), "1", "talked to from fourteen tiles off: {}", g.status());
    heard(g);
    cast(g, "message");
    at(g, 8.0, 3.0);
    assert_eq!(heard(g), ["There is nobody there to hear you."]);
    // A merchant answers, its counter stays shut.
    cast(g, "message");
    at(g, 9.0, 8.0);
    assert_eq!(heard(g), ["I hear you. Come to my counter, and we will talk."]);
    frames(g, 10);
    assert_eq!(field(g, "shop"), "None", "{}", g.status());
    // Project Image goes where it is pointed, and on until it meets somebody.
    cast(g, "project-image");
    at(g, 14.0, 4.0);
    assert!(until(g, 400, |g| field(g, "busy") == "false"));
    frames(g, 20);
    assert_eq!(greeted(g), "1");
    assert_eq!(ask(g, "concentrating()"), "project-image");
    at(g, 20.0, 6.0);
    assert!(until(g, 400, |g| field(g, "busy") == "false"));
    frames(g, 30);
    assert_eq!(greeted(g), "2", "the double speaks to who stands there: {}", g.status());
}

/// The one who waits at the meadow's first spawn point.
fn waiting_friend(g: &mut Game) {
    run(g, r#"wait_at("Friend", "spellmeadow")"#, 10);
    assert_eq!(ask(g, "waiting_members().len()"), "1", "{}", g.status());
}

#[test]
fn a_beast_and_a_dream_fetch_who_waits() {
    if !start("a_beast_and_a_dream_fetch_who_waits") {
        return;
    }
    let tmp = Scratch::new("ms_messenger");
    let mut game = meadow(&tmp, "bard", &["animal-messenger", "dream"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 4, 9);
        put(m, EntityKind::Character, FOE, "Foe", 27, 2);
        put(m, EntityKind::Character, "cow", "Cow", 27, 10);
    });
    let g = &mut game;
    cast(g, "animal-messenger");
    frames(g, 5);
    assert_eq!(heard(g), ["No beast is near enough to carry your words."]);
    waiting_friend(g);
    run(g, r#"place("Cow", 8, 6)"#, 10);
    cast(g, "animal-messenger");
    frames(g, 5);
    let said = heard(g).join(" ");
    assert!(said.contains("takes your words"), "{said}");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("I am coming"), "{said}");
    frames(g, 10);
    assert_eq!(ask(g, "party_size()"), "2", "{}", g.status());
    // Dream: a message.
    run(g, r#"leave_party("Friend")"#, 10);
    waiting_friend(g);
    cast(g, "dream");
    frames(g, 3);
    assert!(g.bar_pick_row(0), "{}", field(g, "bar"));
    frames(g, 5);
    answer(g, 0);
    heard(g);
    frames(g, 10);
    assert_eq!(ask(g, "party_size()"), "2", "{}", g.status());
    // Dream: a nightmare. (The foe's Wisdom is 1: its save never reaches the DC of 19.)
    let hp = |g: &mut Game| ask(g, r#"hp_of("Foe")"#).parse::<i32>().unwrap();
    let before = hp(g);
    cast(g, "dream");
    frames(g, 3);
    assert!(g.bar_pick_row(1), "{}", field(g, "bar"));
    frames(g, 5);
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("caught in a nightmare"), "{said}");
    frames(g, 30);
    let lost = before - hp(g);
    assert!((3..=18).contains(&lost), "3d6: {lost} {}", g.status());
}

#[test]
fn the_old_tales_tell_of_what_is_near() {
    if !start("the_old_tales_tell_of_what_is_near") {
        return;
    }
    let tmp = Scratch::new("ms_lore");
    let mut game = meadow(&tmp, "wizard", &["legend-lore"], |m| {
        put(m, EntityKind::Prop, "chest", "Chest", 12, 6);
    });
    let g = &mut game;
    assert!(!g.cast_spell("legend-lore"), "no incense, no tales");
    run(g, r#"give_item("incense", 30)"#, 5);
    cast(g, "legend-lore");
    answer(g, 0);
    let said = heard(g).join(" ");
    assert!(said.contains("old tales speak of") && said.contains("to the east"), "{said}");
    assert_eq!(ask(g, r#"item_count("incense")"#), "5");
}

#[test]
fn a_barrier_is_made_and_the_ground_seems_another() {
    if !start("a_barrier_is_made_and_the_ground_seems_another") {
        return;
    }
    let tmp = Scratch::new("ms_creation");
    let mut game = meadow(&tmp, "wizard", &["creation", "hallucinatory-terrain"], |_| {});
    let g = &mut game;
    // The second and the third on the very tiles of the one before: it goes, and the new one stands there.
    let mut stood = String::new();
    // (Turned to the east, where it is walked against.)
    walks(g, 2);
    run(g, r#"place("player", 6, 6)"#, 3);
    for mode in [0, 1, 1] {
        cast(g, "creation");
        frames(g, 3);
        assert!(g.bar_pick_row(mode), "{}", field(g, "bar"));
        frames(g, 5);
        let areas = field(g, "areas");
        assert!(areas.contains("creation:2:") && areas.contains("+2") && areas.matches("creation").count() == 1, "mode {mode}: {areas}");
        let at = areas.split('@').nth(1).unwrap_or_default().to_string();
        assert!(stood.is_empty() || stood == at, "the same tiles: {stood} {at}");
        stood = at;
    }
    // It stops who walks against it, and gone it leaves the ground as it was.
    let far = walks(g, 60);
    assert!(far < 1.8, "stopped by the barrier: {far}");
    run(g, r#"place("player", 6, 6); pass_time(13)"#, 10);
    assert!(!field(g, "areas").contains("creation"), "{}", field(g, "areas"));
    let far = walks(g, 60);
    assert!(far > 4.0, "the way is free again: {far}");
    run(g, r#"place("player", 14, 6)"#, 20);
    for mode in 0..3 {
        cast(g, "hallucinatory-terrain");
        frames(g, 3);
        assert!(g.bar_pick_row(mode), "{}", field(g, "bar"));
        frames(g, 5);
        let areas = field(g, "areas");
        assert!(areas.contains("hallucinatory-terrain:36:") && areas.contains("+36"), "mode {mode}: {areas}");
    }
}

/// The keys held for `n` frames that walk along a row of tiles, east: how many tiles far the hero (or the one walked) came.
fn walks(g: &mut Game, n: usize) -> f32 {
    let from = walked_x(g);
    inject(&[KeyCode::Right, KeyCode::Down], &[]);
    frames(g, n);
    inject(&[], &[]);
    frames(g, 1);
    walked_x(g) - from
}

/// Where the one walked stands: the friend when it walks alone, else the hero.
fn walked_x(g: &mut Game) -> f32 {
    if field(g, "walking").starts_with("Friend") { friend_x(g) } else { ask(g, "player_x()").parse().unwrap() }
}

fn friend_x(g: &mut Game) -> f32 {
    ask(g, r#"near(0, 0, 0).filter(|t| t.title == "Friend")[0].x"#).parse().unwrap()
}

/// The speed in feet the one whose turn it is has this turn (`combat=ROUND:WHO:MOVED/SPEED:…`).
fn turn_speed(g: &Game) -> u32 {
    field(g, "combat").split(':').nth(2).and_then(|m| m.split('/').nth(1)?.parse().ok()).unwrap_or_else(|| panic!("a turn: {}", field(g, "combat")))
}

fn about(what: &str, a: f32, b: f32) {
    assert!((a - b).abs() < 0.04 * b.max(1.0), "{what}: {a} against {b}");
}

#[test]
fn a_boon_of_speed_counts_while_exploring_and_once_in_a_fight() {
    if !start("a_boon_of_speed_counts_while_exploring_and_once_in_a_fight") {
        return;
    }
    let tmp = Scratch::new("ms_speed");
    let mut game = meadow(&tmp, "wizard", &["longstrider", "phantom-steed", "fire-bolt"], |m| {
        put(m, EntityKind::Character, FOE, "Foe", 28, 1);
        put(m, EntityKind::Character, FRIEND, "Friend", 6, 9);
    });
    let g = &mut game;
    // (Twelve steps, not further: the foe in the east sees ten tiles far.)
    let own = walks(g, 12);
    run(g, r#"place("player", 6, 6)"#, 3);
    assert!(own > 1.0, "{own}");
    // Longstrider: 40 ft instead of 30.
    cast(g, "longstrider");
    about("Longstrider", walks(g, 12), own * 40.0 / 30.0);
    run(g, r#"place("player", 6, 6)"#, 3);
    // Phantom Steed over it: 110 (100 alone).
    cast(g, "phantom-steed");
    frames(g, 3);
    about("both", walks(g, 12), own * 110.0 / 30.0);
    g.world.hero.effects.retain(|a| !a.source.starts_with("longstrider"));
    run(g, r#"place("player", 6, 6)"#, 3);
    about("Phantom Steed", walks(g, 12), own * 100.0 / 30.0);
    run(g, r#"place("player", 6, 6)"#, 3);
    // In a fight the same hundred feet, not more; an attack ends it, and the feet with it.
    run(g, r#"place("Foe", 15, 6); start_combat()"#, 5);
    g.turn_command("fast on");
    my_turn(g);
    assert_eq!(turn_speed(g), 100, "{}", field(g, "combat"));
    run(g, r#"place("Foe", 8, 6)"#, 5);
    assert_eq!(g.turn_command("cast fire-bolt Foe"), "ok", "{}", log(g));
    frames(g, 5);
    assert!(!hero_has(g).contains("phantom-steed"), "{}", hero_has(g));
    next_turn(g);
    assert_eq!(turn_speed(g), 30, "{}", field(g, "combat"));
    run(g, "defeat_enemies()", 60);
    assert!(until(g, 200, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    // Outside a fight damage ends it too.
    run(g, r#"place("player", 6, 6)"#, 3);
    cast(g, "phantom-steed");
    frames(g, 3);
    assert!(hero_has(g).contains("phantom-steed"));
    run(g, r#"heal_character("player", -5)"#, 5);
    assert!(!hero_has(g).contains("phantom-steed"), "{}", hero_has(g));
    about("on foot again", walks(g, 12), own);
    run(g, r#"place("player", 6, 6)"#, 3);

    // A member walked alone, and one that follows.
    run(g, r#"join_party("Friend")"#, 20);
    let boon = r#"cast_spell("longstrider", "Friend", true)"#;
    run(g, r#"place("Friend", 6, 9); walk_alone("Friend")"#, 5);
    let alone = walks(g, 30);
    run(g, r#"place("Friend", 6, 9)"#, 5);
    run(g, boon, 5);
    about("a member alone", walks(g, 30), alone * 40.0 / 30.0);
    run(g, "walk_together()", 5);
    let catches_up = |g: &mut Game| {
        run(g, r#"place("player", 13, 6); place("Friend", 2, 6)"#, 4);
        let from = friend_x(g);
        frames(g, 14);
        friend_x(g) - from
    };
    // (The first time it waits a moment before it follows.)
    catches_up(g);
    let with = catches_up(g);
    g.world.party.members[0].sheet.effects.clear();
    let without = catches_up(g);
    assert!(without > 1.0, "it follows: {without}");
    about("a member following", with, without * 40.0 / 30.0);
}

#[test]
fn in_the_stone_nobody_walks() {
    if !start("in_the_stone_nobody_walks") {
        return;
    }
    let tmp = Scratch::new("ms_stone");
    let mut game = meadow(&tmp, "druid", &["meld-into-stone"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 6, 9);
        put(m, EntityKind::Character, FOE, "Foe", 28, 1);
    });
    let g = &mut game;
    cast(g, "meld-into-stone");
    assert_eq!(g.world.hero.slots_spent, [0; 9], "a ritual");
    frames(g, 5);
    assert!(hero_has(g).contains("Apart"), "{}", hero_has(g));
    // Neither the keys nor a click walk; a foe close by sees nobody.
    assert_eq!(walks(g, 40), 0.0);
    at(g, 10.0, 6.0);
    frames(g, 40);
    assert_eq!(ask(g, "player_x()").parse::<f32>().unwrap().floor(), 6.0);
    run(g, r#"place("Foe", 9, 6)"#, 60);
    assert_eq!(field(g, "combat"), "off");
    run(g, r#"place("Foe", 28, 1)"#, 5);
    // Cast again it is over, for free.
    assert!(g.cast_spell("meld-into-stone"));
    frames(g, 5);
    assert!(!hero_has(g).contains("meld-into-stone"), "{}", hero_has(g));
    assert!(walks(g, 40) > 1.0);
    // A member in the stone stays there when the party goes on, however far.
    run(g, r#"place("player", 6, 6); join_party("Friend")"#, 20);
    run(g, r#"cast_spell("meld-into-stone", "Friend", true)"#, 5);
    let from = friend_x(g);
    run(g, r#"place("player", 25, 9)"#, 60);
    assert_eq!(friend_x(g), from, "{}", g.status());
    g.world.party.members[0].sheet.effects.clear();
    frames(g, 60);
    assert!(friend_x(g) > from + 1.0, "it catches up: {}", friend_x(g));
}

/// Imprisonment cast on a foe in sight with this Wisdom, its fight begun.
fn imprisons(tmp: &Scratch, wisdom: i32) -> Game {
    let mut game = meadow(tmp, "wizard", &["imprisonment"], |m| {
        put(m, EntityKind::Character, FOE, "Foe", 11, 10);
    });
    let g = &mut game;
    let foe = g.project.db.characters.iter_mut().find(|c| c.id == FOE).unwrap();
    foe.stats.as_mut().unwrap().abilities.0[4] = wisdom;
    // It opens the fight, aimed at the foe, and is cast on the hero's first turn.
    // (Six and a half tiles off it has not seen the hero yet; by the squares the spell reaches it.)
    assert_eq!(field(g, "combat"), "off");
    assert!(g.cast_spell("imprisonment"), "{}", g.status());
    g.turn_command("fast on");
    my_turn(g);
    assert_eq!(g.turn_command("cast imprisonment Foe"), "ok", "{}", log(g));
    frames(g, 5);
    println!("{}", log(g));
    game
}

#[test]
fn the_imprisoned_is_gone_and_its_fight_over() {
    if !start("the_imprisoned_is_gone_and_its_fight_over") {
        return;
    }
    let tmp = Scratch::new("ms_prison");
    let mut game = imprisons(&tmp, 1);
    let g = &mut game;
    assert!(until(g, 200, |g| field(g, "combat") == "off"), "the last foe is gone, the fight over: {}", g.status());
    assert_eq!(ask(g, r#"near(0, 0, 0).filter(|t| t.title == "Foe").len()"#), "0");
    assert_eq!(field(g, "corpses"), "-");
    assert!(g.world.hero.xp > 0, "it counts as defeated");
    // For good: the map entered again, it isn't there.
    g.save_game("gone").expect("saved");
    g.finish_writes();
    g.load_game("gone").expect("loads");
    assert!(until(g, 300, |g| field(g, "map") == "spellmeadow" && !g.fading()));
    frames(g, 10);
    assert_eq!(ask(g, r#"near(0, 0, 0).filter(|t| t.title == "Foe").len()"#), "0");
}

#[test]
fn whoever_saves_is_not_imprisoned() {
    if !start("whoever_saves_is_not_imprisoned") {
        return;
    }
    let tmp = Scratch::new("ms_freed");
    let mut game = imprisons(&tmp, 60);
    let g = &mut game;
    assert_ne!(field(g, "combat"), "off", "{}", g.status());
    assert_eq!(ask(g, r#"near(0, 0, 0).filter(|t| t.title == "Foe").len()"#), "1");
    assert!(npc_effects(g).is_empty(), "{}", npc_effects(g));
}

/// The friend, a member, falls dead beside the hero.
#[track_caller]
fn friend_dies(g: &mut Game) {
    run(g, r#"heal_character("Friend", -99999)"#, 60);
    assert!(field(g, "dead").starts_with("Friend:lying@"), "{} {}", field(g, "dead"), g.status());
}

/// The friend's body taken out of its corpse into the hero's bag.
#[track_caller]
fn body_carried(g: &mut Game) {
    let map = field(g, "map");
    let key = g.world.party.dead[0].key();
    let item = rustpg_engine::state::body_item(&key);
    let uid = g.world.maps.corpses[&map].iter().find(|c| c.member == key).expect("its corpse").uid;
    assert_eq!(g.world.maps.containers.get_mut(&map).and_then(|m| m.get_mut(&uid)).unwrap().remove(&item, 1), 1);
    run(g, &format!(r#"give_item("{item}", 1)"#), 5);
    assert_eq!(field(g, "dead"), "Friend:carried>player", "{}", g.status());
}

fn saved_and_loaded(g: &mut Game) {
    g.save_game("kept").expect("saved");
    g.finish_writes();
    g.load_game("kept").expect("loads");
    assert!(until(g, 300, |g| field(g, "map") == "spellmeadow" && !g.fading()));
    frames(g, 10);
}

/// Gentle Repose cast, and what it says.
fn reposes(g: &mut Game) -> Vec<String> {
    cast(g, "gentle-repose");
    frames(g, 5);
    heard(g)
}

#[test]
fn a_body_keeps_for_ten_days() {
    if !start("a_body_keeps_for_ten_days") {
        return;
    }
    let tmp = Scratch::new("ms_repose");
    let mut game = meadow(&tmp, "cleric", &["gentle-repose", "raise-dead", "revivify"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 7, 6);
    });
    let g = &mut game;
    assert_eq!(reposes(g), ["No body of a companion of yours is at hand."]);
    run(g, r#"give_item("diamond", 60); join_party("Friend")"#, 20);
    let days = |g: &mut Game, n: i32| {
        for _ in 0..n {
            run(g, "pass_time(24)", 3);
        }
        g.world.hero.hp = Some(500);
    };
    // Dead for nine days, carried; ten more in the keeping of the spell, saved and loaded in between: Raise Dead's ten are not over.
    friend_dies(g);
    body_carried(g);
    days(g, 9);
    assert_eq!(reposes(g), ["Friend lies there as if asleep. The body will keep for ten days."]);
    days(g, 5);
    saved_and_loaded(g);
    days(g, 5);
    cast(g, "raise-dead");
    frames(g, 5);
    assert_eq!((field(g, "dead").as_str(), ask(g, "party_size()").as_str()), ("-", "2"), "{}", g.status());
    // Without the spell eleven days are too long.
    friend_dies(g);
    body_carried(g);
    days(g, 11);
    cast(g, "raise-dead");
    frames(g, 5);
    assert_eq!(field(g, "dead"), "Friend:carried>player", "{}", g.status());
    // Lying under the spell it doesn't decay, not on a map the party leaves either; Revivify's minute stands still.
    run(g, r#"revive("Friend", 0)"#, 10);
    friend_dies(g);
    reposes(g);
    days(g, 3);
    frames(g, 1300);
    assert!(field(g, "dead").starts_with("Friend:lying@"), "{}", g.status());
    let here = field(g, "map");
    g.transition("village", rustpg_engine::runtime::Arrival::Pos(vec2(20.0 * 32.0, 20.0 * 32.0)));
    assert!(until(g, 400, |g| field(g, "map") == "village" && !g.fading()));
    frames(g, 5);
    assert_eq!(field(g, "dead"), format!("Friend:lying>{here}"));
    g.transition(&here, rustpg_engine::runtime::Arrival::Pos(vec2(6.5 * 32.0, 6.5 * 32.0)));
    assert!(until(g, 400, |g| field(g, "map") == here && !g.fading()));
    frames(g, 5);
    cast(g, "revivify");
    frames(g, 5);
    assert_eq!(field(g, "dead"), "-", "within its minute: {}", g.status());
    // Its days over, a body that lies decays as any.
        friend_dies(g);
    reposes(g);
    days(g, 9);
    assert!(field(g, "dead").starts_with("Friend:lying@"), "{}", g.status());
    days(g, 2);
    assert_eq!(field(g, "dead"), "Friend:gone", "{}", g.status());
}

#[test]
fn whoever_is_raised_where_it_died_can_be_hurt() {
    if !start("whoever_is_raised_where_it_died_can_be_hurt") {
        return;
    }
    let tmp = Scratch::new("ms_raised");
    let mut game = meadow(&tmp, "cleric", &["raise-dead", "cure-wounds"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 7, 6);
    });
    let g = &mut game;
    run(g, r#"give_item("diamond", 60); join_party("Friend")"#, 20);
    let figures = |g: &mut Game| ask(g, r#"near(0, 0, 0).filter(|t| t.title == "Friend").len()"#);
    // By the spell, then by a script (as a temple does), its body taken up each time; no save in between.
    for by in ["spell", "temple"] {
        friend_dies(g);
        body_carried(g);
        if by == "spell" {
            cast(g, "raise-dead");
        } else {
            run(g, r#"revive("Friend", 0)"#, 5);
        }
        frames(g, 5);
        assert_eq!((field(g, "dead").as_str(), ask(g, "party_size()").as_str()), ("-", "2"), "{by}: {}", g.status());
        assert_eq!(figures(g), "1", "{by}: one figure of it");
        run(g, r#"heal_character("Friend", 99999)"#, 5);
        let hp = |g: &Game| crate::areas_and_counts::companion_hp(g, "Friend");
        let whole = hp(g);
        run(g, r#"heal_character("Friend", -3)"#, 5);
        assert_eq!(hp(g), whole - 3, "{by}: hurt by what hurts it: {}", field(g, "companions"));
    }
    friend_dies(g);
}

#[test]
fn a_dead_companion_is_born_again() {
    if !start("a_dead_companion_is_born_again") {
        return;
    }
    let tmp = Scratch::new("ms_reincarnate");
    let mut game = meadow(&tmp, "druid", &["reincarnate"], |m| {
        put(m, EntityKind::Character, FRIEND, "Friend", 7, 6);
    });
    let g = &mut game;
    run(g, r#"join_party("Friend")"#, 20);
    run(g, r#"give_item("diamond", 10); heal_character("Friend", -99999)"#, 60);
    assert!(field(g, "dead").starts_with("Friend:"), "{}", g.status());
    cast(g, "reincarnate");
    frames(g, 10);
    assert_eq!((field(g, "dead"), ask(g, r#"item_count("diamond")"#)), ("-".to_string(), "0".to_string()), "{}", g.status());
    assert_eq!(ask(g, "party_size()"), "2");
}

#[test]
fn a_message_and_a_double_work_in_a_fight_too() {
    if !start("a_message_and_a_double_work_in_a_fight_too") {
        return;
    }
    let tmp = Scratch::new("ms_fightmessage");
    let mut game = room(&tmp, "wizard", 20, &["message", "project-image"], 200);
    let g = &mut game;
    my_turn(g);
    assert_eq!(g.turn_command("cast message 6 8"), "ok", "{}", g.turn_command("log 5"));
    frames(g, 10);
    assert_eq!(heard(g), ["There is nobody there to hear you."]);
    next_turn(g);
    assert_eq!(g.turn_command("cast project-image 6 8"), "ok", "{}", g.turn_command("log 5"));
    assert!(until(g, 400, |g| field(g, "busy") == "false"));
    assert!(!field(g, "said").contains("script"), "{}", field(g, "said"));
}

/// Every spell of 0.46 and the twelve of 0.48 with every mode and every answer its dialogs offer: no function of a script stops with an error, and none
/// that asks for a place is left asking.
#[test]
fn every_mode_and_every_answer_runs_without_an_error() {
    if !start("every_mode_and_every_answer_runs_without_an_error") {
        return;
    }
    const ALL: &[&str] = &[
        "druidcraft", "elementalism", "mage-hand", "mending", "minor-illusion", "prestidigitation", "thaumaturgy", "create-or-destroy-water", "disguise-self",
        "floating-disk", "silent-image", "speak-with-animals", "unseen-servant", "alter-self", "arcane-lock", "augury", "detect-thoughts", "enthrall",
        "locate-animals-or-plants", "locate-object", "phantasmal-force", "rope-trick", "zone-of-truth", "blink", "clairvoyance", "gaseous-form", "major-image",
        "plant-growth", "sending", "speak-with-dead", "speak-with-plants", "tiny-hut", "arcane-eye", "divination", "fabricate", "locate-creature",
        "resilient-sphere", "commune", "commune-with-nature", "contact-other-plane", "geas", "mislead", "modify-memory", "scrying", "seeming", "wind-walk",
        "etherealness", "magnificent-mansion", "control-weather", "glibness", "maze", "shapechange", "true-polymorph", "wish", "message", "animal-messenger",
        "hallucinatory-terrain", "creation", "dream", "legend-lore", "reincarnate", "project-image", "phantom-steed", "meld-into-stone", "gentle-repose", "imprisonment",
        "secret-chest", "demiplane", "instant-summons",
    ];
    let tmp = Scratch::new("ms_all");
    let mut game = meadow(&tmp, "wizard", ALL, |m| {
        put(m, EntityKind::Prop, "chest", "Chest", 9, 6);
        put(m, EntityKind::Prop, "herb_bush", "Bush", 7, 8);
        put(m, EntityKind::Prop, "candle_stand", "Candles", 5, 8);
        put(m, EntityKind::Character, FRIEND, "Friend", 8, 4);
        put(m, EntityKind::Character, "cow", "Cow", 4, 4);
    });
    let g = &mut game;
    run(g, r#"give_item("incense", 400); give_item("diamond", 100); give_item("diamond-dust", 99); give_item("waterskin", 3)"#, 5);
    let mut cast_now = 0;
    for id in ALL {
        let modes = g.project.db.spell(id).unwrap_or_else(|| panic!("no spell {id}")).modes().len().max(1);
        for mode in 0..modes {
            // (Answer 0 to the first choice, 1 to it the next time...: until there is no further one.)
            let (mut k, mut most) = (0, 1);
            while k < most {
                g.world.hero.slots_spent = [0; 9];
                g.world.hero.hp = Some(500);
                g.world.hero.effects.clear();
                if !g.cast_spell(id) {
                    // (Refused with a reason: nobody hurt to mend, nothing to do.)
                    println!("{id}: {}", list(g, "toasts").join(" / "));
                    break;
                }
                cast_now += 1;
                frames(g, 3);
                if modes > 1 {
                    assert!(g.bar_pick_row(mode), "{id} mode {mode}: {}", field(g, "bar"));
                    frames(g, 3);
                }
                // A place, up to three times: the friend's.
                for _ in 0..3 {
                    if field(g, "aiming") != "None" || field(g, "aim") != "-" {
                        at(g, 8.0, 4.0);
                    }
                }
                for n in 0..12 {
                    heard(g);
                    frames(g, 4);
                    let options = list(g, "dialog_options").len();
                    if options == 0 {
                        break;
                    }
                    most = most.max(options.min(12));
                    // (From the sixth question on the last answer: "enough".)
                    answer(g, if n > 5 { options - 1 } else { k.min(options - 1) });
                }
                for _ in 0..4 {
                    if field(g, "aiming") != "None" || field(g, "aim") != "-" || field(g, "loot") != "-" || field(g, "bar").contains(":open") || !field(g, "rest").starts_with("closed") || !matches!(field(g, "crafting").as_str(), "None" | "-") {
                        press(g, KeyCode::Escape);
                        frames(g, 3);
                    }
                }
                assert!(until(g, 600, |g| field(g, "busy") == "false"), "{id} mode {mode} answer {k}: {}", g.status());
                let said = field(g, "said");
                assert!(!said.contains("script"), "{id} mode {mode} answer {k}: {said}");
                k += 1;
            }
        }
    }
    assert!(cast_now > 100, "{cast_now}");
}
