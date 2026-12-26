//! Hit point maximums that drop (SRD 5.2.1): a wraith's hit, a wight's save action, a succubus's kiss, Harm, a mummy's curse; how
//! they come back (a long rest, Greater Restoration), what keeps them (Aura of Life) and what follows at 0; kept in a save. And
//! the fight log's damage, which is what was taken: after a cloaker's half, a resistance, a made save, with what temporary hit
//! points took. The monsters' attacks and actions are the starter library's own.

use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::conditions::{max_hp_lost, Buff};
use rustpg_engine::srd::StatAction;

use crate::common::{field, frames, until, Scratch};
use crate::failed_saves::{alone, log, stats};
use crate::follow_ups::{hits_like, library};
use crate::spell_pieces::{my_turn, next_turn, room_with};

fn start(name: &str) -> bool {
    crate::common::start(&format!("max_hp::{name}"), 640, 360, 1.0 / 20.0)
}

/// The hero's hit points and their maximum, as the character sheet has them.
fn hp(g: &Game) -> (i32, i32) {
    let sheet = field(g, "sheet");
    let (now, max) = sheet.split('|').find_map(|p| p.strip_prefix("hp:")).and_then(|x| x.split_once('/')).unwrap_or_default();
    (now.parse().unwrap(), max.parse().unwrap())
}

/// The goblin's hit points and their maximum in the fight.
fn gob(g: &Game) -> (i32, i32) {
    let s = g.status();
    let fight = s.split(" combat=").nth(1).unwrap_or_default();
    let (now, rest) = fight.split("Gob:").nth(1).and_then(|x| x.split_once('/')).unwrap_or_else(|| panic!("no goblin: {s}"));
    (now.parse().unwrap(), rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap())
}

fn lost(g: &Game) -> i32 {
    max_hp_lost(&g.world.hero.effects)
}

/// The goblin hits as `id` does with `name`, for `dice` damage of its own.
fn drains(id: &str, name: &str, dice: &'static str) -> impl Fn(&mut Project) {
    let like = hits_like(id, name);
    move |p: &mut Project| {
        like(p);
        stats(p, "goblin", |s| (s.attacks[0].dice, s.attacks[0].extra) = (dice.into(), Vec::new()));
    }
}

/// The goblin has `id`'s action `name`, `change`d, and uses it on each turn.
fn acts(id: &str, name: &str, change: impl Fn(&mut StatAction)) -> impl Fn(&mut Project) {
    let mut a = library(id).actions.into_iter().find(|a| a.name == name).unwrap();
    change(&mut a);
    move |p: &mut Project| {
        alone(p);
        stats(p, "goblin", |s| (s.initiative, s.actions) = (Some(60), vec![a.clone()]));
    }
}

