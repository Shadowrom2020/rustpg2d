//! The script's words that a page, a workshop or a window of the editor answers with a line
//! (`RUSTPG_STUDIO_SCRIPT`, `Documentation/dev/editor-script.md`): a table, a word a line in
//! alphabetical order, so two branches that each add a word meet only when their words are
//! neighbours. `Studio::word` (main.rs) looks here first; its own `match` keeps the words of the
//! window itself (input, tabs, the map view, the Play tab) and those that print more than an
//! answer (`status`, `library`, `publish`, `graph`…).
//!
//! A new page's word: its line here and its entry in the reference, with what it does beside the
//! page in its own file (`pub fn script_word(shell: &mut Shell, args: &[String]) -> String`, the
//! page's `word` and `status` reached through `shell.pages`), not in shell.rs.

use eframe::egui;

use crate::shell::Shell;

/// What a word does with the words after it: its answer, printed as `[WORD] answer` (an answer of
/// several lines joins them with `\n[WORD] `).
pub type Run = fn(&mut Shell, &egui::Context, &[String]) -> String;

/// The words and what each does, in alphabetical order (a test keeps it so).
pub const WORDS: &[(&str, Run)] = &[
    ("agents", |s, ctx, a| s.agents_word(ctx, a)),
    // The animation's tab in front: `anim [time SECS|play|pause|loop on|off]`.
    ("anim", |s, _, a| s.anim_word(a)),
    // Generate art: `art kind KIND`, `art id ID`, `art describe TEXT…`, `art for CHARACTER`, `art attack NAME`,
    // `art extras A,B`, `art draw` (the cost confirmed), `art redo JOB PICTURE`, `art add JOB [ID]`.
    ("art", |s, _, a| s.art_word(a)),
    // A character's workshop (its tab in front): `char model ID`, `char part SLOT ID|-|own`,
    // `char color FEATURE RRGGBB|-`, `char random`, `char face front|left|back|right|turn`, `char anim walk|idle|attack|hurt|die`.
    ("char", |s, _, a| s.char_word(a)),
    ("cleanup", |s, _, a| s.cleanup_word(a)),
    // Where the document in front is: `crumbs` prints its breadcrumbs.
    ("crumbs", |s, _, _| s.crumbs_status()),
    // The Delete / Rename window: `defask delete|rename KIND ID`, `defask cancel`; alone it prints what it asks.
    ("defask", |s, _, a| s.defask_word(a)),
    // How hard the encounter zone selected on the map is for the party, and its monsters scaled to it: `encounter at MAP
    // ZONE`, `encounter size N`, `encounter level N`, `encounter aim low|moderate|high`, `encounter propose|apply|cancel`.
    ("encounter", |s, _, a| crate::encounterblock::script_word(s, a)),
    ("factions", |s, _, a| crate::gamepages::factions_word(&mut s.ws, a)),
    // A script's find bar (its tab in front): `find open TEXT…`, `find next|prev`, `find case on|off`,
    // `find all` (in all scripts), `find hit K` (goes there), `find close`; prints the tab's line.
    ("find", |s, _, a| s.find_word(a)),
    // The Help tab: `help topic` (as F1: the manual for the tab in front), `help open FILE [ANCHOR]`,
    // `help search TEXT…`, `help hit K`, `help back`.
    ("help", |s, _, a| s.help_word(a)),
    ("hooks", |s, _, a| {
        let unsaved = s.unsaved_scripts();
        crate::gamepages::hooks_word(&mut s.ws, a, &unsaved)
    }),
    // The icon on the tab in front (an item's, a spell's, an achievement's, a character's portrait,
    // a vehicle's picture): `icon draw`, `icon file PATH`, `icon library ID`, `icon pixels WORDS…`.
    ("icon", |s, _, a| crate::iconblock::script_word(s, a)),
    // (`itemshop`: `item` alone is a kind's name in other words.)
    ("itemshop", |s, _, a| s.item_word(a)),
    // The shortcuts: `keys` = those changed, `keys set COMMAND SHORTCUT|-`, `keys reset [COMMAND]`.
    ("keys", |s, _, a| s.keys_word(a)),
    ("lang", |s, _, a| s.lang_word(a)),
    // The layouts: `layout` = the presets and yours, `layout use NAME`, `layout save NAME`, `layout delete NAME`.
    ("layout", |s, _, a| s.layout_word(a)),
    // Leaving the project with unsaved changes: `leave` = what is asked, `leave save|discard|stay` answers.
    ("leave", |s, _, a| s.leave_word(a)),
    // The Log tab (opened): `log filter TEXT|-`, `log copy`.
    ("log", |s, ctx, a| crate::logpage::script_word(s, ctx, a)),
    // The menu bar: `menubar` prints the menus shown and those folded under More.
    ("menubar", |s, _, _| s.menubar_status()),
    // A 3D model's workshop (its tab in front): `model play ANIM CLIP|-`, `model fps ANIM N`, `model guess`,
    // `model rig TEMPLATE|- [TURN]`, `model face …`, `model anim NAME`, `model check`.
    ("model", |s, _, a| s.model_word(a)),
    // A visual script's canvas (its tab in front): `nodes add KIND X Y`, `nodes link FROM OUT TO IN`,
    // `nodes value NODE INPUT VALUE`, `nodes select N…`, `nodes delete|group|copy|paste [X Y]|code`.
    ("nodes", |s, _, a| s.nodes_word(a)),
    // The packs of the Library tab: `packs file PATH` (a pack file looked at), `packs same keep|replace|copy`,
    // `packs install`, `packs cancel`, `packs add ADDRESS` / `packs remove ADDRESS` (a source).
    ("packs", |s, _, a| s.packs_word(a)),
    // The pixel editor of the texture's tab in front: `pixels open|close|frame K|tool NAME|color RRGGBB [2]|dot X Y [2]|
    // line|rect X1 Y1 X2 Y2 [2]|fill X Y [2]|undo|redo|copy|paste|flip|clear|nudge DX DY|replace FROM TO [all]|save`.
    ("pixels", |s, _, a| s.pixels_word(a)),
    ("plugins", |s, _, a| s.plugins_word(a)),
    // The editor's own settings: `prefs theme dark|light|system`, `prefs scale N` (percent); alone it prints them.
    ("prefs", |s, _, a| s.prefs.word(a)),
    // A prop's workshop (its tab in front): `prop state NAME`, `prop turn`, `prop dark on|off`; prints
    // where its handles are in the window (for `drag`).
    ("prop", |s, _, a| s.prop_word(a)),
    // The quest designer (a quest's tab in front): `quest` prints the quest in one line, `quest add JOURNAL…`,
    // `quest up N`, `quest remove N` change its steps.
    ("quest", |s, _, a| s.quest_word(a)),
    // A sound's tab in front: `sound play|loop|stop`.
    ("sound", |s, ctx, a| s.sound_word(a, ctx.input(|i| i.time))),
    // A spell's tab in front: `spell` prints its area, `spell aim DX DY` / `spell aim -` aims it.
    ("spell", |s, _, a| s.spell_word(a)),
    ("start", |s, _, a| crate::gamepages::start_word(&mut s.ws, a)),
    // The test setup: `testsetup [open|close|level N|class ID|-|item ID N|flag NAME on|off|var NAME N|-|quest ID STAGE [done]|-|hour H|-|day N|party NAME on|off|clear]`.
    ("testsetup", |s, _, a| s.testsetup_word(a)),
    // A texture's tab in front: `texture cut ACROSS DOWN`, `texture frame K`.
    ("texture", |s, _, a| s.texture_word(a)),
    // A cut-scene's timeline (its tab in front): `timeline time SECS`, `timeline cue TRACK CUE`,
    // `timeline add TRACK ACTION…`, `timeline play`; alone it prints where everyone is.
    ("timeline", |s, _, a| s.timeline_word(a)),
    // The title screen's preview on the Title & menus page: `shown|hidden|held|waiting WxH rebuilt=N ms=M`.
    ("titlepreview", |s, _, _| s.pages.title_preview.status()),
    // A guided tour: `tour start first-map|talking-character|a-quest`, `tour skip`, `tour end`; `tour` prints
    // `ID done/steps [x - .] now=STEP at=X,Y` (where the control it points at is).
    ("tour", |s, ctx, a| s.tour_word(ctx, a)),
    // What another program changed in the project's files: `watch` prints `clean` or
    // `changed:FILES` (waiting for an answer), `watch reload|keep` answers.
    ("watch", |s, _, a| s.watch_word(a)),
    ("worldmap", |s, _, a| crate::worlddoc::script_word(s, a)),
];

/// What `word` does, when it is a word of the table.
pub fn find(word: &str) -> Option<Run> {
    WORDS.iter().find(|(w, _)| *w == word).map(|(_, run)| *run)
}
