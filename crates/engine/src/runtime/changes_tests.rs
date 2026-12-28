//! What a new game, a loaded one and a map change take away of what the game keeps between frames and doesn't save, pinned as
//! a table (the whole one, field by field with the reasons, is in `Documentation/architecture.md`, *What a new game, a load
//! and a map change clear*). A real game in the room of `screens_tests.rs`: each thing is made there, the change happens, and
//! the table says whether the thing is still there.

use super::screens_tests::{is_open, open, room, room_map, tick};
use super::*;
use crate::events::GameEvent;
use crate::routes::RouteStep;

/// Name, `new` / `load` / `map`: gone after it, `-` still there. What a line's `map` keeps is meant: it goes with the player, not
/// with the map. (*walked alone* goes with this map because the hero is alone; with a party it stays.)
const TABLE: &str = "\
fight          | new load map
fight's debt   | new load -
someone dying  | new load map
running event  | new load -
queued event   | new load -
common events  | new load -
move route     | new load map
camera move    | new load map
encounter      | new load -
cutscene's dim | new load -
lasting area   | new load map
foe's spell    | new load map
spell's mode   | new load -
sneaking       | new load -
leap           | new load map
furniture ask  | new load -
jammed lock    | new load -
leaving ask    | new load -
rejoin ask     | new load -
revive ask     | new load -
walked alone   | new load map
damage number  | new load map
mood           | new load -
offers         | new load -
HUD hidden     | new load -
worn magic     | new load -
walk order     | new load map
emote          | new load -
dialog         | new load -
shop           | new load map
crafting       | new load map
journal        | new load -
skills         | new load -
inventory      | new load -
script window  | new load -
input box      | new load -
rest           | new load -
scroll text    | new load -
travel         | new load -
image          | new load map
minigame       | new load -
lock menu      | new load map
chasm menu     | new load -
world map      | new load -
action bar     | new load -
";

/// Makes the thing, or (`make` false) says whether it is there.
fn thing(g: &mut Game, name: &str, make: bool) -> bool {
    /// Sets it, or tests it.
    macro_rules! state {
        ($set:expr, $there:expr) => {{
            if make {
                $set;
            }
            $there
        }};
    }
    match name {
        "fight" => state!(
            {
                let e = g.loaded.entities.iter_mut().find(|e| e.def == "merchant_f").expect("the merchant");
                (e.hostile, e.max_hp, e.own_hp) = (true, 10, 10);
                // (Struck: it doesn't run from the fight.)
                let uid = e.uid;
                g.nerves.struck.push(uid);
                assert!(g.start_combat(false, false), "a fight begins")
            },
            g.fight.is_some()
        ),
        "someone dying" => state!(
            {
                g.world.hero.hp = Some(0);
                g.falls_outside_fight(Who::HERO)
            },
            g.anyone_dying()
        ),
        "fight's debt" => state!(g.turns.clock.owed = 6.0, g.turns.clock.owed > 0.0),
        "running event" => state!(g.events.runner.push(&[Action::Wait { seconds: 60.0 }], &ActionCtx::default()), g.events.runner.busy()),
        "queued event" => state!(g.events.pending.push((GameEvent::Custom { name: "left_over".into() }, Source::Broadcast)), g.events.pending.iter().any(|(e, _)| matches!(e, GameEvent::Custom { name } if name == "left_over"))),
        "common events" => state!({ g.events.common.insert("test".into(), Default::default()); }, !g.events.common.is_empty()),
        "move route" => state!({ g.start_route_for(Who::HERO, &[RouteStep::Wait { seconds: 60.0 }], false, false, false); }, !g.events.routes.is_empty()),
        "camera move" => state!({ g.start_camera(&crate::camera::CameraAim::Tile { x: 1, y: 1 }, None, 0.0, Default::default(), 1.0); }, g.cam.is_some()),
        "encounter" => state!((g.roadside.start_fight, g.roadside.stepped_out) = (true, true), g.roadside.start_fight || g.roadside.stepped_out),
        "cutscene's dim" => state!(
            {
                g.dim_to(0.5, 0.0);
                tick(g, &[]);
            },
            g.scene_dimmed()
        ),
        "lasting area" => state!(area(g), !g.areas.is_empty()),
        "foe's spell" => state!({ g.skills.npc_concentration.insert(7, ("bane@7".into(), 60.0)); }, !g.skills.npc_concentration.is_empty()),
        "spell's mode" => state!(g.resolving.mode = 1, g.resolving.mode != 0),
        "sneaking" => state!(g.combat.sneak = true, g.combat.sneak),
        "leap" => state!(g.chasms.leap = Some(chasms::Leap { edge: (3, 3), land: (5, 3), goal: (5, 3), jumped: false }), g.chasms.leap.is_some()),
        "furniture ask" => state!(g.furniture.ask = Some(housing::FurnitureAsk { uid: 1, usable: true }), g.furniture.ask.is_some()),
        "jammed lock" => state!({ g.locks.jams.insert(("village".into(), 1), 1e6); }, !g.locks.jams.is_empty()),
        "leaving ask" => state!(g.party.leaving = Some(("village".into(), Arrival::Pos(Vec2::ZERO))), g.party.leaving.is_some()),
        "rejoin ask" => state!(g.party.rejoin_ask = Some(("village".into(), 1)), g.party.rejoin_ask.is_some()),
        "revive ask" => state!(g.party.reviving = Some((vec!["x".into()], 1)), g.party.reviving.is_some()),
        "walked alone" => state!(g.party.walking = walking::Walking::Alone(Who::HERO), !matches!(g.party.walking, walking::Walking::Party)),
        "damage number" => state!(g.damage_number((vec2(100.0, 100.0), 0.0), 3, juice::NumberKind::Hurt), !g.juice.numbers.is_empty()),
        "mood" => state!({ g.speaking.moods.insert("guard".into(), "angry".into()); }, !g.speaking.moods.is_empty()),
        "offers" => state!(g.quest_watch.offers.push((1, "x".into())), !g.quest_watch.offers.is_empty()),
        "HUD hidden" => state!((g.hud.hidden, g.hud.hidden_by_key) = (true, true), g.hud.hidden || g.hud.hidden_by_key),
        "worn magic" => state!(g.seen.magic = 77, g.seen.magic == 77),
        "walk order" => state!(g.hero_walk_to((8, 6)), g.mouse.order.is_some()),
        "emote" => state!(assert!(g.start_emote(Who::HERO, "surprise", 60.0)), g.loaded.entities.hero.emote.is_some()),
        screen => state!(open(g, screen), is_open(g, screen)),
    }
}

