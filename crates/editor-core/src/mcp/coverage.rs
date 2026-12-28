//! The agent tools checked against the command registry ([`crate::commands::COMMANDS`]): for
//! every tool what it does in the registry's words, and for every command a tool doesn't do
//! why agents go without it. A test keeps both lists complete, so a new tool or command can't
//! be forgotten on the other side.

/// What an agent tool does.
pub enum Does {
    /// What these commands do, in the agents' form (structured parameters, several at once).
    Commands(&'static [&'static str]),
    /// Something no command does: the core function (or the reading) behind it.
    Own(&'static str),
}

use Does::{Commands, Own};

/// Every agent tool, by name.
pub const TOOLS: &[(&str, Does)] = &[
    ("project_info", Own("reads: Workspace::mcp_project_info (the project, its maps, the check)")),
    ("create_project", Own("files::create_project / create_project_file and Workspace::set_up_new_game (the home screen's A new game)")),
    ("editor_state", Own("reads: the workspace's open map, selection, history and status")),
    ("save", Commands(&["file.save_all"])),
    ("list_maps", Own("reads: Project::list_maps with each map's facts")),
    ("screenshot_editor", Own("a picture of the window, taken by the window")),
    ("list_scripts", Own("reads: the script files and their functions")),
    ("art_settings", Own("reads: the Generate art account and prices (art/)")),
    ("art_jobs", Own("reads: the art jobs of the session (art/)")),
    ("undo", Commands(&["edit.undo"])),
    ("redo", Commands(&["edit.redo"])),
    ("set_project_config", Own("a merge patch of project.ron (the settings pages' forms)")),
    ("get_map", Own("reads: a map region as text")),
    ("get_object", Own("reads: a placed thing or zone as JSON")),
    ("view_image", Own("reads: a texture's or material's picture")),
    ("texture_colors", Own("reads: a texture's colours")),
    ("import_model", Own("Workspace::use_model_file (fromfile.rs, the model workshop)")),
    ("model_info", Own("reads: a 3D model's facts")),
    ("model_sheet", Own("a picture of a 3D model (Models::sheet)")),
    ("clip_edit", Own("clipedit.rs: Workspace::clip_new / clip_copy / clip_open / clip_save / clip_plays… (the model workshop's 3D view)")),
    ("clip_key", Own("clipedit.rs: Workspace::clip_turn / clip_move / clip_key / clip_paste / clip_unkey / clip_move_key (the 3D view's strip)")),
    ("carry_clips", Own("carry.rs: Workspace::bone_map / bone_map_set / carry_clips (the model workshop's Carry clips over)")),
    ("model_check", Own("reads: Workspace::model_checked")),
    ("kit_build", Own("the figure kit's scripts (scripts/art/kit)")),
    ("compact_models", Commands(&["assets.compact_models"])),
    ("fit_rig", Own("Workspace::fit_rig (the model workshop's rig templates)")),
    ("share_model_clips", Own("Workspace::share_clips (the model workshop's Share)")),
    ("edit_frames", Own("frame_ops.rs on a texture's picture (the pixel editor's frame operations)")),
    ("generate_art", Own("art/ jobs (the Generate art page)")),
    ("art_result", Own("reads: an art job's pictures")),
    ("art_apply", Own("art/ jobs added to the project (the Generate art page)")),
    ("art_redo", Own("art/ jobs (the Generate art page)")),
    ("screenshot_map", Own("a picture of map tiles (the window's map view, or a graphics device without one)")),
    ("create_map", Commands(&["map.new"])),
    ("paint_ground", Commands(&["map.paint", "map.paint_line", "map.paint_rect", "map.circle", "map.ellipse", "map.smooth"])),
    ("fill_ground", Commands(&["map.fill"])),
    ("place_objects", Commands(&["map.scenery", "map.row", "map.along"])),
    ("scatter", Commands(&["map.scatter"])),
    ("erase_objects", Commands(&["map.delete"])),
    ("set_collision", Commands(&["map.collision"])),
    ("clear_region", Commands(&["map.delete"])),
    ("resize_map", Commands(&["map.resize"])),
    ("delete_map", Commands(&["map.delete_map"])),
    ("place_entity", Commands(&["map.place"])),
    ("update_entity", Commands(&["map.set", "map.move", "map.turn", "map.angle", "map.put", "map.waypoint", "map.waypoint_remove", "map.stop", "map.stop_remove", "map.spot", "map.replace"])),
    ("remove_entity", Commands(&["map.delete"])),
    ("add_zone", Commands(&["map.zone"])),
    ("update_zone", Commands(&["map.set"])),
    ("encounter_difficulty", Own("reads: Workspace::encounter_facts (encounter.rs, the zone Inspector's difficulty for the party)")),
    ("scale_encounter", Own("Workspace::encounter_scaling / scale_encounter (encounter.rs, the zone Inspector's Scale to the party)")),
    ("remove_zone", Commands(&["map.delete"])),
    ("link_maps", Commands(&["map.link"])),
    ("set_triggers", Commands(&["map.set", "map.settings"])),
    ("add_trigger", Commands(&["map.set", "map.settings"])),
    ("set_map_settings", Commands(&["map.settings", "map.water_way"])),
    ("place_structure", Commands(&["map.place", "map.paste"])),
    ("capture_structure", Commands(&["map.save_structure", "map.copy"])),
    ("rename", Commands(&["edit.rename"])),
    ("list_defs", Own("reads: the definitions of a kind")),
    ("get_def", Own("reads: a definition as JSON")),
    ("def_template", Own("reads: a fresh definition of a kind")),
    ("fields", Own("reads: the field schema of a kind, a placed thing, a zone or the settings (schema.rs)")),
    ("upsert_def", Commands(&["defs.new", "defs.make", "defs.duplicate"])),
    ("edit_world_map", Commands(&["world.place_add", "world.place_move", "world.place_remove", "world.place_rename", "world.route_add", "world.route_remove", "world.route_rename", "world.point_add", "world.point_move", "world.point_remove", "world.set"])),
    ("find_usages", Commands(&["find.usages"])),
    ("delete_def", Commands(&["defs.delete"])),
    ("events_reference", Own("reads: the event system's shapes")),
    ("read_script", Own("reads: a script file")),
    ("write_script", Own("a script file written and checked (the script's tab)")),
    ("check_script", Own("reads: the script check")),
    ("problems", Commands(&["check.problems", "check.models"])),
    ("scripting_api", Own("reads: the script API table")),
    ("translation_template", Own("langs.rs (the Languages page's Add)")),
    ("read_translation", Own("reads: a translation file")),
    ("write_translation", Own("langs.rs (the Languages page's table)")),
    ("play_test", Own("the game run with an autoplay script (the Play tab is the window's: play.title, play.here)")),
    ("library_list", Own("reads: the asset library")),
    ("library_info", Own("reads: one library asset")),
    ("library_add", Commands(&["defs.make"])),
    ("library_send", Own("library.rs: Workspace::project_to_library (the Library tab's Send)")),
    ("pack_list", Commands(&["packs.list", "packs.source"])),
    ("pack_look", Commands(&["packs.look"])),
    ("pack_install", Commands(&["packs.install", "packs.get"])),
    ("pack_share", Commands(&["packs.share"])),
    ("pack_source_add", Own("packs.rs: add_source (the Library tab's sources)")),
    ("pack_source_remove", Own("packs.rs: remove_source (the Library tab's sources)")),
    ("pack_to_project", Own("library.rs: Workspace::library_to_project from an installed pack")),
    ("rename_file", Own("a file of the asset folders renamed, its definitions following (assetfiles.rs)")),
    ("delete_file", Own("a file of the asset folders deleted, kept in editor/backup (assetfiles.rs)")),
    ("write_asset", Own("a file written into the project's art folders, the art reloaded")),
];

