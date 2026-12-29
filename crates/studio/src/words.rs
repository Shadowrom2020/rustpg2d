//! The words of the editor's script (`RUSTPG_STUDIO_SCRIPT`, `Documentation/dev/editor-script.md`): one table, a word a line in
//! alphabetical order, so two branches that each add a word meet only when their words are neighbours. `Studio::word` (main.rs)
//! looks here; a line whose first word isn't here is a command of the editor.
//!
//! A word is either a page's, a workshop's or a window's ([`Run::Page`]: it answers with a line), or the main window's own
//! ([`Run::Window`]: input, tabs, the map view, the Play tab, and those that print more than an answer: `status`, `library`,
//! `publish`, `graph`…; what they do is in `windowwords.rs`).
//!
//! A new page's word: its line here and its entry in the reference, with what it does beside the
//! page in its own file (`pub fn script_word(shell: &mut Shell, args: &[String]) -> String`, the
//! page's `word` and `status` reached through `shell.pages`), not in shell.rs.

use eframe::egui;

use crate::shell::Shell;
use crate::Studio;
use Run::{Page, Window};

/// What a word does.
#[derive(Clone, Copy)]
pub enum Run {
    /// With the words after it: its answer, printed as `[WORD] answer` (an answer of several lines joins them with `\n[WORD] `).
    Page(fn(&mut Shell, &egui::Context, &[String]) -> String),
    /// With the whole line, the word itself first: it prints what it has to say.
    Window(fn(&mut Studio, &egui::Context, &[String])),
}

