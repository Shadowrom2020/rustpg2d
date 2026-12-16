//! A monster's initiative is its stat block's (SRD 5.2.1, "Initiative +7 (17)": `StatBlock::initiative`), not its
//! DEX modifier (`Game::who_initiative`): on a scratch copy of the example, a test room with two giant rats, one whose
//! block says +40 and one -40 (a d20 can't make up the difference), and a fight started there.

use rustpg_engine::entity::{EntityInstance, EntityKind};
use rustpg_engine::map::Map;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

use crate::common::{example_copy, field, until, Scratch};

#[test]
fn a_monster_rolls_initiative_with_its_stat_blocks_bonus() {
    if !crate::common::start("initiative::a_monster_rolls_initiative_with_its_stat_blocks_bonus", 640, 360, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("initiative");
    let root = tmp.join("proj");
    example_copy(&root);
    let mut m = Map::new("initiative", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (def, name, x) in [("rat_quick", "Quick", 9.0), ("rat_slow", "Slow", 10.0)] {
        let uid = m.alloc_uid();
        let mut rat = EntityInstance::new(uid, EntityKind::Character, def, x * 32.0 + 16.0, 6.0 * 32.0 + 31.0);
        rat.name = name.into();
        m.entities.push(rat);
    }
    rustpg_engine::map::io::save(&m, &root.join("maps/initiative.map")).unwrap();
    std::fs::create_dir_all(root.join("saves")).unwrap();
    let text = "(version: 3, flags: [], vars: {}, inventory: (slots: []), entities: {}, fired: [], current_map: \"initiative\", player_pos: (112.0, 208.0), player_facing: Right, day: 1, hour: 12.0)";
    std::fs::write(root.join("saves/start.ron"), text).unwrap();
    let mut project = Project::load(&root).expect("the example loads");
    let rat = project.db.character("giant-rat").expect("the example's giant rat").clone();
    for (id, name, bonus) in [("rat_quick", "Quick", 40), ("rat_slow", "Slow", -40)] {
        let mut def = rat.clone();
        (def.id, def.name) = (id.into(), name.into());
        def.triggers.clear();
        def.stats.as_mut().expect("the giant rat's stat block").initiative = Some(bonus);
        project.db.characters.push(def);
    }
    project.db.reindex();
    let mut game = Game::new(project, StartOptions { load: Some(root.join("saves/start.ron")), title: false, dev: true, ..Default::default() }).expect("the game starts");
    assert!(until(&mut game, 200, |g| field(g, "map") == "initiative" && !g.fading()), "the test room: {}", game.status());
    game.console_command("start_combat()");
    assert!(until(&mut game, 600, |g| field(g, "combat") != "off"), "a fight: {}", game.status());
    // The fight log's "Fight! Initiative:" and the order with each one's roll: "Quick 58, Alex 14, Slow -27".
    let log = game.turn_command("log 40");
    let order = log.split(" | ").skip_while(|l| !l.contains("Initiative:")).nth(1).unwrap_or_else(|| panic!("the order in the log: {log}")).to_string();
    let rolls: Vec<(String, i32)> = order.split(", ").map(|p| {
        let (name, roll) = p.rsplit_once(' ').unwrap();
        (name.trim_end_matches(" ~").to_string(), roll.parse().unwrap())
    }).collect();
    assert_eq!(rolls.first().map(|r| r.0.as_str()), Some("Quick"), "+40 goes first: {order}");
    assert_eq!(rolls.last().map(|r| r.0.as_str()), Some("Slow"), "-40 goes last: {order}");
    assert!(rolls[0].1 >= 41 && rolls.last().unwrap().1 <= -20, "d20 + 40 and d20 - 40 (the rats' DEX is +2): {order}");
}
