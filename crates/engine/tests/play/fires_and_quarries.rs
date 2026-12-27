//! The fifteenth SRD batch (SRD 5.2.1; the blocks, spells and items are the starter library's own): Banishment out of the world and,
//! for a creature of another plane, for good; Hunter's Mark's new quarry and the search for it; a Ring and a Cloak of Invisibility and
//! Dust of Disappearance; what keeps a spell from being readied; the experience for a foe with a class; whom a summoned creature's
//! aura spares; creatures on fire; a bolt whose number comes when it lands; Wall of Ice's sections seen and gone.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::defs::ItemDef;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::Game;
use rustpg_engine::skills::{SpellDef, SpellPart};
use rustpg_engine::srd::conditions::{self, Buff, ConditionSpec};
use rustpg_engine::srd::{Abilities, Condition, Mode, StatBlock};

use crate::areas_and_counts::{companion_hp, meadow_with};
use crate::common::{field, frames, until, Scratch};
use crate::curses_and_ways::lines;
use crate::enemies_and_slots::{cast, casting};
use crate::failed_saves::{alone, hero, log, on_gob, stats};
use crate::follow_ups::library;
use crate::monster_tricks::held;
use crate::testroom::ask;
use crate::spell_pieces::{menu_rows, my_turn, next_turn, npc_effects, room_with, row_of};

fn start(name: &str) -> bool {
    crate::common::start(&format!("fires_and_quarries::{name}"), 640, 360, 1.0 / 20.0)
}

/// The starter library's item `id`, put into the project.
fn bring(p: &mut Project, ids: &[&str]) {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/starter_library/defs/items.ron");
    let items: Vec<ItemDef> = ron::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    p.db.items.retain(|d| !ids.contains(&d.id.as_str()));
    p.db.items.extend(items.into_iter().filter(|d| ids.contains(&d.id.as_str())));
}

fn hp(g: &Game) -> i32 {
    g.world.hero.hp.unwrap()
}

/// The tile the active character `name` stands on.
fn tile_of(g: &Game, name: &str) -> Option<(i32, i32)> {
    g.named_entity_feet(name).map(|p| (p.x.floor() as i32, p.y.floor() as i32))
}

/// `numbers=`: the last damage numbers shown.
fn numbers(g: &Game) -> String {
    let s = g.status();
    s.split(" numbers=[").nth(1).and_then(|r| r.split(']').next()).expect("numbers= in the status").to_string()
}

/// Everyone hostile on tile `x`, `y` is dealt more than it has.
fn kill(g: &mut Game, x: i32, y: i32) {
    g.console_command(&format!("damage_area({x}.5, {y}.9, 0.5, 5000)"));
    frames(g, 3);
}

/// The hero is given `buff` (nobody's) for an hour.
fn boon(g: &mut Game, buff: Buff) {
    conditions::apply_buff(&mut g.world.hero.effects, buff, 3600.0, "test");
}

fn burns(g: &Game) -> bool {
    conditions::burning(&g.world.hero.effects)
}

fn unseen(g: &Game) -> Option<Option<f32>> {
    g.world.hero.effects.iter().find(|a| a.condition == Some(Condition::Invisible)).map(|a| a.remaining)
}

#[test]
fn banishment_takes_its_target_out_of_the_world() {
    if !start("banishment_takes_its_target_out_of_the_world") {
        return;
    }
    // "must succeed on a Charisma saving throw or be transported to a harmless demiplane for the duration. While there, the target has the
    // Incapacitated condition."
    let tmp = Scratch::new("banish");
    let mut game = casting(&tmp, &["banishment", "fire-bolt", "fireball"], 1, "humanoid");
    let g = &mut game;
    cast(g, "banishment Gob");
    assert!(on_gob(g).contains("incapacitated") && on_gob(g).contains("banishment"), "{} {}", npc_effects(g), log(g));
    // Nothing reaches it there: no blow, no bolt, no fire over the place it left.
    assert_ne!(g.turn_command("attack Gob"), "ok", "{}", log(g));
    next_turn(g);
    assert_ne!(g.turn_command("cast fire-bolt Gob"), "ok", "{}", log(g));
    let whole = g.named_entity_hp("Gob");
    cast(g, "fireball 4 6");
    assert_eq!(g.named_entity_hp("Gob"), whole, "{}", log(g));
    // Somebody else stands where it stood: "the target reappears in the space it left or in the nearest unoccupied space if that space is
    // occupied".
    next_turn(g);
    assert_eq!(g.turn_command("move 4 6"), "ok", "{}", log(g));
    frames(g, 60);
    assert_eq!(field(g, "tile"), "(4,6)", "an empty place: {}", log(g));
    for _ in 0..12 {
        if on_gob(g).is_empty() {
            break;
        }
        next_turn(g);
    }
    assert!(on_gob(g).is_empty(), "a minute: {} {}", npc_effects(g), log(g));
    let t = tile_of(g, "Gob").unwrap();
    assert!(t != (4, 6) && (t.0 - 4).abs().max((t.1 - 6).abs()) == 1, "{t:?} {}", log(g));
    assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
}