/// The commands no tool does, and why agents go without them.
pub const NOT_FOR_AGENTS: &[(&str, &str)] = &[
    ("file.close_project", "the person's: an agent works on the open project"),
    ("edit.preferences", "the window's"),
    ("view.back", "the window's"),
    ("view.forward", "the window's"),
    ("view.reset_layout", "the window's"),
    ("view.log", "the window's"),
    ("view.commands", "the window's"),
    ("view.zoom_in", "the window's"),
    ("view.zoom_out", "the window's"),
    ("view.zoom_reset", "the window's"),
    ("play.title", "the window's Play tab: agents play-test with play_test"),
    ("play.here", "the window's Play tab: agents play-test with play_test"),
    ("help.topic", "the window's; agents read the manual's resources"),
    ("meta.tag", "the creator's own sorting of the Project browser"),
    ("meta.untag", "the creator's own sorting of the Project browser"),
    ("meta.folder", "the creator's own sorting of the Project browser"),
    ("meta.favorite", "the creator's own sorting of the Project browser"),
    ("meta.notes", "the creator's own notes"),
    ("map.open", "every map tool takes `map` and opens it (mcp_target_map)"),
    ("map.close", "agents' tools open maps as they need them; closing one is the person's"),
    ("map.graph", "a view: agents read events with get_map (triggers), get_object and find_usages"),
    ("map.duplicate", "agents copy with get_object and place_entity / add_zone"),
    ("map.align", "agents place by tiles (update_entity tile_x / tile_y)"),
    ("map.interactive", "agents place things that act with place_entity and scenery with place_objects"),
    ("map.make_scenery", "agents place things that act with place_entity and scenery with place_objects"),
    ("map.cut", "agents move regions as structures: capture_structure, clear_region, place_structure"),
    ("map.walls", "the Build tool's; agents place lines of wall props with place_objects"),
    ("map.room", "the Build tool's; agents use place_objects, paint_ground and building props (upsert_def)"),
    ("map.level", "the Build tool's; agents make the map with create_map and join it with place_entity (the stairs) and add_zone (a portal and a spawn on each side)"),
    ("map.house", "the Build tool's; agents make a building prop with upsert_def and place it"),
    ("map.roof", "the Build tool's; agents make a building prop with upsert_def and place it"),
    ("map.opening", "the Build tool's; a building's openings are fields of its prop (upsert_def)"),
    ("map.take_opening", "the Build tool's; a building's openings are fields of its prop (upsert_def)"),
    ("map.take_wall", "the Build tool's; agents use erase_objects"),
    ("map.hide", "the editor's view of a map, not the game"),
    ("map.show", "the editor's view of a map, not the game"),
    ("map.lock", "the editor's view of a map, not the game"),
    ("map.unlock", "the editor's view of a map, not the game"),
    ("map.open_structure", "agents change structures as definitions (upsert_def) and capture new ones (capture_structure)"),
    ("map.resize_structure", "agents change structures as definitions (upsert_def)"),
    ("find.search", "agents read with list_defs, get_map, list_scripts and find_usages"),
    ("settings.find", "agents read the settings as project.ron (project_info, set_project_config)"),
    ("assets.library", "the window's: agents read the library with library_list (the same filters) and take from it with library_add"),
    ("assets.reload", "the tools that write art reload it themselves"),
    ("assets.cleanup", "deleting the creator's files is theirs to decide (the window's clean-up asks)"),
    ("assets.render_prop", "a prop's picture is only what the editor and the library show of it (the game draws its model, and the editor shows the model when it has none); an agent writes one with write_asset"),
    ("assets.render_icons", "rendering needs the window's graphics device, which the agent server without a window lacks; the kit's icons.py writes the window's script"),
    ("agent.start", "the agent server itself"),
    ("agent.stop", "the agent server itself"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::COMMANDS;

    /// Every tool has its line, every command a tool or a reason, and both lists name only what
    /// is there.
    #[test]
    fn the_tools_are_checked_against_the_commands() {
        let tools: Vec<String> = super::super::server::Handler::tool_router().list_all().iter().map(|t| t.name.to_string()).collect();
        let mut missing = Vec::new();
        for t in &tools {
            if !TOOLS.iter().any(|(n, _)| n == t) {
                missing.push(format!("the tool {t} has no line in mcp/coverage.rs TOOLS (the commands it does, or Own(what it runs))"));
            }
        }
        let mut done = std::collections::BTreeSet::new();
        for (name, does) in TOOLS {
            assert!(tools.iter().any(|t| t == name), "TOOLS names {name}, which is no tool");
            match does {
                Commands(ids) => {
                    assert!(!ids.is_empty(), "{name}: no commands named (Own(…) instead)");
                    for id in *ids {
                        assert!(crate::commands::find(id).is_some(), "{name} names {id}, which is no command");
                        done.insert(*id);
                    }
                }
                Own(what) => assert!(!what.is_empty(), "{name}: say what it runs"),
            }
        }
        for c in COMMANDS {
            let why = NOT_FOR_AGENTS.iter().find(|(id, _)| *id == c.id);
            match (done.contains(c.id), why) {
                (true, Some(_)) => missing.push(format!("{} is done by a tool and listed in NOT_FOR_AGENTS: take it out there", c.id)),
                (false, None) => missing.push(format!("the command {} is done by no tool: name it in a tool's line of mcp/coverage.rs TOOLS, or say why agents go without it in NOT_FOR_AGENTS", c.id)),
                _ => {}
            }
        }
        for (id, why) in NOT_FOR_AGENTS {
            assert!(crate::commands::find(id).is_some(), "NOT_FOR_AGENTS names {id}, which is no command");
            assert!(!why.is_empty(), "{id}: say why");
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }
}
