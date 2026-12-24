//! A small game built from an empty project through the editor's AI agent server, as an agent
//! builds one, then played through: the example built from an empty project by an agent through
//! the server reaches a play-test (a check of `scripts/ci/smoke.sh`).
//!
//! *Lantern Glen*: the glen (its ground painted with library materials, a cottage and a pond
//! from the library's structures, woods scattered) where Warden Elm asks, in a dialog with a
//! choice, to open the way to the Whispering Grove: the quest *The Way to the Grove* with two
//! steps (the key from the old chest by the pond, a prop that opens and gives it; then the
//! grove itself, a second map joined by a transition, whose *Map enter* event runs a script that
//! sets the flag the second step waits for). German beside English. Then the project check, a
//! picture of each map, and a play-test: the hero talks to the warden, takes the quest, opens the
//! chest, walks into the grove, and the quest is done, all read from the game's `status` lines;
//! a second, short run in German.
//!
//! It makes everything it needs under WORK (wiped first): a fresh asset library (filled with the
//! starter library as a new one is: a build from source takes `assets/starter_library`, else
//! `RUSTPG_STARTER_PACK`), the editor's settings, a home folder; it starts the editor without a
//! window and without a project (`rustpg-editor --headless --mcp PORT`, beside this example in
//! `target/debug`, or `BIN`), makes the empty project WORK/game with the tool `create_project`
//! (`basics: false`: what `project empty` makes) and stops the editor at the end. The pictures are kept in WORK: `glen.png`,
//! `grove.png` (the maps as the editor draws them) and `play-end.png` (the game at the end).
//!
//! ```sh
//! cargo build -p rustpg-game -p rustpg-editor && cargo build -p rustpg-editor --example mcp_build
//! target/debug/examples/mcp_build target/scratch/mcp-build [PORT [walk]]
//! ```
//!
//! With `walk` after the port it then walks the server's other tools on the game it built, as
//! `mcp_smoke` does on the example (`common::walk`): `scripts/ci/smoke.sh` runs it so.
//!
//! The play-test opens the game's window (under Xvfb in `scripts/ci/smoke.sh`, with
//! `RUSTPG_ALLOW_SOFTWARE=1`). Prints one PASS / FAIL line per check and exits with 1 when
//! something failed.

mod common;

