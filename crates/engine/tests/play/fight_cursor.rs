//! The turn's cursor at the hero's first turn of a fight (`runtime/turns`): it starts on the
//! hero's own tile and stays there while the pointer rests, as at every later turn; it follows the
//! pointer once that moves. (It jumped to the resting pointer one frame into the first turn: the
//! pointer's last place was not known when the fight began.) The "Fight!" toast stands below the turn
//! order bar. On a scratch copy of the example with
//! a test room: the hero and a foe, the fight started by a script. The pointer on the foe outlines it
//! in the foe's colour (`outline=foe`).

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The cursor's tile in `combat=` (`R:WHO:…@X,Y[…]`), and whose turn it is.
fn cursor(game: &Game) -> (String, String) {
    let c = field(game, "combat");
    let who = c.split(':').nth(1).unwrap_or_default().to_string();
    let at = c.split('@').next_back().and_then(|s| s.split('[').next()).unwrap_or_default().to_string();
    (who, at)
}

#[test]
fn the_cursor_stays_on_the_hero_at_the_first_turn_until_the_pointer_moves() {
    if !crate::common::start("fight_cursor::the_cursor_stays_on_the_hero_at_the_first_turn_until_the_pointer_moves", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("fight_cursor");
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(5);
    let mut m = Map::new("cursortest", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    let uid = m.alloc_uid();
    let mut foe = EntityInstance::new(uid, EntityKind::Character, "cursor_foe", 9.0 * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
    foe.name = "Foe".into();
    m.entities.push(foe);
    rustpg_engine::map::io::save(&m, &root.join("maps/cursortest.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let (hx, hy) = (3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0);
    let text = format!("(version: 3, flags: [], vars: {{}}, inventory: (slots: []), entities: {{}}, fired: [], current_map: \"cursortest\", player_pos: ({hx:.1}, {hy:.1}), player_facing: Right, hour: 12.0)");
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    // (The example's guard as a foe.)
    let mut foe = project.db.character("guard").expect("the example's guard").clone();
    (foe.id, foe.name, foe.hostile, foe.faction) = ("cursor_foe".into(), "Foe".into(), true, "monsters".into());
    foe.triggers.clear();
    project.db.characters.push(foe);
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");

    // The pointer rests over another tile of the room from the start.
    assert!(until(&mut game, 200, |g| field(g, "map") == "cursortest" && !g.fading()), "the test room: {}", game.status());
    let resting = game.tile_to_screen(6.0, 10.0);
    inject_mouse(Some(MouseInject { pos: resting, ..Default::default() }));
    frames(&mut game, 2);
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    // The "Fight!" toast stands below the turn order bar and its round line (it covered them until 0.42).
    assert!(until(&mut game, 20, |g| field(g, "toasts").contains("Fight!@")), "the fight's toast: {}", field(&game, "toasts"));
    let toasts = field(&game, "toasts");
    let y: f32 = toasts.split("Fight!@").nth(1).and_then(|r| r.split('"').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("toasts={toasts}"));
    assert!(y >= 72.0, "the fight's toast at y {y}, over the turn order bar (it ends at 72): toasts={toasts}");
    assert!(until(&mut game, 1200, |g| cursor(g).0 == "player"), "the hero's first turn: {}", field(&game, "combat"));
    let hero = field(&game, "tile");
    let hero = hero.trim_matches(|c| c == '(' || c == ')').to_string();
    // On the hero's tile, and still there frame after frame while the pointer rests.
    for k in 0..20 {
        assert_eq!(cursor(&game), ("player".to_string(), hero.clone()), "frame {k} of the hero's first turn: the cursor on the hero");
        frames(&mut game, 1);
    }
    // The pointer moves: the cursor follows it.
    let moved = game.tile_to_screen(5.0, 9.0);
    inject_mouse(Some(MouseInject { pos: moved, ..Default::default() }));
    frames(&mut game, 2);
    assert_eq!(cursor(&game).1, "5,9", "the cursor follows the pointer once it moves");
    assert_eq!(field(&game, "outline"), "-", "open ground: no outline");
    // On the foe: outlined as a foe (0.42).
    let (fx, fy) = game.nearest_enemy_tile().expect("the foe");
    inject_mouse(Some(MouseInject { pos: game.tile_to_screen(fx, fy), ..Default::default() }));
    frames(&mut game, 2);
    assert_eq!(field(&game, "outline"), "foe", "the pointer on the foe at {fx},{fy}: {}", field(&game, "combat"));
    inject_mouse(None);
}