#[test]
fn a_banished_fiend_does_not_come_back() {
    if !start("a_banished_fiend_does_not_come_back") {
        return;
    }
    // "If the target is an Aberration, a Celestial, an Elemental, a Fey, or a Fiend, the target doesn't return if the spell lasts for 1
    // minute."
    let tmp = Scratch::new("banish_fiend");
    let mut game = casting(&tmp, &["banishment"], 1, "fiend");
    let g = &mut game;
    cast(g, "banishment Gob slot 5");
    // (Let go before the minute is over it is back.)
    next_turn(g);
    g.console_command(r#"apply_condition("player", "incapacitated", 60); remove_condition("player", "incapacitated")"#);
    frames(g, 4);
    assert!(on_gob(g).is_empty() && tile_of(g, "Gob") == Some((4, 6)), "{} {}", npc_effects(g), log(g));
    let xp = g.world.hero.xp;
    g.world.hero.slots_spent = [0; 9];
    cast(g, "banishment Gob");
    for _ in 0..12 {
        if !lines(g, &["doesn't come back"]).is_empty() {
            break;
        }
        next_turn(g);
    }
    assert_eq!(lines(g, &["Goblin Archer", "doesn't come back"]).len(), 1, "{}", log(g));
    assert_eq!(tile_of(g, "Gob"), None, "{}", log(g));
    assert!(g.world.hero.xp > xp && field(g, "combat") != "off", "beaten, the rats are not: {} {}", g.world.hero.xp, field(g, "combat"));
}

#[test]
fn hunters_mark_finds_a_new_quarry() {
    if !start("hunters_mark_finds_a_new_quarry") {
        return;
    }
    let tmp = Scratch::new("quarry");
    let mut game = casting(&tmp, &["hunters-mark"], 10, "humanoid");
    let g = &mut game;
    let marks = |g: &Game| g.world.hero.effects.iter().filter_map(|a| if let Some(Buff::HitDamage { mark, .. } | Buff::Quarry { mark }) = &a.buff { Some(mark.clone()) } else { None }).collect::<Vec<_>>();
    cast(g, "hunters-mark Gob");
    let first = marks(g);
    assert!(first.len() == 2 && first[0] == first[1] && !first[0].is_empty(), "{first:?}");
    let slots = g.world.hero.slots_spent;
    // "If the target drops to 0 Hit Points before this spell ends, you can take a Bonus Action to move the mark to a new creature": not
    // while it stands.
    next_turn(g);
    g.turn_command("action magic");
    let rows = menu_rows(g).len();
    kill(g, 4, 6);
    // (In the same turn already: it isn't Hex's "on a later turn".)
    g.turn_command("action magic");
    assert_eq!(menu_rows(g).len(), rows + 1, "the row *again*, without a slot: {:?}", menu_rows(g));
    assert_eq!(g.turn_command("pick 0"), "ok", "{:?}", menu_rows(g));
    assert_eq!(g.turn_command("cast hunters-mark RatA slot 0"), "ok", "{}", log(g));
    frames(g, 5);
    let second = marks(g);
    assert!(second.len() == 2 && second[0] == second[1] && second[0] != first[0], "{first:?} {second:?} {}", log(g));
    assert_eq!({ g.world.hero.slots_spent }, slots, "no new slot: {}", log(g));
    assert!(field(g, "concentration").starts_with("hunters-mark"), "{}", field(g, "concentration"));
}

#[test]
fn a_marked_foe_is_found_with_advantage() {
    if !start("a_marked_foe_is_found_with_advantage") {
        return;
    }
    // "You also have Advantage on any Wisdom (Perception or Survival) check you make to find it." On its turn the goblin hides from a hero
    // who can't see (Nimble Escape); then the hero looks for it.
    for marked in [false, true] {
        let tmp = Scratch::new("found");
        let mut game = room_with(&tmp, "ranger", 5, &["hunters-mark"], 900, |p| {
            held(p);
            stats(p, "goblin", |s| s.abilities = Abilities([10, 24, 10, 10, 10, 10]));
        });
        let g = &mut game;
        my_turn(g);
        if marked {
            cast(g, "hunters-mark Gob");
        }
        let mut looked = false;
        for _ in 0..30 {
            g.console_command(r#"apply_condition("player", "blinded", 600)"#);
            let n = lines(g, &["Goblin Archer: hides"]).len();
            next_turn(g);
            g.console_command(r#"remove_condition("player", "blinded")"#);
            if lines(g, &["Goblin Archer: hides"]).len() == n {
                continue;
            }
            // (10 and +5 for Wisdom; 5 more against the quarry.)
            let total = g.world.dice.rolls.iter().rev().find(|r| r.id == "stealth").unwrap().total;
            let passive = if marked { 20 } else { 15 };
            assert_eq!(g.turn_command("action search"), "ok", "{}", log(g));
            let roll = g.world.dice.rolls.iter().rev().find(|r| r.id == "perception").cloned().unwrap();
            if total > passive {
                assert_eq!(roll.mode, if marked { Mode::Advantage } else { Mode::Normal }, "{total} {roll:?}");
                looked = true;
            } else {
                assert_eq!(roll.mode, Mode::Normal, "found before it was looked for ({total}): {roll:?}");
            }
            if looked {
                break;
            }
        }
        assert!(looked || marked, "it never hid well: {}", log(g));
    }
}

#[test]
fn a_ring_and_a_cloak_of_invisibility_hold_through_a_blow() {
    if !start("a_ring_and_a_cloak_of_invisibility_hold_through_a_blow") {
        return;
    }
    let tmp = Scratch::new("ring");
    let mut game = room_with(&tmp, "wizard", 20, &["fire-bolt", "blur"], 900, |p| {
        held(p);
        bring(p, &["ring-of-invisibility", "cloak-of-invisibility"]);
    });
    let g = &mut game;
    my_turn(g);
    for (item, free, lasts) in [("ring-of-invisibility", false, None), ("cloak-of-invisibility", true, Some(3600.0f32))] {
        g.console_command(&format!(r#"give_item("{item}", 1); equip("player", "{item}")"#));
        g.world.hero.attuned.push(item.into());
        frames(g, 3);
        g.world.hero.slots_spent = [0; 9];
        // (Another spell's concentration goes on beside it.)
        cast(g, "blur");
        next_turn(g);
        assert_eq!(g.turn_command(&format!("use {item}")), "ok", "{}", log(g));
        frames(g, 3);
        let left = unseen(g).unwrap_or_else(|| panic!("{item}: {}", log(g)));
        assert!(match (left, lasts) { (None, None) => true, (Some(a), Some(b)) => (b - 10.0..=b).contains(&a), _ => false }, "{item}: {left:?}");
        assert!(field(g, "concentration").starts_with("blur"), "{item}: {}", field(g, "concentration"));
        assert_ne!(g.turn_command("cast fire-bolt Gob"), "ok", "a Magic action: {}", log(g));
        // "You remain Invisible until the ring is removed or until you take a Bonus Action to become visible again": neither a blow nor a
        // spell ends it.
        next_turn(g);
        cast(g, "fire-bolt Gob");
        assert!(unseen(g).is_some(), "{item}: {}", log(g));
        next_turn(g);
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 20);
        assert!(unseen(g).is_some(), "{item}: {}", log(g));
        // Its end is asked of the item again: a Bonus Action the ring's, nothing the hood's.
        assert_eq!(g.turn_command(&format!("use {item}")), "ok", "{}", log(g));
        frames(g, 3);
        assert_eq!(unseen(g), None, "{item}");
        let bar = field(g, "combat");
        next_turn(g);
        assert_eq!(g.turn_command(&format!("use {item}")), "ok", "{item}: {}", log(g));
        frames(g, 3);
        assert!(unseen(g).is_some(), "{item}: {bar}");
        if free {
            // One charge each time.
            assert!(field(g, "charges").contains("cloak-of-invisibility:1/3"), "{}", field(g, "charges"));
        }
        // "until the ring is removed", "cease wearing the cloak".
        g.console_command(&format!(r#"unequip("player", "{}")"#, if free { "cloak" } else { "ring" }));
        frames(g, 3);
        assert_eq!(unseen(g), None, "{item} taken off: {}", log(g));
        next_turn(g);
    }
}

#[test]
fn dust_of_disappearance_hides_everyone_near() {
    if !start("dust_of_disappearance_hides_everyone_near") {
        return;
    }
    // "you and each creature and object within a 10-foot Emanation originating from you have the Invisible condition for 2d4 minutes. The
    // duration is the same for all subjects ... Immediately after an affected creature makes an attack roll, deals damage, or casts a
    // spell, the Invisible condition ends for that creature."
    let tmp = Scratch::new("dust");
    let mut game = room_with(&tmp, "wizard", 20, &["fire-bolt"], 900, |p| {
        held(p);
        bring(p, &["dust-of-disappearance"]);
    });
    let g = &mut game;
    my_turn(g);
    // (It does nothing meanwhile.)
    g.console_command(r#"apply_condition("Gob", "stunned", 600)"#);
    g.console_command(r#"give_item("dust-of-disappearance", 1)"#);
    assert_eq!(g.turn_command("use dust-of-disappearance"), "ok", "{}", log(g));
    frames(g, 5);
    let left = unseen(g).flatten().unwrap_or_else(|| panic!("{}", log(g)));
    let minutes = left / 60.0;
    assert!((1.9..=8.0).contains(&minutes), "{minutes}");
    assert!(on_gob(g).contains("invisible"), "beside the hero: {}", npc_effects(g));
    assert_eq!(npc_effects(g).matches("invisible").count(), 1, "not the rats, 35 feet off: {}", npc_effects(g));
    assert_eq!(ask(g, r#"item_count("dust-of-disappearance")"#), "0", "used up");
    next_turn(g);
    assert!(unseen(g).is_some());
    cast(g, "fire-bolt RatA");
    assert_eq!(unseen(g), None, "{}", log(g));
    assert!(on_gob(g).contains("invisible"), "it did nothing: {} {}", npc_effects(g), log(g));
}

#[test]
fn a_spell_is_readied_as_it_is_cast() {
    if !start("a_spell_is_readied_as_it_is_cast") {
        return;
    }
    // "When you Ready a spell, you cast it as normal": what keeps it from being cast keeps it from being readied, and what a cast ends
    // ends then.
    let ready = |g: &mut Game, what: &str| {
        assert_eq!(g.turn_command("action ready"), "ok", "{}", log(g));
        let k = row_of(g, what);
        g.turn_command(&format!("pick {k}"))
    };
    let tmp = Scratch::new("ready_as_cast");
    let mut game = casting(&tmp, &["fire-bolt", "silence", "antimagic-field", "invisibility"], 10, "humanoid");
    let g = &mut game;
    cast(g, "invisibility player");
    assert!(unseen(g).is_some());
    next_turn(g);
    assert_eq!(ready(g, "Fire Bolt"), "ok", "{}", log(g));
    frames(g, 3);
    assert_eq!(unseen(g), None, "readying is casting: {}", log(g));
    next_turn(g);
    // Slow: "If the creature casts a spell with a Somatic component, there is a 25 percent chance the spell fails".
    let slow: Vec<Buff> = g.project.db.spell("slow").unwrap().parts.iter().filter_map(|p| if let SpellPart::Buff { buff, .. } = p { Some(buff.clone()) } else { None }).filter(|b| matches!(b, Buff::SomaticFails { .. })).collect();
    assert_eq!(slow.len(), 1, "{slow:?}");
    let mut all = slow;
    if let Buff::SomaticFails { percent } = &mut all[0] {
        *percent = 100;
    }
    boon(g, all.remove(0));
    assert_eq!(ready(g, "Fire Bolt"), "ok", "{}", log(g));
    frames(g, 3);
    assert!(field(g, "concentration") == "-", "nothing is held: {} {}", field(g, "concentration"), log(g));
    next_turn(g);
    assert!(lines(g, &["(readied)", "Fire Bolt"]).is_empty(), "{}", log(g));
    g.world.hero.effects.retain(|a| a.source != "test");
    for (spell, why) in [("silence 3 6", "ilen"), ("antimagic-field", "ntimagic")] {
        let tmp = Scratch::new("ready_kept");
        let mut game = casting(&tmp, &["fire-bolt", "silence", "antimagic-field"], 10, "humanoid");
        let g = &mut game;
        cast(g, spell);
        next_turn(g);
        assert_eq!(g.turn_command("action ready"), "ok", "{}", log(g));
        let rows = menu_rows(g);
        let row = rows.iter().find(|r| r.contains("Fire Bolt")).unwrap();
        assert!(row.contains(why), "{spell}: {rows:?}");
        let k = row_of(g, "Fire Bolt");
        assert_ne!(g.turn_command(&format!("pick {k}")), "ok", "{spell}: {}", log(g));
    }
}

#[test]
fn a_foe_with_a_class_gives_what_it_counts() {
    if !start("a_foe_with_a_class_gives_what_it_counts") {
        return;
    }
    let mut gained = Vec::new();
    for level in [0, 1, 8] {
        let tmp = Scratch::new("class_xp");
        let mut game = room_with(&tmp, "fighter", 3, &[], 900, |p| {
            alone(p);
            for c in p.db.characters.iter_mut().filter(|c| c.id == "goblin" && level > 0) {
                (c.class, c.level) = (Some(HeroClass { class: "rogue".into(), ..Default::default() }), level);
            }
        });
        let g = &mut game;
        my_turn(g);
        let d = g.project.db.character("goblin").unwrap().clone();
        let xp = g.world.hero.xp;
        kill(g, 4, 6);
        let got = (g.world.hero.xp - xp) as u32;
        assert_eq!(got, rustpg_engine::srd::encounter::foe_xp(&d), "level {level}");
        gained.push(got);
    }
    // (A challenge rating of a quarter of the level: 50 and 450.)
    assert_eq!((gained[1] - gained[0], gained[2] - gained[0]), (50, 450), "{gained:?}");
}

/// The auras of the library's `id` on a creature of the meadow that does nothing else; every save fails, its dice say 20.
fn auras_of(id: &str) -> Vec<rustpg_engine::srd::StatAura> {
    let mut a = library(id).auras;
    a.iter_mut().for_each(|a| (a.does.dc, a.does.dice) = (99, if a.does.dice.is_empty() { String::new() } else { "20".into() }));
    a
}

#[test]
fn a_summoned_creatures_aura_spares_whom_its_text_spares() {
    if !start("a_summoned_creatures_aura_spares_whom_its_text_spares") {
        return;
    }
    // The azer's Fire Aura takes "each creature of the azer's choice", the salamander's "each creature of the salamander's choice"; the
    // fire elemental's "each creature in a 10-foot Emanation".
    for (id, spares) in [("azer-sentinel", true), ("salamander", true), ("fire-elemental", false)] {
        let auras = auras_of(id);
        assert!(!auras.is_empty(), "{id}");
        let tmp = Scratch::new("summoned_aura");
        let quiet = StatBlock { attacks: Vec::new(), actions: Vec::new(), auras: Vec::new(), ..library("goblin") };
        let mut game = meadow_with(&tmp, (13, 6), [(9, 11), (2, 2)], &quiet, |_| {});
        let g = &mut game;
        // The hero calls it (a spell of the test's): it stands two tiles from the hero and the foe.
        let mut spell: SpellDef = g.project.db.spell("find-familiar").or(g.project.db.spell("animate-dead")).unwrap().clone();
        (spell.id, spell.name, spell.level, spell.material) = ("t-call".into(), "Call".into(), 0, String::new());
        spell.casting = rustpg_engine::skills::SpellCast::Action;
        spell.range = rustpg_engine::skills::SpellRange::Feet(60);
        spell.duration_rounds = 100;
        spell.costly = Default::default();
        spell.parts = vec![SpellPart::Summon { creature: "t_called".into(), count: 1, scale: None, hours: 0 }];
        g.project.db.spells.push(spell);
        let mut c = g.project.db.character("guard_f").unwrap().clone();
        (c.id, c.name) = ("t_called".into(), "Called".into());
        let s = c.stats.as_mut().unwrap();
        (s.auras, s.attacks, s.hp, s.speed_ft, s.actions) = (auras, Vec::new(), 500, 0, Vec::new());
        g.project.db.characters.push(c);
        g.project.db.reindex();
        g.world.hero.prepared.push("t-call".into());
        g.world.hero.spells.insert("t-call".into());
        my_turn(g);
        g.console_command(r#"apply_condition("Gob", "stunned", 600)"#);
        cast(g, "t-call 13 7");
        assert!(field(g, "summons").contains("t_called"), "{} {}", field(g, "summons"), log(g));
        let (foe, burnt) = (g.named_entity_hp("Gob").unwrap(), |g: &mut Game, who: &str| !lines(g, &[&format!("{who}: 20")]).is_empty());
        for _ in 0..12 {
            frames(g, 2);
            if g.named_entity_hp("Gob").unwrap() < foe && (spares || burnt(g, "Alex")) {
                break;
            }
            until(g, 400, |g| ["player", "kit", "fen"].iter().any(|w| field(g, "combat").split(':').nth(1) == Some(w)));
            // (The computer places an aura that takes everyone so that it leaves its friends out: the hero comes near by themselves.)
            if let (false, Some((x, y))) = (spares, tile_of(g, "")) {
                g.turn_command(&format!("move {x} {}", y + 1));
                frames(g, 60);
            }
            g.turn_command("end");
        }
        assert!(burnt(g, "Goblin Archer"), "{id}: its foe is hurt: {}", log(g));
        assert_eq!(!burnt(g, "Alex"), spares, "{id}: its summoner: {:?} {} {}", tile_of(g, ""), field(g, "tile"), log(g));
    }
}

#[test]
fn a_creature_set_alight_burns_until_it_rolls() {
    if !start("a_creature_set_alight_burns_until_it_rolls") {
        return;
    }
    // A magmin's Touch: "If the target is a creature ..., it starts burning." Burning: "takes 1d4 Fire damage at the start of each of its
    // turns. As an action, you can extinguish fire on yourself by giving yourself the Prone condition and rolling on the ground."
    let tmp = Scratch::new("burning");
    let mut touch = library("magmin").attacks[0].clone();
    (touch.bonus, touch.dice) = (90, "0".into());
    let mut game = room_with(&tmp, "fighter", 5, &[], 900, |p| {
        alone(p);
        stats(p, "goblin", |s| (s.initiative, s.speed_ft, s.attacks, s.actions) = (Some(60), 0, vec![touch.clone()], Vec::new()));
    });
    let g = &mut game;
    my_turn(g);
    assert!(burns(g), "{}", log(g));
    // (The touch itself deals 1.)
    let first = 1000 - hp(g);
    assert!((2..=5).contains(&first), "as the turn began: {first} {}", log(g));
    // Touched again it doesn't burn twice.
    next_turn(g);
    let second = 1000 - first - hp(g);
    assert!((2..=5).contains(&second), "{second} {}", log(g));
    assert_eq!(g.world.hero.effects.iter().filter(|a| a.buff == Some(Buff::Burning)).count(), 1);
    assert!(g.world.hero.effects.iter().any(|a| a.badge() == "BRN"), "its own badge, no word cut");
    // The goblin has nothing more to touch with.
    let whole = hp(g);
    assert_eq!(g.turn_command("action grapple"), "ok", "Put out: {}", log(g));
    assert!(!burns(g) && hero(g).contains(&"prone"), "{:?} {}", hero(g), log(g));
    assert_eq!(hp(g), whole);
    assert_ne!(g.turn_command("attack Gob"), "ok", "it was the action: {}", log(g));
    assert!(!lines(g, &["rolls on the ground"]).is_empty(), "{}", log(g));
}

#[test]
fn a_fire_goes_out_by_itself_and_the_ai_rolls_too() {
    if !start("a_fire_goes_out_by_itself_and_the_ai_rolls_too") {
        return;
    }
    let tmp = Scratch::new("burning_ai");
    let mut game = room_with(&tmp, "fighter", 5, &[], 900, |p| {
        held(p);
        bring(p, &["alchemists-fire-flask"]);
        stats(p, "goblin", |s| s.hp = 60);
    });
    let g = &mut game;
    my_turn(g);
    // The flask's fire (thrown: an attack roll against AC 1).
    g.console_command(r#"give_item("alchemists-fire-flask", 5); equip("player", "alchemists-fire-flask")"#);
    frames(g, 3);
    for _ in 0..5 {
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        frames(g, 30);
        if on_gob(g).contains("urning") {
            break;
        }
        next_turn(g);
        g.console_command(r#"equip("player", "alchemists-fire-flask")"#);
        frames(g, 3);
    }
    assert!(on_gob(g).contains("urning"), "{} {}", npc_effects(g), log(g));
    let before = g.named_entity_hp("Gob").unwrap();
    next_turn(g);
    let after = g.named_entity_hp("Gob").unwrap();
    assert!((1..=4).contains(&(before - after)), "{before} {after} {}", log(g));
    assert!(on_gob(g).contains("urning"), "well enough to fight on: {}", log(g));
    // With little left it puts the fire out.
    for _ in 0..30 {
        if !on_gob(g).contains("urning") {
            break;
        }
        next_turn(g);
    }
    assert!(!on_gob(g).contains("urning") && on_gob(g).contains("prone"), "{} {}", npc_effects(g), log(g));
    assert!((1..=8).contains(&g.named_entity_hp("Gob").unwrap()), "{}", log(g));

    // Out of a fight one that burns has beaten it out after a round.
    g.console_command("damage_area(8, 6, 12, 5000)");
    assert!(until(g, 200, |g| field(g, "combat") == "off"), "{}", field(g, "combat"));
    conditions::apply_from(&mut g.world.hero.effects, &ConditionSpec::boon(Buff::Burning, 0.0), "test");
    let whole = hp(g);
    assert!(until(g, 400, |g| !burns(g)), "{:?}", g.world.hero.effects);
    assert!((1..=8).contains(&(whole - hp(g))), "{whole} {}", hp(g));

    // What is immune to fire doesn't burn.
    let tmp = Scratch::new("burning_immune");
    let mut game = room_with(&tmp, "fighter", 5, &[], 900, |p| {
        held(p);
        bring(p, &["alchemists-fire-flask"]);
        stats(p, "goblin", |s| s.immunities = vec!["fire".into()]);
    });
    let g = &mut game;
    my_turn(g);
    g.console_command(r#"give_item("alchemists-fire-flask", 5); equip("player", "alchemists-fire-flask")"#);
    frames(g, 3);
    for _ in 0..3 {
        assert_eq!(g.turn_command("attack Gob"), "ok", "{}", log(g));
        next_turn(g);
        assert!(!on_gob(g).contains("urning"), "{} {}", npc_effects(g), log(g));
        g.console_command(r#"equip("player", "alchemists-fire-flask")"#);
        frames(g, 3);
    }
}

#[test]
fn a_fire_elementals_aura_sets_alight() {
    if !start("a_fire_elementals_aura_sets_alight") {
        return;
    }
    let tmp = Scratch::new("fire_aura");
    let mut b = StatBlock { attacks: Vec::new(), actions: Vec::new(), abilities: Abilities([1; 6]), ..library("fire-elemental") };
    b.multiattack_of.clear();
    b.size = rustpg_engine::srd::Size::Medium;
    let mut game = meadow_with(&tmp, (13, 6), [(15, 7), (20, 6)], &b, |_| {});
    let g = &mut game;
    my_turn(g);
    // "At the end of each of the elemental's turns, each creature in a 10-foot Emanation ... takes 5 (1d10) Fire damage. Creatures and
    // flammable objects in the Emanation start burning."
    assert!(burns(g) && hp(g) < 1000, "{} {}", hp(g), log(g));
    assert!(companion_hp(g, "kit") < 100 && companion_hp(g, "fen") == 100, "{}", log(g));
}

#[test]
fn a_bolts_number_comes_when_it_lands() {
    if !start("a_bolts_number_comes_when_it_lands") {
        return;
    }
    let tmp = Scratch::new("bolt");
    let mut game = casting(&tmp, &["fire-bolt", "scorching-ray"], 1, "humanoid");
    let g = &mut game;
    for (line, who, shots) in [("fire-bolt RatA", "RatA", 1), ("scorching-ray RatB", "RatB", 3)] {
        for _ in 0..6 {
            next_turn(g);
            g.turn_command("fast off");
            g.world.hero.slots_spent = [0; 9];
            let (before, seen) = (g.named_entity_hp(who).unwrap(), numbers(g));
            assert_eq!(g.turn_command(&format!("cast {line}")), "ok", "{}", log(g));
            // The rules are done with, the bolt is in the air: nothing is seen of what it does.
            assert_eq!(g.shots_waiting().len(), shots, "{line}");
            let shown = field(g, "shown");
            assert!(shown != "-", "{line}: {}", log(g));
            assert_eq!(numbers(g), seen, "{line}: {shown}");
            let hit = g.named_entity_hp(who).unwrap() < before;
            assert!(until(g, 100, |g| g.shots_waiting().is_empty()), "{line}");
            assert!(until(g, 3, |g| field(g, "shown") == "-"), "{line}: {}", field(g, "shown"));
            assert_ne!(numbers(g), seen, "{line}: now it is: {}", log(g));
            frames(g, 80);
            g.turn_command("fast on");
            if hit {
                break;
            }
        }
    }
}

#[test]
fn a_wall_of_ice_stands_and_its_broken_sections_are_gone() {
    if !start("a_wall_of_ice_stands_and_its_broken_sections_are_gone") {
        return;
    }
    let tmp = Scratch::new("ice_seen");
    let mut game = casting(&tmp, &["wall-of-ice", "fireball"], 10, "humanoid");
    let g = &mut game;
    cast(g, "wall-of-ice 6 5");
    // (`areas=…+N…`: the pieces of ice standing, one a tile.)
    let pieces = |g: &Game| field(g, "areas").split("wall-of-ice:").nth(1).and_then(|a| a.split('+').nth(1).map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>())).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    let whole = g.breakable_tiles().len();
    assert_eq!(pieces(g), whole, "{}", field(g, "areas"));
    next_turn(g);
    let t = *g.breakable_tiles().iter().min_by_key(|t| (t.0 - 3).abs().max((t.1 - 6).abs())).unwrap();
    cast(g, &format!("fireball {} {}", t.0, t.1));
    let left = g.breakable_tiles().len();
    assert!(left < whole && pieces(g) == left, "{whole} {left} {}", field(g, "areas"));
}

/// The two at the raided cart (one of them with a rogue's class) and the magmin by the depths' pool stay easy for the parties they are for.
#[test]
fn the_examples_new_foes_are_fair() {
    if !start("the_examples_new_foes_are_fair") {
        return;
    }
    let p = Project::load(&crate::common::example()).unwrap();
    let rated = |map: &str, uids: &[u32], level: u32| {
        let m = p.load_map(map).unwrap();
        let of = |uid: &u32| p.db.character(&m.entities.iter().find(|e| e.uid == *uid).unwrap().def).unwrap();
        let xp: u32 = uids.iter().map(|u| rustpg_engine::srd::encounter::foe_xp(of(u))).sum();
        (xp, rustpg_engine::srd::encounter::budgets(level, 4)[0], uids.iter().map(|u| of(u).id.clone()).collect::<Vec<_>>())
    };
    let (xp, low, who) = rated("forest", &[41, 42], 1);
    assert_eq!(who, ["outlaw", "outlaw_cutpurse"]);
    assert_eq!((xp, low), (150, 200));
    assert_eq!(p.db.character("outlaw_cutpurse").unwrap().class.as_ref().unwrap().class, "rogue");
    let (xp, low, who) = rated("mine_depths", &[10], 2);
    assert_eq!((xp, low, who), (100, 400, vec!["magmin".to_string()]));
    // (It bursts as it dies and sets alight whom it touches.)
    let b = p.db.character("magmin").unwrap().stats.clone().unwrap();
    assert!(b.auras.iter().any(|a| a.does.name == "Death Burst") && b.attacks[0].on_hit.iter().any(|h| matches!(h.after.buff, Some(Buff::Burning))));
}
