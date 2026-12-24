//! Loose ends of the party (0.44): toasts stack over an open window, members catch, suffer and are cured of contagions
//! as the hero, a greeting names the member who talks (`{speaker}`, `{speaker:sir|madam}`), and a quest's Conditions
//! step is met by whoever of the party carries the key. On a scratch copy of the example in a test room, Edda (the
//! example's dwarf cleric, `party_cleric`) joined beside the hero.

use std::path::Path;

use rustpg_engine::diseases::{Course, DiseaseDef};
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Cond, Condition, Trigger, TriggerOn};
use rustpg_engine::gfx;
use rustpg_engine::gfx::prelude::{KeyCode, MouseButton};
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::{Map, Zone, ZoneKind, ZoneShape};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{EventOwner, Game, StartOptions};
use rustpg_engine::state::Sex;

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero at 3,6 of `endsroom`, Edda (`party_cleric`, a Priest's Pack first in her bag) joined beside
/// him. The clock stands still.
fn room(tmp: &Scratch, edit: impl FnOnce(&mut Project, &mut Map)) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("endsroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_cleric", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "edda".into();
    m.entities.push(e);
    let mut project = Project::load(&root).expect("the example loads");
    edit(&mut project, &mut m);
    rustpg_engine::map::io::save(&m, &root.join("maps/endsroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"endsroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_cleric") {
        c.triggers.clear();
        c.inventory = vec![ItemStack::new("priests-pack", 1)];
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "endsroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero_own.max_hp = 40;
    game.world.player_hp = Some(40);
    game.console_command(r#"join_party("edda")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "edda")), "Edda joins: {}", game.status());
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

/// Keeps a picture of the screen in `RUSTPG_PARTY_SHOT` (when set).
fn keep(name: &str) {
    if let Some(dir) = std::env::var_os("RUSTPG_PARTY_SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        gfx::texture::get_screen_data().export_png(&Path::new(&dir).join(name).to_string_lossy());
    }
}

/// The toasts as `status` says them: (text, top).
fn toasts(game: &Game) -> Vec<(String, f32)> {
    let s = game.status();
    let at = s.find(" toasts=[").expect("toasts= in the status") + " toasts=[".len();
    let list = &s[at..at + s[at..].find(']').unwrap_or(0)];
    list.split("\", \"").map(|t| t.trim_matches('"')).filter(|t| !t.is_empty()).map(|t| {
        let (text, y) = t.rsplit_once('@').unwrap_or((t, "0"));
        (text.to_string(), y.parse().unwrap_or(0.0))
    }).collect()
}

/// Two toasts at once, with Edda's window open: "Edda unpacks the Priest's Pack: …" and "Edda walks alone." stand one
/// under the other, neither covering the other.
#[test]
fn toasts_stack_over_an_open_window() {
    if !crate::common::start("party_ends::toasts_stack_over_an_open_window", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_ends_toasts");
    let mut game = room(&tmp, |_, _| {});
    game.console_command(r#"open_companion("edda")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("edda")), "her window opens: {}", game.status());
    press(&mut game, KeyCode::Enter);
    game.walk_alone("edda").expect("Edda walks alone");
    frames(&mut game, 3);
    let t = toasts(&game);
    keep("toasts.png");
    let at = |text: &str| t.iter().find(|x| x.0.starts_with(text)).map(|x| x.1).unwrap_or_else(|| panic!("no toast {text}: {t:?}"));
    let (unpack, walk) = (at("Edda unpacks the Priest's Pack"), at("Edda walks alone."));
    // (A toast's box is 34 pixels tall at least, with a gap of 6 under it.)
    assert!(walk >= unpack + 40.0, "one under the other: {t:?}");
    // More than four at once: four shown, the rest wait for their turn.
    for who in ["party", "player", "edda"] {
        game.walk_alone(who).expect("the walk changes");
        frames(&mut game, 1);
    }
    frames(&mut game, 2);
    let s = game.status();
    assert!(s.contains("@queued"), "a toast waits: {}", &s[s.find(" toasts=").unwrap_or(0)..]);
}

/// The middle of tile `x, y` clicked with `b` (a right click walks the one walked there and uses what is there).
fn click_tile(game: &mut Game, x: i32, y: i32, b: MouseButton) {
    let pos = game.tile_to_screen(x as f32, y as f32);
    inject_mouse(Some(MouseInject { pos, pressed: vec![b], down: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![b], ..Default::default() }));
    frames(game, 1);
    inject_mouse(None);
    frames(game, 2);
}

/// Edda's hit points and their most (`companions=`'s `edda:HP/MAX`).
fn edda_hp(game: &Game) -> (i32, i32) {
    let s = game.status();
    let list = &s[s.find(" companions=[").expect("companions=")..];
    let at = list.find("\"edda:").expect("Edda in companions=") + 6;
    let rest = &list[at..];
    let (hp, rest) = rest.split_once('/').unwrap();
    let max: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (hp.parse().unwrap(), max.parse().unwrap())
}

/// Edda's level of exhaustion (`npc_effects=`'s `edda:…exhausted N…`, 0 without).
fn edda_exhaustion(game: &Game) -> u32 {
    let s = game.status();
    let Some(at) = s.find(" npc_effects=[") else { return 0 };
    let list = &s[at..at + s[at..].find(']').unwrap_or(0)];
    let Some(e) = list.split('"').find(|e| e.starts_with("edda:")) else { return 0 };
    let e = e.to_lowercase();
    let Some(k) = e.find("exhaust") else { return 0 };
    e[k..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)
}

/// Edda catches a magical contagion in the world (a zone she walks into alone sets *Expose to contagion* off as her: her
/// own save, failed), suffers it as the hero would (its exhaustion, the badge in her window, a hit point maximum lower
/// every 24 hours, kept in her saved record), is cured by an event she sets off (its *Has contagion* condition reads
/// her), and caught again it keeps her exhaustion and her hit points through a long rest, and its course's save after
/// the rest is hers. The hero catches nothing.
#[test]
fn a_member_catches_suffers_and_is_cured_of_a_contagion() {
    if !crate::common::start("party_ends::a_member_catches_suffers_and_is_cured_of_a_contagion", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_ends_contagion");
    let mut game = room(&tmp, |project, m| {
        project.db.diseases.push(DiseaseDef {
            id: "test_plague".into(),
            name: "Test Plague".into(),
            dc: 30,
            exhaustion: 1,
            keeps_exhaustion: true,
            no_natural_healing: true,
            max_hp_loss: "2".into(),
            course: Course::Exhaustion,
            ..Default::default()
        });
        let catch = Trigger { on: TriggerOn::Enter, conditions: vec![], actions: vec![Action::ExposeDisease { disease: "test_plague".into(), save: true }], once: false };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "sick".into(), x: 8, y: 6, w: 1, h: 1, kind: ZoneKind::Trigger, triggers: vec![catch], loot: None, shape: ZoneShape::default() });
        let cure = Trigger { on: TriggerOn::Enter, conditions: vec![Condition::new(Cond::HasDisease { disease: "test_plague".into() })], actions: vec![Action::CureDisease { disease: "test_plague".into() }, Action::SetFlag { name: "cured".into(), value: true }], once: false };
        let uid = m.alloc_uid();
        m.zones.push(Zone { uid, name: "well".into(), x: 8, y: 9, w: 1, h: 1, kind: ZoneKind::Trigger, triggers: vec![cure], loot: None, shape: ZoneShape::default() });
    });
    game.walk_alone("edda").expect("Edda walks alone");
    frames(&mut game, 3);
    let (_, max) = edda_hp(&game);

    // Into the zone: her save fails (DC 30), the contagion shows at once (no onset): its exhaustion, the badge.
    click_tile(&mut game, 8, 6, MouseButton::Left);
    assert!(until(&mut game, 300, |g| field(g, "memberdiseases").contains("edda[test_plague:sick:30/0/-0]")), "Edda caught it: {} at {}", field(&game, "memberdiseases"), field(&game, "companions"));
    assert_eq!(field(&game, "diseases"), "-", "the hero caught nothing");
    assert!(game.status().contains("Edda feels sick: Test Plague."), "her toast: {}", toasts_text(&game));
    assert_eq!(edda_exhaustion(&game), 1, "its exhaustion is hers: {}", game.status());
    game.console_command(r#"open_companion("edda")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("edda")), "her window opens: {}", game.status());
    frames(&mut game, 20);
    keep("contagion-window.png");
    press(&mut game, KeyCode::Escape);

    // A day later her hit point maximum is 2 lower; saved and loaded, it stays so.
    game.world.advance_hours(25.0);
    assert!(until(&mut game, 10, |g| edda_hp(g).1 == max - 2), "two less: {:?} of {max}", edda_hp(&game));
    assert!(game.status().contains("Test Plague weakens Edda: -2 hit point maximum."), "said: {}", toasts_text(&game));
    game.save_game("sick").expect("saved");
    game.load_game("sick").expect("loaded");
    assert!(until(&mut game, 200, |g| field(g, "map") == "endsroom" && !g.fading()), "back: {}", game.status());
    assert!(field(&game, "memberdiseases").contains("edda[test_plague:sick:30/0/-2]"), "kept in her record: {}", field(&game, "memberdiseases"));
    assert_eq!(edda_hp(&game).1, max - 2, "the maximum stays lower after loading");

    // The well cures her (her contagion read by its condition): the maximum comes back, the hit points don't.
    game.walk_alone("edda").expect("Edda walks alone");
    frames(&mut game, 3);
    click_tile(&mut game, 8, 9, MouseButton::Left);
    assert!(until(&mut game, 300, |g| g.world.flag("cured")), "the well's event ran for her: {}", game.status());
    frames(&mut game, 3);
    assert_eq!(field(&game, "memberdiseases"), "edda[-]", "cured");
    assert_eq!(edda_hp(&game), (max - 2, max), "the maximum is back, her hit points as they were");
    assert!(game.status().contains("Edda: Test Plague has ended."), "said: {}", toasts_text(&game));

    // Caught again: a long rest gives her no hit points and keeps its exhaustion; its course's save fails (one more).
    click_tile(&mut game, 8, 6, MouseButton::Left);
    assert!(until(&mut game, 300, |g| field(g, "memberdiseases").contains("edda[test_plague:sick")), "caught again: {}", field(&game, "memberdiseases"));
    let before = edda_exhaustion(&game);
    game.console_command("long_rest()");
    assert!(until(&mut game, 200, |g| g.status().contains("Edda: Test Plague gets worse.")), "her save after the rest: {}", toasts_text(&game));
    assert_eq!(edda_hp(&game).0, max - 2, "no hit points from the rest");
    assert_eq!(edda_exhaustion(&game), before + 1, "kept, and one more: {}", game.status());
    assert_eq!(field(&game, "diseases"), "-", "the hero still has none");
}

/// The toasts shown now.
fn toasts_text(game: &Game) -> String {
    let s = game.status();
    s[s.find(" toasts=").unwrap_or(0)..].to_string()
}

/// The gate guard's greeting (the example's `guard_talk`) names whoever talks to him and addresses them by their own
/// sex: Edda (her definition: female) is "Edda" and "ma'am", the hero (male) himself and "sir".
#[test]
fn a_greeting_names_the_member_who_talks() {
    if !crate::common::start("party_ends::a_greeting_names_the_member_who_talks", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_ends_greeting");
    let mut guard = 0;
    let mut game = room(&tmp, |_, m| {
        guard = m.alloc_uid();
        let mut e = EntityInstance::new(guard, EntityKind::Character, "guard", 9.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
        e.name = "gate_guard".into();
        e.triggers = vec![Trigger { on: TriggerOn::Interact, conditions: vec![], actions: vec![Action::RunScript { function: "guard_talk".into() }], once: false }];
        m.entities.push(e);
    });
    game.world.player_name = "Alex".into();
    game.world.player_sex = Sex::Male;
    game.walk_alone("edda").expect("Edda walks alone");
    frames(&mut game, 3);
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(guard)), "the guard's talk runs");
    assert!(until(&mut game, 120, |g| g.status().contains("dialog_text=\"Halt! Oh, it's you, Edda. Careful in Whisperwood, ma'am - strange lights out there.\"")), "he greets Edda: {}", game.status());
    frames(&mut game, 50);
    keep("greeting-edda.png");
    close(&mut game);
    game.walk_alone("player").expect("the hero walks alone");
    frames(&mut game, 3);
    assert!(game.raise(&TriggerOn::Interact, EventOwner::Entity(guard)), "the guard's talk runs");
    assert!(until(&mut game, 120, |g| g.status().contains("dialog_text=\"Halt! Oh, it's you, Alex. Careful in Whisperwood, sir - strange lights out there.\"")), "he greets the hero: {}", game.status());
    close(&mut game);
}

/// Reads every open dialog away.
fn close(game: &mut Game) {
    for _ in 0..10 {
        if field(game, "dialog") != "true" {
            break;
        }
        press(game, KeyCode::E);
        frames(game, 10);
    }
}

/// The quest strange_lights' first step (*Conditions*: has the key) is met when Edda, walked alone, picks the key up
/// into her own bag: the step reads the whole party.
#[test]
fn a_quest_step_is_met_by_a_members_key() {
    if !crate::common::start("party_ends::a_quest_step_is_met_by_a_members_key", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_ends_quest");
    let mut game = room(&tmp, |_, m| {
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, EntityKind::Item, "key", 8.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0));
    });
    game.console_command(r#"start_quest("strange_lights")"#);
    frames(&mut game, 3);
    close(&mut game);
    let stage = |g: &mut Game| {
        g.console_command(r#"set_var("st", quest_stage("strange_lights"))"#);
        frames(g, 2);
        g.world.var("st")
    };
    assert_eq!(stage(&mut game), 0, "the quest waits for the key");
    game.walk_alone("edda").expect("Edda walks alone");
    frames(&mut game, 3);
    click_tile(&mut game, 8, 6, MouseButton::Right);
    assert!(until(&mut game, 300, |g| g.status().contains("Edda takes ")), "Edda picks the key up: {}", toasts_text(&game));
    assert_eq!(game.world.hero.inventory.count("key"), 0, "into her bag, not the hero's");
    let mut moved = false;
    for _ in 0..12 {
        frames(&mut game, 10);
        close(&mut game);
        if stage(&mut game) >= 1 {
            moved = true;
            break;
        }
    }
    keep("quest-step-by-member.png");
    assert!(moved, "the step is met by her key: stage {}", stage(&mut game));
}