/// The words and what each does, in alphabetical order (a test keeps it so).
pub const WORDS: &[(&str, Run)] = &[
    ("above", Window(Studio::windows_words)),
    ("agents", Page(|s, ctx, a| s.agents_word(ctx, a))),
    ("allfields", Window(Studio::allfields_word)),
    // The animation's tab in front: `anim [time SECS|play|pause|loop on|off]`.
    ("anim", Page(|s, _, a| s.anim_word(a))),
    // Generate art: `art kind KIND`, `art id ID`, `art describe TEXT…`, `art for CHARACTER`, `art attack NAME`,
    // `art extras A,B`, `art draw` (the cost confirmed), `art redo JOB PICTURE`, `art add JOB [ID]`.
    ("art", Page(|s, _, a| s.art_word(a))),
    ("back", Window(Studio::nav_words)),
    // The Balance page: `balance view fights|creatures|items`, `balance size N|own`, `balance level N|own`, `balance accept
    // low|moderate|high`, `balance marked on|off`, `balance find TEXT|-`, `balance sort COLUMN [down]|-`, `balance list`, `balance go K`.
    ("balance", Page(|s, _, a| crate::balancepage::script_word(s, a))),
    ("bulk", Window(Studio::bulk_word)),
    // A character's workshop (its tab in front): `char model ID`, `char part SLOT ID|-|own`,
    // `char color FEATURE RRGGBB|-`, `char random`, `char face front|left|back|right|turn`, `char anim walk|idle|attack|hurt|die`.
    ("char", Page(|s, _, a| s.char_word(a))),
    ("cleanup", Page(|s, _, a| s.cleanup_word(a))),
    ("click", Window(Studio::pointer_words)),
    ("clickon", Window(Studio::control_words)),
    ("closeothers", Window(Studio::windows_words)),
    ("closetab", Window(Studio::windows_words)),
    ("closewindow", Window(Studio::closewindow_word)),
    // Where the document in front is: `crumbs` prints its breadcrumbs.
    ("crumbs", Page(|s, _, _| s.crumbs_status())),
    // The Delete / Rename window: `defask delete|rename KIND ID`, `defask cancel`; alone it prints what it asks.
    ("defask", Page(|s, _, a| s.defask_word(a))),
    ("drag", Window(Studio::drag_word)),
    ("draghold", Window(Studio::draghold_word)),
    ("dragrelease", Window(Studio::dragrelease_word)),
    ("dropfile", Window(Studio::dropfile_word)),
    // How hard the encounter zone selected on the map is for the party, and its monsters scaled to it: `encounter at MAP
    // ZONE`, `encounter size N`, `encounter level N`, `encounter aim low|moderate|high`, `encounter propose|apply|cancel`.
    ("encounter", Page(|s, _, a| crate::encounterblock::script_word(s, a))),
    ("factions", Page(|s, _, a| crate::gamepages::factions_word(&mut s.ws, a))),
    ("field", Window(Studio::field_word)),
    // A script's find bar (its tab in front): `find open TEXT…`, `find next|prev`, `find case on|off`,
    // `find all` (in all scripts), `find hit K` (goes there), `find close`; prints the tab's line.
    ("find", Page(|s, _, a| s.find_word(a))),
    ("findsetting", Window(Studio::findsetting_word)),
    ("forward", Window(Studio::nav_words)),
    ("goto", Window(Studio::palette_words)),
    ("graph", Window(Studio::graph_word)),
    // The Help tab: `help topic` (as F1: the manual for the tab in front), `help open FILE [ANCHOR]`,
    // `help search TEXT…`, `help hit K`, `help back`.
    ("help", Page(|s, _, a| s.help_word(a))),
    ("hooks", Page(|s, _, a| {
        let unsaved = s.unsaved_scripts();
        crate::gamepages::hooks_word(&mut s.ws, a, &unsaved)
    })),
    ("hover", Window(Studio::pointer_words)),
    ("hoveron", Window(Studio::control_words)),
    // The icon on the tab in front (an item's, a spell's, an achievement's, a character's portrait,
    // a vehicle's picture): `icon draw`, `icon file PATH`, `icon library ID`, `icon pixels WORDS…`.
    ("icon", Page(|s, _, a| crate::iconblock::script_word(s, a))),
    // (`itemshop`: `item` alone is a kind's name in other words.)
    ("itemshop", Page(|s, _, a| s.item_word(a))),
    ("key", Window(Studio::key_word)),
    ("keyhold", Window(Studio::keyhold_word)),
    // The shortcuts: `keys` = those changed, `keys set COMMAND SHORTCUT|-`, `keys reset [COMMAND]`.
    ("keys", Page(|s, _, a| s.keys_word(a))),
    ("labels", Window(Studio::labels_word)),
    ("lang", Page(|s, _, a| s.lang_word(a))),
    // The layouts: `layout` = the presets and yours, `layout use NAME`, `layout save NAME`, `layout delete NAME`.
    ("layout", Page(|s, _, a| s.layout_word(a))),
    // Leaving the project with unsaved changes: `leave` = what is asked, `leave save|discard|stay` answers.
    ("leave", Page(|s, _, a| s.leave_word(a))),
    ("library", Window(Studio::library_word)),
    // The Log tab (opened): `log filter TEXT|-`, `log copy`.
    ("log", Page(crate::logpage::script_word)),
    ("mapact", Window(Studio::map_words)),
    ("mapalong", Window(Studio::map_words)),
    ("mapbuild", Window(Studio::map_words)),
    ("mapclick", Window(Studio::map_words)),
    ("mapdrag", Window(Studio::map_words)),
    ("mapground", Window(Studio::map_words)),
    ("maphover", Window(Studio::map_words)),
    ("mapopt", Window(Studio::map_words)),
    ("mapplace", Window(Studio::map_words)),
    ("maprelease", Window(Studio::map_words)),
    ("mapselect", Window(Studio::map_words)),
    ("mapshot", Window(Studio::mapshot_word)),
    ("maptool", Window(Studio::map_words)),
    ("mapview", Window(Studio::map_words)),
    ("mapzone", Window(Studio::map_words)),
    // The menu bar: `menubar` prints the menus shown and those folded under More.
    ("menubar", Page(|s, _, _| s.menubar_status())),
    // A 3D model's workshop (its tab in front): `model play ANIM CLIP|-`, `model fps ANIM N`, `model guess`,
    // `model rig TEMPLATE|- [TURN]`, `model face …`, `model anim NAME`, `model check`.
    ("model", Page(|s, _, a| s.model_word(a))),
    ("names", Window(Studio::names_word)),
    ("new", Window(Studio::new_word)),
    // A visual script's canvas (its tab in front): `nodes add KIND X Y`, `nodes link FROM OUT TO IN`,
    // `nodes value NODE INPUT VALUE`, `nodes select N…`, `nodes delete|group|copy|paste [X Y]|code`.
    ("nodes", Page(|s, _, a| s.nodes_word(a))),
    // The packs of the Library tab: `packs file PATH` (a pack file looked at), `packs same keep|replace|copy`,
    // `packs install`, `packs cancel`, `packs add ADDRESS` / `packs remove ADDRESS` (a source).
    ("packs", Page(|s, _, a| s.packs_word(a))),
    ("palette", Window(Studio::palette_words)),
    ("panel", Window(Studio::panel_word)),
    ("pause", Window(Studio::pause_words)),
    ("pick", Window(Studio::pick_word)),
    ("pickanswer", Window(Studio::pickanswer_word)),
    ("pin", Window(Studio::windows_words)),
    // The pixel editor of the texture's tab in front: `pixels open|close|frame K|tool NAME|color RRGGBB [2]|dot X Y [2]|
    // line|rect X1 Y1 X2 Y2 [2]|fill X Y [2]|undo|redo|copy|paste|flip|clear|nudge DX DY|replace FROM TO [all]|save`.
    ("pixels", Page(|s, _, a| s.pixels_word(a))),
    ("play", Window(Studio::play_word)),
    ("playconsole", Window(Studio::console_words)),
    ("playdebug", Page(|s, _, a| crate::playdebug::script_word(s, a))),
    ("playerrors", Window(Studio::console_words)),
    ("playflag", Window(Studio::play_bar_words)),
    ("playinspect", Window(Studio::play_bar_words)),
    ("playkeep", Window(Studio::playkeep_word)),
    ("playmessages", Page(|s, _, a| crate::playmessages::script_word(s, a))),
    ("playspeed", Window(Studio::play_bar_words)),
    ("playstate", Window(Studio::play_bar_words)),
    ("playstep", Window(Studio::play_bar_words)),
    ("playvar", Window(Studio::play_bar_words)),
    ("plugins", Page(|s, _, a| s.plugins_word(a))),
    // The editor's own settings: `prefs theme dark|light|system`, `prefs scale N` (percent); alone it prints them.
    ("prefs", Page(|s, _, a| s.prefs.word(a))),
    ("press", Window(Studio::press_word)),
    ("project", Window(Studio::project_word)),
    // A prop's workshop (its tab in front): `prop state NAME`, `prop turn`, `prop dark on|off`, `prop view …`; prints
    // where its handles are in the window (for `drag`).
    ("prop", Page(|s, _, a| s.prop_word(a))),
    ("publish", Window(Studio::publish_word)),
    // The quest designer (a quest's tab in front): `quest` prints the quest in one line, `quest add JOURNAL…`,
    // `quest up N`, `quest remove N` change its steps.
    ("quest", Page(|s, _, a| s.quest_word(a))),
    ("quit", Window(Studio::quit_word)),
    ("resume", Window(Studio::pause_words)),
    ("setting", Window(Studio::setting_word)),
    ("shot", Window(Studio::shot_word)),
    ("size", Window(Studio::size_word)),
    // A sound's tab in front: `sound play|loop|stop`.
    ("sound", Page(|s, ctx, a| s.sound_word(a, ctx.input(|i| i.time)))),
    // A spell's tab in front: `spell` prints its area, `spell aim DX DY` / `spell aim -` aims it.
    ("spell", Page(|s, _, a| s.spell_word(a))),
    ("start", Page(|s, _, a| crate::gamepages::start_word(&mut s.ws, a))),
    ("status", Window(Studio::status_word)),
    ("tab", Window(Studio::tab_word)),
    ("tearback", Window(Studio::windows_words)),
    ("tearoff", Window(Studio::windows_words)),
    // The test setup: `testsetup [open|close|level N|class ID|-|item ID N|flag NAME on|off|var NAME N|-|quest ID STAGE [done]|-|hour H|-|day N|party NAME on|off|clear]`.
    ("testsetup", Page(|s, _, a| s.testsetup_word(a))),
    // A texture's tab in front: `texture cut ACROSS DOWN`, `texture frame K`.
    ("texture", Page(|s, _, a| s.texture_word(a))),
    // A cut-scene's timeline (its tab in front): `timeline time SECS`, `timeline cue TRACK CUE`,
    // `timeline add TRACK ACTION…`, `timeline play`; alone it prints where everyone is.
    ("timeline", Page(|s, _, a| s.timeline_word(a))),
    // The title screen's preview on the Title & menus page: `shown|hidden|waiting WxH rebuilt=N ms=M`.
    ("titlepreview", Page(|s, ctx, _| s.pages.title_preview.status(ctx))),
    ("toasts", Window(Studio::toasts_word)),
    // A guided tour: `tour start first-map|talking-character|a-quest`, `tour skip`, `tour end`; `tour` prints
    // `ID done/steps [x - .] now=STEP at=X,Y` (where the control it points at is).
    ("tour", Page(|s, ctx, a| s.tour_word(ctx, a))),
    ("type", Window(Studio::type_word)),
    ("unpin", Window(Studio::windows_words)),
    ("wait", Window(Studio::wait_word)),
    // What another program changed in the project's files: `watch` prints `clean` or
    // `changed:FILES` (waiting for an answer), `watch reload|keep` answers.
    ("watch", Page(|s, _, a| s.watch_word(a))),
    ("wheel", Window(Studio::wheel_word)),
    ("where", Window(Studio::where_word)),
    ("windows", Window(Studio::windows_words)),
    ("windowshot", Window(Studio::windowshot_word)),
    ("worldclick", Window(Studio::world_map_pointer)),
    ("worlddrag", Window(Studio::world_map_pointer)),
    ("worldmap", Page(|s, _, a| crate::worlddoc::script_word(s, a))),
    ("worldplace", Window(Studio::worldplace_word)),
];

/// What `word` does, when it is a word of the table.
pub fn find(word: &str) -> Option<Run> {
    WORDS.iter().find(|(w, _)| *w == word).map(|(_, run)| *run)
}
