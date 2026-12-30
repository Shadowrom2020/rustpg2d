# Workspace map

What lives where: the crates of R(ust)PG and their modules, for sessions and people working on
the code. CLAUDE.md points here; `Documentation/architecture.md` explains how the pieces work
together. The test `the_workspace_map_names_real_files` (`crates/editor-core/tests/content.rs`)
fails when a source file this map names is gone or moved. (`architecture.md` covers the
runtime's frame, the data model, formats and compatibility rules, caveats: keep it current when
the architecture changes, and this map when a module is added, moved or removed; the numbers measured are in
`Documentation/dev/measurements.md`.) The modules:

```
crates/gfx/src/         the platform layer (0.36): lib.rs (the context, begin / end frame, with_screen, screen_copy), batch.rs
                        (the draw list: draw calls with their projection, one render pass per run into the same
                        picture), texture.rs (Image with bleed / half, Texture2D with from_image_mipmapped, RenderTarget, Screen, read-backs;
                        layer_target = a picture the screen's size whose alpha is coverage, set_screen_target = what is drawn for the
                        screen goes into one), material.rs
                        (WGSL materials, declarations generated), camera.rs, shapes.rs, text.rs (+ atlas; macroquad's
                        code), input.rs (Input: fed by the window or an embedder), window.rs (winit; off_screen_size = RUSTPG_OFFSCREEN),
                        audio.rs (kira), time.rs (shader_time = the materials'
                        `_Time.x`), rand.rs (random numbers for effects, a sequence a thread, exchanged with a game's), gpu.rs, scene.rs
                        (the 3D scene's pass, 0.39: meshes kept on the card, instances, a depth
                        buffer, MSAA or a supersampled picture, a sun's shadow map; see-through meshes blended once, lit panes
                        into marks against the depth; begin_capture / end_capture keep what is drawn flat meanwhile, which
                        batch.rs hands over as triangles in screen pixels; skinned meshes (SkinnedVertex) with their bones in a storage buffer (`vs_skin`);
                        Kind::Terrain = the ground's chunks with the textures of group 3 (EXTRAS); Kind::Outline / OutlineCard =
                        what is outlined drawn again into the outline mask (a side picture, 0.42); only the engine's
                        render/scene3d/ uses it)
crates/editor-core/src/ the editor without its UI: workspace.rs (Workspace: project, open maps, selection, view,
                        status), doc.rs (MapDoc + undo), history.rs (definitions' undo: history_frame), timeline.rs (the one history over definitions and maps: `Workspace::begin` names a step), meta.rs (the
                        creator's folders, tags, notes, favourites, and the pack an asset came from with what the project keeps of that pack: editor/meta.ron, `Workspace::meta_edit`, `packs_used`, `add_pack_credits`; a map's things hidden and locked in the Outliner, by `mark_of` (`e12`, `z3`, `s:oak`), no step of the history: `view_marks` / `set_view_marks` / `clear_view_marks`), schema.rs (the
                        field schema: shapes from the engine's types + labels, sections, id fields), rename.rs, icons.rs (a definition's icon file: icon_to_draw = a blank 32 x 32 at icons/<kind>/<id>.png, icon_from_file / icon_from_bytes / icon_from_library copied there, one step of the history each; icon_follows_rename, icon_problems for the Problems list), assetfiles.rs (a file of the asset folders renamed with its definitions following, or deleted with a backup: `rename_file` / `delete_file`, the agents' tools of the same names),
                        filestamp.rs (whether a file changed: `FileStamp::of` / `still` / `still_kept`, size and time, a stamp younger than the file system's clock step not trusted; used by refs, problems, unknownfields, projectcheck, project_file and mcp/watcher), refs.rs, search.rs, problems.rs, unknownfields.rs (fields nobody reads and conditions that are none, by the field schema: `Workspace::unknown_field_problems` for the Problems list, `warnings` for the agents' replies, `ron_value` = RON as plain data), schedulecheck.rs (characters' daily schedules walked as the game walks: `check` = a stop off its map or out of reach (`walk_of` over `decor::walk_grids`, `path::reachable`: a thin wall cuts its edge, not its tile), furniture or an activity's *at* missing, work at nothing; Problems' lines and the example's test `the_examples_schedules_can_be_walked`), projectcheck.rs (`Workspace::project_check`: the export's `release::check` asked again only when its `CheckKey` changed: agents' writes, `project_info`, Problems), mapops.rs, along.rs (placing along a line, 0.43: `pieces` = where each piece of a prop stands and how it turns, `Workspace::place_along` one step; the Place tool's *Along a line*, `map.along`, `place_objects {along}`), mapedit.rs (what changes the open map, a step each; `placed_one` = a placed one of a definition, start map first, and `beside` = a free tile next to it, for *Try it*), events.rs (triggers, conditions and actions in words; the actions' groups), scripts.rs (a script editor's logic: context, suggestions, typing, painting, issues; `error_place` / `Workspace::script_error_place` = a game's script error as its file and line), names.rs (flags, variables, text variables: where each is set and read, rename everywhere), export.rs + package.rs (the game's export with its pre-flight; AppImage / Flatpak), cutscene.rs (a cut-scene at a moment: where its actors are, the camera), fromfile.rs (new definitions from files: a .glb or .png as a prop, a .png as a sheet or as ground, a sound file as a sound, a .ttf / .otf as a font), plugins.rs (a project's plugins: rows with their plugin.ron, added from the library or a file, removed with the folder kept aside, on / off, parameters, order), cleanup.rs (clean up unused files over the engine's unused.rs: Cleanup with its picks, cleanup_find / cleanup_apply, `cleanup_start` = `CleanupScan`, the look on a thread over copies of the settings and definitions, what is kept remembered in the editor's settings; `files::config_dir_here` gives a test settings of its own: the core's tests never touch the real ones), langs.rs (translations: Workspace::languages = how far each is, LangTable = a language's texts being translated, written as lang/<code>.ron), structdoc.rs (a structure worked on as a map of its own, MARGIN tiles larger on every side (own_tiles): open_structure, sync_structures = finished changes into the definition and the map rebuilt when the definition changed, resize_structure), packs.rs (packs in the editor, free functions under the Workspace's: `preview_of`, `install_into`, `update_in`, `record_installed`, `forget_starter` (a library filled before 0.41.0: the starter offered whole), `take_over_starter` (one of 0.41.0 to 0.44.0: its record under the pack's present id), `starter_news` (said once: `packs.ron`'s `told`); pack_preview, install_pack into the library with SameId::Keep / Replace / Copy and the record `packs.ron`, update_pack = a newer version asset by asset over starter_update::plan / apply with the pack's history `packs/<id>/history.ron` and a backup of the library first, share_pack = a selection as a pack file + its index entry, read_index / download = sources by web address or folder; `sources` = the official one (`official_source`: the release's `index.ron`, `starter::official_index`) unless removed, then the creator's, `add_source` / `remove_source` in the editor's settings; commands `packs.share|look|install|source|get|list`), pixels.rs (a picture painted a frame at a time: PixelDoc with its tools, frame operations and own undo; `seamless` = a material's texture, wrapped at the frame's edges), tours.rs (guided tours as data: TOURS, each Step with its Check of the project's state, its anchors (the controls to point at, the nearest first) and its Place (the tab it is done in); TourRun::done / current / tab), manual.rs (the Creator's Manual built in: chapters() from Documentation/manual, parse = Markdown into blocks, search, topic = a chapter's section by words; a test keeps the manual's links valid; releases() = the changelog's newest versions for *What's new*; drawable = what the editor's font lacks written plainly: a studio test draws every chapter, so a new sign in the manual needs its line there), partfit.rs (a piece moved, turned and sized on its bone, for every body or one: fit_move / fit_turn / fit_size / fit_scope / fit_reset, fit_grip / fit_gimbal = by the gimbal), kitmade.rs (the figure kit's models changed by hand: `Table` = scripts/art/kit/built.json, what the kit built last; `merged` = a build laid under what was changed, for kit_build; kit_changes / kit_put_back = the workshop's block), proportions.rs (a figure's build by its bones: build_set / build_reset with the other side, build_save = a model of its own, offered in the character creator or not, `Bars` / `Stretch` = the two bars on the bone and a drag of one), propmarks.rs (a prop's numbers as marks on its model: `Mark` with its names, `place` = where one is, `dragged` / `moved` = what a drag comes to, `prop_hitbox` / `prop_spot` / `prop_light` / `prop_anchor` = the same by number, a step each), clipedit.rs (clips made in the model workshop: `ClipEdit` = the one edited, its keys by bone and its pose not keyed yet; `impl Workspace`: clip_new / clip_copy / clip_open, clip_turn / clip_move / clip_key…, clip_drag / clip_reach = a hand, foot or paw brought to a place, clip_copy_pose / clip_paste / clip_mirror (`twins` = left and right by name), clip_step = its own undo, clip_save / clip_delete = the file `<model>_made.glb` written as one step, clip_plays = the mapping), bonemap.rs (which bone of one skeleton is which of another: `BoneMap::guess` by names, then by `Shape` = the hips, back, head and limbs found from the rest pose), carry.rs (clips carried over through it: `Workspace::bone_map`, `bone_map_set`, `clip_carried`, `carry_clips`), carryfrom.rs (its sources besides the project's models: `Workspace::carry_from_library`, `carry_from_file`, each a small workspace by its key, `Source`; a file without a mesh gets a point on each bone), gimbal.rs (the gimbal on a picked bone, pure: `Gimbal` = its rings and arrows as they are seen, `pick`, `along`; `Pull` = a drag with Shift and Ctrl), limbs.rs (limbs that follow their end: `limbs` = a skeleton's hands, feet and paws with the two bones that turn, found from the rest pose; `solve` = how they turn, pure), modellacks.rs (what the game can ask of a figure's model and what it has of it: `Workspace::model_lacks`, the bones by `Models::bones_used`), modelcheck.rs (a 3D model looked over: Workspace::model_checked (kept until its files or definition change) = the engine's check with the clips its files hold and what is missing, model_play / model_guess / model_rig = the fixes; `model_height` = how tall it is shown, one step; `nearest_bone` = the bone a click in the 3D view means; `sync_models` = loaded models following their definitions after undo / redo), looks.rs (a character's look: the colour features and piece slots of its model, what another model changes), balance.rs (every fight of the game for the Balance page, 0.47: `Workspace::balance_survey` reads the maps and groups foes and zones into fights (`REACH`), `fights` = XP, difficulty and estimated rounds for a party and a lone hero (`round_of`, `member`, `ESTIMATE`), `creatures`, `item_rows`), encounter.rs (how hard an encounter zone is for a party, 0.44: `Workspace::encounter_facts` = the monsters' XP against the SRD 5.2.1 budgets of the project's `party_size` at the zone's `level`, `encounter_scaling` / `scale_encounter` = new numbers of its own monsters for a difficulty, one step; the Inspector's block, the agents' `encounter_difficulty` / `scale_encounter`), graph.rs (a map's events graph: who has events, their events, script functions, maps; edges owns / calls / event / state / travel; `Workspace::events_graph`, a `Card` a node in the event sheet's words, `Graph::dump`), visualedit.rs (a visual script's canvas without its UI: the palette's entries, linking, adding, copying, grouping), settingsfind.rs (*Find a setting*: every setting and the fields inside them with page, pointer and the groups on the way; `Workspace::find_setting`), exportjob.rs (the export as a job on a thread: `Workspace::export_job`, progress and cancel; `Workspace.exporting` makes saving wait; `Staging` = each step written into `.<slug>-export-<pid>` beside the target and moved in whole, leftovers cleared by the next export), build.rs of the crate (the manual's pictures built in: `manual::picture`), words.rs (counted nouns: `plural`, `count_of`, `counted`), quests.rs (a quest told from the project: `Workspace::places`, `quest_story` with lines that lead somewhere and worries; `quest_add_step` / `quest_move_step` / `quest_remove_step`), bulk.rs (one field of several definitions: `BulkOp`, `Workspace::bulk_change`, the Rhai formula of x), scriptfind.rs (text in scripts: `find_in`, `Workspace::find_in_scripts`), build.rs (the Build tool: walls, rooms, houses, roofs, openings; round houses and rooms: `build_round_house`, `build_round_room`, `round_hit`; sync_buildings; a building by hand: `building_opening_at`, `building_opening_angle` (round ones), `building_look`, `prop_from_measures`, `houses_here` / `save_house_as_structure`),
                        mapcmds.rs (the map view's operations as the commands `map.place|scenery|row|along|scatter|paint|paint_line|paint_rect|fill|collision|zone|delete|duplicate|move|turn|align|replace|interactive|make_scenery|copy|cut|paste|waypoint[_remove]|stop[_remove]|spot|set|settings|link|save_structure|walls|room|house|roof|opening|take_opening|take_wall|hide|show|lock|unlock|open_structure|resize_structure`; things by words `e12`, `z3`, NAME, `X,Y`, `PROP@X,Y`, `X,Y+WxH`, none = the selection; `Workspace.clip` the one map clipboard, `Workspace.picked` what a command selected, for the view), gamesettings.rs (the settings pages beyond forms: factions (`names::NameKind::Faction`), hooks, where the game starts, `add_start_spawn`, `map_picture`, `says_own_text`), chardoc.rs (a character as one document: rules, day, talk, shop, loot, every placed one; `Workspace::character_doc`), packjob.rs (packs looked at, installed and updated on a thread as `exportjob.rs` does: on a copy of the library handed back with `Workspace::library_changed`, step, download progress, stop until it writes),
                        testsetup.rs (what a test-play starts with: kept per project, written as a save),
                        world.rs (the maps and the ways between them: survey_world, link_transitions; the world maps as cards with their places: survey_world_maps), worldedit.rs (a world map drawn: the commands `world.place_add|place_move|place_remove|place_rename|route_add|route_remove|route_rename|point_add|point_move|point_remove|set`, each one step; `world_place_users` = what names a place outside it; `line_of`, `point_slot`), models.rs, library.rs (the asset library as the workspace uses it: library_to_project, make_from_library, start_with_basics, library_look = one library asset with what it needs as a workspace to draw pictures from; the Library tab's `library_assets`, `library_detail`, `library_tag`, `bring_from_library`, `library_pictures`, `picture_ready`; `look_from_library` over `library_merge`; `LibState::check_news`; `library_add_many` = *Add N to the project*, one step), libfilter.rs (the library filtered by what a kind is about: `FILTERS` = per kind the fields that make filters (a JSON pointer and how it reads: a value, its first word, set or not, which of some fields hold something, the id's start), labels and value words from the field schema; `offers` = the values the library's assets of a kind have, with counts; `LibQuery` = kind, search, pack / licence / tag and the kind's own filters, all "and"; the Library tab, its script words and `library_list` / `library_add` share it), starter.rs (where the starter library comes from; `open_library` fills a new library once by installing it, records an old one, leaves the starter's own folder alone), art/ (Meshy
                        jobs), project_file.rs (projects are one file, <name>.rpgproject = the data.pack format: a working copy
                        in <data>/rustpg/work (`<RUSTPG_EDITOR_CONFIG>/work` in tests), packed again on a thread
                        when it changed, `.rpgwork` record, recovery, "(changed N)" copies; folders are converted on
                        open unless RUSTPG_FOLDER_PROJECTS=1), playsaves.rs (where a project file's play-tests save:
                        <data>/rustpg/games/<ProjectConfig::id>/saves, `<RUSTPG_EDITOR_CONFIG>/games` in tests; `settle` = the id
                        found or made, a copy told from a moved file, old saves taken over; `Workspace::play_saves`), files.rs (settings = <config>/editor.ron, recent, the bundled
                        example of packaged R(ust)PG = packed into ~/rustpg/example_project.rpgproject), repo_mode.rs (repository
                        mode: started in a checkout, the editor works on example_project and the starter library), mcp/ (the agent server:
                        tools.rs = the catalogue, exec*.rs (exec_packs.rs = the `pack_*` tools, exec_clips.rs = `clip_edit`, `clip_key` and `model_sheet` of a clip), coverage.rs = each tool against the command registry (`TOOLS`, `NOT_FOR_AGENTS`; a test), play.rs, kit.rs = `kit_build` run on the agent thread, watcher.rs, server.rs), tests/every_command.rs (every command applied, saved, undone and saved: byte for byte)
crates/studio/src/      the editor (package and binary rustpg-editor): main.rs (the eframe window, the RUSTPG_STUDIO_SCRIPT
                        runner `run_script` / `word`; `--headless [PROJECT] --mcp PORT` = the agent server without a window), words.rs (the script's words: one table, a word a line in alphabetical order; `Run::Page` = a page's or workshop's, answered with a line, `Run::Window` = the window's own), windowwords.rs (what the window's own words do: a function each), offscreen.rs (the editor without a window for scripted runs, `RUSTPG_OFFSCREEN=WxH`: the frame loop, the drawing, `shot`), shell.rs (the window: `Shell`, its `ui` and `run`, the dock's tabs, the windows torn off, `Ask` = what a tab wants from the window; `Pages` = the project's pages and workshops, borrowed whole by `Viewer`),
                        menus.rs (`impl Shell`: the menu bar from the command list, *More*, the *Window* menu; the breadcrumbs `crumbs`; `name_menu` = a small menu a tag or folder is taken from),
                        palette.rs (`impl Shell`: the command palette and *Go to anything*),
                        leaving.rs (`impl Shell`: a project opened, made, closed, the editor quit: unsaved changes asked about, the clean-up offered; `Leaving`),
                        layouts.rs (`impl Shell`: the layouts restored, chosen, kept; over layout.rs),
                        pagewords.rs (`impl Shell`: what the older pages' and workshops' script words do; a new page keeps its `script_word` in its own file),
                        browser.rs (`impl Viewer`: the Project browser, `GROUPS`, the creator's folders, drops from the Library tab),
                        overview.rs (`impl Viewer`: the Overview, the news banner),
                        homepage.rs (`impl Viewer`: the home screen, `Home` = what is typed on it, *Learn*),
                        problemspage.rs (`impl Viewer`: the Problems panel and its fixes),
                        historypage.rs (`impl Viewer`: the History panel),
                        kindpage.rs (`impl Viewer`: everything of a kind as cards, a list or a table),
                        settingspage.rs (`impl Viewer`: a page of the game's settings),
                        definitionpage.rs (`impl Viewer`: a definition's tab: form, buttons, tags and notes, *Try it*; the tabs of a cut-scene's timeline, a structure, a visual script, a world map),
                        form/ (forms from the field schema: form/mod.rs = `Cx`, `Ask`, `Pictures`, `Said`, `take`, `definition_ui`, `sections_ui`, `page_ui`;
                        form/rows.rs = a field's row, groups, lists, maps, `hand_made` / `body` = where the editors of their own plug in; form/inline.rs = the controls that
                        fit on a row, by what they hold, and a table's `cell`; form/pickers.rs = `picker` (an id), `named` (a name), *Last used*, the library's;
                        form/labels.rs = labels with their help and menu, widths, a group's header, `name`; form/variants.rs = an enum's kinds; form/problems.rs = the place in
                        the value and what the check found there; form/summary.rs = a folded row's words; form/plain.rs = `value_ui`, a value without a schema;
                        form/tests.rs = the harnesses its tests share; a tab narrower than `form::NARROW_BELOW` (640) draws its form narrow: `is_narrow` / `set_narrow`), thumbs.rs (pictures of assets from the engine's textures), gallery.rs (New…),
                        sheet.rs (the event sheet: every list of triggers / conditions / actions in a form as When / If / Do rows), scriptedit.rs (a script's tab), namespage.rs (Flags and variables), balancepage.rs (the Balance page: the fights, creatures and items as sortable tables; script word `balance`), publish.rs (Publishing), timeline.rs (a cut-scene's timeline, in its tab), nodesview.rs (a visual script's canvas, in its tab), artshop.rs (a sound played, its waveform with loop points and volume, and a sprite sheet cut into frames, at the top of their tabs; `SoundStage::listen` = play / loop / stop only, for the Library tab), encounterblock.rs (an encounter zone's difficulty in the map's Inspector: the party's size and level asked *what if*, the budgets, *Scale to the party* = Propose, Apply as one step; script word `encounter`), iconblock.rs (a definition's icon at the top of its tab: the picture, *Draw…* = the pixel editor on its file (kept in `Pages::pixels` under `icon:KIND:ID`), *Browse…*, *From library…*; script word `icon`), pixeledit.rs (the pixel editor under a sprite sheet's picture, at the top of a ground material's tab and on an icon's file (`PixelEdit::of_file`): the canvas, tools, colours, the wheel zooming at the pointer, *On the ground*), modelshop.rs (the model workshop at the top of a 3D model's tab: the model playing its animations, the check's problems, each animation's clip picked, rig templates, the skeleton from the front / side / top with joints dragged, *Mirror*, *Where the blow lands*, *Colours on the model*), carrywin.rs (its window *Carry clips over*: `CarryWindow` = where the clips come from (`Place`: the project, the library's cards, a file), both models in a clip, the table of bones, the clips ticked), modellacks.rs (its block *What this model still lacks*: the gaps with their buttons), modelview.rs (its 3D view: `ModelView` = the model turned and zoomed freely, its bones over it and picked, any clip played or stopped at a time, a clip made: the gimbal that turns and moves a bone (`draw_gimbal`), a row of keys a bone, poses copied and pasted, the clip's own Ctrl+Z; of a piece the figure it is seen on and its fit: `fit_rows`, `fit_word`), proportions.rs (a figure's build in that view: the bars W and D on the picked bone, *Proportions* beside it, *Save as a new build…*), kitblock.rs (*Made by the figure kit* in the model workshop: what was changed by hand, *Put back as built*; script words `model kit …`), animshop.rs (an animation's stage at the top of its tab: a straw dummy with the animation drawn as the game draws it, a strip of time), itemshop.rs (the item workshop at the top of an item's tab: its 3D model in the hero's hand, where and how it is held, its icon rendered), charshop.rs (the character workshop at the top of a character's tab: the figure animated, its model, pieces and colours picked, *Start from…* the project's or the library's characters (`LibPictures`), the whole character's cards), spellshop.rs (a spell's area at the top of its tab: the tiles it covers on the isometric grid, the caster, the aim), propshop.rs (the prop workshop at the top of a prop's tab: the prop on a stage, its hitbox, use spot and light dragged, someone using it, a building's ridge, eaves and openings dragged), propview.rs (that prop from any side: `PropView` = its model on a ground of tiles with the marks of `propmarks.rs` over it, its light's glow, the numbers beside it; script words `prop view …`), librarypage.rs (the Library tab: pictures, filters by pack / licence / tag, an asset's detail, drags onto maps and the browser), tourpanel.rs (a tour being followed: its window, the frame around the control to use; a control a tour points at calls `tourpanel::mark(ui, "tool:Terrain", rect)` (one scrolled out of view says nothing), in a form `mark_here` under the scope the Inspector sets (`thing:add:event`); every tab marks `tab:NAME` while it is drawn), helpview.rs (the Help tab: the manual's chapters, search, links, *What's new*, a field asked about; `Shell::help_topic` = what F1 opens), pluginspage.rs (plugins at the top of the Scripts & plugins page), cleanupwin.rs (the *Clean up unused files* window), defwin.rs (*Delete…* and *Rename…* of a definition or a map as windows: where a used one is used (a map's: `Workspace::map_usages`), a new name and under *More* a new id), setupwin.rs (*Test setup…*: what a test-play starts with, as a form), logpage.rs (the Log tab: `Shell::log` newest first, a filter, *Copy*, paths said as `~`), langpage.rs (translations at the top of the Languages page: the languages, a language's table, the language play-tests start in), agentspage.rs (the AI agents page: the agent server started and stopped, the set-up for an agent's program copied, the calls), packspage.rs (packs on the Library tab: a pack shown before it is installed, the installed ones, sources read beside the editor, the job line with *Stop*; the *Share…* window), gamepages.rs (the settings pages' own blocks: *Where the game starts*, the factions' table, the hooks; script words `factions`, `hooks`, `start`), statblock.rs (a stat block's editor in the forms: template, abilities, attacks / actions / traits as cards), classlevels.rs (a class's levels as a table: features, numbers, spell slots, *New feature…*), classfeatures.rs (a class's Features list saying whose each is (`whose`, `uses`), filtered by it, *Delete* for an unused one; a new feature's id `fresh_id`, the *New feature…* menu), subclasses.rs (a class's subclasses, each with its levels as a table: features by name, *Edit* in place, *Take out*, *New feature…*, levels added), dialogpreview.rs (the line of talk being written, drawn by a silent game's `Game::draw_dialog_preview`: asked for by the sheet, painted by the shell after the dock), artpage.rs (the Generate art page: the form, the account, the jobs; a UI test must never click *Draw it*), pick.rs (the system's file dialogs: `pick::browse` = a *Browse…* button, the answer taken by its `Key` in a later frame; `answer_next` for tests), labels.rs (the script's controls by name: an egui plugin keeping each frame's AccessKit nodes, their places from `read_response`; `clickon`, `where`, `labels`),
                        mapview/ (a map's tab, blocks of `impl MapView`: mapview/mod.rs = the struct, `Tool`, `Ask`, `Parts`, `show`, the camera, what is under a point;
                        mapview/bar.rs = the bar above the map, mapview/panels.rs = the tools' panels, mapview/along.rs = *Along a line* and the ghosts of what is about to be
                        placed, mapview/input.rs = `input_frame`, `keys`, the right button's menu, mapview/press.rs = what a press places, builds or paints, mapview/acts.rs =
                        `act`, turning, *Try it*, mapview/outliner.rs, mapview/inspector.rs, mapview/draw.rs = `draw_map`, the names over it, `shot`; buildtool.rs = the Build
                        tool's panel) over scene.rs (a map drawn as the game does),
                        windows.rs (tabs torn off into windows of the system: `Windows`, `Torn` with a dock of its own drawn as an immediate egui viewport; `take_floating` turns egui_dock's floating windows into them; `put_back`, `pinned_left`), dragref.rs (assets dragged from the browser onto a form's reference field; `released::<T>(resp, accept)` = a drop zone's payload, only of its type; `carry` = a drop let go over another window handed to it), pictures.rs (the home screen's pictures of the projects, `<config>/pictures`), layout.rs also: presets, windows and pins in the kept text, a layout per project (`EditorSettings.layouts`, `layout_presets`, `recent_docs`, and the pickers' *Last used*: `EditorSettings.recent_picks` by project and kind, `note_pick` in form/pickers.rs),
                        worldview.rs (every map and the ways between them, the world maps' places and the maps they lead to; `Canvas` = a pan and zoom shared with the world map document), worlddoc.rs (a world map's tab: its picture with places added, dragged and routes drawn through points, the Outliner and the selected one's form, its own form while nothing is selected; script words `worldmap`, `worldclick`, `worlddrag`), graphview.rs (a map's events graph in its tab `graph:MAP`: cards on an egui Scene, a click = `Ask::GoTo`; `on_screen` maps a card's place to the window for tests),
                        playdebug.rs (the Play tab's *Debug* panel: the overlays' switches, what changed just now, the last events action by action; `Look` = what it reads of a game, `Workspace::event_place` = where an event is written; script word `playdebug`),
                        playmessages.rs (the Play tab's *Messages*: the running game's, or the own window's log; script word `playmessages`),
                        nav.rs (back and forward: the documents looked at), toasts.rs (toasts with Undo: `toasts::say` / `refuse` for buttons that change much; commands get theirs in `Shell::run`), prefs.rs (the Preferences tab: theme, size of everything; `prefs::dark()` / `ok_color` for colours that follow the theme), keys.rs (`Keymap` = every shortcut through one lookup, `KeySheet` = the shortcut sheet with rebinding; `Shell::invoke` does a command as its menu entry), layout.rs (the dock's arrangement kept in the editor's settings), titlepreview.rs (the title screen as the game draws it on the Title & menus page), findsetting.rs (the search at the top of the settings pages), questshop.rs (the quest designer at the top of a quest's tab), bulkbar.rs (the bar of a kind's table while rows are chosen), golden.rs + snapshots.rs (tests only: kept pictures compared, the main screens drawn), play.rs (the game in a panel: its bar = `Bar`, the State panel = `StatePanel`, both tested without a GPU, the *Console* and *Script errors* panels, the Inspect click's menu (*Its place on MAP* / *Its definition*), *Run in the game*); examples/mcp_smoke.rs
crates/content/src/      what the editor and the toolkit's tasks do with a project's content and the game does not (package rustpg-content,
                        0.45: until then in the engine; the engine must not depend on it):
  library.rs            asset library + .rpgpack bundles (open_library only opens or makes an empty one: nothing comes
                        in by itself; a model's files, its clips and its
                        colour masks with it, are `ModelDef::files` / `files_mut` in defs/models.rs)
  packs.rs              packs (0.36): the one file format (`.rpgpack`, a zip: pack.ron = PackManifest, assets/ = a
                        Bundle, plugins/, previews/, history.ron; FORMAT, 3 since 0.45); check_is_pack refuses older packs and
                        0.35's files with the one message; SourceIndex / IndexEntry =
                        what a source offers (size and SHA-256 checked); starter_from_dir = the starter library's
                        folder as the pack `rustpg.starter` (`starter_file_name`: rustpg-starter-library-X.Y.Z.rpgpack)
  plugins.rs            a plugin as a pack of its own (pack) and the plugins of a shared pack (from_file); a plugin put into a project
                        and taken out (install, install_from, remove); the rest is the engine's plugins.rs
  starter_update.rs     a pack's update asset by asset (StarterHistory, plan, apply, backup)
  starter_pack.rs       a folder's files and checksums for the starter pack
  unused.rs             unused assets: models / textures / sounds / materials / fonts nothing names (other defs, config,
                        maps' Meta as RON strings, script + plugin text as substrings; used assets add theirs until
                        stable; playable models, pieces fitting used bodies, mannequin, emotions textures by rule; rig_*
                        = tools) + stray files in asset folders; slim (release::game_files: exports leave them out),
                        delete (backup first); the editor's cleanup.rs / cleanupwin.rs (Assets menu, when a project is left)
  release.rs            standalone game export (Platform:
                        Linux / Windows / MacOS = <Name>.app, data in Contents/Resources;
                        packed = data.pack, else a loose data folder), check, runner_build (the engine build in a runner's bytes)
  macsign.rs            ad-hoc signing of exported macOS apps (CodeResources + code directories, no Mac needed)
crates/engine/src/      library: everything shared by game and editor
  defs/                 the definitions and their serde formats (defs/*.ron), one path for all: `crate::defs::X` (0.45, A16: until then one file):
                        mod.rs (LightSpec, SoundDef with loop_from / loop_to: SoundDef::loop_region, the test defaults_match_the_file_format),
                        defs/database.rs (Database: a list a kind, its lookups by id; StructureDef; Def, with_def_kind!),
                        defs/textures.rs (TextureDef, TextureRef), defs/models.rs (ModelDef with ClipMap, ModelPart, Sway, RigFit; ItemModel; Appearance),
                        defs/items.rs (ItemDef, Weapon, Armor, EquipSlot, ItemAnims, Crop), defs/props.rs (PropDef: states, ContainerSpec, LockSpec,
                        WalkOn, MapSymbol, Gather, UseSpot), defs/buildings.rs (BuildingShape: roof, openings, chimneys), defs/building_styles.rs (BuildingStyleDef, TimberFrame, StylePart),
                        defs/characters.rs (CharacterDef, Behavior), defs/shops.rs (LootEntry, roll_loot, ShopSpec)
  skills.rs             SkillSettings (project: magic), SpellDef (SRD 5.2.1 spells: level, SpellCast, SpellRange, Area/Shape (`SpellDef::area_tiles(origin, point)` = the tiles it hits, for fights and the editor's preview),
                        components, concentration, classes, parts: Vec<SpellPart>, story_only, SpellVisual);
                        runtime/spells.rs (slots by class level, known / prepared / spellbook, concentration, scrolls,
                        casting out of fights, level-up picks), runtime/turns/casting.rs (Cast in fights: targets,
                        areas, resolve_spell, buffs in AC / speed / rolls); buffs = srd::conditions::Buff on ActiveCondition
  srd/                  the SRD 5.2.1 rules: equipment.rs (armor_class, weapon / armor proficiency, coins: change,
                        format_cp, FOCUS; ItemDef srd / cost_cp / weight / coin_cp, Weapon category + properties,
                        Armor category / base_ac / dex_max / str_min;
                        runtime/equipment.rs, runtime/money.rs = the purse, shops in coins), magic_items.rs (MagicItem =
                        ItemDef.magic: rarity, attunement (MAX_ATTUNED 3), bonus, effects = FeatureEffect, charges +
                        recharge at dawn (ItemStack.spent), ItemSpell, use_parts; SRD text parsers; runtime/magic_items.rs:
                        items in effect folded into hero_traits / who_traits, WorldState.attuned / ability_base, dawn,
                        spells from items in the Cast window; EquipSlot::WORN = neck, cloak, belt, feet, hands, two rings), dice.rs (expressions `2d6+STR`, seedable, a game's own `Dice`: `seed`,
                        RUSTPG_SEED, autoplay starts at 1; advantage / disadvantage), abilities.rs (six abilities,
                        modifier, proficiency bonus, the 18 SKILLS and the TOOLS by SRD index id, proficiency_id),
                        check.rs (Spec = what a check rolls: skill / ability / ability:tool / save; RollRecord = the
                        encounter.rs (Difficulty, EncounterEntry, the SRD's
                        XP_BY_CR, budget = own formula, pick within it, seed_of); combat.rs (pure rules of fights: FEET_PER_TILE, AttackSituation / odds, attack rolls, crit_dice,
                        Cover::of_lines, DeathSaves, step_cost); statblock.rs StatAttack + multiattack;
                        roll log); conditions.rs (Condition, ConditionSpec / ActiveCondition = WorldState.effects and
                        RtEntity.person.own_effects, rules(); 0.27's status effects read through reprs; runtime/effects.rs, rest.rs =
                        short / long rest, runtime/inspiration.rs = Heroic Inspiration: inspiration_frame, arm_inspiration,
                        WorldState::spend_inspiration / give_inspiration); damage.rs (DamageType, Defenses); rules.rs (rules.ron = the SRD's
                        texts of conditions, damage types, languages, alignments, abilities, skills + its race /
                        background ids; ATTRIBUTION / ATTRIBUTION_FILE, srd_content(db),
                        ProjectConfig.srd); statblock.rs (StatBlock = CharacterDef.stats / EntityInstance.stats; npcs.ron = the
                        SRD 5.2.1's 26 NPC templates: npc_template(id)); RulesSettings (ProjectConfig.rules: the new hero's scores, proficiencies, show
                        checks). WorldState.person.abilities /
                        proficiencies / rolls + check() / roll_dice(); runtime/rolls.rs shows checks, the journal's
                        Rolls page, status rolls= abilities= prof= profs=
  rooms.rs              the rooms of an interior (0.41): Rooms::of = a flood fill over the wall pieces (is_wall: a
                        block >= WALL high or a door), a room number per tile, `near` = a near wall drawn low,
                        `inward` = a window's inside, `way_out` = a door in a portal left by its door (stands
                        whole); runtime/interiors.rs (Loaded.rooms, near_walls, room= / indoor= status),
                        the editor's studio/src/scene.rs draws the same
  races.rs              RaceDef (defs/races.ron): bodies per sex, creator looks, proficiencies (no max HP / speed / defense since 0.36: walk_ft, hp_per_level, traits)
                        (RaceDef.skills), size, SRD data (parent = subrace's race, merged(), ability_bonuses,
                        walk_ft, size_category, darkvision_ft, languages, resistances, traits, choices
                        (RaceChoice/ChoiceKind), colors); build_hero (creator picks -> scores, proficiencies,
                        languages, resistances); runtime/races.rs applies them (WorldState.person.race)
  backgrounds.rs        BackgroundDef (defs/backgrounds.ron: proficiencies, language_choices, equipment, feature),
                        LANGUAGES / language_label (runtime key language:<id>)
  classes.rs            ClassDef (defs/classes.ron: hit die, saves, proficiencies, skill choices, equipment, levels 1-20
                        with features + numbers, subclasses), ClassFeature (FeatureEffect = the passive vocabulary +
                        Resource / Act (ActEffect, ActCost) / riders, FeatureChoice), HeroClass (class, subclass, picks: WorldState.class, CharacterDef.class + level,
                        Companion.class), ClassTraits::of (effects at a level); runtime/classes.rs (hit die, AC, speed,
                        training for checks, member_block = a classed party member's stat block, set_class of anyone of the party),
                        runtime/levelup.rs (the level-up window over WorldState.party.levelups, a feat's rows: `level_rows`, `feat_options`, `feat_rows`; autoplay `levelup`)
  feats.rs              FeatDef (defs/feats.ron, SRD 5.2.1: category, Prerequisite + `refusal(Candidate)`, AbilityIncrease, effects),
                        TakenFeat (`feat:<id>` picks in HeroClass.picks, WorldState.person.feats), `raise` (scores), `add_traits` (into ClassTraits);
                        runtime/feats.rs (`give_feat`, the status field `feats=`)
  alignment.rs          Alignment (the nine + Unaligned; reads the variant or the SRD's words), Law, Morality,
                        `matches` (the condition *Alignment is…*), `parse_test` (scripts' words); WorldState.person.alignment,
                        StatBlock.alignment
  gods.rs               GodDef (defs/gods.ron: a project's own gods, a pantheon = the name they share), `in_order`;
                        runtime/faith.rs (*Set alignment* / *Set god*, `must_have_god`, autoplay `alignment` / `god`,
                        the status fields `alignment=` and `god=`); the creator's Page::Beliefs in runtime/creator/ (0.45, A16, until then one file: mod.rs = Creator, Page, Row, update_creator, start_created;
                        creator/pages.rs = what a page offers; creator/rules.rs = scores, increases, picks, kit; creator/draw.rs = layout and look; creator/tests.rs = the rules' unit tests),
                        the level-up's god row in runtime/levelup.rs; crates/engine/tests/play/faith.rs plays them
  achievements.rs       AchievementDef (defs/achievements.ron), Progress = the player's unlocks
                        (achievements.ron next to settings.ron, not in save games)
  crafting.rs           RecipeDef (defs/recipes.ron): result, ingredients, station, skill level;
                        missing / craft / fits
  structure.rs          StructureDef::capture / place (ground cells + decorations + clear marks +
                        collision + entities; editor-only, placing writes ordinary ground / decor)
  project.rs            ProjectConfig (project.ron), defs loading/saving (DEFS list, parse_defs),
                        TILE_SIZE = 32, CharacterCreation / SexChoice, ENGINE_VERSION (written as engine_version),
                        made_before_045 / refuse_older (PROJECT_FORMAT; MADE_BEFORE_045: the one message for every file before 0.45.0)
  settings.rs           player options (Options menu): ~/.config/rustpg/<game>/settings.ron,
                        RUSTPG_SETTINGS_DIR overrides the folder (set it to a scratch dir in tests)
  render/character.rs   Anim (what a character does: walk, idle, attack, hurt, extra clips) and the look /
                        equipment of a placed character. Characters are 3D models: an Appearance =
                        model + colors (feature name -> colour); Models::look_of resolves it (model, else
                        the built-in mannequin, models/mannequin*.glb embedded in the engine); render/recolor.rs maps a model's feature shades onto
                        the chosen colour by brightness. ModelDef.playable / female = offered by the
                        creator. Old figure sheets (`kind: Body`) load as plain textures.
  hands.rs              held items: in_hands() = what is in which Hand (the weapon or a tool in use, the left
                        hand's item, by their kind; a carried prop fills both); render/model/posed.rs
                        puts their 3D models (ItemDef.model) on the hand bones (an item without one isn't
                        shown), held_tip = a held item's far end; carried_model() = a carried prop's 3D
                        model (its first state's), drawn upright in front of the chest at most ARMFUL of
                        the figure's height (render/model/posed.rs carried_prop; a painted prop isn't drawn).
                        Items on the ground: model::lying_rotation (long along the ground, flat on its face,
                        else standing, from the hold data), render/model/items.rs lying_id(item) = a still model
                        made on first draw (LYING_SCALE, LYING_MIN), Assets::draw_item / draw_item_contact /
                        item_rect (the game, the editor's scene); without a model the icon
  (pieces)              figures from pieces: ModelDef.part (ModelPart: slot, style, fits, hides, offer) = a model worn
                        by others, ModelDef.parts = a figure's own pieces, ModelDef.stand = the figure's height when
                        its file is only its head, Appearance.parts (slot -> piece id or style, NO_PART), ItemDef.wear
                        = the style shown while worn (Gear.worn); render/model/gear.rs parts_of (own < chosen < worn, hides),
                        pieces skinned with the body's pose (Model::bind_to / skin_on) and drawn with it,
                        feature colours by name with the body's defaults; creator rows Hair style / Beard
                        (CHOSEN_SLOTS); Models::sheet / check (agent tools model_sheet, model_check); status parts=
  model.rs              3D character models: Model::load (gltf crate: skinned mesh, nodes, skin, clips,
                        texture downsized), add_clips (more files of the same rig), pose (root motion
                        removed), skin (CPU), facing_of (clip alignment), put_clip / remove_clip (a clip written into
                        or taken out of a file of clips); model/carry.rs (a clip carried to a
                        skeleton with other bones: Model::clip_carried, carry::Pair); render/model/posed.rs puts poses
                        together (held items at the hand bones, pieces, a carried prop, busts; Models in Assets;
                        PoseReq / Cell / Gear): live in the game (Models::set_live, Cell::live: the meshes and
                        their bones for render/scene3d/, LIVE_PER_FRAME / LIVE_KEEP), else a picture drawn
                        by the scene's pass (Models::picture, PX = 2 or the density asked; PICTURES_MB,
                        RENDERS_PER_FRAME), render_item_icon (scene3d::parts_picture); status / made /
                        poses_report; ModelDef in defs/models.ron, Appearance.model
  ground.rs             painted ground: MaterialDef (defs/materials.ron), Ground = chunked 8 px cells (a
                        map material slot + 1), brushes (paint_circle / line / flood_fill, paint_ellipse with rings, smooth), MaterialTable
                        (walking per cell, tiles blocked when half their cells are, footsteps), Shore and
                        distances_inside (a cell's distance to its material's border, for the shore fade);
                        render/ground.rs draws it with a WGSL shader (cell textures with two cells of
                        border, an atlas of slots sized per material with mipmaps, the material table
                        texture, MaterialDef::texels, filtered wrap sampling, anti-tiling, the second texture in
                        patches and the detail picture (`Assets::ground_pictures`), the shore fade from the
                        cell textures' green channel, wide soft
                        edges over 4 x 4 cells, straight edges, round hard edges over 5 x 5, rims, flow); its
                        functions are render/shaders/ground.wgsl, shared with the 3D scene's terrain (scene_ground = the chunks
                        in view, the atlas, the table, the noise: SceneGround)
  building.rs           buildings from measurements: PropDef.building (BuildingShape: walls on the hitbox, Gable / Hip /
                        Shed / Flat roof, ridge, pitch, overhang, tiled pictures, Opening doors / windows by
                        WallSide, chimneys) -> build() = a still Model (units = tiles, x east, y up, z south), registered as
                        model `@building:<prop>`, and one for each place it stands at (`@building:<prop>@x,y`: place_id, Models::place);
                        BuildingShape.walls = false: a roof alone; joins = joined buildings (build_joined: the roof runs
                        on into the other's; the scene's depth buffer hides what lies inside it);
                        lit windows: Placed::windows (SeenWindow: pane, light), glows / map_glows (Glow; a light
                        dropped where a building hides its ground: Placed::hides), lit_picture (the glass lit);
                        round ones (BuildingShape.round: round_geometry, Cone / Dome roofs, roof_of, openings by
                        angle; Placed::angle_of, Placed::footprint) and round rooms (room_wall: room_geometry in
                        sectors whole and as kerbs = Model::parts, room_sectors, Placed::ring / sectors,
                        ROOM_WALL / ROOM_HEIGHT)
                        building/look.rs (Look: a style with what it leaves open chosen from seed(prop, feet)), parts.rs
                        (what a style builds on: frames, stones, buttresses, sills and shutters, ivy, bay, porch, dormers, chimneys,
                        turret), field.rs (Field: lean, bulge, sag, storey, batter; natural = cut finer, weathered, bent),
                        atlas.rs (Pages: the pictures shared by a style's buildings), foot.rs (WallFoot: the ground before
                        walls, for scatter sets against walls), hung.rs (hangs_on_wall, hung_on: the house a sign or lamp
                        hangs on, HungOn::stands_out: how far its wall stands out there; drawn so by Assets::hung_feet), doorway.rs
                        (Doorway: the opening a drawn door is set into: the wall cut open round it, its reveal, DEEP)
  decks.rs              props walked on (PropDef.walk_on: piers, bridges, ramps): Deck::of (its footprint and length by facing),
                        profile (Flat / Ramp / Arch / Sag), Decks (of_map, of_placed, height_at, seen_at = the ground point whose top the
                        pointer sees), lift (a height as a step on the ground), raised_light; drawn by scene3d::raise
  decor.rs              decorations: Decor (a prop's picture at a pixel position; Flat / Sorted / Above),
                        Map.decor_defs + Map.decor, DecorIndex (by chunk), DecorLook (rect_at: turned, a building
                        mirrored; a round building's ellipse and a round room's ring: overlaps_at / crossed_at /
                        ring_at), ScatterDef
                        (defs/scatter.ron); the runtime
                        draws them sorted with characters and puts solid ones into the occupancy base
  hooks.rs              script hooks: HookDef (ProjectConfig.hooks: hook, function, priority, enabled), HOOKS (names, map
                        fields, docs), HookTable; ScriptHost::call_hook (map in, changed map or () out, under
                        HOOK_OPERATIONS); runtime/hooks.rs Game::hook / hooked at the call sites (damage, heal,
                        item_use, xp, level_up, buy / sell (shop_ui price cache), craft, map_enter, new_game,
                        save, load, menu_open, effect_apply); status hooks=
  plugins.rs            plugins: plugins/<id>/ (plugin.ron = PluginDef: version, api, parameters (ParamDef / ParamKind /
                        ParamValue), hooks, title / pause entries, hud, keys (KeyDef / KeyWhen); scripts/, defs/ with files relative to
                        the folder), ProjectConfig.plugins (PluginRef: id, enabled, parameter values, keys' defaults, load order);
                        game_keys / keys_of = the keys a game has (PluginKey, id `plugin/name`); keys.rs's
                        plugins' keys (Chord = a key with modifiers, set_plugin_keys / set_plugin_bindings, place,
                        plugin_conflicts / act_plugin_conflicts, default_clashes for release::check), runtime/plugin_keys.rs
                        (update_plugin_keys each frame: where the player is, calls the functions; status plugin_keys=,
                        plugin_keys_at=), the Controls page's rows in runtime/menu.rs (Row::PluginName / PluginBind,
                        Settings.plugin_keys);
                        apply (the game adds the enabled ones in Game::new: hooks, menus, missing defs; scripts via
                        ScriptHost::set_extra_dirs, plugin_param); shared as a pack (id `plugin.<id>`), read from one, installed and removed:
                        plugins.rs of crates/content; the editor's plugins.rs / pluginspage.rs (the
                        Scripts & plugins page; `plugins …` script words); status plugins=
  dialog_codes.rs       message codes in dialog / choice texts ({c:gold}…{/c}, {i:item}, {w:0.5}, {s:2},
                        {name:…}, {at:top}): split / plain / unknown_codes; runtime/ui.rs types and
                        draws them (codes become private-use marks that survive wrapping)
  fog.rs                fog of war: Explored (tiles per map, saved as a compact string), REVEAL_RADIUS
  fonts.rs              project fonts: FontDef (defs/fonts.ron: TTF / OTF, pixel grid, scale, licence),
                        FontRoles (ProjectConfig.fonts: ui / dialog / hud / title / map / number + fallbacks), Coverage
                        (ttf-parser cmap), BUILTIN + builtin_chain (the fonts built into the game, engine/fonts/,
                        each beside its OFL licence: Alegreya Sans, Alegreya, Cinzel, EB Garamond, IM FELL,
                        Noto Serif CJK JP / SC cut to the runtime's texts), builtin_covers / proggy_covers;
                        runtime/text.rs draws with them (text::role guards, runs split per character by font:
                        the role's project chain, then its built-in chain, then ProggyClean; split_label)
  menus.rs              the title screen and pause menu: TitleScreen (ProjectConfig.title: background map
                        at a tile / hour or a picture, logo, music, darkening, entries, align, panel),
                        PauseMenu (ProjectConfig.menu), MenuEntry (built-in + Custom = a script function),
                        ProjectConfig.credits; runtime/menu.rs builds its rows from them (empty = built in)
  pictures.rs           picture layers: Picture / PictureLook / PictureMove / PictureTargets, Easing, Blend
                        (WorldState.on_screen.pictures, saved); runtime/pictures.rs runs Show / Move / Erase picture
                        and draws them above the map, below the HUD
  routes.rs             move routes: RouteStep (move, toward / away, turn, wait, jump, speed, anim, sound,
                        through, script; summary / parse); runtime/routes.rs runs them (Action::MoveRoute,
                        routes end with the map, hop drawing, route clips)
  common_events.rs      CommonEventDef (defs/common_events.ron): name, CommonTrigger (Call | Parallel{flag} |
                        Autorun{flag}), actions; Action::CallCommon inserts them; runtime/common.rs runs the
                        parallel ones (own ActionRunner each, Game.common_runs) and queues autorun ones
  camera.rs             CameraAim (Player | Tile | Follow) of Action::Camera; runtime/camera.rs pans / zooms
                        (Game.cam, camera_focus feeds Game::camera; back to the player when the event is
                        over); runtime/scroll_text.rs = Action::ScrollText (modal overlay, also on the title)
  runtime/screens.rs    every screen and window over the world (enum Screen, the list `screens!`): is it open, who is asked
                        first (update_screens), what lies over what (Layer, draw_screens), what each holds back
                        (Rule: screen_says; plugins' keys: screen_keys); a new screen is one entry; screens_tests.rs
                        pins the orders on a real game
  runtime/input_box.rs  Input number / Input text: the window, its input, status input=; WorldState.story.texts = text
                        variables ({name} placeholders, Cond::TextVar, get_text / set_text)
  timers.rs             timers: Timer (left, shown, function / event at the end), tick, clock
                        (WorldState.story.timers, saved); runtime/timers.rs counts down (not in menus / dialogs),
                        draws shown ones, queues their end; Cond::Timer
  screen_fx.rs          Tint screen / Fade out / Fade in: Overlay (a colour changing over seconds), ScreenFx
                        (WorldState.on_screen.screen, saved); runtime/juice.rs draws them (+ the unsaved flash)
  script_ui.rs          script UI data: HudElement / HudKind (text, image, bar, minimap: runtime/worldmap.rs draw_minimap, drawn by runtime/parchment.rs) / Anchor (WorldState.on_screen.hud, saved),
                        Source (a bar's value: variable, number, hp:NAME, max_hp:NAME), ScriptWindow /
                        WindowRow / WindowRequest (WorldState.asks.window, not saved); runtime/script_hud.rs
                        draws the HUD elements and the modal script window
  skin.rs               UI skins: SkinDef (defs/skins.ron: nine-slice pictures of texture frames, colours,
                        dialog colour names; every part optional), ProjectConfig.skin; runtime/skin.rs
                        draws every window frame, button, cursor, toast, HUD frame, bar and window text
                        colour (each call takes the place's built-in colour: no skin = unchanged look), the
                        outline's colours (skin::Outline: usable, locked, foe; 0.42) and
                        scroll_bar; runtime/ui.rs Scrolls = the windows' long texts that scroll in their
                        box (Scrolls::text draws one, input once a frame; status desc_scroll=)
  formation.rs          the party's formations (0.44): PartyFormation (WorldState.party.formation: the chosen id, two own
                        ones), the predefined slots per party size, validate (set_own_formation), filled / moved / own_default (the formation window's edits), turned / heading_of;
                        runtime/formation.rs walks them
  character.rs          CharacterState = what the hero (WorldState.hero) and a party member (Companion.sheet) have alike
                        (class, xp, level, slots, prepared, spent, conditions…); write_flat / read_flat keep its fields
                        among the outer struct's in a save
  state.rs              WorldState = save game, its functions (checks, money, dropped things…), Sex, expand_text() placeholders;
  state/parts.rs        its parts: Place, Clock, HeroPerson, PartyState, Story, TravelState, MapsState, DiceLog, OnScreen (and
                        Asks, SpeakerName: not saved)
  strict.rs             fields nobody reads in a RON text, by where they are (unknown_fields): `WorldState::from_ron` refuses such a save
                        in unit tests and with RUSTPG_STRICT_SAVES=1 (the play tests); the game itself passes over them
  map/                  Map (painted ground, decorations, collision, objects), zones (spawn, portal,
                        trigger, spawner, encounter, transition), io.rs = map file format (postcard ground /
                        decor + RON `Meta`; versions 1 / 2 (tile maps) are refused)
  worldmaps.rs          world maps (0.38): WorldMapDef (defs/world_maps.ron: picture, size in points, Place = a map
                        and spawn at a point, known or not; Route = a line through Points between two places,
                        time in hours or days (walked_between: 8 h a day), terrain, Needs = flag / item / text),
                        Journey and WorldPlace (WorldState.travel.journey / world_place / known_places, saved);
                        runtime/travel.rs = the travel screen on parchment (ZoneKind::WorldExit, Action::OpenWorldMap,
                        open_world_map / travel_to / know_place), journey_step (clock, meals at midnight, forced
                        march, a camp's long rest), status travel= journey= world_place= places=;
                        Encounters (a route's or its Terrain's table, chance per stretch: roll_stretch), Terrain
                        (battle map, spawn, foes zone), RouteEvent (When: share / after / chance; common event or
                        script function), Journey's delay / turn_back / detour, RoadFight (the encounter fought);
                        runtime/roadside.rs = encounters and events on the way (road_points rolls and runs them
                        from journey_step, road_encounter puts the party on the battle map, update_roadside starts
                        the fight and goes on or flees, RoadEncounters = autoplay `encounters`, status
                        road_encounters=); crates/engine/tests/play/travel.rs plays a journey and a save made
                        halfway, crates/engine/tests/play/roadside.rs an encounter won, fled and an event's change;
                        Route.vehicles (the kinds that travel it), Place.passage (passage and hire), encounters_of
                        (the tables of a journey: the route's or terrain's, the vehicle's beside or instead)
  vehicles.rs           mounts and vehicles (0.38): VehicleDef (defs/vehicles.ron: kind, speed, seats, load, price,
                        picture, own Encounters with TableUse, Upkeep), Passage (fare per hour of a route),
                        OwnedVehicle (WorldState.travel.vehicles, where each waits), JourneyVehicle (Journey.vehicle);
                        runtime/vehicles.rs = the ways to a place (Way: foot, owned, passage; ways_there, pay_way),
                        vehicles given / bought / taken, upkeep at midnight (update_upkeep), status vehicles=
                        upkeep=; crates/engine/tests/play/vehicles.rs plays the example's horse, boat and ship,
                        crates/engine/tests/play/world_paths.rs the rest (an encounter by chance, an event by
                        chance turning the boat back, the seats and load refused, vehicles as quests' rewards and
                        the scripts' vehicle functions)
  mapdraw.rs            maps drawn in ink on parchment, the parts without a GPU: masks (the ground's kinds,
                        MaterialDef::map_kind, as soft masks per band with the depth into water and void),
                        things (props by PropDef::map_symbol, woods thinned), open_edges (wall pieces outlined
                        as one), place_labels (greedy, leader lines, dropped when crowded), minimap_view (a
                        small map fitted); runtime/parchment.rs draws them
  render/model/         the project's 3D models posed and drawn (`Models`), a file a job: mod.rs (`Models`, `Loaded` / `Core`, live
                        poses `Live` and the cache of poses, begin_frame), loading.rs (`Need`, load_shared / lazy /
                        on_demand, get / item, take_arrived, let_go, set_def, core_of), gear.rs (`Gear`, `PoseReq`, parts_of, sheathed,
                        anim_for, clip_req), posed.rs (posed = a pose put together, the hand bones, carried_prop, `Shot`, pose_with),
                        items.rs (held items' models, lying ones, render_item_icon), textures.rs (colour features, `Levels`,
                        `TextureJob`), detail.rs (follow_plan, close views), buildings.rs (`BuildingKit`), stills.rs (`StillMesh`,
                        `StillJob`, ground_rect), pictures.rs (still, sheet, bust_image, draw),
                        orbit.rs (one model from any side in any clip, for the editor: `Orbit`, clip_pose, clip_picture), info.rs (check, info, rig_view), tests.rs
  render/detail.rs      texture detail follows the view (0.42): Plan (the player's TextureDetail and the view's scale
                        in steps; ground / standing = the top mipmap levels a ground picture or a model's texture
                        leaves out), plan / set, next / follow / settle (finer at once, coarser after two seconds or
                        at a map change), option (Full in the editor and tests); used by render/ground.rs build_atlas
                        and render/model/mod.rs Loaded::detail_skip; runtime/menu.rs follow_detail sets it each frame
  render/texturedetail.rs the project's textures on the card and the texture detail (0.42): sort (which follow the
                        plan: pictures only props, beds' covers and crops name, 2 texels per world pixel and more;
                        which the game makes when first drawn: buildings' wall, roof and opening pictures; through
                        refactor.rs textures_named), Follows (skip: Plan::standing held to whole
                        frames), texture_at (a picture made smaller, gfx's Texture2D::from_mips_as standing for its
                        size), made_now (SheetPicture::texture when first drawn), Assets::follow_sheet_plan (remakes
                        beside the frame, three a frame to the card; runtime/menu.rs follow_detail each frame)
  render/icons.rs       the icons (0.42): Icons::load = every picture file the definitions name as an icon (items,
                        spells, achievements, portraits, vehicles, shots) decoded beside each other and packed onto
                        pages of at most 2048 x 2048 (2 px apart, edges bled), `[perf]` step `icons`; Assets::draw_icon_in
                        (a grey stand-in when missing), draw_picture_fit / draw_picture_rotated / draw_picture_at_feet
                        in render/mod.rs; runtime/combat.rs ShotLook = a shot drawn from frames (spells) or a picture
  render/keptground.rs  the ground pictures' average colours kept between starts (0.46): KeptGround::open (a RON file per project in
                        the cache folder, `<RUSTPG_SETTINGS_DIR>/ground/` in tests), color (by the picture's size and time), keep,
                        write; `[perf]` step `materials`: `known=` how many weren't decoded
  render/sketch.rs      the bestiary's ink sketches: make (a pose rendered whole and larger by render/model/pictures.rs
                        Models::still: colours, normals, depth; sketch_yaw: animals from the side), ink (the CPU
                        filter: outline, lines where parts overlap and between colour areas, hatching, Pen), fit
                        (placed in the frame by its drawn bounds); runtime/journal.rs draws the journal's pages on
                        parchment with them; crates/engine/tests/play/bestiary.rs fits every starter creature (GPU)
  render/cloth.rs       skirts and cloaks as sheets of points (0.46): sheet_of / Grid::build (laid over a piece's mesh when it loads), Drive (what
                        a pose does with it), Sheet::step (one step), room_of, PoseCloth::settled (hanging at rest, for pictures), Care
  render/moving.rs      figures from frame to frame (0.46): figure (between two poses, turns and clip changes eased, sheets and chains
                        moved on), at_rest (without an owner), care_for (who is moved finely), gust (the wind at a figure), report (`cloth=`)
  render/model/clothed.rs  what a pose does with the cloth worn in it: sheet_pose (a sheet's Drive), sway_pose (chains)
  render/model/fitted.rs   a piece moved, turned and sized on its bone (ModelPart::fitted, 0.47): fit_of (the fit as a matrix, put before the piece's
                        bones by posed.rs), grid_on (its sheet of cloth moved with it), Models::seat (the bone's axes, for the editor)
  render/sway.rs        hair, beards and tails that swing (ModelDef::sway): rig_of (the Sway… bone chains of a piece), settle (a
                        pose's chains at rest, for pictures), live_bones (a figure's own chains stepped at a fixed
                        step in the world's pixels, by owner: sway::owner round the hero and each entity), Sim::step
  render/scene3d/       the world as a 3D scene, the one way the game and the editor's map view draw; one path for all, `scene3d::X`
                        (0.45, A16: until then one file): mod.rs (options, the camera, State = what lives from frame to frame, Globals, glow
                        and outline over the screen), scene3d/capture.rs (what is asked: begin, set_anchor, prop, block, card, pane, figure,
                        outline, ground, flats, lamps, indoor), scene3d/finish.rs (finish, figures, card_bias, caster_view), scene3d/cover.rs
                        (drawn_rect, pick_box, mesh_hit, model_cover, card_cover), scene3d/sky.rs (Sky, sun, contact_share),
                        scene3d/pictures.rs (live_draw and the pictures made with it), scene3d/tests.rs (those that draw);
                        live_picture / parts_picture / live_stills draw live poses into pictures (thumbnails, workshops,
                        Models::sheet, bust_image, item icons) and Models::still (sketches);
                        what stands is collected while Game::draw (and the editor's map view, studio's scene.rs) walks
                        it in depth order, set_anchor per thing (prop = a 3D model as its mesh, block = a box, card = a
                        picture upright at its anchor, pane = a lit window's pane, casts_no_shadow = a prop whose
                        PropDef::shadow is off, left out of the shadow map; what else is drawn
                        flat meanwhile, arrows, spells, the hit flash, a bed's sleeper, as triangles in its anchor's
                        plane); card_bias keeps the depth order's word for flat things (CARD_DEPTH .. CARD_REACH);
                        finish draws it through gfx::scene with the iso view as an orthographic camera (view_matrix)
                        and a sun from the hour (sun, light_matrix), lays the picture on the screen and the panes'
                        marks into the screen's alpha; Models::still_mesh gives the meshes, drawn_rect a 3D
                        prop's rectangle (Assets::prop_drawn_rect); figures are live poses (render/model/mod.rs Live: a
                        pose's bones and its picture's camera, Cell::live, Models::set_live,
                        figure_mesh = a FigureMesh skinned on the card) collected by `figure` (Lay: standing, cut off
                        when sitting, lying in a bed) and drawn by `figures` with their bones in one texture
                        (gfx::scene send_bones); the hit flash and see-through figures are the same meshes drawn
                        Faded; figure_picture draws one into the game's windows (portraits, the creator, the
                        character's window); the ground (`ground`: the chunks as Terrain with its
                        materials, shaded by the sun) with what lies on it (flats_begin / flats_end: a layer of the
                        screen drawn into the terrain); what is marked on the ground is drawn after the scene, over
                        everything; the sun (`Sky::of`: the hour, the map's lighting, MapLighting.fixed_sun,
                        ProjectConfig.shadow_softness; the moon by night, FIXED_SUN indoors and fixed) and one shadow map
                        drawn again only when what casts or the sun changed (State.shadow_keys, a hash of the casting
                        groups; bones every BONES_EVERY frames; gfx::scene SceneFrame.shadow_redraw); faded things
                        cast through a dither at their fade's strength (fs_shadow); `lamps` hands the nearest LAMPS
                        of the light map's circles (light.rs Light::now, `under` / `height`) to the shader, which
                        lights the faces turned to them (solid_light); `options` = the environment, then the
                        player's Options › Graphics › Shadows / Smoothing (a game's own, scene3d::Own; set_choices from runtime/menu.rs
                        apply_settings), then the device (software: off);
                        `casts` says whether the soft patches under what stands (render/mod.rs contact shadows,
                        the figures' blobs) give way to the shadow map; tests a_wall_hides_a_card_behind_it,
                        a_figure_inside_what_was_drawn_before_stays_in_front, a_faded_wall_shows_what_stands_behind_it,
                        flat_drawing_lands_in_the_scene, a_pane_is_marked_only_where_it_shows,
                        a_skinned_figure_stands_where_its_picture_stood, new_live_poses_wait_for_the_next_frame,
                        the_ground_lies_in_the_scene_and_takes_the_shadows, marks_go_over_what_stands_and_flats_under_it,
                        the_shadow_map_is_drawn_when_needed_and_faded_things_cast_faintly,
                        a_lamp_lights_the_face_turned_to_it, what_casts_no_shadow_leaves_the_ground_lit (GPU),
                        the_sun_follows_the_clock; mirror (water seen and Options › Graphics › Water reflections:
                        what stands drawn again mirrored, half size, pass 2, into extras[5]), glow / draw_glow (the
                        lamps' streaks on water, a gfx::scene Glow side pass added after the light map), water_said
  render/water/         water drawn by depth (0.41, MaterialDef.water = ground.rs WaterLook; 0.45, A16, until then one file: water/making.rs =
                        the field's making and mending on the CPU, mod.rs = the field on the card and what the frame asks): build makes the map's
                        water field on the CPU (bank distance and distance to what stands in the water by exact
                        distance transforms, a stream's share and direction along its course from a structure tensor,
                        the bed's material from the nearest bank; decks count as water), Field (its texture, blocks
                        for `seen`), textures (ripples, foam: crates/engine/water/*.png), globals (sky, glint, rain,
                        night lift, the pass), render/shaders/water.wgsl (the scene shader's water: surface, waterline, submerge,
                        mirror_cut, fs_glow); render/ground.rs makes the field again (GroundRenderer::water_field,
                        on entering and at most four times a second while the ground or decorations change); tests
                        a_stream_runs_along_its_course, decks_over_water_and_what_stands_in_it
  render/shaders/       the engine's shaders, a .wgsl file each, read with include_str!: scene (+ ground + water = the 3D scene's,
                        joined in render/scene3d/mod.rs), ground_chunk_vertex + ground + ground_chunk_fragment (the 2D ground's, in
                        render/ground.rs), grade, outline (render/scene3d/mod.rs), white (runtime/juice.rs), map_ink and map_fog
                        (runtime/parchment.rs); render/shader_tests.rs validates each as it is put together (a new file is added
                        there); gfx's own two (default, present) are in crates/gfx/src/shaders/
  render/chasm.rs       chasms (0.43, MaterialDef.depth > 0): Specs (the chasm materials by cell value: depth, floor,
                        wall picture), build_chunk (one chunk's rock walls by marching squares over the 8 px cells:
                        rows from the rim down, rough at depth and none at the rim, smooth normals over a ring of one
                        square, a skirt only where a chasm meets the map's edge, the floor's rectangles), rock_picture
                        (the built-in wall rock), Chasms (the map's cache: rebuilt per chunk when the 3x3 chunks'
                        Ground::chunk_edit changed) -> Drawn (walls, floors, deepest); drawn by render/scene3d/
                        (fs_solid chasm_wall, fs_terrain chasm_floor, lava's glow in render/shaders/water.wgsl fs_glow); tests
                        a_pit_has_walls_from_its_rim_to_its_depth, a_skirt_only_where_the_chasm_meets_the_edge
  render/interior.rs    the light inside a building (0.41, LightMode::Indoors): Window (window_of: a prop with
                        PropDef.window, its opening from Models::span, its inward side and room from rooms.rs),
                        patches (the sky's band and the sun's patch through each window by the hour, rain; Patch =
                        a quad on the floor), fills / fill_of (a room's daylight), casters (the nearest CASTERS = 2
                        lamps or sunlit windows that cast shadows: Caster::Lamp / Window), patch_picture; drawn into
                        the light map by lighting.rs LightPass::draw_indoors and in the scene's shader (scene3d/capture.rs
                        `indoor`: Globals.patches / casters, the casters' shadow views in halves of the sun's
                        shadow map, gfx::scene::ShadowView); runtime/interiors.rs gathers it for a frame
  events/               GameEvent, TriggerOn, Cond, Action (mod.rs; Action::Off = an action switched off, skipped); ActionRunner (runner.rs); ActionCtx.subject = who set the event off
                        (a Who, or None: nobody in particular, 0.44); speaker.rs (Speaker: a party member as conditions and scripts read it)
  script/               mod.rs = Rhai engine (ScriptEngine, ScriptCtx, limits) and `register_api`, which calls the script API's
                        sections: vars.rs (flags, variables, timers, chance), items.rs (items, money, equipment), player.rs (the hero),
                        dialog.rs (say, ask, barks), entities.rs (placed things by name), party.rs (companions, members), travel.rs
                        (maps, journeys), scenes.rs (cut-scenes, camera, fades, pictures), windows.rs (script windows, the HUD),
                        system.rs (sounds, music, saves, plugins), quests.rs, time.rs (clock, weather), rules.rs (checks, damage, conditions), spells.rs,
                        levels.rs (experience, classes, feats)
  script_refs.rs        ids inside scripts: string arguments of API calls (API_IDS), used for
                        renames (rename_in_script) and the editor's script check
  runtime/              Game: mod.rs (the struct, `new`, the frame's order: `frame`, `step`, `update`), and its jobs beside it. What
                        a system keeps between frames is one struct in its file, a field of Game: firing.rs Events, entermap.rs
                        MapChange, saves.rs Saving, spells.rs Resolving, turns/ Turns, companions.rs Party, screens.rs Windows, drawing.rs
                        FrameView and Painters, hud_buttons.rs Hud, fx.rs Effects, furniture.rs InUse, gather.rs Gathering, locks.rs Locks,
                        spawner.rs Spawning, portraits.rs Speaking, waiting.rs OtherMaps, quests.rs QuestWatch, races.rs RaceCache, look.rs
                        Languages, hooks.rs Hooks, plugin_keys.rs Plugins, item_use.rs ItemUse, party_builder.rs YourParty; the jobs:
                        runtime/who.rs (`Entities`: the map's list with the hero's entity in it; `Who` = a runtime uid, the hero's `HERO_UID`; `player`, `body`, `who_named`),
                        runtime/entity.rs (`Body`, `RtEntity` with its `Rare` parts, `Loaded`: made (`new_rt_entity`, `build_placed`), found by name, moved (`update_entities`), kept (`persist`)),
                        runtime/entermap.rs (`Arrival`, `Fade`, `take_map`, `enter_map`, `transition`, `finish_transition`),
                        runtime/collide.rs (`Mover`, `tile_solid`, `rebuild_occupancy`, `rect_blocked_by`, `free_spot`, `try_move`),
                        runtime/firing.rs (`Source`, `zones_at`, `put_down`, `zones_changed`, `collect`, `fire`, `check_clock`; *Try it*: `raise`, `raise_one`, `add_stand_in`),
                        runtime/record.rs (`Dev::record`, only in the editor's Play tab: what events did, `record_events`, `recorded_events`, `recorded_changes`, `running_events`),
                        runtime/overlays.rs (`Overlays`, only in the editor's Play tab: zones, hitboxes, use spots, ways and senses drawn over the world),
                        runtime/interact.rs (`update_player`, counters, what is in front and in reach, `interact_entity`, `use_item`),
                        runtime/saves.rs (`save_game`, `write_save`, the autosave, `adopt_world`, `load_game`, `prepare_world`),
                        runtime/drawing.rs (the view and cameras, `draw`, decorations and blocks, `update_cover`, `draw_entity`, `draw_debug`),
                        runtime/execute/ (`impl ActionHost for Game` in mod.rs: `execute` hands each action to its group's file: talking.rs, state.rs, world.rs,
                        scenes.rs, rules.rs, magic.rs, the groups of editor-core's `ACTION_GROUPS`; `blocked`: what the running event waits for),
                        runtime/timing.rs (`Perf`: frame times, the loading report, memory: `RUSTPG_PERF`'s lines);
                        then status.rs (`Game::status`: the status line written a field a line), writer.rs (save games, thumbnails and photos encoded and written by one thread, in order; `Game::finish_writes`), mapread.rs (the next map read and its `ground::TileGrids` made on a thread while the screen fades out), minipre.rs (the minimap's signs and ground masks of the map about to be shown made on a thread: `start`, `make`), arrival.rs (what a map's first frame would make, made before it: `Game::prepare_view` as a map is entered, `prepare_arrival` a step a frame of a change's fade-out, `draw_ahead`; `ground_ready` / `models_ready` for tests), loadsign.rs (the sign on a long map change's black: the map's title and a moving mark, `ProjectConfig::loading_sign`, `RUSTPG_ARRIVAL_HOLD` / `Game::hold_arrival`, `loading_sign=`), charwin (the tabbed character window:
                        Character = inventory_ui, Sheet (SRD character sheet) / Spells = skills; C/I, K, L, Tab), cutscene (Play
                        cutscene: HUD off, bars, walk_to / approach / place), combat (HP, damage outside fights, defeat, HUD), bodies (falling
                        and lying: the model's `die` clip played once and held, RtEntity.lying, a defeated body
                        fading after it, the fight's and the game over's wait; status bodies=); `outline(colour)` after a
                        thing's set_anchor outlines it (0.42: its meshes, card or figure drawn again into a mask of up to
                        three colours, Kind::Outline / OutlineCard, after the scene; `draw_outline` lays the line round the
                        mask's shapes on the screen with the EDGE_SHADER, after the light; the editor's selection too), corpses (a defeated character's corpse:
                        Game::leave_corpse from defeat_how, its loot in WorldState.maps.containers under its own uid, WorldState.maps.corpses;
                        decay by the clock and on leaving the map, left-behind loot's DroppedItem.loot_at; the *Looted*
                        trigger; status corpses= / ground_loot=), dead_members (a party member who died, 0.44:
                        Game::member_dies keeps it in WorldState.party.dead and leaves its body as a corpse (Corpse.member); the body item
                        `body:KEY` made by sync_body_defs, taken out (bodies_taken), laid down (lay_body); revive_spell / raise_member,
                        the play-minute limit (WorldState.clock.play_clock); status dead=), party_builder (0.44: the step *Your party* after the
                        creator, ProjectConfig.party_building: Builder with the cards and picks, the nested creator for a member
                        (Creator.for_member, creator_member_def), update_party_start joins the picks once the map is in; status creator=,
                        autoplay `builder`), waiting (0.44: WorldState.party.waiting = characters waiting away from their placement
                        (wait_at, a member the player made who left: own_member_waits), WorldState.party.own_members = members made in
                        play (the map `@own`, their definitions synced into the db), join_anywhere / join_placed for `join_party`
                        from any map, ask_rejoin, the hooks party_join / party_leave / waiting_talk; status waiting=), turns/ (SRD
                        turn-based fights: turns/mod.rs = Game.fight = Combat (not saved), whose turn (begin_turn, next_turn, update_turns);
                        turns/begin.rs = start / join, initiative; turns/ending.rs = the end; turns/walking.rs = the walk with
                        opportunity attacks, reachable, way_distances (the way over turns, by jumps too), entering_cost (a step's feet, for both); turns/attack.rs = weapon_spec, attacks, combat_damage; turns/downed.rs = falls,
                        death saves, combat_heal; turns/dying.rs = the same outside a fight (falls_outside_fight, update_dying: no fight, a save a
                        round, first aid by who stands beside, who is walked while the hero is down); turns/command.rs = the autoplay's words and status; turns/orders.rs = who does as it is told or can't as it would (Command's words, Bestow Curse's faltering, Calm Emotions'
                        indifference, what rust ate, the antennae's reaction); area_ways.rs beside areas.rs = a wall that
                        breaks and leaves something (Wall of Ice), a creature's own area that moves and carries (a djinni's whirlwind); turns/auras.rs = what happens around a
                        creature by itself (StatBlock.auras: death bursts, auras, stenches: when, on whom, once a turn, what the AI keeps
                        off, drawn; status auras=); burning.rs beside objects.rs = props with object statistics in fights and on fire: attacks and spells at them, ignite_object, burn_objects
                        (once a round, a rest's hours too), douse_at, put_out_object; status burning=; turns/asked.rs = the who_* functions
                        a fight asks of a Who (0.45, A16: until then in mod.rs; who is who is runtime/who.rs); actions.rs = TurnAct + the SRD's actions;
                        ai.rs; ai_doors.rs = a shut door in an enemy's way (at_doors: who opens, who breaks one; door_on_way, ai_door_step; who_opens_doors = by Intelligence, also outside fights and in the party); doors.rs = the player's doors in a fight (use_door_or_walk); eyes.rs = whose eyes the screen shows (eyes, as_seen, blind_dark; status eyes=); ui.rs = order / action bars, overlays, cursor, log, input; features.rs = class actions
                        (the bar's Class entry, uses in WorldState.spent / Companion.spent, rests), riders, reactions,
                        ClassFx (rage…), ai_class_step; casting.rs = spells (Aim::Cast(spell, slot)); status combat= / death_saves= / resources= / class_fx=,
                        autoplay `turn …` = Game::turn_command, `turn class ACT`, `turn cast SPELL [NAME|X Y] [slot N]`, `turn aim`, `turn log`), equipment, locks (keys, picking: `pick_lock`, `shows_locked`, `lock_jammed`), lockmenu
                        (0.42: the lock menu beside a locked door or chest, LockMenu with what can work now (LockChoice: key, pick,
                        Knock, force, leave), `use_locked` = E / a click on a locked thing; LockNote = the popup over it; status
                        lock_menu= / lock_note=, autoplay `lock`), pickpocket (0.45: `pick_pocket`, the question beside someone while sneaking, Pockets),
                        undying (0.46: who can't die: `cannot_die`, `spared` = 1 hit point and the *Would have died* event),
                        nerve (0.46: who is hostile for a while and who runs: `turn_hostile`, `provoke`, `keeps_out`, `nerve_step`, `leaves_map`, `person_died` = a giver's quests cancelled; Nerves; status turned=), attackask (0.46: the question before a friend is attacked: `ask_attack`, `ask_before` for a fight's aim, AttackAsk; status attack_ask=, autoplay `attackanswer`),
                        shown (what is seen and heard of a fight's attack waits for the attacker's blow: Hold while turns::make_attack runs, the Show queue, held figures standing, shown_hp for the HUD and the turn order, status shown=),
                        inventory_ui (the one inventory window, opened for the hero, a party member or a container: what it does) / inventory_draw (its layout and look), hud_buttons (the corner's buttons), shop_ui, crafting_ui (Open crafting window; quality steps roll a check), achievements (checks, toasts), minigame (fishing; locks are DEX checks in locks.rs), furniture (sitting, sleeping: PropDef.use_spot), gather (gathering props with a tool, regrowing prop states), farm (farm plots: planting seeds, crops growing, harvest), activities (characters seen fishing / hammering / reading at their spot), crafting_ui also checks RecipeDef.station_state against the station prop (cooking fires), orders (companion orders menu, B / pad LB: stay, follow, gear), npc_use (characters use the items they carry: potions when critical, cures, buffs; companion ammo), healing ("heal whom?" choice for heal spells / items with ItemDef.use_on, companions' HUD rows, Action::HealCharacter), journal, creator, patrol (routes; walk_to_tile = A* walking shared with schedule = daily routines, stops on other maps = visitors, furniture), companions (follow, carried across maps via WorldState.party.members, the player plays every member's turns in fights, Link.ai only for summons and autoplay's test word `turn ai`), walking (walking one party member alone outside fights, 0.44: Game.walking = Walking::Party / Alone(Who), not saved; walked_body / walked_tile / walked_mover drive update_player, mouse.rs and the camera; member_takes / member_loots / member_drop, row_walk from healing.rs's party_rows (the hero's row first); status walking=, autoplay select / partyrow), item_use (using an item, the same for the hero and a member, 0.45: Game.actor() = who acts (fight: acting, else the walked member, else the hero); use_item(who, item) = wands, scrolls, poisons, keys, seeds, furniture, whom to heal, use_item_on(item, by, target) = its magic and on-use triggers with ActionCtx.subject, fight_use = what it costs in a fight; say_unpacked (a pack's one message); status actor=, memberbags=), speaker (whoever speaks, 0.44: event_subject = the subject of a GameEvent from Game.actor(), speaker_of builds an events::speaker::Speaker (the member's place in WorldState.party.members and what is worked out with the definitions; the rest is read on its sheet), member_cond, check_by_subject, enter_subject sets WorldState.speaking.name ({speaker}) and the scripts' speaker(), answerer = the name the dialog box shows before a member's answers; status dialog_by=), hitpoints (hit points in one place each, 0.45: the hero's and a member's on the sheet, everyone else's on RtEntity::own_hp; who_hp / hp_of / set_hp / gain_hp; hit dice by Who: hit_dice_pool / _left, spend_hit_die; long_rest_of), formation (the party walking in formation, 0.44: FormationRt = the leader's heading and trail, the order, the hero following a member who leads as a member follows the hero (`follow`, walk_to_tile in patrol.rs); follow_goal = a slot or the trail in narrow places, place_party on arrival; status formation=, the key Next formation), formwin (the formation window, 0.44: FormWin, the formation buttons with their dots, the grid of portraits where the own formations are dragged (formation::moved), Reset; the key Formation window, the orders menu's Formation...; status formwin=, autoplay formwin), lights (light sources,
                        clock), skills (skill bonuses, spells, aiming, K screen), fx (Fly /
                        Effect actions: sprite sheets' frames flying and played once, scripted), menu (title/pause/options),
                        worldmap (M map screen, fog of war; the minimap hidden by its HUD element's hide_flag, the Minimap plugin's key N), parchment (the map screen's and the minimap's
                        picture drawn in ink: ink and fog shaders, symbols (the skin's or made), names, pin, flags, cartouche,
                        compass; RUSTPG_MAP_PICTURES writes the pictures), paperdoll (drawing characters: Game::look, model poses), needs (what a map shows, loaded before its first frame),
                        things (what somebody wears and carries, by who: a party member's in its sheet, anyone else's on its entity; moved between bags), npc_items (the things of those who aren't in the party: drops, saved changes), mouse (the pointer: `mouse_world_at` / `seen_on_screen` find a deck's top; `outline_target` = what is outlined and in which skin::Outline colour, `draw_door_outline` a building's doorway; status outline=), decks (what is walked on in play: refresh_decks, drawn_lift / entity_lift = how high a thing is drawn, on_deck / deck_shift / above = marks lifted, deck_step, status deck=),
                        spawner (spawner and encounter zones: groups, SpawnerRt.group, encounter_group = the budget pick;
                        status encounters=), ui (dialogs, toasts), input (the mouse and typed text, + injection for autoplay; the keyboard is keys.rs), look (`Look`, keys, dice, `scene3d::Own`: what is a game's own, in place on the thread while it runs: `Game::put_in_place`), hints (help lines naming the player's keys: `{key:ACTION}`), barks (speech
                        bubbles over heads), soundscape (Ambience zones, footsteps by material), stealth (sneaking:
                        Act::Sneak toggle, light at the player, enemies' player_sight; a foe that hadn't noticed is surprised in the fight), movement (Drop
                        zones: falls, running jumps as a player route; climbable walls with PropDef.climb_dc;
                        status fall= / climbing=), chasms (0.43: the rules of a chasm material, ground::Chasm / Loaded.chasms:
                        pushed_to_chasm = the catch-the-edge save from force_move / push_away (Edge), fall_into_chasm, lost_in_chasm
                        (combat::defeat_gone: no corpse), climb_out, the Jump / Climb out menu (ChasmMenu, Offer; plan_leap in
                        mouse.rs), status chasm= / chasm_menu=, autoplay `chasm` / `chasmmenu`), survival (srd/survival.rs in play, one rule for everyone of the party (members_here, party_here): the load (carried weight, plain
                        rule: srd::survival::Load -> speed), the travel pace (hero_pace -> Training.pace: srd::check::Pace,
                        advantage / disadvantage by skill), food and water at each day's end, the forced march;
                        RulesSettings options; status survival= / load= / membersurvival=),
                        checks (checks outside fights: Training.sight from the light at the hero + darkvision,
                        Training.help from companions, group checks, contests via WorldState; status senses=),
                        actionbar (the action bar outside fights: BarEntry lists, Make camp;
                        the quick bar is gone; status bar=), objects (props as SRD objects: PropDef.object,
                        breaking by the swing, forcing in locks.rs, RtEntity.prop.obj_hp; status objects=), traps
                        (srd/traps.rs TrapSpec on ZoneKind::Trap / PropDef.trap, WorldState.maps.traps by map/uid: noticing
                        once a second, Search, E disarms, springing with TrapSpec::at_level (SRD 5.2.1 tables by the hero's
                        level), Reset::Again counted in TrapState.sprung; status traps=), poisons (srd/poisons.rs
                        PoisonDef on ItemDef.poison: coating the weapon or ammunition as a Bonus Action in fights
                        (WorldState.coating with Coating.more, AttackSpec.poison, spend_coating), expose_to_poison
                        (Action::Poison), poison saves' advantage, wake_poisoned; status coating=),
                        diseases (the SRD 5.2.1's magical contagions: diseases.rs DiseaseDef in defs/diseases.ron,
                        WorldState.diseases / immune_until: catching from HitRider.disease / ExposeDisease, onset,
                        saves after long rests or at dawn (Course::Exhaustion / Successes), healing blocked, fits when
                        hurt, condition_ended_by_magic; status diseases=), curses (Buff::Curse effects named
                        curse:NAME, curse / lift_curses / has_curse, MagicItem.cursed binding attunement,
                        Action::LiftCurse, SpellPart::Cure.curse; status curses=),
                        max_hp (hit point maximums that drop: srd MaxHpLoss on HitRider / StatAction / SpellPart::LowerMaxHp,
                        kept as Buff::LessMaxHp among the conditions; lose_max_hp, count_max_hp_lost, max_hp_gone,
                        give_back_max_hp, a curse's CurseDoes),
                        turns/said.rs (the damage the fight's log says = what was taken: Said, Taken, damage_said_of),
                        weapon mastery (SRD 5.2.1: Weapon.mastery = defs::Mastery; runtime/mastery.rs who may use which
                        kind (FeatureEffect::WeaponMastery / TacticalMaster, WorldState.masteries / mastery_changes /
                        tactical_mastery), mastery_for, the sheet's M list, autoplay mastery, status masteries=;
                        turns/mastery.rs what each property does in a fight: MasteryFx on Combat, mastery_hit /
                        mastery_miss / cleave / nick_ready; throwing.rs throw_net = the net by 5.2.1),
                        turns/monster_actions.rs (StatBlock actions / legendary / regeneration / pack_tactics in
                        fights: save actions as synthetic spells with Game.action_dc, recharge, legendary actions
                        after turns, Legendary Resistance in who_check, troll regeneration; status monster_fx=),
                        turns/swallow.rs (who is inside whom: StatAction.swallow, Buff::Swallowed; parted = nothing passes
                        between the two, settle_inside, comes_out, inside_hurts, throws_up; settle_vanished = a ghost gone while it possesses),
                        turns/multi.rs (what a Multiattack holds: StatBlock.multiattack_of / MultiPart, Turn.multi / begun /
                        used, attack_fits, action_worth = the AI's judgement of what replaces attacks),
                        turns/vision.rs senses (sense_of / perceives: stat block senses text, Buff::Sense and
                        FeatureEffect::Sense for the hero; stealth.rs sense_tiles for noticing outside fights),
                        turns/reactions.rs (make_attack = attack_with: protection_before the roll, hit_reaction
                        (Shield, StatBlock::parry, Uncanny Dodge, Deflect) then land_attack, hurt_reaction =
                        Hellish Rebuke; the hero's and the party members' (players_reactor, reactor) asked in
                        MenuKind::Reaction (Combat.pending_react holds the
                        attack; settings.auto_reactions = by rule); status react=), shapes.rs (WorldState.shape =
                        HeroShape: hero_form_block stands in via who_block(Player) and the hero's AC / speed /
                        max HP / attacks; a party member's Wild Shape = Companion.shape, member_form_block in
                        who_block, Link.own_look, paperdoll::shown_equipment; RtEntity.shape keeps the old entity (Polymorph), RtEntity.summon
                        (SpellPart::Summon: AI companions, join fights); ActEffect::Shape = Wild Shape; Action::ChangeShape / change_shape() =
                        change_shape (NpcShape.keep_hp: shared hit points, defeat_how reverts first: lycanthropes; characters' own
                        triggers also get Hour / MapEnter, MapEnter also on loading); the
                        beast window MenuKind::Shape / BarPick::Shape; status shape= summons=)
  quest.rs, inventory.rs, entity.rs, path.rs (A*; `reachable` = the tiles its steps reach, for the editor's checks), render/ (Assets, chunked tile renderer;
                        shared.rs = what the editor and its Play tab load alike (models' `Core`, items' `ItemCore`, sheets' `SheetPicture`) shared by weak
                        references keyed by definition + file stamps; `shared::enable` (Workspace with a GPU), off in the game binary;
                        loading.rs = loading beside the frame (0.36.2): `Loader` (a queue
                        worked off by background threads; asked twice = made once); the game's models
                        load on demand (`Models::lazy`: the first map's needs side by side, runtime/needs.rs lists them; the rest beside
                        the frame, unless `RUSTPG_LOAD=asked`, the play tests' way: `loading::only_asked`; `Models::get` loads one not arrived yet when asked), the editor's all at once (`Models::load_shared`, side by side);
                        lighting.rs = day/night ambient (daylight and `Light`: light.rs), LightPass light map, tile_lights; window_light (lit windows'
                        strength by the hour), LitPane::draw_marked + pane_base / pane_mark (lit panes marked in the screen's alpha at
                        their strength, a faded building's too, lit again
                        after the multiply: LightPass::draw_with_panes; Assets::draw_lit_windows / lit_pane);
                        parallax.rs = Map.parallax image layers behind / over the map;
                        grade.rs = the last pass over the world (a colour grade and a vignette: Grade::apply
                        over gfx::screen_copy), before the HUD;
                        iso.rs = the isometric view: normal_scale (the view's scale by the window's size:
                        VIEW_HEIGHT, DETAIL_HEIGHT, MORE_WORLD; Game::view_scale times Settings::view_size),
                        project (x − y, (x + y) / 2; it, UPRIGHT, HEIGHT and STUB are grid.rs's), View (ground camera turned 45°
                        and squashed, upright cameras at feet, above() for screen overlays), order (depth by
                        feet, big footprints box to box), border_fade; Game::view / camera / upright; model.rs
                        ELEVATION 30° + ISO_TURN; keys move along the screen (screen_dir_to_world); draw_block = PropDef.block
                        walls as boxes, hides = the cut-away: a block whose drawn box covers the hero (Game::block_cuts once a frame, with_runs, HOLD); status view= … walls=;
                        Game::supports = what stands on a block or 3D prop, drawn right after it (after_holders): on the stub of a cut
                        block, or gone with it when its model reaches below the block's top (a window, Models::lowest; the pointer
                        skips it); status on_top= PROP@X,Y>UNDER:stub|hidden|ALPHA)
  icons.rs              a definition's icon is a picture file of its own (0.42): place(kind, id) = icons/<kind>/<id>.png,
                        named / files / files_of / for_each_mut = every icon file the definitions name (items' icons
                        and shots, spells, achievements, characters' portraits and moods, vehicles, props' pictures:
                        icons/props/, only the editor's; `files`, what the game packs, leaves them out), MAX_SIDE 64,
                        PROP_MAX_SIDE 256 (max_side); content's library.rs asset_files carries them, unused.rs ASSET_DIRS counts `icons/`
  refactor.rs           RefKind, unique_id, id renames (rename_in_db / rename_in_map) and refs_of_* (what a definition refers to,
                        `Def::refs`): one walk over every reference; textures_named = the same walk for the game's texture detail
  pack.rs               the data.pack format of exported games (scrambled index + files; Pack reads by seek);
                        hash.rs = SHA-256 / SHA-1 / Base64
  lang.rs               languages: lang/<code>.ron (texts = content, ui = runtime texts; built-in runtime texts in
                        engine/lang/<code>.ron: de, fr, es, pt-br, it, pl, ru, ja, zh-hans; builtin_ui), tr (content, used by expand_text + translate_db), tr_ui (runtime
                        texts, `{}` templates), content_texts / template (translation templates);
                        runtime/text.rs = the draw_text / measure_text the runtime imports (translating)
  sys.rs                the game's file / clock access: std::fs (+ a mounted data.pack); use it, not
                        std::fs, in game code; `file_changed` = this process wrote a file the game loads (heard by
                        `changes_of`: render/shared.rs)
  threads.rs            run_side_by_side (a list worked off on scoped threads), threads_now, THREADS_BESIDE
  say.rs                messages: `say!(Kind, "…")` prints `[kind] …` and keeps the line (`List`: a game's own, runtime/look.rs;
                        `Game::said`), `Place` (map, thing, script function: `about`, `in_function`), `carried` (a thread's
                        work with its asker's list), the log file (`open_log`, `log_path`, `log_panics`); test
                        `every_message_is_said`: no `eprintln!` outside tests; crates/engine/tests/play/said.rs plays it
  keys.rs               the keyboard, below render and runtime: every key's name, `Act` (what the player's keys drive),
                        the bindings, the plugins' keys (`Chord`) and their clashes, `{key:ID}` in texts (key_text),
                        held / pressed with autoplay's injected keys; `Keys` = one game's (runtime/look.rs)
  light.rs              a light of the world (`Light`), daylight, is_night
  desktop.rs            Windows start-up of game and editor (attach console, panic message box);
                        icon.rs = window icons, hero_icon (icon.png, else the player portrait) /
                        fit_icon / emblem (also the packages' icons; exports write the icon as
                        icon.png, the editor renders the player model's bust when there is no
                        portrait: editor-core's Workspace::model_icon)
  paths.rs              per-user folders per platform (XDG / %APPDATA%, %LOCALAPPDATA%, %USERPROFILE% /
                        ~/Library/Application Support, ~/Library/Caches); under_test() = a cargo test binary's own home,
                        test_scratch(tag) = a test's folder in it (removed when the test ends, swept when the run was stopped);
                        a released game's: bundled_root (data/ beside the executable, or data.pack mounted), user_saves_dir, slug
  glibc_compat.rs       math functions newer glibc re-versioned, defined in the engine so the game
                        and editor binaries need only glibc 2.34 even when built on a rolling
                        release (check: `readelf -V target/release/rustpg-game`, weak needs don't count)
crates/game/src/main.rs game binary: CLI args, window, RUSTPG_AUTOPLAY script runner; words.rs = its commands (a table, a word a line in alphabetical order, a function each)
crates/packaging/       AppImage (pinned type2 runtime + squashfs via backhand) and Flatpak bundles
                        (flatpak CLI, or `flatpak-spawn --host` inside a sandbox) from an AppSpec;
                        glibc_needed (ELF version needs); re-exports the engine's icon.rs
crates/checkout/        a checkout made whole: src/lib.rs (fill = the starter library's files on the example's list,
                        example_project/.gitignore, put in place as hard links; fill_opened for the game and the
                        editor; update_list, shared; no dependencies)
crates/checkout-filled/ the dev-dependency of crates whose tests read example_project: its build script fills it
crates/xtask/           `cargo xtask check-version | check-branch | fill-example | release-notes` (no engine, builds in
                        seconds) and `cargo xtask-dist` (feature `dist`: toolkit AppImage + Flatpak, Windows
                        zip, macOS app folder + tar to sign on a Mac, the starter library as a pack
                        (rustpg-starter-library-X.Y.Z.rpgpack; also `xtask starter-pack [DIR]`) and `index.ron`
                        beside it = the official source of packs, published with the release)
.github/                workflows/ci.yml (required checks; scripts/ci/needed.sh = what a job has to do: nothing for a
                        merge already tested or a change of documents alone, master's cache filled), workflows/release.yml (merging a release PR =
                        tag + GitHub Release with the packages of the merged PR's CI run),
                        workflows/builds.yml (release builds of every platform in parallel: macOS per
                        architecture, Linux + xtask, Windows), workflows/macos-app.yml (codesign +
                        zip of the app the Packages job assembled), both called by ci.yml and release.yml,
                        actions/packages (assembly: llvm-lipo, xtask dist, smoke test; no compiling);
                        scripts/ci/smoke.sh (every PR's runtime smoke), scripts/ci/editor-tests.sh (the
                        editor's tests, each in a process of its own: CI's memory), scripts/ci/engine-tests.sh (the
                        engine's tests with only the play tests of scripts/ci/play-tests.txt: CI's time),
                        scripts/ci/package-smoke.sh (a
                        release's packages run on Linux, Windows and macOS),
                        scripts/balance/fights.py (the example's fights played by a party of four whose turns the AI
                        takes, on a scratch copy: wins, members down, rounds; `table` = the Markdown table),
                        dependabot, PR / issue templates
assets/starter_library/ the editor's starter asset library: a library folder (project.ron, defs/,
                        textures/, materials/, tilesets/ (pictures of converted tiles), sounds/, fonts/,
                        scripts/library.rhai) = the example's assets + extras; beside it starter_history.ron
                        (every version shipped since 0.41.0: the `starter_history` example adds the working tree's). Not built into
                        the editor: releases ship it as the pack rustpg-starter-library-X.Y.Z.rpgpack
                        (rustpg-content's packs::starter_from_dir, written by `xtask dist` / `xtask starter-pack`), editor-core's
                        starter.rs finds it (RUSTPG_STARTER_PACK=<file>|installed, repository
                        folder, the installed pack `<data>/rustpg/starter/starter-library.rpgpack`,
                        a dev build's source folder), fills a new library with it once, and
                        the Library tab takes it as a pack (packspage.rs: *Take the one this editor has*,
                        or *Download it* from the release, checked against its SHA256SUMS)
example_project/        the example game, plain project files (edit them through the editor / its
                        AI agent server, see *Example content*); its files that are the starter library's are not in
                        git here but on the list .gitignore, and are filled in (crates/checkout, `cargo xtask fill-example`)
scripts/coverage/map.py the coverage map of the tests by names (which tests plausibly reach which file, what nothing names):
                        `--write Documentation/dev/test-coverage.md` makes that document's tables again
scripts/fill-example.sh  the filling for scripts that copy or read example_project: call it first
scripts/fonts/build.py  the built-in fonts (engine/fonts/) and the starter's Noto Serif CJK (JP, SC, TC, KR)
                        from the official downloads: static instances, cut to the scripts and characters needed
scripts/art/props/painted.py  3D models of the props that were painted pictures, from those pictures (pictures/
                        beside it): turned shapes, slabs, boxes and cards painted by projecting the picture
                        from the isometric view; writes the GLBs and report.json (each model's height)
scripts/art/props/mark_glow.py  marks a model's painted glow (fire, a lamp's glass: warm; crystals, a pale
                        flower: --cool; coloured glass: --stained) as glTF's emissive texture; painted.py marks its own (GLOW), the
                        other glowing props' models were marked with it (their rules: MARKED)
scripts/art/buildings/  the buildings' painted pictures (0.46, numpy and PIL): paint.py OUT (walls, roofs, timbers, ivy, bare
                        patches), interiors.py MATERIALS OUT (the rooms' crooked timber-framed wall blocks)
scripts/art/shots.py    the shots ranged weapons fire (0.42): slim arrow, bolt, dart and blowgun needle pictures
                        pointing right (icons/shots/), drawn at their size in world pixels
scripts/art/ui/leather_skin.py  the Leather skin's pictures (ui_leather, ui_leather_parts) from two painted originals
scripts/art/rigs/       templates.py: the rig templates (Blender: skeleton, stand-in mesh, Walk / Idle /
                        Attack / Hurt / Die) -> models/rig_*.glb of the example and the starter library
scripts/art/meshy_figures.py  a rigged Meshy figure and its bought clip files -> the figure (texture at 1024 px,
                        JPEG) and one file of its clips only (keys it doesn't need dropped): the demo figures
scripts/art/kit/        the figure kit: the starter library's voxel people built by script (README.md = style
                        guide, served as the agent resource rustpg://docs/figure-kit): kitlib.py (skeleton from
                        rig/human.glb, voxel blocks with merged faces, the .glb writer), maker.py (the name the kit's files give as their maker), figure.py (a build's body,
                        outfits, hair, beards, headwear, cloak as separate meshes on the same bones), kit.py (RACE_BODY = each
                        race's one body per sex, heads, pieces, the cast as definitions over the heads' files, items' shown styles), gear.py (item
                        models: weapons, shields, tools, backpacks, each with its hold point, direction and front; and every
                        other item by family: FAMILY_GEAR = `item_<what>` files from parameterised builders (flask, scroll,
                        tome, fruit, coins, gem, ring_band, pendant, key, wand, sack, coil, folded, helm, boots, case, …) with
                        their hold style), items.py (ITEMS: item id -> model file or `prop:<id>`), icons.py (`plan LIBRARY` = the editor script rendering the
                        icons other things share, each into icons/items/<id>.png, `sync PORT LIBRARY` = the example takes them; test
                        different_things_have_different_icons), creatures.py
                        (animals and monsters sculpted in voxels with the joints of their rig template; kit.py CREATURE_MODELS =
                        models over those files by size and colour, MONSTERS / MONSTER_CAST = the library characters that use them), clips.py (the kit's own
                        clips on rig/human.glb: Read, Sweep_<build>_<m|f>, Die_<build>_<m|f>[_front], Carry / Walk_carry,
                        Rest_spear / Walk_spear; `clips.py held` adds the last four to a Meshy figure's clip file), smooth.py (Blender: remesh,
                        smooth, decimate, the occlusion baked into vertex colours; build.py runs it in $KIT_JOBS processes with a
                        cache by hash), look.py (close renders of kit files in Blender, for judging a look), build.py (--out DIR, --check, --jobs N; ends with a report of
                        its parts; writes manifest.json, compared by the test the_figure_kit_is_built_and_applied in crates/editor-core/tests/content.rs), apply.py PORT
                        (through an editor's agent server: files, model defs, items' wear, every item's model by items.py, race bodies, the
                        monsters' models; `--used-creatures --used-items` for the example, `--gear-only` = kit_build of the gear alone). After a change:
                        build, apply to the example (repository mode) and to the starter library (opened as a project),
                        then the starter_history example. sync.py does both at once: the build applied to copies of the two, the
                        differences shown, written with `--yes`. byhand.py (what was changed by hand in the editor on the kit's models and how
                        a rebuild keeps it: built.json = what the kit built last, `byhand.py DIR` writes it, `--list` says the changes;
                        byhand_test.py with byhand_cases.json, run by a test in crates/editor-core/tests/content.rs).
scripts/art/kit/ (mesh bodies)  bodies.py (a table per supplied base mesh: height, ids, cuts, fist, clips by animation, the cast's
                        slighter figures (the elder) as bone scales, the strong and heavy builds: BUILDS, ARMS_OUT, BUILD_PLATE, BUILD_HEAD;
                        base/ = the meshes), reshape.py (a body reshaped into its strong or heavy build on the same skeleton), meshbody.py (read, scale, cut, close the hands, masks, the .glb writer),
                        meshclips.py (one clip file per skeleton, kit clips moved over by bone, feet on the ground; arms_out: a build's arms held out), garments.py
                        (the kit's outfit tables draped on the body, skirts and panels as sheets, baked shade, the cloak), meshyarmour.py
                        (a Meshy-made armour fitted to every body: wrap, straighten, neck, feet, breastplate, push out, one steel, gauntlets as
                        a solid round the fist; FITTED in
                        garments.py; meshyarmour_bl.py = its Blender decimation), meshyhair.py (Meshy hair, beards and the
                        helmet fitted to every head: register, scalp, back, ears, mouth, rig; the helmet rigid: placed and sized as a whole,
                        nasal turned, holes with rims for horns and ears; the hood placed whole by head and shoulders, its cape pushed
                        out of the clothes and under the cloak; the mohawk a crest carried to the nape; meshyhair_bl.py = its Blender
                        remesh and bakes), tails.py (the tieflings' and dragonborn's tails: a piece on the hips with a sway chain, the body's
                        skin under a mask of its own), meshsimplify.py
                        (fewer triangles for the body before it is dressed), headpieces.py (hair,
                        beards, headwear fitted to the head), meshfigures.py (the driver; build.py --mesh, apply.py --mesh);
                        crates/engine/examples/figure_sheet.rs = contact sheets of looks with gear (Models::sheet_at)
```