/// Fog around the hero.
fn area(g: &mut Game) {
    let d = g.project.db.spell("fog-cloud").expect("the example has Fog Cloud").clone();
    let fog = d.parts.iter().find_map(|p| if let crate::skills::SpellPart::Lasting { effect: l } = p { Some(l.clone()) } else { None }).expect("its lasting part");
    g.start_area(Who::HERO, &d, 1, None, &fog, 3600.0);
}

#[test]
fn what_a_new_game_a_load_and_a_map_change_clear() {
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(std::env::var("RUSTPG_GPU_TESTS").map_or(true, |v| v != "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    gfx::time::set_fixed_step(Some(0.05));
    let mut g = room();
    let _in = g.put_in_place();
    let g = &mut g;
    // (The saves in a folder of the test's own: this is the repository's example.)
    let saves = std::env::temp_dir().join(format!("rustpg-changes-{}", std::process::id()));
    std::fs::create_dir_all(&saves).unwrap();
    crate::project::set_saves_dir(&g.project.root.clone(), saves.clone());
    std::fs::write(saves.join("there.ron"), "(version: 4, place: (map: \"farmhouse_cellar\", pos: (144.0, 144.0), facing: Up), clock: (hour: 12.0))").unwrap();
    let mut found = String::new();
    for name in TABLE.lines().map(|l| l.split('|').next().unwrap().trim()) {
        let mut row = format!("{name:<14} |");
        for change in ["new", "load", "map"] {
            assert!(thing(g, name, true), "{name} is made: {}", g.status());
            match change {
                "new" => g.reset_world(),
                "load" => g.load_game("there").expect("the save loads"),
                _ => g.enter_map(Map::new("changesroom", 16, 12), Arrival::Pos(vec2(112.0, 112.0))),
            }
            let left = thing(g, name, false);
            row.push_str(&format!(" {}", if left { "-" } else { change }));
            // Back to the room, nothing left over.
            g.reset_world();
            g.events.pending.clear();
            g.saving.resuming = false;
            g.enter_map(room_map(), Arrival::Pos(vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)));
            g.map_change.fade = Fade::None;
            for _ in 0..3 {
                tick(g, &[]);
            }
        }
        found.push_str(&row);
        found.push('\n');
    }
    let _ = std::fs::remove_dir_all(&saves);
    assert!(found == TABLE, "what goes with what (now):\n{found}");
}
