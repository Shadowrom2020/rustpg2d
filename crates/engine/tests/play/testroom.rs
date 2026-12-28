//! A room of its own for a test, and the hands and eyes of its player: a square of grass on a scratch copy of the example
//! project ([`open`]), the characters and events the test puts there, keys and clicks as the player's ([`press`],
//! [`click`]), what a script function answers ([`ask`]), and the parts of `status` that hold spaces ([`list`]).

use rustpg_engine::defs::Behavior;
use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::events::{Action, Trigger, TriggerOn};
use rustpg_engine::gfx::prelude::{vec2, KeyCode, MouseButton, Vec2};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::input::{inject, inject_mouse, MouseInject};
use rustpg_engine::runtime::{Game, StartOptions};
use rustpg_engine::srd::{Abilities, StatBlock};

use crate::common::{example_copy, field, frames, until, Scratch};

/// The foe every room knows: a guard without darkvision whose saves are poor (every ability 1), armour class 1 and hit
/// points to spare, so the dice don't decide what is checked.
pub const FOE: &str = "t_foe";
/// The same, but friendly.
pub const FRIEND: &str = "t_friend";

/// The room `name` (`w` x 12 tiles of grass) with the hero at tile `at`: `map` adds to the map, `project` changes the
/// definitions and settings. No character creator, the food rule off; the dice seeded.
pub fn open(tmp: &Scratch, name: &str, w: u32, at: (i32, i32), map: impl FnOnce(&mut Map), project: impl FnOnce(&mut Project)) -> Game {
    let root = tmp.join("proj");
    example_copy(&root);
    rustpg_engine::srd::dice::seed(11);
    let mut p = Project::load(&root).expect("the example loads");
    p.config.creation.enabled = false;
    let guard = p.db.character("guard").expect("the example's guard").clone();
    for (id, name, hostile, faction) in [(FOE, "Foe", true, "monsters"), (FRIEND, "Friend", false, "")] {
        let mut c = guard.clone();
        (c.id, c.name, c.hostile) = (id.into(), name.into(), hostile);
        if hostile {
            c.faction = faction.into();
        }
        c.triggers.clear();
        // (It stays where the test puts it: a guard strolls about and goes back to its post.)
        c.behavior = if hostile { Behavior::chase(6.0) } else { Behavior::Static };
        let s = c.stats.get_or_insert_with(StatBlock::default);
        (s.abilities, s.ac, s.hp) = (Abilities([1; 6]), 1, 5000);
        p.db.characters.push(c);
    }
    project(&mut p);
    p.db.reindex();
    let mut m = Map::new(name, w, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (w as f32 * 32.0, 12.0 * 32.0), grass);
    map(&mut m);
    rustpg_engine::map::io::save(&m, &root.join(format!("maps/{name}.map"))).unwrap();
    let pos = vec2(at.0 as f32 * 32.0 + 16.0, at.1 as f32 * 32.0 + 16.0);
    let mut game = Game::new(p, StartOptions { map: Some(name.into()), pos: Some(pos), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 300, |g| field(g, "map") == name && !g.fading()), "the test room: {}", game.status());
    frames(&mut game, 5);
    game
}

/// A character or prop of definition `def` named `name` on tile `x`, `y`.
pub fn put(m: &mut Map, kind: EntityKind, def: &str, name: &str, x: i32, y: i32) -> u32 {
    let uid = m.alloc_uid();
    let mut e = EntityInstance::new(uid, kind, def, x as f32 * 32.0 + 16.0, y as f32 * 32.0 + 31.0);
    e.name = name.into();
    m.entities.push(e);
    uid
}

/// An event of the map that the script's `emit("name")` starts, any number of times.
pub fn event(m: &mut Map, name: &str, actions: Vec<Action>) {
    m.triggers.push(Trigger { actions, ..Trigger::new(TriggerOn::Custom { name: name.into() }) });
}

/// The hero's hit points: `hp` of `max`.
pub fn hit_points(game: &mut Game, hp: i32, max: i32) {
    game.world.person.own.max_hp = max;
    game.world.hero.hp = Some(hp);
}

/// One key pressed and let go.
pub fn press(game: &mut Game, key: KeyCode) {
    inject(&[key], &[key]);
    frames(game, 1);
    inject(&[], &[]);
    frames(game, 1);
}

/// The pointer rests on screen point `pos`.
pub fn point(game: &mut Game, pos: Vec2) {
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 2);
}

/// A click at screen point `pos`: the pointer goes there, the button down, then up; it stays there.
pub fn click_with(game: &mut Game, pos: Vec2, button: MouseButton) {
    point(game, pos);
    inject_mouse(Some(MouseInject { pos, pressed: vec![button], down: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, released: vec![button], ..Default::default() }));
    frames(game, 1);
    inject_mouse(Some(MouseInject { pos, ..Default::default() }));
    frames(game, 1);
}

pub fn click(game: &mut Game, pos: Vec2) {
    click_with(game, pos, MouseButton::Left);
}

/// What the Rhai expression `line` answers in the developer console, as text (what it queues runs in the next frames).
/// An error of the script fails the test.
pub fn ask(game: &mut Game, line: &str) -> String {
    let typed = format!("> {line}");
    game.console_command(line);
    let lines = game.console_lines();
    let at = lines.iter().rposition(|l| *l == typed).unwrap_or_else(|| panic!("the console doesn't show {line}"));
    let said: Vec<&str> = lines[at + 1..].iter().map(|l| l.as_str()).filter(|l| !l.ends_with("run when the console is closed")).collect();
    assert!(!said.iter().any(|l| l.starts_with("error: ")), "{line}: {said:?}");
    said.join("\n")
}

/// A line of script whose effect is looked at `n` frames later.
pub fn run(game: &mut Game, line: &str, n: usize) {
    ask(game, line);
    frames(game, n);
}

/// The status field `name` whose value is a list (`name=["a b", "c"]`), its entries.
pub fn list(game: &Game, name: &str) -> Vec<String> {
    let status = game.status();
    let at = status.find(&format!(" {name}=[")).unwrap_or_else(|| panic!("no list {name}= in the status")) + name.len() + 3;
    let rest = &status[at..];
    // (An entry may hold brackets itself: the list ends at the bracket after a quote, or at once.)
    let end = if rest.starts_with(']') { 0 } else { rest.find("\"]").map_or(rest.len(), |k| k + 1) };
    rest[..end].split("\", \"").map(|s| s.trim_matches('"').to_string()).filter(|s| !s.is_empty()).collect()
}

/// The status field `name` whose value is a text in quotes (`dialog_text="Good day."`).
pub fn text(game: &Game, name: &str) -> String {
    let status = game.status();
    let at = status.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("no text {name}= in the status")) + name.len() + 3;
    status[at..].split('"').next().unwrap_or_default().to_string()
}

/// The choices of every level someone has reached, the first of each taken.
pub fn take_levels(game: &mut Game) {
    for _ in 0..20 {
        if game.levelup_command("") == "no level-up" {
            break;
        }
        frames(game, 3);
    }
    frames(game, 5);
}