use common::{call, call_again, colours, is_error, pngs, text, Checks, SAID_UNKNOWN};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The editor started for the build; stopped when this ends, however it ends.
struct Editor(std::process::Child);

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The uid in a reply "… with uid 12."
fn uid_in(reply: &str) -> Option<u64> {
    let at = reply.find("with uid ")? + "with uid ".len();
    reply[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// A field of a game's `status` line: `quests=[…]`, `inv={…}`, `dialog_text="…"`, `map=glen`.
fn field(line: &str, name: &str) -> String {
    let Some(at) = line.find(&format!(" {name}=")) else { return String::new() };
    let rest = &line[at + name.len() + 2..];
    let end = match rest.chars().next() {
        Some('"') => rest[1..].find('"').map_or(rest.len(), |i| i + 2),
        Some(open @ ('[' | '{')) => {
            let close = if open == '[' { ']' } else { '}' };
            let mut depth = 0;
            rest.char_indices().find(|&(_, c)| {
                depth += (c == open) as i32 - (c == close) as i32;
                depth == 0
            }).map_or(rest.len(), |(i, _)| i + 1)
        }
        _ => rest.find(' ').unwrap_or(rest.len()),
    };
    rest[..end].to_string()
}

/// The `status` lines of a play-test's reply.
fn statuses(reply: &str) -> Vec<String> {
    reply.lines().filter(|l| l.starts_with("[autoplay] ") && l.contains(" map=")).map(str::to_string).collect()
}

/// What the agent translates into German: its own texts (the library's assets keep theirs).
const GERMAN: &[(&str, &str)] = &[
    ("Lantern Glen", "Laternental"),
    ("Glen", "Tal"),
    ("Grove", "Hain"),
    ("Warden Elm", "Hüter Elm"),
    ("Welcome to the glen, {player}. The old way east has been shut for years.", "Willkommen im Tal, {player}. Der alte Weg nach Osten ist seit Jahren verschlossen."),
    ("Will you open the way to the Whispering Grove?", "Öffnest du den Weg zum Flüsterhain?"),
    ("I will.", "Das mache ich."),
    ("Not now.", "Jetzt nicht."),
    ("Thank you! The key lies in the old chest by the pond.", "Danke! Der Schlüssel liegt in der alten Truhe am Teich."),
    ("Come back when you are ready.", "Komm wieder, wenn du bereit bist."),
    ("The grove breathes again. Thank you, {player}.", "Der Hain atmet wieder. Danke, {player}."),
    ("The chest is by the pond; the path east leads to the grove.", "Die Truhe steht am Teich; der Weg nach Osten führt zum Hain."),
    ("Under old leaves lies an iron key.", "Unter altem Laub liegt ein eiserner Schlüssel."),
    ("The chest is empty.", "Die Truhe ist leer."),
    ("Old Chest", "Alte Truhe"),
    ("Grove Key", "Hainschlüssel"),
    ("An old iron key with moss in its teeth. It opens the way to the Whispering Grove.", "Ein alter eiserner Schlüssel mit Moos im Bart. Er öffnet den Weg zum Flüsterhain."),
    ("The Way to the Grove", "Der Weg zum Hain"),
    ("Warden Elm asked me to open the old way to the Whispering Grove, east of the glen.", "Hüter Elm hat mich gebeten, den alten Weg zum Flüsterhain östlich des Tals zu öffnen."),
    ("Find the grove key in the old chest by the pond.", "Finde den Hainschlüssel in der alten Truhe am Teich."),
    ("Follow the path east into the Whispering Grove.", "Folge dem Weg nach Osten in den Flüsterhain."),
    ("The trees whisper as you step into the grove.", "Die Bäume flüstern, als du den Hain betrittst."),
];

/// The warden's dialog: a greeting, the question with two answers, the quest started on the
/// first; later what to do next, and thanks once it is done.
fn warden_triggers() -> Value {
    let say = |text: &str| json!({"Dialog": {"speaker": "Warden Elm", "text": text}});
    let quest_is = |check: &str| json!([{"cond": {"Quest": {"quest": "grove_way", "check": check, "stage": 0}}, "negate": false}]);
    json!([{"on": "Interact", "conditions": [], "once": false, "actions": [
        {"If": {"conditions": quest_is("NotStarted"),
            "then": [
                say("Welcome to the glen, {player}. The old way east has been shut for years."),
                {"Choice": {"speaker": "Warden Elm", "text": "Will you open the way to the Whispering Grove?", "options": ["I will.", "Not now."], "var": "warden_answer"}},
                {"If": {"conditions": [{"cond": {"Var": {"name": "warden_answer", "op": "Eq", "value": 0}}, "negate": false}],
                    "then": [{"Quest": {"quest": "grove_way", "op": "Start", "stage": 0}}, say("Thank you! The key lies in the old chest by the pond.")],
                    "otherwise": [say("Come back when you are ready.")]}}],
            "otherwise": [{"If": {"conditions": quest_is("Completed"),
                "then": [say("The grove breathes again. Thank you, {player}.")],
                "otherwise": [say("The chest is by the pond; the path east leads to the grove.")]}}]}}]}])
}

const GROVE_SCRIPT: &str = "// The Whispering Grove: arriving does the second step of the warden's quest (it waits for the flag).\nfn enter_grove() {\n    if !flag(\"reached_grove\") {\n        set_flag(\"reached_grove\", true);\n        say(\"The trees whisper as you step into the grove.\");\n    }\n}\n";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let work = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| std::env::temp_dir().join("rustpg-mcp-build").display().to_string()));
    let port = std::env::args().nth(2).unwrap_or_else(|| "7744".into());
    let work = std::path::absolute(&work)?;
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let game = work.join("game");
    // The editor without a project: the agent makes it.
    let editor = start_editor(&work, &port)?;
    let client = common::connect(&port).await?;
    let mut c = Checks::default();
    let started = std::time::Instant::now();

    // ------------------------------------------------------------ the empty project
    let tools = client.list_all_tools().await?;
    c.check("tools/list", tools.len() >= 70, format!("{} tools", tools.len()));
    let r = call_again(&client, "project_info", json!({})).await?;
    c.check("project_info: no project open yet", text(&r).contains("create_project"), text(&r));
    // (As `project empty` makes it: one map "start" with a spawn, nothing else.)
    let r = call(&client, "create_project", json!({"path": game.display().to_string(), "basics": false})).await?;
    c.check("create_project: an empty project, opened", text(&r).starts_with("Made the project") && game.join("project.ron").is_file(), text(&r));
    let r = call_again(&client, "project_info", json!({})).await?;
    c.check("project_info: an empty project", text(&r).contains("Maps (1):") && text(&r).contains("0 items, 0 props, 0 characters"), text(&r).replace('\n', " | "));
    let r = call_again(&client, "pack_list", json!({"read_sources": false})).await?;
    c.check("pack_list: the starter library is installed in the new library", text(&r).contains("(id rustpg2d.starter)"), text(&r).replace('\n', " | "));

    // ------------------------------------------------------------ assets from the library
    let lib = |kind: &str, ids: &[&str]| ids.iter().map(|id| json!({"kind": kind, "id": id})).collect::<Vec<_>>();
    let mut assets = lib("material", &["grass", "forest_path", "forest_floor", "meadow"]);
    assets.extend(lib("scatter", &["forest", "wild_plants", "rocks"]));
    assets.extend(lib("character", &["hero", "elder"]));
    assets.extend(lib("item", &["key"]));
    assets.extend(lib("texture", &["glow"]));
    let r = call(&client, "library_add", json!({"assets": assets})).await?;
    c.check("library_add: materials, scatter sets, the hero, the elder's look, the key's icon, a texture", text(&r).starts_with("Added to the project:") && !is_error(&r), text(&r));
    let mut assets = lib("structure", &["cottage", "pond", "pine_grove", "campsite"]);
    assets.extend(lib("prop", &["chest"]));
    let r = call(&client, "pack_to_project", json!({"pack": "rustpg2d.starter", "assets": assets})).await?;
    c.check("pack_to_project: structures and the chest's models from the starter pack", text(&r).starts_with("Added to the project:") && !is_error(&r), text(&r));

    // ------------------------------------------------------------ the glen (the empty project's map)
    let r = call(&client, "rename", json!({"kind": "map", "old": "start", "new": "glen"})).await?;
    c.check("rename the map start to glen", !is_error(&r), text(&r));
    let r = call(&client, "resize_map", json!({"map": "glen", "width": 32, "height": 22})).await?;
    c.check("resize_map glen", !is_error(&r), text(&r));
    let r = call(&client, "fill_ground", json!({"map": "glen", "material": "grass", "x": 1, "y": 1})).await?;
    c.check("fill_ground grass", text(&r).starts_with("Filled "), text(&r));
    let r = call_again(&client, "get_map", json!({"map": "glen", "collision": false, "ground": false})).await?;
    let spawn = text(&r).lines().find(|l| l.starts_with("Z ") && l.contains("\"start\" spawn")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok());
    c.check("get_map: the spawn zone", spawn.is_some(), text(&r).replace('\n', " | "));
    let r = call(&client, "update_zone", json!({"map": "glen", "uid": spawn.unwrap_or(1), "patch": {"x": 4, "y": 11}})).await?;
    c.check("update_zone: the spawn moved to the road's start", !is_error(&r), text(&r));
    let r = call(&client, "set_project_config", json!({"patch": {"name": "Lantern Glen", "start_map": "glen", "start_spawn": "start", "player": "hero", "srd": true, "progression": {"enabled": true}}})).await?;
    c.check("set_project_config: name, start, the hero, SRD content, experience", text(&r).starts_with("Project settings changed:") && !text(&r).contains("Project warning: No player"), text(&r).replace('\n', " | "));
    let r = call(&client, "paint_ground", json!({"map": "glen", "material": "forest_path", "lines": [{"points": [[0, 11.5], [10, 11.5], [16, 10.5], [32, 10.5]], "width": 2}, {"points": [[9.5, 8], [10, 11]], "width": 1.2}]})).await?;
    c.check("paint_ground: the road", text(&r).starts_with("Painted "), text(&r));
    let r = call(&client, "paint_ground", json!({"map": "glen", "material": "meadow", "circles": [[22, 5, 2.5], [5, 16, 2.5], [27, 15, 2]]})).await?;
    c.check("paint_ground: meadows", text(&r).starts_with("Painted "), text(&r));
    for (s, x, y) in [("cottage", 6, 3), ("pond", 17, 14)] {
        let r = call(&client, "place_structure", json!({"map": "glen", "structure": s, "x": x, "y": y})).await?;
        c.check(&format!("place_structure {s}"), text(&r).starts_with("Placed structure"), text(&r));
    }
    let r = call(&client, "scatter", json!({"map": "glen", "set": "forest", "circles": [[2, 3, 2.5], [26, 3, 3.5], [3, 19, 2.5], [29, 18, 2.5]], "seed": 7})).await?;
    c.check("scatter: woods", text(&r).starts_with("Scattered "), text(&r));
    let r = call(&client, "scatter", json!({"map": "glen", "set": "wild_plants", "circles": [[14, 16, 2], [22, 6, 2], [5, 15, 1.5]], "seed": 3})).await?;
    c.check("scatter: plants", text(&r).starts_with("Scattered "), text(&r));
    let r = call(&client, "scatter", json!({"map": "glen", "set": "rocks", "circles": [[23, 7, 2], [14, 19, 1.5]], "seed": 5})).await?;
    c.check("scatter: rocks", text(&r).starts_with("Scattered ") && !text(&r).starts_with("Scattered 0 "), text(&r));

    // ------------------------------------------------------------ the grove, a second map
    let r = call(&client, "create_map", json!({"name": "grove", "width": 24, "height": 18, "fill": "forest_floor"})).await?;
    c.check("create_map grove", text(&r).starts_with("Created map \"grove\""), text(&r));
    let r = call(&client, "add_zone", json!({"map": "grove", "name": "start", "kind": "Spawn", "x": 3, "y": 9, "w": 1, "h": 1})).await?;
    c.check("add_zone: the grove's spawn", text(&r).starts_with("Added zone"), text(&r));
    let r = call(&client, "paint_ground", json!({"map": "grove", "material": "forest_path", "lines": [{"points": [[0, 9], [8, 9], [12, 8]], "width": 2}], "circles": [[13, 8, 2.5]]})).await?;
    c.check("paint_ground: the grove's path and clearing", text(&r).starts_with("Painted "), text(&r));
    // (A camp on the clearing at the path's end, pines beside it; the woods around them.)
    for (s, x, y) in [("campsite", 11, 6), ("pine_grove", 17, 6)] {
        let r = call(&client, "place_structure", json!({"map": "grove", "structure": s, "x": x, "y": y})).await?;
        c.check(&format!("place_structure {s}"), text(&r).starts_with("Placed structure"), text(&r));
    }
    let r = call(&client, "scatter", json!({"map": "grove", "set": "forest", "circles": [[4, 3, 3], [19, 2.5, 3], [5, 15, 2.5], [19, 15, 3], [12, 16, 2]], "seed": 11})).await?;
    c.check("scatter: the grove's trees", text(&r).starts_with("Scattered "), text(&r));
    let r = call(&client, "scatter", json!({"map": "grove", "set": "wild_plants", "circles": [[9, 12, 2], [9, 4, 1.5], [15, 11, 1.5]], "seed": 4})).await?;
    c.check("scatter: the grove's plants", text(&r).starts_with("Scattered "), text(&r));
    let r = call(&client, "set_map_settings", json!({"map": "grove", "patch": {"lighting": {"mode": "Outdoor", "darkness": 0.3}}})).await?;
    c.check("set_map_settings: the grove's light", !is_error(&r), text(&r));
    // (The grove is open behind the glen now: the link reaches it there, see `linking_reaches_a_map_open_behind_the_one_in_front`.)
    let r = call(&client, "link_maps", json!({"map": "glen", "rect": [31, 9, 1, 4], "to_map": "grove", "to_rect": [0, 7, 1, 4]})).await?;
    c.check("link_maps glen and grove", text(&r).starts_with("Linked \"glen\""), text(&r));
    let r = call_again(&client, "list_maps", json!({})).await?;
    c.check("list_maps: both ways", text(&r).contains("grove") && text(&r).matches("to_").count() >= 2, text(&r).replace('\n', " | "));

    // ------------------------------------------------------------ definitions
    let r = call(&client, "upsert_def", json!({"kind": "items", "def": {"id": "grove_key", "name": "Grove Key", "description": "An old iron key with moss in its teeth. It opens the way to the Whispering Grove.", "icon": "icons/items/key.png", "max_stack": 1}})).await?;
    c.check("upsert_def item grove_key", text(&r).starts_with("Created item"), text(&r));
    let chest = json!({"id": "old_chest", "name": "Old Chest", "model": "chest_3d", "picture": "icons/props/chest.png", "solid": true, "low": true, "hitbox": [28, 16],
        "default_state": "closed", "states": [{"name": "open", "model": "chest_open_3d", "solid": true}],
        "triggers": [{"on": "Interact", "conditions": [], "once": false, "actions": [{"If": {
            "conditions": [{"cond": {"PropState": {"target": "self", "state": "open"}}, "negate": false}],
            "then": [{"Dialog": {"speaker": "", "text": "The chest is empty."}}],
            "otherwise": [{"SetState": {"target": "self", "state": "open"}}, {"GiveItem": {"item": "grove_key", "count": 1}}, {"Dialog": {"speaker": "", "text": "Under old leaves lies an iron key."}}]}}]}]});
    let r = call(&client, "upsert_def", json!({"kind": "props", "def": chest})).await?;
    c.check("upsert_def prop old_chest (closed / open, gives the key)", text(&r).starts_with("Created prop"), text(&r));
    let r = call(&client, "upsert_def", json!({"kind": "characters", "def": {"id": "warden", "name": "Warden Elm", "race": "human", "behavior": "Static", "appearance": {"model": "elder"}, "equipment": {"clothing": {"item": "elder_garb", "count": 1}}, "portrait": "icons/portraits/elder.png"}})).await?;
    c.check("upsert_def character warden", text(&r).starts_with("Created character"), text(&r));
    let quest = json!({"id": "grove_way", "title": "The Way to the Grove", "description": "Warden Elm asked me to open the old way to the Whispering Grove, east of the glen.",
        "stages": ["Find the grove key in the old chest by the pond.", "Follow the path east into the Whispering Grove."], "xp": 50,
        "targets": [{"map": "glen", "name": "old chest"}, {"map": "grove", "name": "start"}],
        "steps": [{"done": {"Conditions": [{"cond": {"HasItem": {"item": "grove_key", "count": 1}}, "negate": false}]}},
                  {"done": {"Conditions": [{"cond": {"Flag": {"name": "reached_grove"}}, "negate": false}]}}],
        "rewards": {"items": []}});
    let r = call(&client, "upsert_def", json!({"kind": "quests", "def": quest})).await?;
    c.check("upsert_def quest grove_way (two steps)", text(&r).starts_with("Created quest"), text(&r));

    // ------------------------------------------------------------ placed, with the warden's dialog
    let r = call(&client, "place_entity", json!({"map": "glen", "kind": "character", "def": "warden", "x": 9, "y": 9, "name": "Warden Elm", "facing": "Down"})).await?;
    let warden = uid_in(&text(&r));
    c.check("place_entity the warden", warden.is_some(), text(&r));
    let r = call(&client, "place_entity", json!({"map": "glen", "kind": "prop", "def": "old_chest", "x": 16, "y": 15, "name": "old chest"})).await?;
    c.check("place_entity the old chest", uid_in(&text(&r)).is_some(), text(&r));
    let r = call(&client, "set_triggers", json!({"map": "glen", "owner": {"entity": warden.unwrap_or(0)}, "triggers": warden_triggers()})).await?;
    c.check("set_triggers: the warden's dialog (Say, Choice, the quest)", text(&r).starts_with("Triggers replaced"), text(&r));

    // ------------------------------------------------------------ the script, called by an event
    let r = call(&client, "write_script", json!({"file": "grove.rhai", "text": GROVE_SCRIPT})).await?;
    c.check("write_script grove.rhai", text(&r).starts_with("Created grove.rhai") && !text(&r).contains("rror"), text(&r).replace('\n', " | "));
    let r = call_again(&client, "check_script", json!({"file": "grove.rhai"})).await?;
    c.check("check_script", text(&r).starts_with("Scripts OK"), text(&r).replace('\n', " | "));
    let r = call(&client, "set_triggers", json!({"map": "grove", "owner": {"map": true}, "triggers": [{"on": "MapEnter", "conditions": [], "actions": [{"RunScript": {"function": "enter_grove"}}], "once": false}]})).await?;
    c.check("set_triggers: the grove's Map enter runs enter_grove", text(&r).starts_with("Triggers replaced") && !text(&r).contains("not defined"), text(&r));

    // ------------------------------------------------------------ German
    let r = call(&client, "translation_template", json!({"code": "de"})).await?;
    c.check("translation_template de", text(&r).starts_with("lang/de.ron:"), text(&r));
    let texts: serde_json::Map<String, Value> = GERMAN.iter().map(|(en, de)| (en.to_string(), json!(de))).collect();
    let r = call(&client, "write_translation", json!({"code": "de", "name": "Deutsch", "texts": texts})).await?;
    c.check("write_translation de", !is_error(&r), text(&r));
    let r = call_again(&client, "read_translation", json!({"code": "de", "missing_only": true})).await?;
    let left: Vec<&str> = GERMAN.iter().map(|(en, _)| *en).filter(|en| text(&r).contains(&format!("\"{en}\" =>"))).collect();
    c.check("read_translation: the game's own texts are translated", left.is_empty(), format!("untranslated: {left:?}"));

    // ------------------------------------------------------------ checked, looked at
    let r = call_again(&client, "problems", json!({"severity": "error"})).await?;
    c.check("problems: no errors", text(&r).starts_with("No problems found"), text(&r).replace('\n', " | "));
    let r = call_again(&client, "problems", json!({})).await?;
    let unknown = SAID_UNKNOWN.lock().unwrap().clone();
    c.check("no unknown fields: in the replies and the project check", unknown.is_empty(), unknown.join(" | "));
    println!("     (the project check: {})", text(&r).replace('\n', " | ").chars().take(400).collect::<String>());
    for (map, w, h) in [("glen", 32, 22), ("grove", 24, 18)] {
        let r = call_again(&client, "screenshot_map", json!({"map": map, "x": 0, "y": 0, "w": w, "h": h})).await?;
        let png = pngs(&r).into_iter().next();
        let n = png.as_deref().map_or(0, colours);
        if let Some(png) = &png {
            std::fs::write(work.join(format!("{map}.png")), png)?;
        }
        c.check(&format!("screenshot_map {map}"), n > 200, format!("{} ({n} colours) -> {}", text(&r), work.join(format!("{map}.png")).display()));
    }

    // ------------------------------------------------------------ played through
    let script = "window 640 360; wait 1; talkto Warden Elm; wait 3; status; press e; wait 2.5; press e; wait 2.5; status; press e; wait 1; \
                  rclick 16 15; wait 6; status; press e; wait 1; rclick 31 10; wait 10; status; press e; wait 1.5; status; shot end";
    let r = play(&client, json!({"from_start": true, "script": script, "timeout_secs": 300}), 5).await?;
    let lines = statuses(&text(&r));
    let at = |i: usize, f: &str| lines.get(i).map(|l| field(l, f)).unwrap_or_default();
    c.check("play_test ran", lines.len() == 5, format!("{} status lines; {}", lines.len(), text(&r).lines().next().unwrap_or("")));
    c.check("the hero talks to the warden", at(0, "dialog_text").contains("Welcome to the glen"), format!("dialog_text={} tile={}", at(0, "dialog_text"), at(0, "tile")));
    c.check("the choice takes the quest", at(1, "quests").contains("grove_way:0:Active") && at(1, "vars").contains("\"warden_answer\": 0"), format!("quests={} vars={} dialog_text={}", at(1, "quests"), at(1, "vars"), at(1, "dialog_text")));
    c.check("the chest opens and gives the key", at(2, "props").contains("old_chest:open") && at(2, "inv").contains("\"grove_key\": 1"), format!("props={} inv={} dialog_text={}", at(2, "props"), at(2, "inv"), at(2, "dialog_text")));
    c.check("the transition leads into the grove, its script runs", at(3, "map") == "grove" && at(3, "flags").contains("reached_grove") && at(3, "dialog_text").contains("trees whisper"), format!("map={} flags={} dialog_text={}", at(3, "map"), at(3, "flags"), at(3, "dialog_text")));
    c.check("the quest is done (its experience given)", at(4, "quests").contains("grove_way:1:Completed") && at(4, "xp") == "50", format!("quests={} xp={}", at(4, "quests"), at(4, "xp")));
    let shot = pngs(&r).into_iter().next();
    if let Some(png) = &shot {
        std::fs::write(work.join("play-end.png"), png)?;
    }
    c.check("the game's picture at the end", shot.as_deref().map_or(0, colours) > 200, work.join("play-end.png").display().to_string());
    let r = play(&client, json!({"from_start": true, "lang": "de", "script": "window 640 360; wait 1; talkto Warden Elm; wait 3; status", "timeout_secs": 300}), 1).await?;
    let lines = statuses(&text(&r));
    let line = lines.first().cloned().unwrap_or_default();
    c.check("in German", field(&line, "lang") == "de" && field(&line, "dialog_text").contains("Willkommen im Tal"), format!("lang={} dialog_text={}", field(&line, "lang"), field(&line, "dialog_text")));

    println!("     (built and played in {:.0} s; pictures in {})", started.elapsed().as_secs_f32(), work.display());

    // ------------------------------------------------------------ the tool walk (`mcp_build WORK PORT walk`)
    // What `mcp_smoke` asks of the example, asked of this game instead, on the editor that is
    // running anyway (the smoke run then starts one editor less). No play-test: it was played.
    if std::env::args().nth(3).is_some_and(|a| a == "walk") {
        println!("     (the tool walk)");
        // (The bench came with the campsite.)
        let on = common::Walk { headless: true, map: "glen", material: "meadow", texture: "glow", view: [4, 2, 20, 12], wide_prop: ("bench", 20, 18), square: (6, 3), prop: "chest", item: "key", shared: work.join("shared-pack"), play: false };
        let before = c.failed;
        common::walk(&client, &on, &mut c).await?;
        println!("     (the tool walk: {})", if c.failed == before { "all checks passed" } else { "failed" });
    }
    client.cancel().await?;
    // (`finish` exits: the editor is stopped first.)
    drop(editor);
    c.finish()
}