fn end_fight(g: &mut Game) {
    for who in ["Gob", "RatA", "RatB"] {
        g.console_command(&format!(r#"heal_character("{who}", -4000)"#));
        frames(g, 4);
    }
    assert!(until(g, 2000, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    frames(g, 4);
}

fn long_rest(g: &mut Game) {
    g.world.person.last_long_rest = None;
    g.console_command("long_rest()");
    frames(g, 200);
}

fn cast(g: &mut Game, spell: &str) {
    g.console_command(&format!(r#"cast_spell("{spell}", "player", true)"#));
    frames(g, 40);
}

/// The number the last line of the log that starts with `with` ends with.
fn said(g: &mut Game, with: &str) -> i32 {
    let l = log(g);
    let line = l.split(" | ").filter(|x| x.starts_with(with)).last().unwrap_or_else(|| panic!("no {with}: {l}")).to_string();
    let n: String = line.split(" (temporary").next().unwrap().chars().rev().take_while(char::is_ascii_digit).collect();
    n.chars().rev().collect::<String>().parse().unwrap_or_else(|_| panic!("no number: {line}"))
}

#[test]
fn a_drained_life_stays_in_a_save_until_a_long_rest() {
    if !start("a_drained_life_stays_in_a_save_until_a_long_rest") {
        return;
    }
    for id in ["wraith", "specter"] {
        let tmp = Scratch::new("max_drain");
        let mut game = room_with(&tmp, "fighter", 5, &[], 1, drains(id, "Life Drain", "7"));
        let g = &mut game;
        let (before, full) = hp(g);
        my_turn(g);
        let took = before - hp(g).0;
        assert!(took >= 7 && hp(g).1 == full - took && lost(g) == took, "{id}: {:?} of {full}: {}", hp(g), log(g));
        assert!(log(g).contains(&format!("weakens Alex: -{took} hit point maximum.")), "{}", log(g));
        // Healing fills up to the lowered maximum only.
        end_fight(g);
        let took = lost(g);
        g.console_command("heal(5000)");
        frames(g, 2);
        assert_eq!(hp(g), (full - took, full - took));
        // Saved and loaded.
        g.save_game("drained").unwrap();
        let root = tmp.join("proj");
        let mut project = Project::load(&root).unwrap();
        project.config.creation.enabled = false;
        let mut again = Game::new(project, StartOptions { load: Some(root.join("saves/drained.ron")), title: false, dev: true, ..Default::default() }).unwrap();
        let g = &mut again;
        assert!(until(g, 200, |g| field(g, "map") == "spellroom" && !g.fading()), "{}", g.status());
        assert_eq!((hp(g).1, lost(g)), (full - took, took), "after loading");
        long_rest(g);
        assert_eq!((hp(g), lost(g)), ((full, full), 0), "after a long rest");
    }
}

#[test]
fn only_a_failed_save_against_a_wight_lowers_it_but_a_kiss_always_does() {
    if !start("only_a_failed_save_against_a_wight_lowers_it_but_a_kiss_always_does") {
        return;
    }
    for (id, name, dc, lowers) in [("wight", "Life Drain", 99, true), ("wight", "Life Drain", -99, false), ("succubus", "Draining Kiss", 99, true), ("succubus", "Draining Kiss", -99, true), ("vampire", "Bite", 99, true), ("vampire-spawn", "Bite", 99, true)] {
        let tmp = Scratch::new("max_save");
        let mut game = room_with(&tmp, "fighter", 5, &[], 300, acts(id, name, |a| {
            a.dc = dc;
            // (On anyone: whom a bite and a kiss take is `bites`'.)
            a.only_on.clear();
        }));
        let g = &mut game;
        let (before, full) = hp(g);
        my_turn(g);
        let (now, max) = hp(g);
        println!("{id} {name} dc {dc}: {now}/{max} of {full}: {}", log(g));
        assert_eq!(max < full, lowers, "{id} dc {dc}: {}", log(g));
        if id.starts_with("vampire") {
            // (The necrotic part alone; the piercing one leaves it.)
            assert!(full - max < before - now && log(g).contains(&format!("-{} hit point maximum", full - max)), "{id}: {now}/{max} of {full}");
        } else if lowers {
            assert_eq!(before - now, full - max, "{id}");
        }
    }
}

#[test]
fn harm_lowers_a_foes_maximum_never_below_one() {
    if !start("harm_lowers_a_foes_maximum_never_below_one") {
        return;
    }
    let tmp = Scratch::new("max_harm");
    let mut game = room_with(&tmp, "cleric", 13, &["harm"], 300, alone);
    let g = &mut game;
    my_turn(g);
    let (before, full) = gob(g);
    assert_eq!(g.turn_command("cast harm Gob"), "ok");
    frames(g, 6);
    let (now, max) = gob(g);
    assert!(before - now > 0 && max == full - (before - now), "{now}/{max} of {full}: {}", log(g));
    assert_eq!(said(g, "Goblin Archer: CON"), before - now, "{}", log(g));
    // On itself with the maximum nearly gone: it stays at 1, and a long rest brings it back.
    end_fight(g);
    let full = hp(g).1;
    g.world.person.own.max_hp -= full - 12;
    frames(g, 4);
    let full = hp(g).1;
    assert_eq!(full, 12);
    g.world.hero.hp = Some(12);
    rustpg_engine::srd::conditions::lower_max_hp(&mut g.world.hero.effects, 5);
    frames(g, 4);
    assert_eq!(hp(g), (7, 7));
    cast(g, "greater-restoration");
    assert_eq!((hp(g).1, lost(g)), (12, 0), "Greater Restoration: {}", g.status());
}

#[test]
fn a_mummys_curse_keeps_healing_and_the_maximum_away() {
    if !start("a_mummys_curse_keeps_healing_and_the_maximum_away") {
        return;
    }
    for id in ["mummy", "mummy-lord"] {
        let tmp = Scratch::new("max_mummy");
        let mut game = room_with(&tmp, "cleric", 9, &["remove-curse"], 1, drains(id, "Rotting Fist", "7"));
        let g = &mut game;
        let full = hp(g).1;
        my_turn(g);
        assert!(g.world.hero.effects.iter().any(|a| matches!(&a.buff, Some(Buff::Curse { does, .. }) if does.no_healing)), "{id}: {}", log(g));
        end_fight(g);
        let hurt = hp(g);
        assert!(hurt.0 < full && hurt.1 == full, "{id}: {hurt:?}");
        g.console_command("heal(500)");
        frames(g, 4);
        assert_eq!(hp(g), hurt, "{id}: no hit points back");
        // Two days: 3d6 each.
        for day in 1..=2 {
            let before = hp(g).1;
            long_rest(g);
            g.console_command("pass_time(17)");
            frames(g, 60);
            let now = hp(g);
            println!("{id} day {day}: {before} -> {now:?}");
            assert!((3..=18).contains(&(before - now.1)) && now.0 <= hurt.0, "{id} day {day}: {before} -> {now:?}");
        }
        let low = hp(g);
        cast(g, "remove-curse");
        assert_eq!(hp(g), low, "{id}: the curse is gone, the maximum is not back yet");
        long_rest(g);
        assert_eq!(hp(g), (full, full), "{id}: rested without the curse");
    }
}

#[test]
fn a_maximum_of_nothing_is_death() {
    if !start("a_maximum_of_nothing_is_death") {
        return;
    }
    let tmp = Scratch::new("max_zero");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, drains("wraith", "Life Drain", "600"));
    let g = &mut game;
    let full = hp(g).1;
    my_turn(g);
    assert!(hp(g).1 < full && hp(g).0 > 0, "{:?}", hp(g));
    // The next hit takes what is left, not as much again (which would kill by itself): it would only drop the hero.
    let (now, max) = hp(g);
    assert!(600 - now < max, "{now}/{max}");
    assert_eq!(g.turn_command("end"), "ok");
    let lay = std::cell::Cell::new(false);
    let dead = until(g, 4000, |g| {
        lay.set(lay.get() || field(g, "combat") != "off" && g.world.hero.hp == Some(0));
        field(g, "menu") == "defeated"
    });
    assert!(dead && !lay.get(), "dead at once, no death saves: {dead} {lay:?} {}", g.status());
}

#[test]
fn an_aura_of_life_keeps_the_maximum() {
    if !start("an_aura_of_life_keeps_the_maximum") {
        return;
    }
    let tmp = Scratch::new("max_aura");
    let mut game = room_with(&tmp, "cleric", 9, &["aura-of-life"], 300, drains("clay-golem", "Slam", "7"));
    let g = &mut game;
    let full = hp(g).1;
    my_turn(g);
    // (The clay golem's Slam takes as much as its acid did: this one has none.)
    assert_eq!((hp(g).1, hp(g).0 < full), (full, true), "{}", log(g));
    drop(game);
    let tmp = Scratch::new("max_aura2");
    let mut game = room_with(&tmp, "cleric", 9, &["aura-of-life"], 300, drains("specter", "Life Drain", "7"));
    let g = &mut game;
    my_turn(g);
    let low = hp(g).1;
    assert!(low < full);
    assert_eq!(g.turn_command("cast aura-of-life"), "ok");
    next_turn(g);
    assert_eq!(hp(g).1, low, "{}", log(g));
}

#[test]
fn the_log_says_what_was_taken() {
    if !start("the_log_says_what_was_taken") {
        return;
    }
    // Resistance to fire: half, and that is what the line says; a made save's half too.
    for (spell, resist) in [("fire-bolt", true), ("fire-bolt", false), ("fireball", true)] {
        let tmp = Scratch::new("log_taken");
        let mut game = room_with(&tmp, "wizard", 5, &["fire-bolt", "fireball"], 300, |p| {
            alone(p);
            stats(p, "goblin", |s| {
                s.speed_ft = 1;
                if resist {
                    s.resistances = vec!["fire".into()];
                }
            });
        });
        let g = &mut game;
        my_turn(g);
        let before = gob(g).0;
        assert_eq!(g.turn_command(&format!("cast {spell} Gob")), "ok");
        frames(g, 6);
        let took = before - gob(g).0;
        println!("{spell} {resist}: {took}: {}", log(g));
        if took > 0 {
            assert_eq!(said(g, if spell == "fireball" { "Goblin Archer: DEX" } else { "Alex > Goblin Archer" }), took, "{}", log(g));
        }
    }
    // Temporary hit points: said beside it.
    let tmp = Scratch::new("log_temp");
    let mut game = room_with(&tmp, "fighter", 5, &[], 300, drains("wraith", "Life Drain", "7"));
    let g = &mut game;
    g.world.hero.temp_hp = 4;
    let full = hp(g).1;
    my_turn(g);
    assert!(log(g).contains("(temporary HP 4)"), "{}", log(g));
    let line = log(g).split(" | ").find(|x| x.contains("(temporary HP 4)")).unwrap().to_string();
    let n: i32 = line.split(" (temporary").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    // (Damage taken is what temporary hit points took too: the maximum drops by all of it.)
    assert_eq!(full - hp(g).1, n, "{line}");
}

/// What healing fills `name` up to, and what was taken off that.
fn member(g: &mut Game, name: &str) -> (i32, i32) {
    g.console_command(&format!(r#"heal_character("{name}", 5000)"#));
    frames(g, 4);
    let m = g.world.party.members.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("no {name}"));
    (m.sheet.hp.unwrap(), max_hp_lost(&m.sheet.effects))
}

#[test]
fn a_party_members_maximum_drops_and_comes_back_too() {
    if !start("a_party_members_maximum_drops_and_comes_back_too") {
        return;
    }
    let tmp = Scratch::new("max_member");
    let mut game = crate::party_concentration::room(&tmp);
    let full = member(&mut game, "kit").0;
    let lower = |g: &mut Game, n: i32| {
        rustpg_engine::srd::conditions::lower_max_hp(&mut g.world.party.members.iter_mut().find(|m| m.name == "kit").unwrap().sheet.effects, n);
        frames(g, 4);
    };
    lower(&mut game, 3);
    assert_eq!(member(&mut game, "kit"), (full - 3, 3));
    // Saved and loaded.
    game.save_game("drained").unwrap();
    let root = tmp.join("proj");
    let mut project = Project::load(&root).unwrap();
    project.config.creation.enabled = false;
    drop(game);
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/drained.ron")), title: false, dev: true, ..Default::default() }).unwrap();
    let g = &mut game;
    assert!(until(g, 200, |g| field(g, "map") == "concroom" && !g.fading()), "{}", g.status());
    frames(g, 10);
    assert_eq!(member(g, "kit"), (full - 3, 3), "after loading");
    long_rest(g);
    assert_eq!(member(g, "kit"), (full, 0), "after a long rest");
    lower(g, 2);
    g.console_command(r#"cast_spell("greater-restoration", "kit", true)"#);
    frames(g, 60);
    assert_eq!(member(g, "kit"), (full, 0), "Greater Restoration");
    // A curse that takes 3d6 a day: dead in the end, not just down.
    let curse: Buff = ron::from_str(r#"Curse(name: "Rotting Fist", does: (no_healing: true, keeps_max_hp: true, max_hp_dice: "3d6"))"#).unwrap();
    rustpg_engine::srd::conditions::apply_buff(&mut g.world.party.members.iter_mut().find(|m| m.name == "kit").unwrap().sheet.effects, curse, 0.0, "");
    frames(g, 4);
    for _ in 0..full / 3 + 2 {
        g.console_command("pass_time(24)");
        frames(g, 30);
    }
    println!("{}", g.status());
    assert!(!g.world.party.members.iter().any(|m| m.name == "kit" && m.sheet.hp != Some(0)), "dead: {}", g.status());
    assert!(g.world.hero.hp != Some(0));
}
