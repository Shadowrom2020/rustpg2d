// Quest glance plugin: while its key (O unless changed) is held, the active quests and their
// goals stand at the left of the screen as HUD lines; let go, they go. The key calls
// quest_glance() every frame it is held and once more when it is let go (held: true).

fn quest_glance() {
    let lines = 0;
    if plugin_key_down("quest_glance/glance") {
        let most = plugin_param("quest_glance", "most");
        let y = 150;
        hud_text("quest_glance_0", 20, y, "Quests", #{ size: 24, color: "gold" });
        lines = 1;
        y += 34;
        let log = quest_log();
        if log.is_empty() {
            hud_text("quest_glance_1", 28, y, "No quests yet.", #{ size: 20 });
            lines = 2;
        }
        let shown = 0;
        for q in log {
            if shown >= most {
                break;
            }
            hud_text("quest_glance_" + lines, 28, y, q.title, #{ size: 21, color: "#f0e0b0" });
            hud_text("quest_glance_" + (lines + 1), 40, y + 24, q.goal, #{ size: 18 });
            lines += 2;
            shown += 1;
            y += 54;
        }
    }
    // What isn't shown now goes (all of it once the key is let go).
    // (21: the heading and a title and a goal for each of at most ten quests.)
    for k in lines..21 {
        hud_remove("quest_glance_" + k);
    }
}

// A game saved while the key was held carries the lines: they go when it is loaded.
fn quest_glance_load(m) {
    for k in 0..21 {
        hud_remove("quest_glance_" + k);
    }
}