/// A play-test from the start, played again (at most three times in all) while it printed fewer than `lines`
/// status lines: on a busy machine the game may start too slowly for its time limit, and a game from the start
/// changes nothing to play it again.
async fn play(client: &common::Client, args: Value, lines: usize) -> Result<rmcp::model::CallToolResult, Box<dyn std::error::Error>> {
    let mut tries = 0;
    loop {
        tries += 1;
        let r = call_again(client, "play_test", args.clone()).await?;
        if statuses(&text(&r)).len() >= lines || tries == 3 {
            return Ok(r);
        }
        println!("     (play_test again: {} of {lines} status lines; {})", statuses(&text(&r)).len(), text(&r).lines().next().unwrap_or(""));
    }
}

/// Starts the editor without a window and without a project (the agent makes it), its settings,
/// library and home in `work`, and waits for its agent server.
fn start_editor(work: &Path, port: &str) -> Result<Editor, Box<dyn std::error::Error>> {
    let bin = std::env::var_os("BIN").map(PathBuf::from).or_else(|| std::env::current_exe().ok()?.parent()?.parent().map(Path::to_path_buf)).ok_or("no BIN")?;
    let exe = bin.join(format!("rustpg-editor{}", std::env::consts::EXE_SUFFIX));
    if !exe.is_file() {
        return Err(format!("{} not found: cargo build -p rustpg-game -p rustpg-editor (or BIN=<folder>)", exe.display()).into());
    }
    let dirs = ["home", "cfg", "settings", "tmp"];
    for d in dirs {
        std::fs::create_dir_all(work.join(d))?;
    }
    let log = std::fs::File::create(work.join("editor.log"))?;
    let mut cmd = std::process::Command::new(&exe);
    // (An hour: the editor quits after it, and a busy machine takes long.)
    cmd.args(["--headless", "--mcp", port, "--seconds", "3600"]);
    // (Nothing of the person's: a scratch home, editor settings, library and game settings. An X
    // display found through the real home's .Xauthority keeps it.)
    if std::env::var_os("XAUTHORITY").is_none() {
        if let Some(xa) = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".Xauthority")).filter(|p| p.is_file()) {
            cmd.env("XAUTHORITY", xa);
        }
    }
    let home = work.join("home");
    cmd.env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("RUSTPG_EDITOR_CONFIG", work.join("cfg"))
        .env("RUSTPG_LIBRARY", work.join("lib"))
        .env("RUSTPG_SETTINGS_DIR", work.join("settings"))
        .env("TMPDIR", work.join("tmp"))
        .env("RUSTPG_REPO", "0")
        .env("RUSTPG_FOLDER_PROJECTS", "1")
        .env("RUSTPG_MUTE", "1")
        // (A call waits for the editor's own loop ten minutes, not two: on a busy machine a call that
        // changes the project may wait longer than usual, and one that gave up can't be asked again.)
        .env("RUSTPG_MCP_TIMEOUT", "600")
        // (The play-tests' games count time in frames of a sixtieth of a second: on a slow software
        // renderer (CI's Xvfb) a `wait` walks as far as on a fast machine, it only takes longer.)
        .env("RUSTPG_FIXED_STEP", "0.0166667")
        .stdout(log.try_clone()?)
        .stderr(log);
    if std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok() {
        return Err(format!("port {port} is in use (another editor?): give another one").into());
    }
    let mut editor = Editor(cmd.spawn()?);
    // (Its port, for three minutes at most: a debug editor on a busy machine starts slowly. One that
    // ended meanwhile is said at once.)
    let until = std::time::Instant::now() + std::time::Duration::from_secs(180);
    while std::time::Instant::now() < until {
        if std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok() {
            return Ok(editor);
        }
        if let Ok(Some(status)) = editor.0.try_wait() {
            return Err(format!("the editor ended before its agent server started ({status}; see {})", work.join("editor.log").display()).into());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err(format!("the editor's agent server did not start on port {port} within 180 s (see {})", work.join("editor.log").display()).into())
}
