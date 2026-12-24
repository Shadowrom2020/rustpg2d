//! Party members are characters of their own outside fights too (0.44, `runtime/member_use.rs`, `Game::actor`): on a
//! scratch copy of the example in a test room, the hero (a cleric with Bless prepared) and Fenwick, the example's gnome
//! wizard (`party_wizard`), joined. Walked alone, Fenwick is the one who acts: the action bar's Cast list and the Spells
//! tab are his (Mage Armor cast spends his slot, not the hero's; the hero's Bless isn't offered); he unpacks the
//! Explorer's Pack of his own bag into his own bag from his window and puts on the backpack that came out of it (his
//! bag grows by its slots; it stays on while its slots hold things; saved and loaded it is still worn); he drinks a
//! potion of his own bag and gives the next one to the hero.

use rustpg_engine::classes::HeroClass;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::gfx::prelude::KeyCode;
use rustpg_engine::inventory::ItemStack;
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::inject;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{field, frames, until, Scratch};

/// The test room: the hero at 3,6 of `fullroom`, a cleric of level 1 with Bless prepared, and Fenwick (the example's
/// `party_wizard`, his Explorer's Pack first in his bag) joined beside him. The clock stands still.
fn room(tmp: &Scratch) -> Game {
    let root = tmp.join("proj");
    crate::common::example_copy(&root);
    rustpg_engine::srd::dice::seed(3);
    let mut m = Map::new("fullroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, EntityKind::Character, "party_wizard", 5.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    e.name = "fen".into();
    m.entities.push(e);
    rustpg_engine::map::io::save(&m, &root.join("maps/fullroom.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"fullroom\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, day: 1, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    project.config.party_size = 4;
    project.config.day_minutes = 0.0;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "party_wizard") {
        c.triggers.clear();
        c.inventory = vec![ItemStack::new("explorers-pack", 1), ItemStack::new("component-pouch", 1), ItemStack::new("potion", 2)];
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "fullroom" && !g.fading()), "the test room: {}", game.status());
    game.world.hero.class = Some(HeroClass { class: "cleric".into(), ..Default::default() });
    game.world.hero.more_classes.clear();
    game.world.hero.level = 1;
    game.world.hero.prepared = vec!["bless".into()];
    game.world.hero_own.max_hp = 40;
    game.world.player_hp = Some(40);
    game.console_command(r#"join_party("fen")"#);
    assert!(until(&mut game, 30, |g| g.world.companions.iter().any(|c| c.name == "fen")), "Fenwick joins: {}", game.status());
    frames(&mut game, 4);
    // His joining line (the hook `party_join`) is read away.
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

/// What Fenwick carries in his bag: item ids with counts.
fn fen_bag(game: &Game) -> String {
    let items = field(game, "npcs");
    items.to_string()
}

/// A field inside `skills={…}`.
fn skills_part(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=")).unwrap_or_else(|| panic!("no {name}= in {status}"));
    status[at + name.len() + 2..].split(' ').next().unwrap_or_default().to_string()
}

/// The open list of the action bar (`bar=…:open=ENTRY[rows]`).
fn bar_list(game: &Game) -> String {
    let status = game.status();
    let at = status.find(" bar=").expect("bar=");
    let rest = &status[at + 5..];
    rest[..rest.find("] ").map_or(rest.len(), |k| k + 1)].to_string()
}

/// Walked alone, Fenwick casts his own spell outside a fight: the Cast list and the Spells tab are his, his slot is
/// spent and not the hero's; walking as a party again, the hero acts.
#[test]
fn a_member_walked_alone_casts_its_own_spells() {
    if !crate::common::start("party_full::a_member_walked_alone_casts_its_own_spells", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_full_cast");
    let mut game = room(&tmp);
    assert_eq!(field(&game, "actor"), "player", "the hero acts first: {}", game.status());
    assert!(skills_part(&game, "spellbook").starts_with("player["), "the hero's spells: {}", skills_part(&game, "spellbook"));
    // (Mage Armor prepared: his definition prepares four others of his spellbook.)
    for c in game.world.companions.iter_mut().filter(|c| c.name == "fen") {
        if !c.sheet.prepared.iter().any(|p| p == "mage-armor") {
            c.sheet.prepared.push("mage-armor".into());
        }
    }
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(&mut game, 3);
    assert_eq!(field(&game, "actor"), "fen", "Fenwick acts: {}", game.status());
    let book = skills_part(&game, "spellbook");
    assert!(book.starts_with("fen[") && book.contains("mage-armor") && !book.contains("bless"), "the Spells tab shows Fenwick's: {book}");
    assert!(game.bar_pick_entry("cast"), "the bar has Cast: {}", bar_list(&game));
    let list = bar_list(&game);
    assert!(list.contains("Mage Armor") && !list.contains("Bless"), "Fenwick's spells, not the hero's: {list}");
    let k = list.split("open=cast[").nth(1).unwrap_or_default().split('|').position(|r| r.contains("Mage Armor")).unwrap_or_else(|| panic!("a Mage Armor row: {list}"));
    let hero_slots = game.world.hero.slots_spent;
    assert!(game.bar_pick_row(k), "Mage Armor picked: {list}");
    frames(&mut game, 5);
    assert_eq!(fen(&game).sheet.slots_spent[0], 1, "Fenwick's level 1 slot is spent: {:?}", fen(&game).sheet.slots_spent);
    assert_eq!(game.world.hero.slots_spent, hero_slots, "the hero's slots stay");
    assert!(field(&game, "npc_effects").contains("mage"), "Fenwick wears Mage Armor: {}", field(&game, "npc_effects"));
    assert!(skills_part(&game, "spellbook").ends_with("1:1/2"), "his slots in the tab: {}", skills_part(&game, "spellbook"));

    // The whole party walks again: the hero acts, the hero's spells are offered.
    game.walk_alone("party").expect("the party walks");
    frames(&mut game, 3);
    assert_eq!(field(&game, "actor"), "player", "the hero acts again: {}", game.status());
    assert!(skills_part(&game, "spellbook").starts_with("player["), "the hero's spells again: {}", skills_part(&game, "spellbook"));
}

/// From his own window Fenwick unpacks the Explorer's Pack into his own bag (the hero gets nothing), puts on the
/// backpack (his bag grows), can't take it off while its slots hold things, and still wears it after saving and
/// loading; he drinks a potion of his own and gives the hero the other.
#[test]
fn a_member_unpacks_wears_a_backpack_and_uses_its_potions() {
    if !crate::common::start("party_full::a_member_unpacks_wears_a_backpack_and_uses_its_potions", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("party_full_bag");
    let mut game = room(&tmp);
    let base = game.project.config.inventory_size as usize;
    assert_eq!(field(&game, "memberbags"), format!("fen:3/{base}"), "Fenwick's bag is the hero's base size: {}", game.status());

    // His window, Enter on the pack (the first slot of his bag): unpacked into his own bag.
    game.console_command(r#"open_companion("fen")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("fen")), "his window opens: {}", game.status());
    press(&mut game, KeyCode::Enter);
    assert!(until(&mut game, 60, |g| field(g, "compwin").contains("small_backpack")), "the pack is unpacked in his bag: {}", field(&game, "compwin"));
    let win = field(&game, "compwin");
    assert!(!win.contains("explorers-pack") && win.contains("bedroll") && win.contains("torchx"), "what the pack held: {win}");
    assert_eq!(game.world.hero.inventory.count("small_backpack") + game.world.hero.inventory.count("bedroll"), 0, "the hero got nothing: {}", fen_bag(&game));

    // Enter on the backpack: worn, the bag grows by its six slots.
    let k = win.split('[').nth(1).unwrap_or_default().split(',').position(|s| s.starts_with("small_backpack")).expect("the backpack in his bag");
    for _ in 0..k {
        press(&mut game, KeyCode::Right);
    }
    press(&mut game, KeyCode::Enter);
    assert!(until(&mut game, 20, |g| field(g, "memberbags").contains("+small_backpack")), "the backpack is worn: {}", field(&game, "memberbags"));
    let bags = field(&game, "memberbags");
    assert!(bags.ends_with(&format!("/{}+small_backpack", base + 6)), "six more slots: {bags}");

    // His bag filled two slots past the base size (a slot still free): the backpack stays on.
    press(&mut game, KeyCode::Escape);
    let used_of = |g: &Game| -> usize { field(g, "memberbags").split(':').nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse().ok()).expect("slots used") };
    let more = base + 2 - used_of(&game);
    game.console_command(&format!(r#"give_item_to("fen", "small_backpack", {more})"#));
    frames(&mut game, 3);
    assert_eq!(used_of(&game), base + 2, "two slots more than the base size: {}", field(&game, "memberbags"));
    game.console_command(r#"open_companion("fen")"#);
    assert!(until(&mut game, 30, |g| field(g, "compwin").starts_with("fen")), "his window opens: {}", game.status());
    // (Tab to the gear, down to the back's slot, Enter takes it off: refused.)
    press(&mut game, KeyCode::Tab);
    press(&mut game, KeyCode::Tab);
    for _ in 0..3 {
        press(&mut game, KeyCode::Down);
    }
    press(&mut game, KeyCode::Enter);
    frames(&mut game, 3);
    assert!(field(&game, "memberbags").contains("+small_backpack"), "the full backpack stays on: {}", field(&game, "memberbags"));
    { let s = game.status(); assert!(s.contains("Make room first"), "the window says why: {}", &s[s.find(" toasts=").unwrap_or(0)..]); }
    press(&mut game, KeyCode::Escape);

    // Saved and loaded: still worn, the bag as big.
    let before = field(&game, "memberbags");
    game.save_game("packed").expect("saved");
    game.load_game("packed").expect("the save loads");
    assert!(until(&mut game, 300, |g| field(g, "map") == "fullroom" && !g.fading()), "loaded: {}", game.status());
    frames(&mut game, 5);
    assert_eq!(field(&game, "memberbags"), before, "the same after loading");

    // His potions: walked alone he drinks one (the choice opens on the one hurt most: him), then gives one to the hero.
    game.console_command(r#"heal_character("fen", -4)"#);
    game.world.player_hp = Some(30);
    game.walk_alone("fen").expect("Fenwick walks alone");
    frames(&mut game, 3);
    let fen_hp = |g: &Game| field(g, "companions").split("fen:").nth(1).and_then(|s| s.split('/').next()).and_then(|n| n.parse::<i32>().ok()).unwrap_or(-1);
    let hurt = fen_hp(&game);
    assert_eq!(game.item_command("use", "potion"), "used");
    assert!(until(&mut game, 30, |g| field(g, "aim") == "heal:fen"), "the choice opens on Fenwick: {}", game.status());
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 60, |g| fen_hp(g) > hurt), "Fenwick drank it: {}", field(&game, "companions"));
    game.console_command(r#"heal_character("fen", 100)"#);
    game.world.player_hp = Some(10);
    frames(&mut game, 3);
    assert_eq!(game.item_command("use", "potion"), "used");
    assert!(until(&mut game, 30, |g| field(g, "aim") == "heal:player"), "the choice opens on the hero: {}", game.status());
    press(&mut game, KeyCode::E);
    assert!(until(&mut game, 60, |g| g.world.player_hp.unwrap_or(0) > 10), "the hero was healed: {:?}", game.world.player_hp);
    frames(&mut game, 5);
    assert!(!field(&game, "npcs").contains("potion"), "both potions came out of his bag: {}", field(&game, "npcs"));
}
