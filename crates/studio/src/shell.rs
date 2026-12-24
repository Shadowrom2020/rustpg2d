//! The window: a menu bar made from the command list, panels and documents as tabs that can be
//! arranged (egui_dock), the status bar, the command palette and *Go to anything*.

use std::path::PathBuf;

use eframe::egui;
use editor_core::commands::COMMANDS;
use editor_core::search::Target;
use editor_core::{Gpu, Workspace};
use egui_dock::{DockArea, DockState};
use rustpg_engine::refactor::RefKind;

use crate::play::PlayView;

/// What a tab shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Tab {
    /// The Project browser.
    Browser,
    Overview,
    /// The game, running.
    Play,
    Problems,
    History,
    /// What the window's commands did and said this session (`Shell::log`).
    Log,
    /// A page of the game's settings (`schema::PAGES`), by its title.
    Settings(&'static str),
    /// Everything of a kind, as a grid of pictures or a list.
    Kind(RefKind),
    /// A definition.
    Def(RefKind, String),
    /// A map.
    Map(String),
    /// Every map and the ways between them.
    World,
    /// A map's events as a graph, by the map's name.
    Graph(String),
    /// A script file of the project, by its name (`main.rhai`).
    Script(String),
    /// Every flag and variable with where it is set and read.
    Names,
    /// The game exported to play without the editor.
    Publish,
    /// The asset library: what it holds, added to the project.
    Library,
    /// Generate art: what Meshy is asked for, the jobs, their results.
    Art,
    /// The Creator's Manual.
    Help,
    /// AI agents: the agent server, the set-up for an agent's program, what the agents did.
    Agents,
    /// The editor's own settings: the theme, the size of everything, the shortcuts.
    Prefs,
}

impl Tab {
    pub fn title(&self, ws: &Workspace) -> String {
        match self {
            Tab::Browser => "Project".into(),
            Tab::Overview => "Overview".into(),
            Tab::World => "World".into(),
            Tab::Graph(m) => format!("Events: {m}"),
            Tab::Script(file) => file.clone(),
            Tab::Names => "Flags and variables".into(),
            Tab::Publish => "Publishing".into(),
            Tab::Library => "Library".into(),
            Tab::Art => "Generate art".into(),
            Tab::Help => "Help".into(),
            Tab::Agents => "AI agents".into(),
            Tab::Prefs => "Preferences".into(),
            Tab::Play => "Play".into(),
            Tab::Problems => {
                let (e, w) = ws.problems.counts();
                if e + w > 0 {
                    format!("Problems ({})", e + w)
                } else {
                    "Problems".into()
                }
            }
            Tab::History => "History".into(),
            Tab::Log => "Log".into(),
            Tab::Settings(page) => page.to_string(),
            Tab::Kind(k) => plural(k.label()),
            Tab::Def(k, id) => format!("{}: {id}", k.label()),
            Tab::Map(m) => {
                let dirty = ws.open_maps().iter().any(|d| d.map.name == *m && d.is_dirty());
                format!("Map: {m}{}", if dirty { " *" } else { "" })
            }
        }
    }

    /// `overview`, `kind:item`, `def:item:potion`, `map:village`: how scripts and `status` name a tab.
    pub fn name(&self) -> String {
        match self {
            Tab::Browser => "project".into(),
            Tab::Overview => "overview".into(),
            Tab::World => "world".into(),
            Tab::Graph(m) => format!("graph:{m}"),
            Tab::Script(file) => format!("script:{file}"),
            Tab::Names => "names".into(),
            Tab::Publish => "publish".into(),
            Tab::Library => "library".into(),
            Tab::Art => "art".into(),
            Tab::Help => "help".into(),
            Tab::Agents => "agents".into(),
            Tab::Prefs => "prefs".into(),
            Tab::Play => "play".into(),
            Tab::Problems => "problems".into(),
            Tab::History => "history".into(),
            Tab::Log => "log".into(),
            Tab::Settings(page) => format!("settings:{}", editor_core::schema::page_slug(page)),
            Tab::Kind(k) => format!("kind:{}", k.name()),
            Tab::Def(k, id) => format!("def:{}:{id}", k.name()),
            Tab::Map(m) => format!("map:{m}"),
        }
    }
}

/// The groups of the Project browser: the same place for the same kind of thing, always.
pub const GROUPS: &[(&str, &[RefKind])] = &[
    ("World", &[RefKind::Map, RefKind::Structure, RefKind::Material, RefKind::Scatter, RefKind::WorldMap, RefKind::Vehicle]),
    ("Objects", &[RefKind::Prop]),
    ("Characters", &[RefKind::Character, RefKind::Race, RefKind::Class, RefKind::Background, RefKind::God]),
    ("Items", &[RefKind::Item, RefKind::Recipe]),
    ("Rules", &[RefKind::Spell, RefKind::Feat, RefKind::Disease]),
    ("Story", &[RefKind::Quest, RefKind::Cutscene, RefKind::CommonEvent, RefKind::Achievement, RefKind::VisualScript]),
    ("Art & sound", &[RefKind::Model, RefKind::Texture, RefKind::Animation, RefKind::Sound, RefKind::Font, RefKind::Skin]),
];

/// The categories of definitions (`editor_core::defs::categories`), by kind and id.
type Cats = std::collections::HashMap<RefKind, std::collections::HashMap<String, (u32, String)>>;

/// What is known to be wrong with assets, and which nothing uses.
#[derive(Default)]
pub struct Marks {
    /// By definition: the texts of its problems, errors first (after *Check the project*).
    problems: std::collections::HashMap<(RefKind, String), Vec<(bool, String)>>,
    /// Definitions nothing uses (after *Unused* was asked for; `None` = not looked yet).
    unused: Option<std::collections::HashSet<(RefKind, String)>>,
}

impl Marks {
    fn problems_of(&self, kind: RefKind, id: &str) -> &[(bool, String)] {
        self.problems.get(&(kind, id.to_string())).map_or(&[], Vec::as_slice)
    }

    fn is_unused(&self, kind: RefKind, id: &str) -> bool {
        self.unused.as_ref().is_some_and(|u| u.contains(&(kind, id.to_string())))
    }

    /// The colour of an asset's mark: red for an error, yellow for a warning, grey when unused.
    fn color(&self, ui: &egui::Ui, kind: RefKind, id: &str) -> Option<egui::Color32> {
        match self.problems_of(kind, id).first() {
            Some((true, _)) => Some(ui.visuals().error_fg_color),
            Some((false, _)) => Some(ui.visuals().warn_fg_color),
            None => self.is_unused(kind, id).then(|| ui.visuals().weak_text_color()),
        }
    }
}

/// A creator's folder dragged in the Project browser (its path: `Village/People`).
#[derive(Clone, Debug)]
struct FolderDrag(String);

/// Rows of a kind in the Project browser that are seen at a glance: more are grouped by what
/// they are (items by category, characters by creature type).
const SCREENFUL: usize = 24;

/// Under the player's character's empty *Class*: where the player's class comes from, with the
/// character creator on (`creator`) or off.
fn player_class_note(creator: bool) -> String {
    if creator {
        "The character creator is on (Hero & party): it gives the player's race, class and scores, so this Race, Class, Level and Stat block aren't used for the player. Turned off, a new game takes them from here.".into()
    } else {
        format!("The character creator is off (Hero & party): a new game makes the hero from here; without a Class it has none (a plain level 1 hero) until a Set class action. {} {}", editor_core::chardoc::PLAYER_TAKEN, editor_core::chardoc::PLAYER_LEFT_OUT)
    }
}

/// The categories among `rows` in their order, with how many rows each has.
fn categories_of(cats: Option<&std::collections::HashMap<String, (u32, String)>>, rows: &[(String, String)]) -> Vec<(u32, String, usize)> {
    let mut found: Vec<(u32, String, usize)> = Vec::new();
    for (id, _) in rows {
        if let Some((rank, label)) = cats.and_then(|c| c.get(id)) {
            match found.iter_mut().find(|(_, l, _)| l == label) {
                Some(entry) => entry.2 += 1,
                None => found.push((*rank, label.clone(), 1)),
            }
        }
    }
    found.sort();
    found
}

// (Counted nouns live in the core, where its messages use them too.)
pub use editor_core::words::{count_of, lower, plural};

thread_local! {
    /// Places said by a name instead of their path (`name_place`).
    static PLACE_NAMES: std::cell::RefCell<Vec<(PathBuf, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How the window says where `path` is: its path with the home folder as `~`
/// (`editor_core::files::said_path`), or, inside a place a test named, that name and the rest of
/// the path (the kept pictures of `snapshots.rs`: a scratch folder differs from run to run).
pub fn said_path(path: &std::path::Path) -> String {
    PLACE_NAMES.with_borrow(|names| {
        names.iter().find_map(|(place, name)| path.strip_prefix(place).ok().map(|rest| if rest.as_os_str().is_empty() { name.clone() } else { format!("{name}/{}", rest.display()) }))
    })
    .unwrap_or_else(|| editor_core::files::said_path(path))
}

/// From here on, this thread's window says `place` (and what is inside it) by `name`.
#[cfg(test)]
pub fn name_place(place: PathBuf, name: &str) {
    PLACE_NAMES.with_borrow_mut(|names| names.push((place, name.to_string())));
}

/// An entry of a menu: its title, its shortcut (if it has one) at the right in weak letters.
/// Its name is the title alone (screen readers and the script's `clickon` find "Save all", not
/// "Save all Ctrl+S").
fn menu_entry(ui: &mut egui::Ui, title: &str, keys: &str) -> egui::Response {
    let r = ui.add(egui::Button::new(title).shortcut_text(keys));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    r
}

/// The Map menu's commands by what they work on, each group a submenu (the menu itself keeps
/// the map's own: open, new, resize, settings…); the palette has them all.
const MAP_SUBMENUS: &[(&str, &[&str])] = &[
    ("Place", &["map.place", "map.scenery", "map.row", "map.along", "map.scatter", "map.zone"]),
    ("Ground", &["map.paint", "map.paint_line", "map.paint_rect", "map.circle", "map.ellipse", "map.smooth", "map.fill", "map.water_way", "map.collision"]),
    ("Selection", &["map.set", "map.move", "map.turn", "map.angle", "map.put", "map.align", "map.duplicate", "map.replace", "map.interactive", "map.make_scenery", "map.copy", "map.cut", "map.paste", "map.delete"]),
    ("Routes", &["map.waypoint", "map.waypoint_remove", "map.stop", "map.stop_remove", "map.spot"]),
    ("Build", &["map.walls", "map.room", "map.level", "map.house", "map.roof", "map.opening", "map.take_opening", "map.take_wall"]),
    ("Structure", &["map.save_structure", "map.open_structure", "map.resize_structure"]),
    ("Outliner", &["map.hide", "map.show", "map.lock", "map.unlock"]),
];

/// A menu's submenus (title, the commands in it): only the Map menu has them.
fn submenus(group: &str) -> &'static [(&'static str, &'static [&'static str])] {
    if group == "map" {
        MAP_SUBMENUS
    } else {
        &[]
    }
}

/// A button that opens a small list to take a name from, or type a new one into (a tag, a
/// folder). `none`: an entry that takes the name away (gives ""). Returns what was chosen.
fn name_menu(ui: &mut egui::Ui, button: &str, hint: &str, known: &[String], none: Option<&str>) -> Option<String> {
    ui.menu_button(button, |ui| {
        let id = ui.scope_id().with("name");
        let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
        let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).desired_width(190.0));
        // (Enter gives the field's focus up: looked at before the field takes it again.)
        let entered = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !entered && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let mut pick = None;
        if entered && !text.trim().is_empty() {
            pick = Some(text.trim().to_string());
        }
        if let Some(none) = none {
            if ui.button(none).clicked() {
                pick = Some(String::new());
            }
        }
        let typed = text.trim().to_lowercase();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for name in known.iter().filter(|k| typed.is_empty() || k.to_lowercase().contains(&typed)) {
                if ui.button(name.as_str()).clicked() {
                    pick = Some(name.clone());
                }
            }
        });
        if pick.is_some() {
            text.clear();
            ui.close();
        }
        ui.data_mut(|d| d.insert_temp(id, text));
        pick
    })
    .inner
    .flatten()
}

/// The palette over the window: commands (Ctrl+Shift+P) or *Go to anything* (Ctrl+P).
#[derive(Default)]
pub struct Palette {
    pub open: Option<PaletteKind>,
    pub text: String,
    sel: usize,
    focus: bool,
    /// The answer of the command run last from the palette, shown until it closes.
    pub answer: Option<Result<String, String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    Commands,
    Search,
}

/// How the Problems tab mends something that is named but doesn't exist.
enum Fix {
    /// An empty one under that id.
    Create,
    /// The asset library's one of that id.
    Library,
    /// Another one that exists, named instead everywhere.
    Another(String),
}

/// What a tab's UI asked for (done after the tabs are drawn).
enum Ask {
    Open(Tab),
    Run(String),
    /// The command palette with this typed (a command waiting for its words).
    Palette(String),
    /// The *New…* gallery, with this kind picked.
    New(Option<RefKind>),
    /// Generate art for this thing of the project.
    Art(RefKind, String),
    /// *Share…*: these assets as a pack.
    Share(Vec<rustpg_engine::library::AssetRef>),
    /// The manual at this chapter.
    Help(&'static str),
    /// *What's new*: the changelog's part for this version, and the news counted as seen.
    News,
    /// The news were put away unread.
    NewsSeen,
    /// Play-tests start in this language from now on; true: one starts now, from the title.
    PlayIn(Option<String>, bool),
    /// Look for what nothing uses.
    FindUnused,
    /// The Library tab, showing this kind's assets (`None`: every kind's).
    Library(Option<RefKind>),
    /// Start the game in the Play tab: from the title screen, on the start map, on a map at a
    /// tile, or again as it was started.
    Play(PlayFrom),
    /// The game in its own window, started as the Play tab's was.
    PlayWindow,
    /// The first tab above the second, both in view.
    Above(Tab, Tab),
    /// Open this project in the window; make a new one there and open it; back to none.
    OpenProject(PathBuf),
    /// A new project there, made as *A new game* asked.
    NewProject(PathBuf, editor_core::library::NewGame),
    CloseProject,
    /// Where a search hit, a usage or a card of the events graph leads.
    GoTo(Target),
    /// *Test setup…*.
    TestSetup,
    /// *Try it*: the game on this map with the hero on the tile and the event raised.
    Try(String, (i32, i32), Box<crate::play::Tried>),
    /// *Delete* / *Rename…* of a definition: asked in a window of its own.
    Delete(RefKind, String),
    Rename(RefKind, String),
    /// A command's shortcut pressed in a window torn off (done as in the main window).
    Invoke(&'static str),
    /// A tab's menu: pinned (true) or unpinned; *Close others*; *Back into the main window*.
    Pin(Tab, bool),
    CloseOthers(Tab),
    Back(Tab),
    /// A breadcrumb's group: the Project browser with that definition shown in its group.
    Reveal(RefKind, String),
}

/// Where a game in the Play tab starts.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayFrom {
    Title,
    Start,
    /// A map and the tile the hero stands on; true: with the project's test setup (a saved
    /// game loaded there: the map's *Map enter* events don't run).
    Tile(String, (i32, i32), bool),
    /// A cut-scene on its map, from this second of it.
    Cutscene(String, f32),
    Again,
}

/// The library asset *New…* shows a picture of: it and what it needs as a small workspace of
/// its own, with the pictures drawn from that.
pub struct LibLook {
    kind: RefKind,
    id: String,
    ws: Box<Workspace>,
    thumbs: crate::thumbs::Thumbs,
}

/// The file of the manual's chapter `k`.
fn manual_file(k: usize) -> &'static str {
    editor_core::manual::chapters().get(k).map_or("README.md", |c| c.file)
}

/// Pixel editors are kept by sheet id; a ground material's under this before its id (no id
/// has a colon).
const MATERIAL_KEY: &str = "material:";

fn material_key(id: &str) -> String {
    format!("{MATERIAL_KEY}{id}")
}

/// What is typed on the home screen.
#[derive(Default)]
pub struct Home {
    /// *A new game*: its name and what is asked about it.
    new: editor_core::library::NewGame,
    /// Where the new project goes (filled in from its name until it is typed).
    new_at: String,
    new_at_typed: bool,
    open_path: String,
    /// The projects' pictures, as shown.
    pictures: crate::pictures::Shown,
}

pub struct Shell {
    pub ws: Workspace,
    pub dock: DockState<Tab>,
    pub play: Option<PlayView>,
    pub play_error: Option<String>,
    pub start: rustpg_engine::runtime::StartOptions,
    pub palette: Palette,
    /// The browser's lists: (kind, id, name), made again when the project changed.
    lists: Vec<(RefKind, Vec<(String, String)>)>,
    /// What each definition is, where its kind has categories: id -> (rank, label).
    cats: Cats,
    browser_filter: String,
    /// Forms holding something that isn't a valid definition yet: what was typed and why it
    /// can't be taken (the definition itself stays as it was until it can).
    forms: std::collections::HashMap<(RefKind, String), (serde_json::Value, String)>,
    /// Forms also show the fields for advanced use.
    pub show_all: bool,
    /// The engine's textures as egui shows them (thumbnails, pictures in forms).
    thumbs: crate::thumbs::Thumbs,
    /// The *New…* gallery while it is open.
    pub new_asset: Option<crate::gallery::NewAsset>,
    /// The *Share…* window while it is open.
    pub share: Option<crate::packspage::ShareWindow>,
    /// *Clean up unused files…* while it is open.
    pub cleanup: Option<crate::cleanupwin::CleanupWindow>,
    lib_look: Option<LibLook>,
    marks: Marks,
    /// The open maps' views (camera, selection, tool), by map.
    pub maps: std::collections::HashMap<String, crate::mapview::MapView>,
    /// The World view.
    pub world: crate::worldview::WorldView,
    /// The events graphs open in tabs, by map.
    pub graphs: std::collections::HashMap<String, crate::graphview::GraphView>,
    /// A transition zone waiting for its other side to be drawn on another map: (map, zone).
    pub link: Option<(String, String)>,
    /// The scripts open in tabs, by file name.
    pub scripts: std::collections::HashMap<String, crate::scriptedit::ScriptTab>,
    /// `Workspace::scripts_rev` when the open scripts were last compared with their files.
    scripts_seen: u64,
    /// Where the main window's inside is on the screen, as seen last (`windows places`).
    main_at: Option<egui::Rect>,
    /// The project's pages and workshops (a new one is a field there, not here).
    pub pages: Pages,
    pub help: crate::helpview::HelpView,
    pub agents: crate::agentspage::AgentsPage,
    /// The language play-tests start in (`None`: as the player's settings say).
    pub play_lang: Option<String>,
    /// The editor is newer than the one whose news were looked at: the Overview says so.
    pub news: bool,
    /// The home screen's fields.
    pub home: Home,
    /// Where a cut-scene has everyone at its playhead (its map, the moment, the frame it was
    /// looked at in): the map's tab shows it while the timeline is in view.
    pub scrub: Option<(String, editor_core::cutscene::Preview, u64)>,
    /// The event the next game in the Play tab raises once it runs (*Try it*).
    pub try_next: Option<crate::play::Tried>,
    /// Answers of commands, newest last (the script prints them too).
    pub log: Vec<String>,
    /// What the creator asked for that leaves the project, waiting for the answer to *There
    /// are changes that aren't saved*.
    pub leaving: Option<Leaving>,
    /// The editor may quit now (asked and answered): the window's close goes through.
    pub quit_now: bool,
    /// The clean-up was offered for this leaving already.
    cleanup_passed: bool,
    /// The window checks a project by itself a few frames after it opened (`check_in` frames
    /// from now), so the status bar shows real counts (not in tests: they check when they ask).
    pub checks_itself: bool,
    check_in: u32,
    /// The project made in this window (*New game*): the clean-up isn't offered when it is left.
    made_here: Option<PathBuf>,
    /// *Delete* or *Rename* of a definition, asking.
    pub def_ask: Option<crate::defwin::DefAsk>,
    /// *Test setup…* while it is open.
    pub setup: Option<crate::setupwin::SetupWindow>,
    /// The documents looked at, for back and forward.
    pub nav: crate::nav::Nav,
    /// What big steps did, at the bottom right for a few seconds (with *Undo*).
    pub toasts: crate::toasts::Toasts,
    /// The editor's own settings (the Preferences page).
    pub prefs: crate::prefs::Prefs,
    /// Where the panels are, kept in the editor's settings.
    pub layout: crate::layout::Keeper,
    /// The windows tabs were torn off into.
    pub windows: crate::windows::Windows,
    /// The pinned tabs, in the order they were pinned: at the left of their group, not closed by
    /// *Close others*, back with the project.
    pub pinned: Vec<Tab>,
    /// The menu bar's menus as drawn last, and whether each is folded under *More*.
    menu_fold: Vec<(String, bool)>,
}

/// The state of the project's pages and workshops, made anew with the project (what belongs to
/// the editor and not to a project, the Help tab, the AI agents page, the Preferences, is kept in
/// `Shell` across projects). `Viewer` borrows it whole, so a new page or workshop is one field
/// here, in its alphabetical place: two branches that each add one meet only when their names are
/// neighbours.
#[derive(Default)]
pub struct Pages {
    /// The animations open in tabs, by id: played on their stage.
    pub anim_stages: std::collections::HashMap<String, crate::animshop::AnimStage>,
    /// Generate art.
    pub art: crate::artpage::ArtPage,
    /// How hard the encounter zone selected on a map is for the party, with *Scale to the party*.
    pub encounter: crate::encounterblock::EncounterBlock,
    /// The workshops of the characters open in tabs, by id.
    pub figures: std::collections::HashMap<String, crate::charshop::CharStage>,
    /// *Find a setting* at the top of the settings' pages.
    pub find_setting: crate::findsetting::FindSetting,
    /// The icon at the top of an item's, a spell's, an achievement's, a character's or a
    /// vehicle's tab (their pixel editors are kept in `pixels`).
    pub icons: crate::iconblock::IconBlock,
    /// The workshops of the items open in tabs, by id.
    pub item_stages: std::collections::HashMap<String, crate::itemshop::ItemStage>,
    /// Translations, on the Languages page.
    pub langs: crate::langpage::LangPage,
    /// The Library tab.
    pub library: crate::librarypage::LibraryPage,
    /// The Log tab.
    pub log: crate::logpage::LogPage,
    /// The workshops of the 3D models open in tabs, by id.
    pub model_stages: std::collections::HashMap<String, crate::modelshop::ModelStage>,
    /// The Flags and variables page.
    pub names: crate::namespage::NamesPage,
    /// The canvases of the visual scripts open in tabs, by id.
    pub nodes: std::collections::HashMap<String, crate::nodesview::NodesView>,
    /// The pixel editors of textures, by texture (a picture changed there waits to be saved).
    pub pixels: std::collections::HashMap<String, crate::pixeledit::PixelEdit>,
    /// Plugins, on the Scripts & plugins page.
    pub plugins: crate::pluginspage::PluginsPage,
    /// The Publishing page.
    pub publish: crate::publish::PublishPage,
    /// The textures open in tabs, by id: cut into frames.
    pub textures: std::collections::HashMap<String, crate::artshop::TextureStage>,
    /// The sounds open in tabs, by id: listened to.
    pub sounds: std::collections::HashMap<String, crate::artshop::SoundStage>,
    /// The spells open in tabs, by id: where their area is aimed in the drawing.
    pub spells: std::collections::HashMap<String, crate::spellshop::SpellStage>,
    /// The workshops of the props open in tabs, by id.
    pub stages: std::collections::HashMap<String, crate::propshop::PropStage>,
    /// The timelines of the cut-scenes open in tabs, by id.
    pub timelines: std::collections::HashMap<String, crate::timeline::Timeline>,
    /// The title screen's preview on the *Title & menus* page.
    pub title_preview: crate::titlepreview::TitlePreview,
    /// The guided tour that is followed.
    pub tour: crate::tourpanel::TourPanel,
    /// The world maps open in tabs, by id: their pictures with places and routes.
    pub world_docs: std::collections::HashMap<String, crate::worlddoc::WorldDoc>,
}

/// What leaves the open project: the editor quits, the project is closed, another one is opened
/// or made (where, and as *A new game* asked).
#[derive(Clone, Debug, PartialEq)]
pub enum Leaving {
    Quit,
    Close,
    Open(PathBuf),
    New(PathBuf, editor_core::library::NewGame),
}

impl Leaving {
    /// For scripts: `quit`, `close`, `open`, `new`.
    pub fn word(&self) -> &'static str {
        match self {
            Leaving::Quit => "quit",
            Leaving::Close => "close",
            Leaving::Open(_) => "open",
            Leaving::New(..) => "new",
        }
    }

    /// What is done once answered, in words: "quit", "open game.rpgproject".
    fn doing(&self) -> String {
        let name = |p: &std::path::Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
        match self {
            Leaving::Quit => "quit".into(),
            Leaving::Close => "close this project".into(),
            Leaving::Open(p) => format!("open {}", name(p)),
            Leaving::New(p, ..) => format!("make the project {}", name(p)),
        }
    }
}

/// What is selected on a map's tab, as the owner of events the graph can be focused on.
fn selected_owner(maps: &std::collections::HashMap<String, crate::mapview::MapView>, map: &str) -> Option<editor_core::graph::Owner> {
    use editor_core::workspace::Selection;
    match maps.get(map).and_then(|v| v.sel.first()) {
        Some(Selection::Entity(uid)) => Some(editor_core::graph::Owner::Entity(*uid)),
        Some(Selection::Zone(uid)) => Some(editor_core::graph::Owner::Zone(*uid)),
        _ => None,
    }
}

impl Shell {
    pub fn open(project: Option<PathBuf>, start: rustpg_engine::runtime::StartOptions) -> Shell {
        // (Started without a project: the home screen.)
        let ws = match project {
            None => Workspace::empty(),
            Some(project) => match Workspace::open_path(project.clone(), Gpu::Yes) {
                Ok(ws) => ws,
                Err(e) => {
                    let mut ws = Workspace::empty();
                    ws.set_status(format!("{}: {e:#}", project.display()));
                    ws
                }
            },
        };
        let mut shell = Shell::around(ws, start);
        // (The window's Help tab opens where it was left; its theme, size and shortcuts are the
        // editor's settings'.)
        shell.help = crate::helpview::HelpView::restored();
        shell.prefs = crate::prefs::Prefs::restored();
        shell.layout = crate::layout::Keeper::restored();
        shell.restore_layout();
        shell.checks_itself = true;
        shell
    }

    /// The window's parts around a workspace (a project just opened, or none).
    pub(crate) fn around(mut ws: Workspace, start: rustpg_engine::runtime::StartOptions) -> Shell {
        ws.refresh_refs();
        ws.history_frame(None);
        // (The agent server's port and whether it starts with the editor are the editor's settings.)
        let settings = editor_core::files::load_settings();
        (ws.mcp.port, ws.mcp.autostart) = (settings.mcp_port, settings.mcp_autostart);
        // Documents in the middle, the browser left, problems and history below (the window puts
        // the panels where the creator left them: `restore_layout`).
        let mut dock = crate::layout::first(ws.project_open);
        // (The Overview is in front: the first place to go back to.)
        if let Some(at) = dock.find_tab(&Tab::Overview) {
            dock.set_focused_node_and_surface(at.node_path());
        }
        let toasts = crate::toasts::Toasts::around(&ws);
        // (A field a line: two branches that each add one meet only when they add beside the same.)
        Shell {
            ws,
            dock,
            play: None,
            play_error: None,
            start,
            palette: Palette::default(),
            lists: Vec::new(),
            cats: Default::default(),
            browser_filter: String::new(),
            forms: Default::default(),
            show_all: false,
            thumbs: Default::default(),
            new_asset: None,
            share: None,
            cleanup: None,
            lib_look: None,
            marks: Marks::default(),
            maps: Default::default(),
            world: Default::default(),
            graphs: Default::default(),
            link: None,
            scripts: Default::default(),
            scripts_seen: 0,
            main_at: None,
            pages: Pages::default(),
            help: Default::default(),
            agents: Default::default(),
            play_lang: None,
            news: false,
            scrub: None,
            try_next: None,
            home: Home::default(),
            log: Vec::new(),
            leaving: None,
            quit_now: false,
            cleanup_passed: false,
            checks_itself: false,
            check_in: 3,
            made_here: None,
            def_ask: None,
            setup: None,
            nav: Default::default(),
            toasts,
            prefs: Default::default(),
            layout: Default::default(),
            windows: Default::default(),
            pinned: Vec::new(),
            menu_fold: Vec::new(),
        }
    }

    /// The window around another workspace (another project, or none). What belongs to the
    /// editor and not to a project stays: its answers, the agent server (agents that are
    /// connected go on in the new project), the Help tab, the news.
    fn around_another(&mut self, mut ws: Workspace) {
        ws.mcp = std::mem::take(&mut self.ws.mcp);
        let (log, help, agents, news, prefs, layout) = (std::mem::take(&mut self.log), std::mem::take(&mut self.help), std::mem::take(&mut self.agents), self.news, std::mem::take(&mut self.prefs), std::mem::take(&mut self.layout));
        let (checks_itself, made_here) = (self.checks_itself, self.made_here.take());
        let (port, autostart) = (ws.mcp.port, ws.mcp.autostart);
        *self = Shell::around(ws, rustpg_engine::runtime::StartOptions::default());
        Shell::forget_the_project_left();
        // (A server that listens keeps its port, whatever the settings say meanwhile.)
        (self.ws.mcp.port, self.ws.mcp.autostart) = (port, autostart);
        (self.log, self.help, self.agents, self.news, self.prefs, self.layout) = (log, help, agents, news, prefs, layout);
        (self.checks_itself, self.made_here) = (checks_itself, made_here);
        self.restore_layout();
    }

    /// What the window's parts of the project left kept beside them is let go of (they are
    /// dropped by then, and with them the textures they had egui show, `thumbs::Registered`):
    /// the quests' designers and the dialog box's preview game (kept by quest id and on the
    /// thread), the renderer's and the game's drawing state on this thread (the 3D scene's
    /// meshes and shapes, fonts, skin: as when the editor started), and the memory freed goes
    /// back to the system (glibc keeps it otherwise; a few milliseconds, in a step that took
    /// seconds).
    fn forget_the_project_left() {
        crate::questshop::forget_all();
        crate::dialogpreview::forget();
        rustpg_engine::runtime::release_graphics();
        rustpg_engine::sys::give_back_memory();
    }

    /// The workspace changed project under the window (an agent's `create_project`): the window
    /// is made around it as around a project opened here.
    pub fn adopt_workspace(&mut self) {
        let mut ws = std::mem::replace(&mut self.ws, Workspace::empty());
        // (around_another takes the agent server from the workspace it replaces.)
        self.ws.mcp = std::mem::take(&mut ws.mcp);
        let said = ws.status.clone();
        self.around_another(ws);
        self.made_here = Some(self.ws.project_location());
        self.ws.status = said;
    }

    /// The scripts open in tabs with changes not saved (shown or not).
    pub fn unsaved_scripts(&self) -> Vec<std::path::PathBuf> {
        self.scripts.values().filter(|t| t.dirty()).map(|t| t.path.clone()).collect()
    }

    /// Whether anything waits to be saved: definitions, maps, scripts.
    pub fn unsaved(&self) -> bool {
        self.ws.is_dirty() || self.scripts.values().any(|t| t.dirty()) || self.pages.pixels.values().any(|p| p.dirty()) || self.pages.langs.dirty()
    }

    /// Opens another project in this window (a project file, or a folder). Refused while
    /// something isn't saved; the project that was open has its file written first.
    pub fn switch_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.open_now(path)
    }

    /// Opens another project, whatever wasn't saved in this one (it is dropped).
    fn open_now(&mut self, path: &std::path::Path) -> Result<(), String> {
        let ws = Workspace::open_path(path.to_path_buf(), Gpu::Yes).map_err(|e| editor_core::project_file::creator_words(&format!("{}: {e:#}", path.display())))?;
        // (The project left gets its picture for the home screen.)
        self.take_picture();
        self.ws.finish_project_file();
        self.around_another(ws);
        self.ws.perf_memory("project_open");
        self.ws.set_status(format!("Opened {}", said_path(path)));
        Ok(())
    }

    /// Makes a new project at `path` (a project file; a folder where folders are allowed) and
    /// opens it, as `game` asks: what the game is called ("": like its file), whether it starts
    /// with what a game needs first from the asset library (ground, a hero, a few props and
    /// items) or empty, the first map's size, the character creator, the hero's sex.
    pub fn new_project(&mut self, path: &std::path::Path, game: &editor_core::library::NewGame) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.new_now(path, game)
    }

    /// `new_project`, whatever wasn't saved in the project open now (it is dropped).
    fn new_now(&mut self, path: &std::path::Path, game: &editor_core::library::NewGame) -> Result<(), String> {
        let made = if editor_core::project_file::folders_allowed() {
            editor_core::files::create_project(path).map(|()| path.to_path_buf())
        } else {
            editor_core::files::create_project_file(path)
        };
        let made = made.map_err(|e| format!("{e:#}"))?;
        // (Filled before it is opened: what comes from the library is no step to undo.)
        let mut said = String::new();
        if *game != (editor_core::library::NewGame { basics: false, ..Default::default() }) {
            let mut new = Workspace::open_path(made.clone(), Gpu::No).map_err(|e| format!("{}: {e:#}", made.display()))?;
            said = new.set_up_new_game(game)?;
            new.close_project();
        }
        self.open_now(&made)?;
        self.made_here = Some(self.ws.project_location());
        if !said.is_empty() {
            self.ws.set_status(format!("Made {}: {said}", self.ws.project.config.name));
        }
        Ok(())
    }

    /// Back to no project (the home screen).
    pub fn close_project(&mut self) -> Result<(), String> {
        if self.unsaved() {
            return Err("there are unsaved changes: save first (Ctrl+S)".into());
        }
        self.close_now();
        Ok(())
    }

    /// Back to no project, whatever wasn't saved (it is dropped: nothing is written but the
    /// project file of what was saved before).
    fn close_now(&mut self) {
        self.take_picture();
        self.ws.close_project();
        self.around_another(Workspace::empty());
        self.ws.perf_memory("project_closed");
    }

    /// The creator asked to leave the project (to quit, close it, open or make another): done at
    /// once when everything is saved, else *There are changes that aren't saved* asks first.
    pub fn leave(&mut self, what: Leaving) {
        if self.unsaved() {
            self.leaving = Some(what);
        } else {
            self.leave_now(what);
        }
    }

    /// The answer to *There are changes that aren't saved*: `Some(true)` = save, then go on;
    /// `Some(false)` = go on, what isn't saved is dropped; `None` = stay.
    pub fn leave_answer(&mut self, save: Option<bool>) -> Result<(), String> {
        let Some(what) = self.leaving.take() else { return Err("nothing is asked".into()) };
        match save {
            None => {
                self.ws.set_status("Stayed: nothing was saved, nothing was dropped");
                return Ok(());
            }
            Some(true) => {
                let _ = self.run("file.save_all");
                // (Something that couldn't be written: the creator stays and reads why.)
                if self.unsaved() {
                    return Err(format!("not everything could be saved, so this didn't {}: {}", what.doing(), self.ws.status.0));
                }
            }
            Some(false) => {}
        }
        self.leave_now(what);
        Ok(())
    }

    /// Does what leaves the project: the clean-up of unused files is offered first (once a
    /// leaving) when the project has some it didn't keep, unless it was made in this window
    /// (a new game has nothing to clean up yet).
    fn leave_now(&mut self, what: Leaving) {
        let made_here = self.ws.project_open && self.made_here.as_ref() == Some(&self.ws.project_location());
        if !std::mem::take(&mut self.cleanup_passed) && !made_here {
            if let Some(c) = self.ws.cleanup_offer() {
                self.cleanup = Some(crate::cleanupwin::CleanupWindow::leaving(c, what));
                return;
            }
        }
        let failed = match what {
            Leaving::Quit => {
                // (The project's picture for the home screen, as it is left.)
                self.take_picture();
                self.quit_now = true;
                Ok(())
            }
            Leaving::Close => {
                self.close_now();
                Ok(())
            }
            Leaving::Open(path) => self.open_now(&path).map_err(|e| format!("Not opened: {e}")),
            Leaving::New(path, game) => self.new_now(&path, &game).map_err(|e| format!("No new project: {e}")),
        };
        if let Err(e) = failed {
            self.ws.set_status(e);
        }
    }

    /// Draws the open project's picture for the home screen (its start map where the hero
    /// starts); said on the console when it can't be (no start map; no graphics device in tests).
    pub fn take_picture(&mut self) -> Option<PathBuf> {
        if !self.ws.project_open || self.ws.gpu == Gpu::No {
            return None;
        }
        match crate::pictures::take(&mut self.ws) {
            Ok(file) => Some(file),
            Err(e) => {
                eprintln!("[editor] no picture of the project for the home screen: {e}");
                None
            }
        }
    }

    /// The clean-up window was answered or closed: what was deleted is gone from the lists,
    /// and leaving goes on (unless deleting failed).
    fn cleanup_closed(&mut self, w: crate::cleanupwin::CleanupWindow) {
        self.lists.clear();
        self.marks.unused = None;
        if let Some(then) = w.then.filter(|_| !w.failed) {
            self.cleanup_passed = true;
            self.leave_now(then);
        }
    }

    /// *Clean up unused files…*, from the menu or offered on leaving.
    fn cleanup_ui(&mut self, ctx: &egui::Context) {
        if let Some(mut w) = self.cleanup.take() {
            if w.show(ctx, &mut self.ws) {
                self.cleanup = Some(w);
            } else {
                // (What was deleted is gone from the lists and the pictures; leaving goes on.)
                self.cleanup_closed(w);
            }
        }
    }

    /// Whether something is being asked before the project is left (unsaved changes, the clean-up).
    pub fn leaving_asks(&self) -> bool {
        self.leaving.is_some() || self.cleanup.as_ref().is_some_and(|w| w.then.is_some())
    }

    /// `leave`: what is asked (`-|quit|close|open|new`); `leave save|discard|stay` answers.
    pub fn leave_word(&mut self, args: &[String]) -> String {
        let answer = match args.first().map(String::as_str) {
            None => return self.leaving.as_ref().map_or("-", Leaving::word).to_string(),
            Some("save") => Some(true),
            Some("discard") => Some(false),
            Some("stay") => None,
            Some(other) => return format!("leave {other}: save, discard, stay"),
        };
        match self.leave_answer(answer) {
            Ok(()) => format!("{} said={}", self.leaving.as_ref().map_or("-", Leaving::word), self.ws.status.0),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *There are changes that aren't saved*, while leaving waits for its answer.
    fn leaving_ui(&mut self, ctx: &egui::Context) {
        let Some(what) = &self.leaving else { return };
        let doing = what.doing();
        let mut answer = None;
        // (Nothing else is clicked meanwhile; Escape or a click beside it is *Stay*.)
        let modal = egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Unsaved changes");
            ui.label("There are changes that aren't saved.");
            ui.label(format!("Save them before you {doing}?"));
            ui.weak("Renames and fixes across the project (a new id, Use another…) were written at once: they stay either way; Undo takes them back.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Save and go on").on_hover_text(format!("Saves everything, then does what you asked: {doing}")).clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Don't save").on_hover_text(format!("What isn't saved is lost (renames and fixes across the project were written at once): {doing}")).clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Stay").on_hover_text("Back to work: nothing is saved, nothing is lost").clicked() {
                    answer = Some(None);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(None);
        }
        if let Some(save) = answer {
            if let Err(e) = self.leave_answer(save) {
                self.ws.set_status(e);
            }
        }
    }

    /// The tab in front of the documents.
    fn front_tab(&mut self) -> Option<Tab> {
        self.in_front()
    }

    /// *Delete*: at once when nothing uses it (the toast's Undo brings it back), else asked in
    /// a window that says where it is used.
    pub fn ask_delete(&mut self, kind: RefKind, id: &str) {
        // (The start map isn't asked about: the command says why it stays.)
        let start = kind == RefKind::Map && self.ws.project.config.start_map == id;
        match crate::defwin::DefAsk::delete(&self.ws, kind, id).filter(|_| !start) {
            Some(ask) => self.def_ask = Some(ask),
            None => {
                let _ = self.run(&crate::defwin::delete_line(kind, id, false));
            }
        }
    }

    /// *Rename…*: its window.
    pub fn ask_rename(&mut self, kind: RefKind, id: &str) {
        self.def_ask = Some(crate::defwin::DefAsk::rename(&self.ws, kind, id));
    }

    /// The *Delete* / *Rename* window while it asks.
    fn def_ask_ui(&mut self, ctx: &egui::Context) {
        let Some(mut ask) = self.def_ask.take() else { return };
        match ask.show(ctx, &mut self.ws) {
            crate::defwin::Outcome::Open => self.def_ask = Some(ask),
            crate::defwin::Outcome::Run(Some(line)) => {
                let _ = self.run(&line);
            }
            crate::defwin::Outcome::Run(None) => {}
            crate::defwin::Outcome::Go(target) => self.go_to(&target),
            crate::defwin::Outcome::Renamed(r) => {
                let said = r.unwrap_or_else(|e| e);
                self.lists.clear();
                self.log.push(said.clone());
                crate::toasts::say(&said);
                self.ws.set_status(said);
            }
        }
    }

    /// `defask`: what the Delete / Rename window asks (`-` when none); `defask delete|rename KIND
    /// ID` opens it as its buttons do, `defask cancel` closes it.
    pub fn defask_word(&mut self, args: &[String]) -> String {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        match (arg(0), RefKind::parse(arg(1))) {
            ("delete", Some(kind)) => self.ask_delete(kind, arg(2)),
            ("rename", Some(kind)) => self.ask_rename(kind, arg(2)),
            ("cancel", _) => self.def_ask = None,
            ("", _) => {}
            _ => return "defask [delete|rename KIND ID|cancel]".into(),
        }
        self.def_ask.as_ref().map_or_else(|| "-".to_string(), |a| a.status())
    }

    /// The Library tab in front showing the library's assets of `kind` (`None`: every kind's):
    /// *Assets › Asset library*, *From the library…* of the Project browser, *Add from the
    /// library…* of a kind's page.
    pub fn open_library(&mut self, kind: Option<RefKind>) {
        self.pages.library.open_at(kind);
        self.show_tab(Tab::Library);
    }

    /// Shows `tab`: brings it to the front when it is open, else opens it beside the documents.
    pub fn show_tab(&mut self, tab: Tab) {
        if let Tab::Map(m) = &tab {
            self.ws.open_map(m);
        }
        // (A structure is worked on as a map of its own: that is then the map in front.)
        if let Tab::Def(RefKind::Structure, id) = &tab {
            if let Ok(name) = self.ws.open_structure(id) {
                self.ws.open_map(&name);
            }
        }
        // (In a window of its own: shown there, and that window brought forward.)
        if let Some(k) = self.windows.find(&tab) {
            let w = &mut self.windows.list[k];
            if let Some(path) = w.dock.find_tab(&tab) {
                let _ = w.dock.set_active_tab(path);
                w.dock.set_focused_node_and_surface(path.node_path());
            }
            let id = w.id;
            (self.windows.front, self.windows.raise) = (Some(id), Some(id));
            return;
        }
        self.windows.front = None;
        if let Some(path) = self.dock.find_tab(&tab) {
            let _ = self.dock.set_active_tab(path);
            // (The tab shown is the one in front: back and forward go from it.)
            self.dock.set_focused_node_and_surface(path.node_path());
            return;
        }
        // (The Log is a panel: beside Problems and History.)
        if tab == Tab::Log {
            crate::windows::put_back(&mut self.dock, tab);
            if let Some(path) = self.dock.find_tab(&Tab::Log) {
                let _ = self.dock.set_active_tab(path);
            }
            return;
        }
        // Next to another document when there is one, else in the first leaf.
        let doc = self.dock.find_tab_from(|t| matches!(t, Tab::Overview | Tab::World | Tab::Graph(_) | Tab::Settings(_) | Tab::Kind(_) | Tab::Def(..) | Tab::Map(_) | Tab::Script(_) | Tab::Names | Tab::Publish | Tab::Library | Tab::Art | Tab::Help | Tab::Agents | Tab::Prefs | Tab::Play));
        match doc {
            Some(path) => {
                self.dock.set_focused_node_and_surface(path.node_path());
                self.dock.push_to_focused_leaf(tab);
            }
            None => {
                self.dock.push_to_first_leaf(tab.clone());
                if let Some(path) = self.dock.find_tab(&tab) {
                    self.dock.set_focused_node_and_surface(path.node_path());
                }
            }
        }
    }

    /// The panels where the creator left them in this project (its own layout, else the
    /// editor's: the start for a project that has none), its pinned tabs and its windows torn
    /// off (with a project: without one there are fewer panels).
    pub fn restore_layout(&mut self) {
        let key = self.ws.project_open.then(|| self.ws.project_location().display().to_string());
        let Some((text, own)) = self.layout.open_project(key) else { return };
        // (Another project's documents don't come into this one: only the panels of the editor's.)
        let ws = &self.ws;
        let resolve = |name: &str| if own { tab_named(ws, name) } else { None };
        if let Some(a) = crate::layout::from_text(&text, &resolve) {
            self.arrange(a);
        }
    }

    /// The window arranged as `a` says: its dock, its pinned tabs, its windows (those torn off
    /// now are closed first: their documents go back into the main window).
    fn arrange(&mut self, a: crate::layout::Arrangement) {
        let open: Vec<Tab> = self.windows.tabs().cloned().collect();
        for tab in open {
            crate::windows::put_back(&mut self.dock, tab);
        }
        self.windows.list.clear();
        let docs = self.dock.filter_tabs(|t| a.dock.find_tab(t).is_none() && !a.windows.iter().any(|(d, _)| d.find_tab(t).is_some()));
        self.dock = crate::layout::with_documents(a.dock, &docs);
        for (dock, rect) in a.windows {
            self.windows.open(dock, rect.map(|r| r.min), rect.map_or(egui::vec2(900.0, 650.0), |r| r.size()));
        }
        self.pinned = a.pinned;
        for tab in self.pinned.clone() {
            if !self.has_tab(&tab) {
                self.show_tab(tab);
            }
        }
        if let Some(at) = self.dock.find_tab(&Tab::Overview).or_else(|| self.dock.iter_all_tabs().next().map(|(p, _)| p)) {
            self.dock.set_focused_node_and_surface(at.node_path());
        }
        self.windows.front = None;
    }

    /// The layout as the settings keep it: the main window, the windows torn off, the pins.
    pub fn layout_text(&self) -> String {
        let windows: Vec<crate::layout::Window> = self.windows.list.iter().map(|w| crate::layout::Window { dock: &w.dock, rect: w.at }).collect();
        crate::layout::to_text(&self.dock, &windows, &self.pinned)
    }

    /// A preset of the editor's (the main window arranged, the windows torn off left as they
    /// are) or one of the creator's layouts (with its windows), by name, with the documents open
    /// now in its documents' place. Err when there is none of that name.
    pub fn use_layout(&mut self, name: &str) -> Result<String, String> {
        // (A preset arranges the main window: the windows torn off stay as they are; a panel
        // in one of them isn't put into the main window a second time.)
        if let Some(fresh) = crate::layout::preset(name, self.ws.project_open) {
            let torn: Vec<Tab> = self.windows.tabs().cloned().collect();
            let mut fresh = fresh;
            for tab in &torn {
                crate::windows::take(&mut fresh, tab);
            }
            self.windows.front = None;
            self.dock = crate::layout::with_documents(fresh, &self.dock);
            return Ok(format!("The layout {name}"));
        }
        let own = self.layout.own_preset(name).ok_or_else(|| format!("there is no layout called {name}: {}", self.layout_names().join(", ")))?;
        let ws = &self.ws;
        let a = crate::layout::from_text(&own, &|n| tab_named(ws, n)).ok_or_else(|| format!("the layout {name} can't be read"))?;
        self.arrange(a);
        Ok(format!("Your layout {name}"))
    }

    /// The layouts to choose from: the editor's presets, then the creator's own.
    pub fn layout_names(&self) -> Vec<String> {
        crate::layout::PRESETS.iter().map(|(n, _)| n.to_string()).chain(self.layout.own_presets()).collect()
    }

    /// `layout`: the layouts (`list`, alone), `layout use NAME`, `layout save NAME`, `layout
    /// delete NAME`; prints the layouts and the one asked about.
    pub fn layout_word(&mut self, args: &[String]) -> String {
        let name = args.get(1..).unwrap_or_default().join(" ");
        let r = match args.first().map(String::as_str) {
            None | Some("list") => Ok(String::new()),
            Some("use") => self.use_layout(&name),
            Some("save") if !name.trim().is_empty() => self.save_layout(&name),
            Some("delete") => {
                if self.layout.delete_preset(&name) {
                    Ok(format!("Forgot the layout {name}"))
                } else {
                    Err(format!("there is no layout of yours called {name}"))
                }
            }
            Some(_) => Err("layout [list|use NAME|save NAME|delete NAME]".into()),
        };
        let said = match r {
            Ok(s) if s.is_empty() => String::new(),
            Ok(s) => format!(" said={s}"),
            Err(e) => format!(" failed: {e}"),
        };
        format!("[{}] own=[{}]{said}", crate::layout::PRESETS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(","), self.layout.own_presets().join(","))
    }

    /// Keeps the layout as it is now as the creator's, under `name` (the editor's presets'
    /// names are taken).
    pub fn save_layout(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if crate::layout::PRESETS.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(format!("{name} is one of the editor's layouts: give yours another name"));
        }
        self.layout.save_preset(name, self.layout_text());
        Ok(format!("Kept this layout as {name}"))
    }

    /// Whether `tab` is open, in the main window or one torn off.
    pub fn has_tab(&self, tab: &Tab) -> bool {
        self.dock.find_tab(tab).is_some() || self.windows.find(tab).is_some()
    }

    /// The tab in front: of the window worked in last (the main window, or one torn off).
    pub fn in_front(&mut self) -> Option<Tab> {
        if let Some(w) = self.windows.front.and_then(|id| self.windows.by_id(id)) {
            if let Some(t) = w.front() {
                return Some(t);
            }
        }
        self.dock.find_active_focused().map(|(_, t)| t.clone())
    }

    /// Tears `tab` off into a window of its own (as *Move to a new window* does); `rect`: where
    /// on the screen (`None`: beside the main window, as large as its group).
    pub fn tear_off(&mut self, tab: &Tab, rect: Option<egui::Rect>) -> Result<u64, String> {
        let size = self.dock.find_tab(tab).and_then(|at| self.dock.leaf(at.node_path()).ok().map(|l| l.rect.size())).filter(|s| s.x.is_finite() && s.x > 50.0);
        let (from, k) = match (self.dock.find_tab(tab), self.windows.find(tab)) {
            (Some(_), _) => (None, 0),
            (None, Some(k)) => (Some(k), k),
            (None, None) => return Err(format!("{} isn't open", tab.name())),
        };
        let taken = match from {
            None => crate::windows::take(&mut self.dock, tab),
            Some(k) => {
                if self.windows.list[k].dock.iter_all_tabs().count() < 2 {
                    return Err(format!("{} has a window of its own already", tab.name()));
                }
                crate::windows::take(&mut self.windows.list[k].dock, tab)
            }
        };
        let _ = k;
        let tab = taken.ok_or_else(|| format!("{} isn't open", tab.name()))?;
        // (A main window without a tab can't stand: the Overview takes the documents' place.)
        if self.dock.iter_all_tabs().next().is_none() {
            self.dock = DockState::new(vec![Tab::Overview]);
        }
        let id = self.windows.open(DockState::new(vec![tab]), rect.map(|r| r.min), rect.map_or_else(|| size.unwrap_or(egui::vec2(900.0, 650.0)), |r| r.size()));
        self.windows.front = Some(id);
        Ok(id)
    }

    /// Back into the main window: `tab` (from the window it is in), or every tab of window `id`.
    pub fn bring_back(&mut self, tab: Option<&Tab>, id: Option<u64>) {
        let mut back = Vec::new();
        match (tab, id) {
            (Some(tab), _) => {
                if let Some(k) = self.windows.find(tab) {
                    back.extend(crate::windows::take(&mut self.windows.list[k].dock, tab));
                }
            }
            (None, Some(id)) => {
                if let Some(w) = self.windows.by_id(id) {
                    w.closing = true;
                }
            }
            (None, None) => self.windows.list.iter_mut().for_each(|w| w.closing = true),
        }
        back.extend(self.windows.closed().into_iter().flatten());
        for t in back.iter().cloned() {
            crate::windows::put_back(&mut self.dock, t);
        }
        if let Some(t) = back.first() {
            self.windows.front = None;
            if let Some(at) = self.dock.find_tab(t) {
                let _ = self.dock.set_active_tab(at);
                self.dock.set_focused_node_and_surface(at.node_path());
            }
        }
    }

    /// Takes the tab dragged out of window `from` (`None`: the main window) to be put into
    /// another: from there, or from the window egui_dock made of it in the same frame (a tab let
    /// go outside its dock floats, and the floating one became a window); never from `into`.
    fn take_dragged(&mut self, tab: &Tab, from: Option<u64>, into: Option<u64>) -> Option<Tab> {
        let there = match from {
            Some(f) => self.windows.by_id(f).and_then(|w| crate::windows::take(&mut w.dock, tab)),
            None => crate::windows::take(&mut self.dock, tab),
        };
        there.or_else(|| {
            let w = self.windows.list.iter_mut().find(|w| Some(w.id) != into && w.dock.find_tab(tab).is_some())?;
            crate::windows::take(&mut w.dock, tab)
        })
    }

    /// A tab dragged out of its window and let go at `at` on the screen: into the main window
    /// when it is there (from a window torn off), into another window torn off when it is let go
    /// over one, else into a new window there. (`main`: the main window's inside on the screen.)
    fn dropped_tab(&mut self, tab: &Tab, from: Option<u64>, at: egui::Pos2, main: Option<egui::Rect>) {
        // (Not a window that holds it: the one it came from, or the one egui_dock just made of it.)
        let over = self.windows.list.iter().find(|w| Some(w.id) != from && w.dock.find_tab(tab).is_none() && w.at.is_some_and(|r| r.contains(at))).map(|w| w.id);
        let source_tabs = match from {
            Some(id) => self.windows.by_id(id).map_or(0, |w| w.dock.iter_all_tabs().count()),
            None => self.dock.iter_all_tabs().count(),
        };
        match over {
            Some(id) => {
                let taken = self.take_dragged(tab, from, Some(id));
                if let (Some(t), Some(w)) = (taken, self.windows.by_id(id)) {
                    // (Into the group it was let go on.)
                    let local = w.inner.map(|o| at - o.to_vec2());
                    crate::windows::put_at_or_back(&mut w.dock, t, local);
                    self.windows.front = Some(id);
                }
                for t in self.windows.closed().into_iter().flatten() {
                    crate::windows::put_back(&mut self.dock, t);
                }
                if self.dock.iter_all_tabs().next().is_none() {
                    self.dock = DockState::new(vec![Tab::Overview]);
                }
            }
            // Into the main window: the group it was let go on.
            None if from.is_some() && main.is_some_and(|m| m.contains(at)) => {
                let local = main.map(|m| at - m.min.to_vec2());
                let taken = self.take_dragged(tab, from, None);
                if let Some(t) = taken {
                    crate::windows::put_at_or_back(&mut self.dock, t, local);
                }
                for t in self.windows.closed().into_iter().flatten() {
                    crate::windows::put_back(&mut self.dock, t);
                }
                self.windows.front = None;
                if let Some(p) = self.dock.find_tab(tab) {
                    let _ = self.dock.set_active_tab(p);
                    self.dock.set_focused_node_and_surface(p.node_path());
                }
            }
            // (The only tab of its window: the window itself is moved by its title bar.)
            None if source_tabs < 2 => {}
            None => {
                let size = self.windows.list.iter().find(|w| Some(w.id) == from).and_then(|w| w.at.map(|r| r.size()));
                let rect = egui::Rect::from_min_size(at - egui::vec2(40.0, 12.0), size.unwrap_or(egui::vec2(900.0, 650.0)));
                if let Err(e) = self.tear_off(tab, Some(rect)) {
                    self.ws.set_status(e);
                }
            }
        }
    }

    /// Pins `tab` (true) or unpins it.
    pub fn pin(&mut self, tab: &Tab, on: bool) {
        self.pinned.retain(|t| t != tab);
        if on {
            self.pinned.push(tab.clone());
        }
    }

    /// *Close others*: the other tabs of `tab`'s group close, but the pinned ones, the Project
    /// browser and those that can't be closed.
    pub fn close_others(&mut self, tab: &Tab) -> usize {
        let pinned = self.pinned.clone();
        let keep = |t: &Tab| t == tab || pinned.contains(t) || matches!(t, Tab::Browser);
        let dock = match self.windows.find(tab) {
            Some(k) => &mut self.windows.list[k].dock,
            None => &mut self.dock,
        };
        let Some(at) = dock.find_tab(tab) else { return 0 };
        let others: Vec<Tab> = dock.leaf(at.node_path()).map(|l| l.tabs().iter().filter(|t| !keep(t)).cloned().collect()).unwrap_or_default();
        for t in &others {
            if let Some(p) = dock.find_tab(t) {
                dock.remove_tab(p);
            }
        }
        others.len()
    }

    /// Closes a tab as its cross does, in whichever window it is (a window left without tabs
    /// closes with the next frame). Refused for the tabs without a cross (the Project browser, a
    /// pinned tab).
    pub fn close_tab(&mut self, tab: &Tab) -> Result<(), String> {
        if matches!(tab, Tab::Browser) || self.pinned.contains(tab) {
            return Err(format!("{} has no cross (pinned, or the Project browser)", tab.name()));
        }
        let dock = match self.windows.find(tab) {
            Some(k) => &mut self.windows.list[k].dock,
            None => &mut self.dock,
        };
        let at = dock.find_tab(tab).ok_or_else(|| format!("{} isn't open", tab.name()))?;
        dock.remove_tab(at);
        Ok(())
    }

    /// The script's words for the windows: `tearoff TAB [X Y W H]`, `tearback TAB|WINDOW|all`,
    /// `pin TAB`, `unpin TAB`, `closeothers TAB`, `closetab TAB`; each prints the windows and the
    /// pins after.
    pub fn windows_word(&mut self, word: &str, args: &[String]) -> String {
        let name = args.first().map(String::as_str).unwrap_or("");
        let tab = self.tab_named(name);
        let r: Result<String, String> = match (word, &tab) {
            ("tearoff", Some(t)) => {
                let n = |i: usize| args.get(i).and_then(|a| a.parse::<f32>().ok());
                let rect = match (n(1), n(2), n(3), n(4)) {
                    (Some(x), Some(y), Some(w), Some(h)) => Some(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))),
                    _ => None,
                };
                self.tear_off(t, rect).map(|id| format!("{} is window {id}", t.name()))
            }
            ("tearback", _) if name == "all" => {
                self.bring_back(None, None);
                Ok("every window's tabs are back".into())
            }
            ("tearback", _) if name.parse::<u64>().is_ok() => {
                self.bring_back(None, name.parse().ok());
                Ok(format!("window {name}'s tabs are back"))
            }
            ("tearback", Some(t)) if self.windows.find(t).is_some() => {
                self.bring_back(Some(t), None);
                Ok(format!("{} is back", t.name()))
            }
            ("pin" | "unpin", Some(t)) => {
                self.pin(t, word == "pin");
                Ok(format!("{} {}", t.name(), if word == "pin" { "pinned" } else { "unpinned" }))
            }
            ("closeothers", Some(t)) => Ok(format!("closed {}", self.close_others(t))),
            ("closetab", Some(t)) => self.close_tab(t).map(|()| format!("{} closed", t.name())),
            // (`above TAB BESIDE`: TAB above BESIDE, both in view: a drag from one to the other.)
            ("above", Some(t)) => match args.get(1).and_then(|b| self.tab_named(b)) {
                Some(beside) => {
                    self.show_above(t.clone(), &beside);
                    Ok(format!("{} above {}", t.name(), beside.name()))
                }
                None => Err("above TAB BESIDE".into()),
            },
            (_, None) if word != "windows" => Err(format!("no tab '{name}'")),
            // (`windows places`: where each window's inside is on the screen, to drag between them.)
            ("windows", _) if name == "places" => {
                let at = |r: egui::Rect| format!("{:.0},{:.0},{:.0}x{:.0}", r.min.x, r.min.y, r.width(), r.height());
                let mut list = vec![format!("main:{}", self.main_at.map_or("-".into(), at))];
                list.extend(self.windows.list.iter().map(|w| format!("{}:{}", w.id, w.inner.zip(w.at).map_or("-".into(), |(o, r)| at(egui::Rect::from_min_size(o, r.size()))))));
                Ok(format!("places=[{}]", list.join(" ")))
            }
            ("windows", _) => Ok(String::new()),
            _ => Err(format!("{} isn't in a window of its own", name)),
        };
        let said = match r {
            Ok(s) if s.is_empty() => String::new(),
            Ok(s) => format!(" said={s}"),
            Err(e) => format!(" failed: {e}"),
        };
        format!("windows={} pinned=[{}] front={}{said}", self.windows.status(), self.pinned.iter().map(Tab::name).collect::<Vec<_>>().join(","), self.windows.front.map_or("main".to_string(), |f| f.to_string()))
    }

    /// The selection on the map the creator is at (kept with that place when it is left).
    fn here_sel(&self) -> Option<Vec<editor_core::workspace::Selection>> {
        match self.nav.peek(0).map(|p| &p.tab) {
            Some(Tab::Map(m)) => self.maps.get(m).map(|v| v.sel.clone()),
            _ => None,
        }
    }

    /// Back (or forward) to the document looked at before (after); a tab that was closed opens
    /// again, a map gets back what was selected on it. False when there is nowhere to go.
    pub fn go_back(&mut self, forward: bool) -> bool {
        // (What can't be shown any more, a definition deleted, a map renamed, is passed over.)
        let known: Vec<bool> = self.nav.tabs().map(|t| self.tab_named(&t.name()).is_some()).collect();
        self.nav.keep(&known);
        let left = self.here_sel();
        let Some(place) = (if forward { self.nav.forward(left) } else { self.nav.back(left) }) else { return false };
        if let Tab::Map(m) = &place.tab {
            self.maps.entry(m.clone()).or_default().sel = place.sel.clone();
        }
        self.show_tab(place.tab);
        true
    }

    /// Notes the document in front as a place (each frame, after the tabs are drawn).
    fn note_place(&mut self) {
        let Some(front) = self.in_front() else { return };
        if crate::nav::Nav::counts(&front) {
            let left = self.here_sel();
            self.nav.visit(&front, left);
            // (The Overview lists the documents worked on last; it is no document of the game's.)
            if !matches!(front, Tab::Overview | Tab::Play | Tab::Prefs | Tab::Help) {
                self.layout.note_document(front.name());
            }
        }
    }

    /// `nav`: where the creator is among the places (`K/N`); `back`, `forward` go.
    pub fn nav_word(&mut self, args: &[String]) -> String {
        match args.first().map(String::as_str) {
            Some("back") => {
                self.go_back(false);
            }
            Some("forward") => {
                self.go_back(true);
            }
            _ => {}
        }
        let here = self.nav.peek(0).map_or("-".to_string(), |p| p.tab.name());
        format!("{} at={here}", self.nav.status())
    }

    /// Shows `tab` above `beside` (both in view: a map over the timeline that scrubs it). A
    /// tab that is in view elsewhere already is only brought forward.
    pub fn show_above(&mut self, tab: Tab, beside: &Tab) {
        if let Tab::Map(m) = &tab {
            self.ws.open_map(m);
            // A cut-scene's map looks at where its moment is: the camera's frame, else its
            // first actor.
            if let (Tab::Def(RefKind::Cutscene, id), ts) = (beside, self.ws.ts()) {
                let time = self.pages.timelines.get(id).map_or(0.0, |t| t.time);
                if let Some(p) = self.ws.cutscene_preview(id, time) {
                    if let Some(at) = p.camera.map(|c| c.0).or_else(|| p.actors.first().map(|a| a.1)) {
                        let view = self.maps.entry(m.clone()).or_default();
                        view.look_at(gfx::math::vec2((at.x + 0.5) * ts, (at.y + 0.5) * ts), 0.8);
                    }
                }
            }
        }
        let (there, anchor) = (self.dock.find_tab(&tab), self.dock.find_tab(beside));
        match (there, anchor) {
            (Some(t), Some(a)) if (t.surface, t.node) != (a.surface, a.node) => {
                let _ = self.dock.set_active_tab(t);
            }
            (there, Some(a)) if a.surface.is_main() => {
                if let Some(t) = there {
                    self.dock.remove_tab(t);
                }
                // (Found again: taking a tab out may have moved the leaf.)
                // (The new tab, above, takes a third: the timeline below keeps the larger share,
                // its tracks under the tab's own header.)
                if let Some(a) = self.dock.find_tab(beside) {
                    self.dock.main_surface_mut().split_above(a.node, 0.35, vec![tab]);
                }
            }
            _ => self.show_tab(tab),
        }
    }

    /// The script's `watch` word: `watch` = `clean|changed:FILES` (files another program, or
    /// the editor elsewhere, changed under unsaved changes: the definitions, maps, and scripts
    /// open in tabs); `watch reload|keep` answers every bar that asks.
    pub fn watch_word(&mut self, args: &[String]) -> String {
        let answer = match args.first().map(String::as_str) {
            Some("reload") => Some(true),
            Some("keep") => Some(false),
            _ => None,
        };
        if let Some(take) = answer {
            if !self.ws.watch.changed.is_empty() {
                self.ws.watch_answer(take);
            }
            for tab in self.scripts.values_mut() {
                tab.answer_disk(take, 0.0);
            }
        }
        let mut changed = self.ws.watch.changed.clone();
        let mut scripts: Vec<String> = self.scripts.values().filter(|t| t.changed_on_disk()).map(|t| format!("scripts/{}", t.name())).collect();
        scripts.sort();
        changed.extend(scripts);
        if changed.is_empty() {
            "clean".into()
        } else {
            format!("changed:{}", changed.join(","))
        }
    }

    /// Writes the scripts changed in their tabs and the pictures painted in their sheets' (with
    /// everything else that is saved; the game reads the files). Returns how many files.
    pub fn save_scripts(&mut self) -> usize {
        // (As everything else: not while the export reads the files.)
        if self.ws.exporting {
            return 0;
        }
        let mut saved = 0;
        for tab in self.scripts.values_mut().filter(|t| t.dirty()) {
            match tab.save(&mut self.ws) {
                Ok(()) => saved += 1,
                Err(e) => {
                    crate::toasts::refuse(format!("Not saved: {e}"));
                    self.ws.set_status(e);
                }
            }
        }
        if saved > 0 {
            self.ws.refresh_refs();
            self.ws.stale = true;
            self.ws.problems.stale = true;
        }
        // A language's table that was typed into is a file too.
        if self.pages.langs.save(&mut self.ws) {
            saved += 1;
        }
        // Pictures painted in their sheets' tabs are files of their own too.
        let painted: Vec<String> = self.pages.pixels.iter().filter(|(_, p)| p.dirty()).map(|(id, _)| id.clone()).collect();
        for key in painted {
            // (A material's editor is kept under a key of its own: its id is what follows.)
            let id = key.strip_prefix(MATERIAL_KEY).unwrap_or(&key).to_string();
            match self.pages.pixels.get_mut(&key).map(|p| p.save(&mut self.ws, &id)) {
                Some(Err(e)) => self.ws.set_status(e),
                Some(Ok(())) => saved += 1,
                None => {}
            }
        }
        saved
    }

    /// The timeline of the cut-scene tab in front: `time SECS`, `cue TRACK CUE` (picks one),
    /// `add TRACK ACTION…` (a cue at the playhead, the action by its name), `play`. Returns
    /// its `status` line ("" when no cut-scene's tab is in front).
    /// `graph …` with an events graph's tab in front (`GraphView::word`); prints its lines.
    pub fn graph_word(&mut self, args: &[String]) -> Vec<String> {
        let Some(Tab::Graph(map)) = self.in_front() else { return vec!["failed: no events graph is in front (map.graph)".into()] };
        // (`graph focus entity 12`: selected on the map, then shown alone.)
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        if arg(0) == "focus" {
            let sel = match (arg(1), arg(2).parse::<u32>()) {
                ("entity", Ok(uid)) => Some(editor_core::workspace::Selection::Entity(uid)),
                ("zone", Ok(uid)) => Some(editor_core::workspace::Selection::Zone(uid)),
                _ => None,
            };
            if let Some(sel) = sel {
                self.maps.entry(map.clone()).or_default().select(sel);
            }
        }
        let selected = selected_owner(&self.maps, &map);
        let (lines, go) = self.graphs.entry(map.clone()).or_default().word(&self.ws, &map, selected, args);
        if let Some(t) = go {
            self.go_to(&t);
        }
        lines
    }

    pub fn timeline_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Cutscene, id)) = self.in_front() else { return String::new() };
        let Some(pos) = self.ws.project.db.cutscenes.iter().position(|d| d.id == id) else { return String::new() };
        let tl = self.pages.timelines.entry(id.clone()).or_default();
        let arg = |k: usize| args.get(k).map(String::as_str).unwrap_or("");
        match arg(0) {
            "time" => tl.time = arg(1).parse().unwrap_or(0.0),
            "cue" => tl.sel = Some((arg(1).parse().unwrap_or(0), arg(2).parse().unwrap_or(0))),
            "add" => {
                let mut def = self.ws.project.db.cutscenes[pos].clone();
                if tl.add_cue(&mut def, arg(1).parse().unwrap_or(0), &args[2.min(args.len())..].join(" ")) {
                    self.ws.begin(&format!("Change the cut-scene {id}"));
                    self.ws.project.db.cutscenes[pos] = def;
                } else {
                    let offers: Vec<&str> = def.tracks.get(arg(1).parse().unwrap_or(0)).map_or(Vec::new(), |t| editor_core::cutscene::offered(t.kind, &t.target).iter().map(|a| a.label()).collect());
                    return format!("{id}: that track offers no such action (it offers: {})", offers.join(", "));
                }
            }
            "map" => {
                if let Some(map) = self.ws.cutscene_map(&id) {
                    self.show_above(Tab::Map(map), &Tab::Def(RefKind::Cutscene, id.clone()));
                    // (The cut-scene's tab keeps the keyboard and the script's words.)
                    if let Some(path) = self.dock.find_tab(&Tab::Def(RefKind::Cutscene, id.clone())) {
                        let _ = self.dock.set_active_tab(path);
                        self.dock.set_focused_node_and_surface(path.node_path());
                    }
                }
                return format!("{id}: its map above");
            }
            "play" => {
                let at = tl.time;
                self.play_from(PlayFrom::Cutscene(id.clone(), at));
                return format!("{id} playing from {at:.1} s");
            }
            _ => {}
        }
        let tl = &self.pages.timelines[&id];
        let preview = self.ws.cutscene_preview(&id, tl.time);
        let actors: Vec<String> = preview.as_ref().map_or(Vec::new(), |p| p.actors.iter().map(|(n, v, w)| format!("{n}@{:.1},{:.1}{}", v.x, v.y, if *w { "~" } else { "" })).collect());
        let cam = preview.and_then(|p| p.camera).map_or("-".into(), |(c, z)| format!("{:.1},{:.1}x{z:.1}", c.x, c.y));
        format!("{id}{} [{}] cam={cam}", tl.status(&self.ws.project.db.cutscenes[pos]), actors.join(" "))
    }

    /// The canvas of the visual script's tab in front: the words of `NodesView::word`; alone,
    /// its `status` line ("" when no visual script's tab is in front).
    pub fn nodes_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::VisualScript, id)) = self.in_front() else { return String::new() };
        let view = self.pages.nodes.entry(id.clone()).or_default();
        if args.is_empty() {
            view.status(&self.ws, &id)
        } else {
            view.word(&mut self.ws, &id, args)
        }
    }

    /// The document of the world map's tab in front: the words of `WorldDoc::word`; alone, its
    /// `status` line (`None` when no world map's tab is in front).
    pub fn world_doc_word(&mut self, args: &[String]) -> Option<String> {
        let Some(Tab::Def(RefKind::WorldMap, id)) = self.in_front() else { return None };
        Some(self.pages.world_docs.entry(id.clone()).or_default().word(&mut self.ws, &id, args))
    }

    /// The document of the world map's tab in front, with its id (the script's `worldclick`).
    pub fn world_doc(&mut self) -> Option<(&mut crate::worlddoc::WorldDoc, String)> {
        let Some(Tab::Def(RefKind::WorldMap, id)) = self.in_front() else { return None };
        Some((self.pages.world_docs.entry(id.clone()).or_default(), id))
    }

    /// The workshop of the prop's tab in front: `state NAME`, `turn`, `dark on|off`; returns
    /// its `status` line ("" when no prop's tab is in front).
    pub fn prop_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Prop, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.stages.entry(id.clone()).or_default();
        stage.word(&mut self.ws, &id, args);
        stage.status(&self.ws, &id)
    }

    /// The workshop of the item's tab in front: the words of `ItemStage::word`; returns its
    /// `status` line ("" when no item's tab is in front).
    pub fn item_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Item, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.item_stages.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The designer of the quest's tab in front: `questshop::word`; "" when no quest's tab is in front.
    pub fn quest_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Quest, id)) = self.in_front() else { return String::new() };
        crate::questshop::word(&mut self.ws, &id, args)
    }

    /// `testsetup …` (`setupwin::word`; `open` / `close` the window): the setup's summary.
    pub fn testsetup_word(&mut self, args: &[String]) -> String {
        match args.first().map(String::as_str) {
            Some("open") => self.setup = Some(crate::setupwin::SetupWindow::open(&self.ws)),
            Some("close") => self.setup = None,
            _ => {
                if let Err(e) = crate::setupwin::word(&mut self.ws, args) {
                    return format!("failed: {e}");
                }
            }
        }
        // (An open window shows what the word changed.)
        if let Some(w) = &mut self.setup {
            w.setup = self.ws.test_setup();
        }
        let s = self.ws.test_setup();
        format!("{}{}", if s == Default::default() { "none".to_string() } else { s.summary() }, if self.setup.is_some() { " window=open" } else { "" })
    }

    /// The animation's tab in front: the words of `AnimStage::word`; returns its `status` line
    /// ("" when no animation's tab is in front).
    pub fn anim_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Animation, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.anim_stages.entry(id.clone()).or_default();
        match stage.word(&self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The workshop of the character's tab in front: the words of `CharStage::word`; returns
    /// its `status` line ("" when no character's tab is in front).
    pub fn char_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Character, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.figures.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The Generate art page: the words of `ArtPage::word`; returns its `status` lines.
    pub fn art_word(&mut self, args: &[String]) -> String {
        match self.pages.art.word(&mut self.ws, args) {
            Ok(()) => self.pages.art.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// Where the manual says something about the tab in front: a chapter's file, and words one
    /// of which the heading of the section has.
    pub fn help_topic(&mut self) -> (&'static str, Vec<String>) {
        let words = |w: &[&str]| w.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let of_kind = |kind: RefKind| -> (&'static str, Vec<String>) {
            let label = plural(kind.label()).to_lowercase();
            match kind {
                RefKind::Character => ("06-characters.md", Vec::new()),
                RefKind::Race | RefKind::Class | RefKind::Background | RefKind::Spell | RefKind::Disease => ("19-srd-rules.md", vec![label]),
                RefKind::Cutscene => ("07-events.md", words(&["cut-scene", "cutscene"])),
                RefKind::CommonEvent => ("07-events.md", words(&["common event"])),
                RefKind::VisualScript => ("20-visual-scripts.md", Vec::new()),
                RefKind::Structure => ("03-maps.md", words(&["structures"])),
                RefKind::Model => ("10-art-and-sound.md", words(&["3d model", "model"])),
                RefKind::Texture | RefKind::Sound | RefKind::Animation => ("10-art-and-sound.md", vec![label]),
                RefKind::Map => ("03-maps.md", Vec::new()),
                RefKind::WorldMap => ("09-gameplay.md", words(&["drawing a world map", "world maps"])),
                RefKind::Vehicle => ("09-gameplay.md", words(&["mounts and vehicles", "vehicles"])),
                RefKind::Feat => ("05-database.md", words(&["feats"])),
                RefKind::God => ("06-characters.md", words(&["gods and pantheons", "gods"])),
                _ => ("05-database.md", vec![label, kind.label().to_lowercase()]),
            }
        };
        match self.in_front() {
            Some(Tab::Map(m)) => match self.maps.get(&m).map(|v| v.tool) {
                Some(crate::mapview::Tool::Terrain) => ("03-maps.md", words(&["ground tool", "painted ground"])),
                Some(crate::mapview::Tool::Build) => ("03-maps.md", words(&["building walls", "walls"])),
                Some(crate::mapview::Tool::Collision) => ("03-maps.md", words(&["collision"])),
                Some(crate::mapview::Tool::Zones) => ("04-objects-and-zones.md", words(&["zones"])),
                Some(crate::mapview::Tool::Place) => ("04-objects-and-zones.md", words(&["placing"])),
                _ => ("03-maps.md", Vec::new()),
            },
            Some(Tab::Def(kind, _)) | Some(Tab::Kind(kind)) => of_kind(kind),
            Some(Tab::World) => ("04-objects-and-zones.md", words(&["transitions"])),
            Some(Tab::Graph(_)) => ("07-events.md", words(&["graph"])),
            Some(Tab::Script(_)) => ("08-scripting.md", Vec::new()),
            Some(Tab::Names) => ("07-events.md", words(&["variables", "flags"])),
            Some(Tab::Publish) => ("14-publishing.md", Vec::new()),
            Some(Tab::Library) => ("11-asset-library.md", Vec::new()),
            Some(Tab::Art) => ("10-art-and-sound.md", words(&["generate art", "meshy"])),
            Some(Tab::Play) => ("02-the-editor.md", words(&["play-test", "play"])),
            Some(Tab::Problems) => ("16-troubleshooting.md", Vec::new()),
            Some(Tab::History) => ("02-the-editor.md", words(&["undo", "saving"])),
            Some(Tab::Log) => ("02-the-editor.md", words(&["log"])),
            // (Each page its own part of the manual: a test holds them all to one.)
            Some(Tab::Settings(page)) => match page {
                "Hero & party" => ("06-characters.md", words(&["the player character"])),
                "Rules" => ("09-gameplay.md", words(&["rules (srd"])),
                "World" => ("09-gameplay.md", words(&["time of day"])),
                "Look & feel" => ("05-database.md", words(&["ui skins"])),
                "Title & menus" => ("05-database.md", words(&["title screen"])),
                "Sound" => ("05-database.md", words(&["sounds"])),
                "Languages" => ("12-languages.md", words(&["translating a game"])),
                "Scripts & plugins" => ("18-plugins.md", words(&["using plugins"])),
                _ => ("05-database.md", words(&["the game's settings"])),
            },
            Some(Tab::Help) => (manual_file(self.help.chapter), Vec::new()),
            Some(Tab::Agents) => ("13-ai-agents.md", Vec::new()),
            Some(Tab::Prefs) => ("02-the-editor.md", words(&["preferences"])),
            _ => ("01-getting-started.md", Vec::new()),
        }
    }

    /// A field of a form was asked about: the Help tab with what it is for and where the
    /// manual names it.
    pub fn open_field_help(&mut self, label: &str, help: &str) {
        let (file, _) = self.help_topic();
        self.help.open_field(label, help, file);
        self.show_tab(Tab::Help);
    }

    /// F1: the Help tab at the manual's part for what is in front.
    pub fn open_help(&mut self) {
        let (file, words) = self.help_topic();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let (chapter, anchor) = editor_core::manual::topic(file, &words);
        self.help.open(chapter, &anchor);
        self.show_tab(Tab::Help);
    }

    /// The Help tab: the words of `HelpView::word`, and `topic` (as F1); returns its `status` line.
    pub fn help_word(&mut self, args: &[String]) -> String {
        if args.first().map(String::as_str) == Some("topic") {
            self.open_help();
            return self.help.status();
        }
        // (*What's new* as its button opens it: in front, and the news count as seen.)
        if args.first().map(String::as_str) == Some("news") && args.len() == 1 {
            self.open_news();
            return self.help.status();
        }
        match self.help.word(args) {
            Ok(()) => {
                // (A chapter opened is one to look at: its tab comes in front.)
                if args.first().map(String::as_str) == Some("open") {
                    self.show_tab(Tab::Help);
                }
                self.help.status()
            }
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *What's new*: the Help tab at the changelog's part for this version; the news count as seen.
    pub fn open_news(&mut self) {
        self.help.open_news(0);
        self.show_tab(Tab::Help);
        self.news_seen();
    }

    /// The news of this version were looked at, or put away: not offered again.
    pub fn news_seen(&mut self) {
        self.news = false;
        editor_core::files::save_settings(&editor_core::files::EditorSettings { seen_version: editor_core::manual::VERSION.to_string(), ..editor_core::files::load_settings() });
    }

    /// Looked at when the editor starts: whether it is newer than the one that ran here last
    /// (then the Overview offers *What's new*). An editor that starts for the first time has
    /// no news; the agent server starts when the settings say so.
    pub fn started(&mut self) {
        let settings = editor_core::files::load_settings();
        if !editor_core::files::settings_exist() {
            editor_core::files::save_settings(&editor_core::files::EditorSettings { seen_version: editor_core::manual::VERSION.to_string(), ..settings });
        } else {
            self.news = settings.seen_version != editor_core::manual::VERSION;
        }
        self.ws.mcp_autostart();
    }

    /// Play-tests start in `code` from now on (`None`: as the player's settings say); `now`:
    /// one starts, from the title screen.
    pub fn play_in(&mut self, code: Option<String>, now: bool) {
        self.ws.set_status(match &code {
            Some(c) => format!("Play-tests start in {c}"),
            None => "Play-tests start in the language the player's settings say".to_string(),
        });
        self.play_lang = code;
        if now {
            self.play_from(PlayFrom::Title);
        }
    }

    /// Translations on the Languages page: the words of `LangPage::word`; returns its `status` line.
    pub fn lang_word(&mut self, args: &[String]) -> String {
        match self.pages.langs.word(&mut self.ws, args) {
            Ok(want) => {
                if let Some(crate::langpage::Want::PlayIn(code, now)) = want {
                    self.play_in(code, now);
                }
                format!("{} play={}", self.pages.langs.status(&self.ws), self.play_lang.as_deref().unwrap_or("-"))
            }
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *Clean up unused files…*: `open`, `pick KEY on|off`, `delete`, `keep`, `cancel`; returns
    /// `closed` or `TICKED/ALL` with a line an entry.
    pub fn cleanup_word(&mut self, args: &[String]) -> String {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        match arg(0) {
            "open" => {
                if let Err(e) = self.run("assets.cleanup") {
                    return format!("failed: {e}");
                }
                // (A script reads the list at once: it waits for the look through the project.)
                if let Some(mut w) = self.cleanup.take() {
                    if w.take_scan(&mut self.ws, true) {
                        self.cleanup = Some(w);
                    } else {
                        return format!("failed: {}", self.ws.status.0);
                    }
                }
            }
            "pick" => {
                if let Some(w) = self.cleanup.as_mut().filter(|w| w.cleanup.picks.contains_key(arg(1))) {
                    w.cleanup.picks.insert(arg(1).to_string(), arg(2) == "on");
                } else {
                    return format!("failed: nothing unused is called {}", arg(1));
                }
            }
            "delete" | "keep" => {
                let Some(mut w) = self.cleanup.take() else { return "failed: the clean-up isn't open".into() };
                match self.ws.cleanup_apply(&w.cleanup, arg(0) == "delete") {
                    Ok(said) => self.ws.set_status(said),
                    Err(e) => {
                        w.failed = true;
                        self.ws.set_status(format!("Cleaning up failed: {e}"));
                    }
                }
                let failed = w.failed.then(|| self.ws.status.0.clone());
                self.cleanup_closed(w);
                if let Some(e) = failed {
                    return format!("failed: {e}");
                }
            }
            // (The window's close button: on leaving, that goes on too.)
            "cancel" => {
                if let Some(w) = self.cleanup.take() {
                    self.cleanup_closed(w);
                }
            }
            _ => {}
        }
        match &self.cleanup {
            Some(w) => std::iter::once(w.status()).chain(w.listing()).collect::<Vec<_>>().join("\n[cleanup] "),
            None => "closed".into(),
        }
    }

    /// Plugins on the Scripts & plugins page: the words of `PluginsPage::word`; returns its `status` line.
    pub fn plugins_word(&mut self, args: &[String]) -> String {
        match self.pages.plugins.word(&mut self.ws, args) {
            Ok(()) => self.pages.plugins.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The AI agents page: the words of `AgentsPage::word`; returns its `status` line.
    pub fn agents_word(&mut self, ctx: &egui::Context, args: &[String]) -> String {
        match self.agents.word(ctx, &mut self.ws, args) {
            Ok(()) => self.agents.status(&self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// The tour that is followed: the words of `TourPanel::word`; returns its `status` line.
    pub fn tour_word(&mut self, ctx: &egui::Context, args: &[String]) -> String {
        match self.pages.tour.word(&self.ws, args) {
            Ok(()) => self.pages.tour.status(ctx, &self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// A file dropped on the window: a pack is looked at on the Library tab; a 3D model, a
    /// picture or a sound opens *New…* with it.
    pub fn dropped(&mut self, file: &std::path::Path) {
        if crate::packspage::PacksPage::takes(file) {
            self.pages.library.on_packs = true;
            self.pages.library.packs.open_file(&mut self.ws, file);
            self.show_tab(Tab::Library);
            return;
        }
        match crate::gallery::NewAsset::of_file(file) {
            Some(new) => self.new_asset = Some(new),
            None => self.ws.set_status(format!("{} is no 3D model (.glb), picture (.png), sound (.ogg, .wav), font (.ttf, .otf) or pack (.rpgpack)", file.display())),
        }
    }

    /// The packs of the Library tab: the words of `PacksPage::word`; returns its `status` line.
    pub fn packs_word(&mut self, args: &[String]) -> String {
        // `packs share …`: the *Share as a pack* window (opened as the menu opens it).
        if args.first().is_some_and(|a| a == "share") {
            if self.share.is_none() {
                if let Err(e) = self.open_share() {
                    return format!("failed: {e}");
                }
            }
            let w = self.share.as_mut().expect("opened above");
            return match w.word(&mut self.ws, &args[1..]) {
                Ok(true) => w.status(),
                Ok(false) => {
                    self.share = None;
                    "closed".into()
                }
                Err(e) => format!("failed: {e} | {}", w.status()),
            };
        }
        self.pages.library.on_packs = true;
        match self.pages.library.packs.word(&mut self.ws, args) {
            Ok(()) => self.pages.library.packs.status(&mut self.ws),
            Err(e) => format!("failed: {e}"),
        }
    }

    /// *Packs › Share as a pack…*: the *Share…* window with the project's assets to tick, the
    /// definition in front ticked and what the Library tab has ticked that the project has too.
    pub fn open_share(&mut self) -> Result<String, String> {
        if !self.ws.project_open {
            return Err("no project is open".into());
        }
        let mut start: Vec<rustpg_engine::library::AssetRef> = match self.front_tab() {
            Some(Tab::Def(kind, id)) if rustpg_engine::library::KINDS.contains(&kind) => vec![(kind, id)],
            _ => Vec::new(),
        };
        let ticked: Vec<_> = self.pages.library.ticked.iter().filter(|a| self.ws.project.db.has(a.0, &a.1) && !start.contains(a)).cloned().collect();
        start.extend(ticked);
        self.share = Some(crate::packspage::ShareWindow::choosing(&self.ws, start));
        Ok("The Share as a pack window".into())
    }

    /// The pixel editor of the texture's or ground material's tab in front: the words of
    /// `PixelEdit::word`; returns its `status` line ("" when neither's tab is in front).
    pub fn pixels_word(&mut self, args: &[String]) -> String {
        let (id, material) = match self.in_front() {
            Some(Tab::Def(RefKind::Texture, id)) => (id, false),
            Some(Tab::Def(RefKind::Material, id)) => (id, true),
            _ => return String::new(),
        };
        let edit = if material { self.pages.pixels.entry(material_key(&id)).or_insert_with(crate::pixeledit::PixelEdit::of_material) } else { self.pages.pixels.entry(id.clone()).or_default() };
        // (The frame a sheet is painted in is the one picked in its picture.)
        if let (false, Some("frame"), Some(k)) = (material, args.first().map(String::as_str), args.get(1).and_then(|k| k.parse().ok())) {
            self.pages.textures.entry(id.clone()).or_default().frame = Some(k);
        }
        match edit.word(&mut self.ws, &id, args) {
            Ok(()) => edit.status(&id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The workshop of the 3D model's tab in front: the words of `ModelStage::word`; returns
    /// its `status` line ("" when no model's tab is in front).
    pub fn model_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Model, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.model_stages.entry(id.clone()).or_default();
        match stage.word(&mut self.ws, &id, args) {
            Ok(()) => stage.status(&self.ws, &id),
            Err(e) => format!("{id}: {e}"),
        }
    }

    /// The sound's tab in front: `play`, `loop`, `stop`; returns its `status` line ("" when no
    /// sound's tab is in front).
    pub fn sound_word(&mut self, args: &[String], now: f64) -> String {
        let Some(Tab::Def(RefKind::Sound, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.sounds.entry(id.clone()).or_default();
        match args.first().map(String::as_str) {
            Some("play") => stage.play(&self.ws, &id, false, now),
            Some("loop") => stage.play(&self.ws, &id, true, now),
            Some("stop") => stage.stop(),
            Some(_) => {
                if let Err(e) = stage.word(&mut self.ws, &id, args) {
                    return format!("{id}: {e}");
                }
            }
            None => {}
        }
        stage.status(&self.ws, &id)
    }

    /// The spell's tab in front: `aim DX DY`, `aim -`; returns its `status` line ("" when no
    /// spell's tab is in front).
    pub fn spell_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Spell, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.spells.entry(id.clone()).or_default();
        if let Err(e) = stage.word(&mut self.ws, &id, args) {
            return format!("{id}: {e}");
        }
        stage.status(&self.ws, &id)
    }

    /// The texture's tab in front: `cut ACROSS DOWN`, `frame K`; returns its `status`
    /// line ("" when no sheet's tab is in front).
    pub fn texture_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Def(RefKind::Texture, id)) = self.in_front() else { return String::new() };
        let stage = self.pages.textures.entry(id.clone()).or_default();
        let num = |k: usize| args.get(k).and_then(|a| a.parse::<u32>().ok());
        match args.first().map(String::as_str) {
            Some("cut") => {
                stage.cut(&mut self.ws, &id, num(1).unwrap_or(1), num(2).unwrap_or(1));
            }
            Some("frame") => stage.frame = num(1),
            _ => {}
        }
        stage.status(&self.ws, &id)
    }

    /// The find bar of the script tab in front: `ScriptTab::find_word`; returns the tab's line
    /// ("" when no script's tab is in front).
    pub fn find_word(&mut self, args: &[String]) -> String {
        let Some(Tab::Script(f)) = self.in_front() else { return String::new() };
        let Some(tab) = self.scripts.get_mut(&f) else { return String::new() };
        match tab.find_word(&self.ws, args) {
            Ok(Some(crate::scriptedit::Ask::Found(path, at, query))) => {
                let n = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.scripts.entry(n.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path)).find_at(&query, at);
                self.show_tab(Tab::Script(n));
            }
            Ok(_) => {}
            Err(e) => return e,
        }
        self.script_status()
    }

    /// `script=…` of the script tab in front ("" when none is).
    pub fn script_status(&mut self) -> String {
        match self.in_front() {
            Some(Tab::Script(f)) => self.scripts.get(&f).map_or_else(String::new, |t| t.status()),
            _ => String::new(),
        }
    }

    /// The tab by its script name (`overview`, `play`, `def:item:potion`, `map:village`).
    pub fn tab_named(&self, name: &str) -> Option<Tab> {
        tab_named(&self.ws, name)
    }

    /// Where a search hit or a usage leads.
    /// What the Play tab's game asked to be shown (an *Inspect* click's place or definition, a
    /// script error's line), done at once: the script's words for them.
    pub fn play_asked(&mut self, ask: crate::play::PlayAsk) {
        use crate::play::PlayAsk;
        match ask {
            PlayAsk::Place(p) => self.go_to(&Target::Entity(p.map, p.uid)),
            PlayAsk::Open(p) => self.show_tab(Tab::Def(editor_core::mapedit::kind_ref(p.kind), p.def)),
            PlayAsk::ScriptError(e) => match self.ws.script_error_place(&e) {
                Some((path, at)) => self.go_to(&Target::Script(path, at)),
                None => self.ws.set_status(format!("That error names no place in the scripts: {}", e.lines().next().unwrap_or(""))),
            },
            _ => {}
        }
    }

    pub fn go_to(&mut self, target: &Target) {
        match target {
            Target::Map(m) | Target::MapTriggers(m) | Target::Entity(m, _) | Target::Zone(m, _) => {
                if let Target::Entity(_, uid) = target {
                    self.maps.entry(m.clone()).or_default().go_to(editor_core::workspace::Selection::Entity(*uid));
                }
                if let Target::Zone(_, uid) = target {
                    self.maps.entry(m.clone()).or_default().go_to(editor_core::workspace::Selection::Zone(*uid));
                }
                self.show_tab(Tab::Map(m.clone()));
            }
            Target::Def(k, id) => self.show_tab(Tab::Def(*k, id.clone())),
            Target::Script(path, at) => {
                let file = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.scripts.entry(file.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path.clone())).reveal(*at);
                self.show_tab(Tab::Script(file));
            }
            Target::Project => self.show_tab(Tab::Overview),
            Target::Setting(pointer) => {
                if let Some(hit) = editor_core::settingsfind::at(pointer) {
                    crate::findsetting::want(hit);
                    self.show_all |= hit.advanced;
                    match hit.kind {
                        None => self.show_tab(Tab::Settings(hit.page)),
                        // A field of a definition's form: in the one of that kind in front (or
                        // open), else the kind's first.
                        Some(kind) => {
                            let front = self.dock.find_active_focused().and_then(|(_, t)| if let Tab::Def(k, id) = t { (*k == kind).then(|| id.clone()) } else { None });
                            let open = || self.dock.iter_all_tabs().find_map(|(_, t)| if let Tab::Def(k, id) = t { (*k == kind).then(|| id.clone()) } else { None });
                            let first = || self.ws.project.db.ids_of(kind).into_iter().next();
                            match front.or_else(open).or_else(first) {
                                Some(id) => self.show_tab(Tab::Def(kind, id)),
                                None => self.show_tab(Tab::Kind(kind)),
                            }
                        }
                    }
                }
            }
        }
    }

    /// Tabs of what was renamed follow it to its new id; those of what was deleted close (an
    /// undo that brings it back doesn't open them again). A tab whose definition went another
    /// way (a file changed outside) stays and says so.
    fn follow_gone(&mut self) {
        for (kind, old, new) in std::mem::take(&mut self.ws.gone) {
            let tabs: Vec<Tab> = if kind == RefKind::Map { vec![Tab::Map(old.clone()), Tab::Graph(old.clone())] } else { vec![Tab::Def(kind, old.clone())] };
            match new {
                Some(new) => {
                    for tab in self.pinned.iter_mut().chain(self.windows.list.iter_mut().flat_map(|w| w.dock.iter_all_tabs_mut().map(|(_, t)| t))).chain(self.dock.iter_all_tabs_mut().map(|(_, t)| t)) {
                        match tab {
                            Tab::Def(k, id) if *k == kind && *id == old => *id = new.clone(),
                            Tab::Map(m) | Tab::Graph(m) if kind == RefKind::Map && *m == old => *m = new.clone(),
                            _ => {}
                        }
                    }
                    // (A map's view, its camera and selection, goes with it.)
                    if kind == RefKind::Map {
                        if let Some(view) = self.maps.remove(&old) {
                            self.maps.insert(new.clone(), view);
                        }
                    }
                }
                None => {
                    for tab in tabs {
                        while let Some(at) = self.dock.find_tab(&tab) {
                            self.dock.remove_tab(at);
                        }
                        for w in self.windows.list.iter_mut() {
                            while let Some(at) = w.dock.find_tab(&tab) {
                                w.dock.remove_tab(at);
                            }
                        }
                        self.pinned.retain(|t| *t != tab);
                    }
                }
            }
        }
    }

    /// Runs a command line and keeps its answer.
    pub fn run(&mut self, line: &str) -> Result<String, String> {
        // (In the window *Find a setting* is the search at the top of the pages, filled in: the
        // first page that has a hit.)
        if let Some(words) = line.trim().strip_prefix("settings.find").filter(|w| w.is_empty() || w.starts_with(' ')) {
            let said = self.ws.run_line(line)?;
            self.pages.find_setting.query = words.trim().to_string();
            let page = self.ws.find_setting(words).into_iter().find(|h| h.kind.is_none()).map_or(editor_core::schema::PAGES[0].0, |h| h.page);
            self.show_tab(Tab::Settings(page));
            return Ok(said);
        }
        // (In the window the clean-up is a list to tick, not a line of text.)
        if line.trim() == "assets.cleanup" {
            self.save_scripts();
            return match crate::cleanupwin::CleanupWindow::open(&mut self.ws) {
                Ok(w) => {
                    self.cleanup = Some(w);
                    Ok("Looking through the project for what nothing uses".into())
                }
                Err(e) => Err(e),
            };
        }
        // (In the window closing the project asks about what isn't saved, offers the clean-up
        // and puts the window back to the start, as *Close this project* does.)
        if line.trim() == "file.close_project" {
            if !self.ws.project_open {
                return Err("no project is open".into());
            }
            self.leave(Leaving::Close);
            return Ok(if self.leaving_asks() { "Asked first: there is something to answer".into() } else { "Closed the project".into() });
        }
        // (The Library tab, of a kind when one is named: `assets.library spell`.)
        if let Some(rest) = line.trim().strip_prefix("assets.library").filter(|r| r.is_empty() || r.starts_with(' ')) {
            let kind = match rest.trim() {
                "" => None,
                k => Some(RefKind::parse(k).filter(|k| rustpg_engine::library::KINDS.contains(k)).ok_or_else(|| format!("the library has no kind {k}"))?),
            };
            self.open_library(kind);
            return Ok(match kind {
                Some(k) => format!("The asset library's {}", plural(k.label()).to_lowercase()),
                None => "The asset library".into(),
            });
        }
        // (The editor's own settings: its page, the size of everything. What else only the
        // window does: the palette, play, the manual.)
        match line.trim() {
            "view.commands" => {
                self.open_palette(PaletteKind::Commands, "");
                return Ok("The command palette".into());
            }
            // (Without words: the *Share as a pack* window, as the Packs menu opens it.)
            "packs.share" => return self.open_share(),
            "play.title" => {
                self.play_from(PlayFrom::Title);
                return Ok(self.ws.status.0.clone());
            }
            "play.here" => {
                self.play_here();
                return Ok(self.ws.status.0.clone());
            }
            "help.topic" => {
                self.open_help();
                return Ok("The manual, at the part for what is in front".into());
            }
            "view.log" => {
                self.show_tab(Tab::Log);
                return Ok("The log".into());
            }
            "view.reset_layout" => {
                self.dock = crate::layout::reset(&self.dock, self.ws.project_open);
                self.layout.forget();
                return Ok("The panels are where they were at first".into());
            }
            "edit.preferences" => {
                self.show_tab(Tab::Prefs);
                return Ok("The editor's preferences".into());
            }
            "view.zoom_in" | "view.zoom_out" | "view.zoom_reset" => {
                self.prefs.zoom(match line.trim() {
                    "view.zoom_in" => 1,
                    "view.zoom_out" => -1,
                    _ => 0,
                });
                let said = format!("Everything is drawn at {:.0} %", self.prefs.scale * 100.0);
                self.ws.set_status(said.clone());
                return Ok(said);
            }
            _ => {}
        }
        // (Back and forward are the window's: the documents looked at.)
        if matches!(line.trim(), "view.back" | "view.forward") {
            let forward = line.trim() == "view.forward";
            return if self.go_back(forward) {
                Ok(format!("{} to {}", if forward { "Forward" } else { "Back" }, self.nav.peek(0).map_or_else(String::new, |p| p.tab.title(&self.ws))))
            } else {
                Err(format!("there is nothing to go {} to", if forward { "forward" } else { "back" }))
            };
        }
        // (In the window the events graph is a tab.)
        if line.trim() == "map.graph" {
            let Some(map) = self.ws.doc.as_ref().map(|d| d.map.name.clone()).filter(|m| !m.starts_with('@')) else { return Err("no map is open".into()) };
            self.show_tab(Tab::Graph(map.clone()));
            return Ok(format!("The events graph of {map}"));
        }
        let scripts = if line.trim() == "file.save_all" { self.save_scripts() } else { 0 };
        let made = self.ws.timeline.made;
        let r = self.ws.run_line(line);
        // (Saved: the project gets its picture for the home screen, when it has none yet.)
        if line.trim() == "file.save_all" && r.is_ok() && crate::pictures::file_for(&self.ws.project_location()).is_some_and(|f| !f.exists()) {
            self.take_picture();
        }
        // (Scripts and painted pictures are saved with everything; said when they were all there was to save.)
        let r = match r {
            Ok(m) if scripts > 0 && m.starts_with("Nothing") => Ok(format!("Saved {scripts} file{} (scripts, pictures)", if scripts == 1 { "" } else { "s" })),
            other => other,
        };
        // (A step a command made gets a toast with *Undo*; a refusal one in red.)
        self.toasts.command(&self.ws, made, &r);
        self.log.push(match &r {
            Ok(m) => format!("{line}: {}", m.lines().next().unwrap_or_default()),
            Err(e) => format!("{line}: failed: {e}"),
        });
        // What a command opened or made gets its tab.
        if r.is_ok() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["map.open", ..] | ["map.new", ..] => {
                    if let Some(m) = self.ws.doc.as_ref().map(|d| d.map.name.clone()) {
                        self.show_tab(Tab::Map(m));
                    }
                }
                ["defs.new", kind, id] | ["defs.duplicate", kind, _, id] => {
                    if let Some(t) = self.tab_named(&format!("def:{kind}:{id}")) {
                        self.show_tab(t);
                    }
                }
                _ => {}
            }
        }
        self.follow_gone();
        r
    }

    /// Changes one field of a definition as its form does: `pointer` is the field's place in the
    /// definition's data (`/name`, `/weapon/damage`, `/stages/0`), `text` its new value as data
    /// (`12`, `"a text"`, `true`). The script's way to fill in forms.
    pub fn set_field(&mut self, kind: RefKind, id: &str, pointer: &str, text: &str) -> Result<String, String> {
        let mut value = self.ws.def_value(kind, id).ok_or_else(|| format!("there is no {} \"{id}\"", kind.name()))?;
        let new: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("{text} isn't data: {e}"))?;
        match value.pointer_mut(pointer) {
            Some(place) => *place = new,
            // A field the definition leaves out while it holds its default: put into its group.
            None => {
                if !editor_core::schema::of_kind(kind).is_some_and(|n| n.at(pointer).is_some()) {
                    return Err(format!("{} definitions have no field {pointer}", kind.label()));
                }
                let (parent, field) = pointer.rsplit_once('/').ok_or_else(|| format!("{pointer} isn't a field's place (/name, /weapon/damage)"))?;
                let group = value.pointer_mut(parent).and_then(|p| p.as_object_mut()).ok_or_else(|| format!("{} \"{id}\" has no {parent} to put {field} into", kind.name()))?;
                group.insert(field.to_string(), new);
            }
        }
        let what = editor_core::schema::of_kind(kind).and_then(|n| n.label_at(pointer));
        let step = self.ws.def_step_name(kind, id, what.as_deref());
        self.ws.set_def_value(kind, id, value)?;
        self.ws.begin(&step);
        self.ws.history_frame(None);
        Ok(format!("{} {id}{pointer} = {text}", kind.name()))
    }

    /// Changes one of the game's settings as its page does: `pointer` is its place in the
    /// project's settings (`/day_minutes`, `/rules/show_checks`), `text` its new value as data.
    pub fn set_setting(&mut self, pointer: &str, text: &str) -> Result<String, String> {
        let mut value = self.ws.config_value();
        let new: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("{text} isn't data: {e}"))?;
        if editor_core::schema::project().at(pointer).is_none() {
            return Err(format!("the settings have no {pointer}"));
        }
        match value.pointer_mut(pointer) {
            Some(place) => *place = new,
            None => {
                let (parent, field) = pointer.rsplit_once('/').ok_or_else(|| format!("{pointer} isn't a setting's place (/day_minutes)"))?;
                let group = value.pointer_mut(parent).and_then(|p| p.as_object_mut()).ok_or_else(|| format!("the settings have no {parent} to put {field} into"))?;
                group.insert(field.to_string(), new);
            }
        }
        let step = editor_core::schema::project().label_at(pointer).map_or_else(|| "Game settings changed".to_string(), |l| format!("Game settings: {l}"));
        self.ws.begin(&step);
        self.ws.set_config_value(value)?;
        self.ws.history_frame(None);
        Ok(format!("settings{pointer} = {text}"))
    }

    /// Ends the game of the Play tab: its sounds and music stop with it (they are its own), its
    /// state is dropped. The Play tab opened again starts it anew.
    pub fn stop_play(&mut self) {
        let was = self.play.take().is_some();
        self.play_error = None;
        self.try_next = None;
        if was {
            self.ws.set_status("The game was stopped: its Play tab was closed");
        }
    }

    /// Starts the game in the Play tab (everything is saved first: the game reads the
    /// project's files).
    pub fn play_from(&mut self, from: PlayFrom) {
        if !self.ws.project_open {
            return;
        }
        self.pages.tour.played();
        if matches!(&from, PlayFrom::Tile(map, ..) if editor_core::structdoc::is_scratch(map)) {
            self.ws.set_status("A structure is no map to play on: place it on a map and play from there");
            return;
        }
        self.save_scripts();
        if self.ws.is_dirty() {
            // (Not saved: the game would be played without the changes. The creator reads why instead.)
            if let Err(e) = self.ws.save_all() {
                self.toasts.command(&self.ws, self.ws.timeline.made, &Err(e));
                return;
            }
        }
        let ts = self.ws.ts();
        // (In the language picked on the Languages page, when one is.)
        let base = rustpg_engine::runtime::StartOptions { dev: true, lang: self.play_lang.clone(), ..Default::default() };
        self.start = match from {
            PlayFrom::Again => self.start.clone(),
            PlayFrom::Title => rustpg_engine::runtime::StartOptions { title: true, ..base },
            PlayFrom::Start => base,
            PlayFrom::Cutscene(id, at) => rustpg_engine::runtime::StartOptions { map: self.ws.cutscene_map(&id), cutscene: Some(id), cutscene_at: at, ..base },
            PlayFrom::Tile(map, (x, y), setup) => {
                let mut start = rustpg_engine::runtime::StartOptions { map: Some(map.clone()), pos: Some(gfx::math::vec2((x as f32 + 0.5) * ts, (y as f32 + 0.5) * ts)), ..base };
                if setup {
                    match self.ws.write_test_save(&map, (x, y)) {
                        Ok((file, problems)) => {
                            start.load = Some(file);
                            if !problems.is_empty() {
                                self.log.push(format!("The test setup has problems: {}", problems.join(", ")));
                            }
                        }
                        Err(e) => {
                            self.ws.set_status(format!("Could not write the test save: {e}"));
                            return;
                        }
                    }
                }
                start
            }
        };
        self.play = None;
        self.play_error = None;
        self.show_tab(Tab::Play);
        let where_ = match (&self.start.map, self.start.title) {
            (Some(m), _) if self.start.cutscene.is_some() => format!("the cut-scene {} on {m} from {:.1} s", self.start.cutscene.as_deref().unwrap_or_default(), self.start.cutscene_at),
            (Some(m), _) if self.start.load.is_some() => format!("on {m} with the test setup ({})", self.ws.test_setup().summary()),
            (Some(m), _) => format!("on {m}"),
            (None, true) => "from the title screen".into(),
            (None, false) => "on the start map".into(),
        };
        self.ws.set_status(format!("Playing {where_}"));
    }

    /// On the map in front (the one worked on, its tab shown), where its view looks (the tile in
    /// the middle); without a map's tab in front, on the start map, as *On the start map* does.
    pub fn play_here(&mut self) {
        let ts = self.ws.ts();
        let front = self.in_front();
        let shown = |t: &Tab| matches!(t, Tab::Map(m) if self.ws.doc.as_ref().is_some_and(|d| d.map.name == *m) && !m.starts_with('@'));
        let in_front = front.as_ref().is_some_and(shown) || self.dock.iter_leaves().chain(self.windows.list.iter().flat_map(|w| w.dock.iter_leaves())).any(|(_, leaf)| leaf.tabs().get(leaf.active.0).is_some_and(shown));
        let Some((view, name)) = self.map_view().filter(|_| in_front) else {
            return self.play_from(PlayFrom::Start);
        };
        let c = view.center();
        self.play_from(PlayFrom::Tile(name, ((c.x / ts).floor() as i32, (c.y / ts).floor() as i32), false));
    }

    /// The game in its own window (the real runner beside this program), started as the Play
    /// tab's was.
    pub fn play_window(&mut self) {
        if !self.ws.project_open {
            return;
        }
        self.save_scripts();
        if self.ws.is_dirty() {
            // (Not saved: the game would be played without the changes. The creator reads why instead.)
            if let Err(e) = self.ws.save_all() {
                self.toasts.command(&self.ws, self.ws.timeline.made, &Err(e));
                return;
            }
        }
        let runner = rustpg_engine::release::Platform::host().game_runner();
        let Some(exe) = std::env::current_exe().ok().map(|e| e.with_file_name(runner)).filter(|e| e.is_file()) else {
            self.ws.set_status(format!("{runner} (the game) was not found next to the editor; from source run `cargo build -p rustpg-game`"));
            return;
        };
        // (A runner of another engine might not read what this editor wrote.)
        if let Err(e) = editor_core::export::runner_check(&exe) {
            self.ws.set_status(e);
            return;
        }
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(self.ws.project.root.canonicalize().unwrap_or_else(|_| self.ws.project.root.clone())).arg("--dev");
        if !self.start.title {
            cmd.arg("--no-title");
        }
        if let Some(file) = &self.start.load {
            cmd.arg("--load").arg(file);
        }
        if let Some(m) = &self.start.map {
            cmd.args(["--map", m]);
            if let Some(s) = &self.start.spawn {
                cmd.args(["--spawn", s]);
            }
            if let Some(p) = self.start.pos {
                cmd.args(["--pos", &format!("{},{}", p.x, p.y)]);
            }
        }
        match cmd.spawn() {
            Ok(_) => {
                // (What happens there isn't seen: a tour's step waiting for it says so.)
                self.ws.seen.started_outside();
                self.pages.tour.played();
                self.ws.set_status("The game runs in its own window")
            }
            Err(e) => self.ws.set_status(format!("The game could not be started: {e}")),
        }
    }

    /// The view of the map being worked on, with the map's name.
    pub fn map_view(&mut self) -> Option<(&mut crate::mapview::MapView, String)> {
        let name = self.ws.doc.as_ref()?.map.name.clone();
        Some((self.maps.entry(name.clone()).or_default(), name))
    }

    /// Something done with the selection of the map being worked on (`delete`, `duplicate`,
    /// `turn`), as its keys and buttons do it.
    pub fn map_act(&mut self, what: &str) {
        let Some(name) = self.ws.doc.as_ref().map(|d| d.map.name.clone()) else { return };
        let view = self.maps.entry(name.clone()).or_default();
        let mut parts = crate::mapview::Parts { ws: &mut self.ws, rs: None, lists: &self.lists, thumbs: &mut self.thumbs, show_all: self.show_all, link: &mut self.link, scrub: None, library: None, encounter: None, asks: Vec::new() };
        view.act(&mut parts, &name, what);
        // (What the script's word asks of the window: an event to try.)
        for ask in parts.asks {
            if let crate::mapview::Ask::Try(tile, on, whose, at, what) = ask {
                use editor_core::workspace::Selection;
                use rustpg_engine::runtime::EventOwner;
                let owner = match whose {
                    Selection::Entity(uid) => EventOwner::Entity(uid),
                    Selection::Zone(uid) => EventOwner::Zone(uid),
                    _ => EventOwner::Map,
                };
                self.try_next = Some(crate::play::Tried { on, owner, at, what, stand_in: None });
                self.play_from(PlayFrom::Tile(name.clone(), tile, true));
            }
        }
    }

    /// The World view's line for `status`.
    pub fn world_status(&self) -> String {
        self.world.status()
    }

    /// The map view's line for `status` (empty without an open map).
    pub fn map_status(&self) -> String {
        self.ws.doc.as_ref().and_then(|d| self.maps.get(&d.map.name).map(|v| v.status(&self.ws, &d.map.name))).unwrap_or_default()
    }

    pub fn status(&mut self) -> String {
        let tabs: Vec<String> = self.dock.iter_all_tabs().map(|(_, t)| t.name()).collect();
        let focus = self.in_front().map(|t| t.name()).unwrap_or_else(|| "-".into());
        let windows = if self.windows.list.is_empty() && self.pinned.is_empty() { String::new() } else { format!(" windows={} pinned=[{}]", self.windows.status(), self.pinned.iter().map(Tab::name).collect::<Vec<_>>().join(",")) };
        let notices = if self.ws.notices.is_empty() { String::new() } else { format!(" notices={}", self.ws.notices.len()) };
        let jobs = self.jobs();
        let jobs = if jobs.is_empty() { String::new() } else { format!(" jobs=[{}]", jobs.iter().map(|(j, _)| j.replace(' ', "_")).collect::<Vec<_>>().join(",")) };
        format!(
            "project={} tabs=[{}] focus={focus} map={} history={} problems={} dirty={} palette={} nav={}{windows}{notices}{jobs}",
            if self.ws.project_open { self.ws.project.config.name.replace(' ', "_") } else { "-".into() },
            tabs.join(","),
            self.ws.doc.as_ref().map_or("-".into(), |d| d.map.name.clone()),
            self.ws.timeline.status(),
            self.ws.problems.status(),
            self.unsaved(),
            match self.palette.open {
                Some(PaletteKind::Commands) => format!("commands:{}", self.palette.text),
                Some(PaletteKind::Search) => format!("search:{}", self.palette.text),
                None => "closed".into(),
            },
            self.nav.status()
        )
    }

    /// What runs beside the window, as the status bar says it, with the tab it is seen in: an
    /// export, a pack looked at or installed, art being generated, the project file written.
    pub fn jobs(&self) -> Vec<(String, Option<Tab>)> {
        let mut jobs = Vec::new();
        if let Some(line) = self.pages.publish.job_line() {
            jobs.push((line, Some(Tab::Publish)));
        }
        if let Some(line) = self.pages.library.packs.job_line() {
            jobs.push((line, Some(Tab::Library)));
        }
        let art = self.ws.art.jobs.iter().filter(|j| j.lock().is_ok_and(|j| matches!(j.stage, editor_core::art::Stage::Drawing | editor_core::art::Stage::Converting))).count();
        if art > 0 {
            jobs.push((format!("Generating art: {}", editor_core::words::count_of(art, "job")), Some(Tab::Art)));
        }
        if self.ws.project_file.as_ref().is_some_and(|pf| pf.busy()) {
            jobs.push(("Writing the project file".to_string(), None));
        }
        jobs
    }

    fn lists(&mut self) {
        if !self.ws.stale && !self.lists.is_empty() {
            return;
        }
        self.lists = GROUPS.iter().flat_map(|(_, kinds)| kinds.iter()).filter(|k| **k != RefKind::Map).map(|k| (*k, editor_core::defs::list(&self.ws.project.db, *k))).collect();
        // (What was unused may be used now.)
        if self.marks.unused.is_some() {
            self.find_unused();
        }
        self.cats = self.lists.iter().map(|(k, _)| (*k, editor_core::defs::categories(&self.ws.project.db, *k).into_iter().map(|(id, rank, label)| (id, (rank, label))).collect())).filter(|(_, c): &(RefKind, std::collections::HashMap<String, (u32, String)>)| !c.is_empty()).collect();
        self.ws.stale = false;
    }

    /// What a form asked besides its asks: a problem's fix at its field, a picker's asset of the
    /// library (brought in now, in the same step as the field that names it).
    pub fn form_extra(&mut self, x: crate::form::Extra) {
        use crate::form::Extra;
        let (r, open) = match x {
            Extra::Create(kind, id) => (self.ws.create_missing(kind, &id), Some((kind, id))),
            Extra::FromLibrary(kind, id) => (self.ws.add_missing_from_library(kind, &id), None),
            Extra::Bring(kind, id) => {
                self.ws.lib.ensure_loaded();
                let r = if self.ws.project.db.has(kind, &id) {
                    Ok(format!("{} \"{id}\" is in the project already", kind.label()))
                } else {
                    self.ws.library_to_project(&[(kind, id.clone())]).map_err(|e| format!("{e:#}"))
                };
                self.ws.refresh_refs();
                (r, None)
            }
        };
        match r {
            Ok(said) => {
                crate::toasts::say(&said);
                self.ws.set_status(said);
                if let Some((kind, id)) = open {
                    self.show_tab(Tab::Def(kind, id));
                }
            }
            Err(e) => {
                crate::toasts::refuse(format!("Not done: {e}"));
                self.ws.set_status(format!("Not done: {e}"));
            }
        }
    }

    /// Looks for the definitions nothing uses (`engine::unused`).
    fn find_unused(&mut self) {
        match rustpg_engine::unused::find_in(&self.ws.project) {
            Ok(u) => {
                let mut unused: std::collections::HashSet<(RefKind, String)> = u.deletable().defs.into_iter().map(|d| (d.kind, d.id)).collect();
                // (Items, props and characters: what no map places and nothing names.)
                unused.extend(self.ws.unused_placeables());
                self.marks.unused = Some(unused);
            }
            Err(e) => {
                self.marks.unused = None;
                self.ws.set_status(format!("Looking for unused assets failed: {e:#}"));
            }
        }
    }

    /// One frame of the window.
    pub fn ui(&mut self, ui: &mut egui::Ui, rs: Option<&eframe::egui_wgpu::RenderState>, fps: f32) {
        let ctx = ui.ctx().clone();
        // The theme and the size of everything, as the Preferences have them.
        self.prefs.apply(&ctx);
        // An export done on its thread, whether its page is in view or not.
        self.pages.publish.poll(&mut self.ws);
        // A file dropped on the window: *New…* with it (a 3D model or a picture as a prop, a sound).
        if self.ws.project_open {
            let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
            if let Some(file) = dropped.first() {
                self.dropped(file);
            }
        }
        self.follow_gone();
        // (What the creator looks at, for the agents' `editor_state`: the tab in front.)
        if let Some(tab) = self.in_front() {
            self.ws.looking_at = format!("the {} tab ({})", tab.title(&self.ws), tab.name());
        }
        // A sound stops when its tab is closed.
        let closed: Vec<String> = self.pages.sounds.keys().filter(|id| !self.has_tab(&Tab::Def(RefKind::Sound, (*id).clone()))).cloned().collect();
        for id in closed {
            if let Some(mut s) = self.pages.sounds.remove(&id) {
                s.stop();
            }
        }
        // The game stops with its last Play tab (closed by its cross, or gone with its window or
        // a layout without it): no music from a game nobody sees. (Behind another tab, or in
        // another window, it plays on.)
        if (self.play.is_some() || self.play_error.is_some()) && !self.has_tab(&Tab::Play) {
            self.stop_play();
        }
        // A structure is open as a map for as long as its tab is.
        let gone: Vec<String> = self.ws.struct_docs.keys().filter(|id| !self.has_tab(&Tab::Def(RefKind::Structure, (*id).clone()))).cloned().collect();
        for id in gone {
            self.ws.close_structure(&id);
            self.maps.remove(&editor_core::structdoc::doc_name(&id));
        }
        crate::pick::frame();
        // (A file picked for a form's field is copied into the project that is open.)
        crate::form::set_root(&ctx, self.ws.project_open.then(|| self.ws.project.root.clone()));
        self.ws.art_tick();
        // (Both look once a second or less: what another program changed in the project's
        // files, and whether the project's file is to be written again.)
        self.ws.watch_project();
        // The editor wrote a script (a hook's new function, a rename, a plugin): its open tab,
        // in view or not, takes the new text, or asks when it has changes of its own.
        if self.ws.scripts_rev != self.scripts_seen {
            self.scripts_seen = self.ws.scripts_rev;
            let now = ctx.input(|i| i.time);
            for tab in self.scripts.values_mut() {
                tab.reconcile(now);
            }
        }
        self.ws.project_file_tick();
        // (A drag that asked for it last frame counts as typing on in one field: one step.)
        let held = ctx.data_mut(|d| d.remove_temp::<u64>(held_step_id()));
        self.ws.history_frame(held.or(ctx.memory(|m| m.focused()).map(|id| id.value())));
        // (What the buttons that change much said, with the step the history just noted.)
        self.toasts.frame(&self.ws);
        self.lists();
        self.shortcuts(&ctx);
        if let Some(rs) = rs {
            self.thumbs.begin_frame(&self.ws, rs);
        }
        // What the last project check found, by definition (errors first).
        self.marks.problems.clear();
        for p in &self.ws.problems.list {
            if let Target::Def(kind, id) = &p.target {
                let entry = self.marks.problems.entry((*kind, id.clone())).or_default();
                let error = p.severity == editor_core::problems::Severity::Error;
                entry.insert(if error { 0 } else { entry.len() }, (error, editor_core::files::said_text(&p.text)));
            }
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menus(ui));
        });
        // Files another program changed while the editor has unsaved changes of its own there.
        if !self.ws.watch.changed.is_empty() {
            let mut answer = None;
            egui::Panel::top("changed on disk").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let what: Vec<String> = self.ws.watch.changed.iter().map(|f| match f.as_str() {
                        "defs/" => "the definitions".to_string(),
                        "project.ron" => "the game's settings".to_string(),
                        f => f.strip_prefix("maps/").map(|m| format!("the map {}", m.trim_end_matches(".map"))).unwrap_or_else(|| f.to_string()),
                    }).collect();
                    ui.colored_label(ui.visuals().warn_fg_color, format!("Another program changed {} on disk while you have changes there that aren't saved.", what.join(", ")));
                    if ui.button("Take the files' version").on_hover_text("Reads them again: your unsaved changes there are dropped").clicked() {
                        answer = Some(true);
                    }
                    if ui.button("Keep mine").on_hover_text("Stays as it is here: saving writes it over the files").clicked() {
                        answer = Some(false);
                    }
                });
            });
            if let Some(reload) = answer {
                self.ws.watch_answer(reload);
            }
        }
        // What a load left out (entries of a definitions file, objects of a map that can't be
        // read): saving that file again drops them, so it stays said until it is dismissed.
        if !self.ws.notices.is_empty() {
            let mut gone = None;
            egui::Panel::top("load notices").show(ui, |ui| {
                for (k, n) in self.ws.notices.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("Dismiss").on_hover_text("Hides this note (the file and its backup stay as they are)").clicked() {
                            gone = Some(k);
                        }
                        ui.add(egui::Label::new(egui::RichText::new(format!("Not all of it could be read: {n}")).color(ui.visuals().warn_fg_color)).wrap());
                    });
                }
            });
            if let Some(k) = gone {
                self.ws.notices.remove(k);
            }
        }
        let mut check_now = false;
        egui::Panel::bottom("status").show(ui, |ui| {
            // The right-hand part first: the message has what is left of the line, cut short
            // where it would run into it (the whole message on hover).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{fps:.0} fps"));
                // What runs beside the window: a click shows it.
                for (line, tab) in self.jobs() {
                    ui.separator();
                    let r = ui.add(egui::Label::new(egui::RichText::new(line).color(ui.visuals().warn_fg_color)).sense(egui::Sense::click()));
                    if let Some(tab) = tab {
                        if r.on_hover_text("Runs beside the editor: click to see it").clicked() {
                            self.show_tab(tab);
                        }
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                }
                // (Without a project there is nothing to count or to save.)
                if self.ws.project_open {
                    ui.separator();
                    let (e, w) = self.ws.problems.counts();
                    let counts = format!("{}, {}", count_of(e, "error"), count_of(w, "warning"));
                    // (Before the first check there is nothing to count: a click checks.)
                    if !self.ws.problems.built {
                        if ui.button("not checked").on_hover_text("The project hasn't been checked yet: click to check it (what players would run into)").clicked() {
                            check_now = true;
                        }
                    } else if self.ws.problems.stale {
                        ui.weak(counts).on_hover_text("What the last check found: the project changed since (Problems, Check again)");
                    } else {
                        ui.label(counts);
                    }
                    ui.separator();
                    let r = ui.label(if self.unsaved() { "unsaved changes" } else { "saved" });
                    crate::tourpanel::mark(ui, "status:saved", r.rect);
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    // A message that offers a deed ends in its button (scenery just placed:
                    // "… as scenery. Make interactive").
                    match self.ws.status_offer().map(|_| self.ws.status.0.rsplit_once(". ")) {
                        Some(Some((said, deed))) => {
                            let (said, deed) = (format!("{said}."), deed.to_string());
                            ui.scope(|ui| {
                                ui.set_max_width((ui.available_width() - 140.0).max(40.0));
                                ui.add(egui::Label::new(editor_core::files::said_text(&said)).truncate());
                            });
                            if ui.small_button(deed).on_hover_text("Gives it a number and a name to give, events, what it says, states").clicked() {
                                match self.ws.take_offer() {
                                    Ok((map, uid)) => self.go_to(&editor_core::search::Target::Entity(map, uid)),
                                    Err(e) => self.ws.set_status(e),
                                }
                            }
                        }
                        _ => {
                            ui.add(egui::Label::new(editor_core::files::said_text(&self.ws.status.0)).truncate());
                        }
                    }
                });
            });
        });

        if check_now {
            let _ = self.run("check.problems");
        }
        // A project just opened is checked by itself, a few frames after its first picture.
        if self.checks_itself && self.ws.project_open && !self.ws.problems.built {
            if self.check_in > 0 {
                self.check_in -= 1;
            } else {
                self.ws.refresh_problems();
            }
        }
        let mut asks = Vec::new();
        // (The browser marks the definition in front.)
        let front = self.in_front().and_then(|t| if let Tab::Def(k, id) = t { Some((k, id)) } else { None });
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("browser front"), front));
        // (A group of tabs one of which can't be closed, the Project browser's, shows no cross that does nothing.)
        let mut style = egui_dock::Style::from_egui(ui.style());
        style.buttons.close_all_tabs_disabled_color = egui::Color32::TRANSPARENT;
        // (Each group's size before the frame: a tab torn off is as large as its group was.)
        let sizes: Vec<(Tab, egui::Vec2)> = self.dock.iter_leaves().flat_map(|(_, l)| l.tabs().iter().map(|t| (t.clone(), l.rect.size())).collect::<Vec<_>>()).collect();
        // (The tab dragged in the frame before, and the window it was in.)
        let dragged: Option<(Tab, Option<u64>)> = ctx.data_mut(|d| d.remove_temp(dragged_tab_id())).flatten();
        let main_inner = ctx.input(|i| i.viewport().inner_rect);
        self.main_at = main_inner;
        let mut dropped: Option<(Tab, Option<u64>, egui::Pos2)> = None;
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        let mut windows = std::mem::take(&mut self.windows);
        crate::windows::pinned_left(&mut dock, &self.pinned);
        set_menu_words(&mut dock);
        {
            // Where the document in front is: group, kind, name, each a link.
            egui::Panel::top("breadcrumbs").show(ui, |ui| {
                if let Some(t) = dock.find_active_focused().map(|(_, t)| t.clone()) {
                    crumbs(ui, &self.ws, &t, &mut asks);
                }
            });
            let mut viewer = self.viewer(rs, &mut asks, None);
            DockArea::new(&mut dock).style(style.clone()).show_inside(ui, &mut viewer);
            // (A line of talk being written, in the game's own dialog box where the sheet asked.)
            crate::dialogpreview::paint(&ctx, rs, &self.ws, self.play.is_some());
        }
        // A tab let go outside the main window: where it was let go (another window, or a new one).
        if let (Some((tab, None)), Some(at)) = (&dragged, released_outside(&ctx)) {
            dropped = Some((tab.clone(), None, at));
        }
        // An asset let go outside the window it was dragged in: for the window under the pointer.
        let mut carried = released_outside(&ctx).and_then(|at| crate::dragref::payload_now(&ctx).map(|p| (at, p)));
        // An asset dragged here with the pointer outside this window: the window under the pointer
        // shows what lies there as hovered (the system gives the pointer's moves to this window
        // alone). (One dragged in a torn-off window: below, seen with the next frame.)
        let mut over_from = dragged_outside(&ctx).map(|at| (egui::ViewportId::ROOT, at));
        if let Some((from, at)) = over_from {
            if let Some((viewport, local)) = window_at(&windows, main_inner, at, from) {
                crate::dragref::over(&ctx, viewport, local);
            }
        }
        // A tab dropped where no group takes it, or *Move to a new window*: a window of its own,
        // where it was let go.
        let screen = |ctx: &egui::Context, p: egui::Pos2| ctx.input(|i| i.viewport().inner_rect.map(|r| r.min + p.to_vec2()));
        let pointer = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| screen(&ctx, p));
        let made = windows.take_floating(&mut dock, pointer, |t| sizes.iter().find(|(s, _)| s == t).map(|(_, s)| *s).filter(|s| s.x.is_finite() && s.x > 50.0));
        if let Some(id) = made.last() {
            windows.front = Some(*id);
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            windows.front = None;
        }
        // The windows torn off: each a window of the system with its own dock.
        let raise = windows.raise.take();
        let mut more = Vec::new();
        let mut front_here = None;
        for w in windows.list.iter_mut() {
            crate::windows::pinned_left(&mut w.dock, &self.pinned);
            set_menu_words(&mut w.dock);
            let title = w.front().map_or_else(|| "Window".to_string(), |t| t.title(&self.ws));
            let (vid, builder) = (w.viewport(), w.builder(&title));
            if raise == Some(w.id) {
                ctx.send_viewport_cmd_to(vid, egui::ViewportCommand::Focus);
            }
            ctx.show_viewport_immediate(vid, builder, |ui, _class| {
                let wctx = ui.ctx().clone();
                w.note(&wctx);
                // (Worked in: its tab in front is the one commands and script words take.)
                if wctx.input(|i| i.pointer.any_pressed()) {
                    front_here = Some(w.id);
                }
                // (The window's shortcuts are the main window's.)
                if let Some(id) = self.pressed(&wctx) {
                    front_here = Some(w.id);
                    asks.push(Ask::Invoke(id));
                }
                egui::Panel::top("breadcrumbs").show(ui, |ui| {
                    if let Some(t) = w.front() {
                        crumbs(ui, &self.ws, &t, &mut asks);
                    }
                });
                let fill = ui.visuals().panel_fill;
                egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(fill)).show(ui, |ui| {
                    let mut viewer = self.viewer(rs, &mut asks, Some(w.id));
                    DockArea::new(&mut w.dock).id(egui::Id::unique(("torn off dock", w.id))).style(style.clone()).show_inside(ui, &mut viewer);
                });
                crate::dialogpreview::paint(&wctx, rs, &self.ws, self.play.is_some());
                if let (Some((tab, Some(from))), Some(at)) = (&dragged, released_outside(&wctx)) {
                    if *from == w.id {
                        dropped = Some((tab.clone(), Some(w.id), at));
                    }
                }
                if let Some(c) = released_outside(&wctx).and_then(|at| crate::dragref::payload_now(&wctx).map(|p| (at, p))) {
                    carried = Some(c);
                }
                if let Some(at) = dragged_outside(&wctx) {
                    over_from = Some((w.viewport(), at));
                }
            });
            // (A tab dragged out of this window: another window.)
            let pointer = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| w.inner.map(|o| o + p.to_vec2()));
            more.push((std::mem::replace(&mut w.dock, DockState::new(Vec::new())), pointer, w.id));
        }
        for (mut d, pointer, id) in more {
            let made = windows.take_floating(&mut d, pointer, |_| None);
            if let Some(w) = windows.by_id(id) {
                w.dock = d;
            }
            if let Some(m) = made.last() {
                windows.front = Some(*m);
            }
        }
        if let Some(id) = front_here {
            windows.front = Some(id);
        }
        // The asset let go over another window: taken there with its next frame.
        if let Some((at, payload)) = carried {
            crate::dragref::over_gone(&ctx);
            if let Some((viewport, local)) = window_at(&windows, main_inner, at, egui::ViewportId::from_hash_of("none")) {
                crate::dragref::carry(&ctx, viewport, local, payload);
                ctx.request_repaint_of(viewport);
            }
        } else {
            match over_from.and_then(|(from, at)| window_at(&windows, main_inner, at, from)) {
                // (Drawn again while it is there: the pointer's moves repaint only the window they go to.)
                Some((viewport, local)) => {
                    crate::dragref::over(&ctx, viewport, local);
                    ctx.request_repaint();
                    ctx.request_repaint_of(viewport);
                }
                None => crate::dragref::over_gone(&ctx),
            }
        }
        // A window closed: its tabs go back into the main window.
        for tab in windows.closed().into_iter().flatten() {
            crate::windows::put_back(&mut dock, tab);
        }
        self.dock = dock;
        self.windows = windows;
        if let Some((tab, from, at)) = dropped {
            self.dropped_tab(&tab, from, at, main_inner);
        }
        for ask in asks {
            match ask {
                Ask::Open(tab) => self.show_tab(tab),
                Ask::GoTo(target) => self.go_to(&target),
                Ask::TestSetup => self.setup = Some(crate::setupwin::SetupWindow::open(&self.ws)),
                Ask::Run(line) => {
                    let _ = self.run(&line);
                }
                Ask::Palette(text) => self.open_palette(PaletteKind::Commands, &text),
                Ask::New(kind) => self.new_asset = Some(crate::gallery::NewAsset::of(kind)),
                Ask::Art(kind, id) => {
                    self.pages.art.set_for(kind, &id, &self.ws);
                    self.show_tab(Tab::Art);
                }
                Ask::Share(assets) => self.share = Some(crate::packspage::ShareWindow::of(&self.ws, assets)),
                Ask::Help(file) => {
                    let (chapter, anchor) = editor_core::manual::topic(file, &[]);
                    self.help.open(chapter, &anchor);
                    self.show_tab(Tab::Help);
                }
                Ask::News => self.open_news(),
                Ask::NewsSeen => self.news_seen(),
                Ask::PlayIn(code, now) => self.play_in(code, now),
                Ask::FindUnused => self.find_unused(),
                Ask::Library(kind) => self.open_library(kind),
                Ask::Play(from) => self.play_from(from),
                Ask::PlayWindow => self.play_window(),
                Ask::Above(tab, beside) => self.show_above(tab, &beside),
                // (The window may be another project's then: what else was asked was the old one's.)
                Ask::OpenProject(path) => {
                    self.leave(Leaving::Open(path));
                    break;
                }
                Ask::NewProject(path, game) => {
                    self.leave(Leaving::New(path, game));
                    break;
                }
                Ask::CloseProject => {
                    self.leave(Leaving::Close);
                    break;
                }
                Ask::Try(map, tile, what) => {
                    // (With the test setup: a game in progress, so the map's intro doesn't play first.)
                    self.try_next = Some(*what);
                    self.play_from(PlayFrom::Tile(map, tile, true));
                }
                Ask::Delete(kind, id) => self.ask_delete(kind, &id),
                Ask::Rename(kind, id) => self.ask_rename(kind, &id),
                Ask::Invoke(id) => self.invoke(Some(&ctx), id),
                Ask::Pin(tab, on) => self.pin(&tab, on),
                Ask::CloseOthers(tab) => {
                    self.close_others(&tab);
                }
                Ask::Back(tab) => self.bring_back(Some(&tab), None),
                Ask::Reveal(kind, id) => {
                    self.show_tab(Tab::Browser);
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("browser reveal"), Some((kind, id))));
                }
            }
        }
        // What forms asked besides (a problem's fix at its field, a picker's asset of the library).
        for x in crate::form::take_extra() {
            self.form_extra(x);
        }
        // (The document in front is a place to go back to.)
        self.note_place();
        // (Where the panels are, kept when they were moved or resized.)
        let (now, dragging) = ctx.input(|i| (i.time, i.pointer.any_down()));
        let key = self.ws.project_open.then(|| self.ws.project_location().display().to_string());
        let mut layout = std::mem::take(&mut self.layout);
        layout.tick(now, dragging, key, || self.layout_text());
        self.layout = layout;
        self.gallery_ui(&ctx, rs);
        // A tour that is followed: its steps, and a frame around the control to use.
        match self.pages.tour.show(&ctx, &self.ws) {
            Some(crate::tourpanel::Want::Help(file, words)) => {
                let (chapter, anchor) = editor_core::manual::topic(file, words);
                self.help.open(chapter, &anchor);
                self.show_tab(Tab::Help);
            }
            // (The tab the step at hand is done in.)
            Some(crate::tourpanel::Want::Show(name)) => {
                if let Some(tab) = self.tab_named(&name) {
                    self.show_tab(tab);
                }
            }
            None => {}
        }
        self.cleanup_ui(&ctx);
        // *Test setup…*
        if let Some(mut w) = self.setup.take() {
            let mut asks = Vec::new();
            if w.show(&ctx, &mut self.ws, &self.lists, &mut asks) {
                self.setup = Some(w);
            }
            for ask in asks {
                match ask {
                    crate::form::Ask::Open(RefKind::Map, map) => self.show_tab(Tab::Map(map)),
                    crate::form::Ask::Open(k, i) => self.show_tab(Tab::Def(k, i)),
                    crate::form::Ask::New(k) => self.new_asset = Some(crate::gallery::NewAsset::of(Some(k))),
                }
            }
        }
        // Leaving the project with changes that aren't saved: asked first.
        self.leaving_ui(&ctx);
        self.def_ask_ui(&ctx);
        // The *Share…* window, and *Send to library* asking first.
        if let Some(mut w) = self.share.take() {
            if w.show(&ctx, &mut self.ws) {
                self.share = Some(w);
            }
        }
        self.pages.library.send_ui(&ctx, &mut self.ws);
        // The editor has a newer starter library than the asset library: said once, a line.
        self.ws.lib.check_news();
        if let Some(line) = self.ws.lib.news.take() {
            crate::toasts::say(line.clone());
            self.ws.set_status(line);
        }
        self.palette_ui(&ctx);
        if let Some(crate::toasts::Want::Undo) = self.toasts.show(&ctx, &self.ws) {
            let _ = self.run("edit.undo");
        }
    }

    /// What draws the tabs, over the window's parts (the dock and the windows are taken out
    /// meanwhile). `window`: the window torn off it draws in (`None`: the main window).
    fn viewer<'a>(&'a mut self, rs: Option<&'a eframe::egui_wgpu::RenderState>, asks: &'a mut Vec<Ask>, window: Option<u64>) -> Viewer<'a> {
        // (A field a line, as in `Shell::around`.)
        Viewer {
            ws: &mut self.ws,
            play: &mut self.play,
            play_error: &mut self.play_error,
            start: &self.start,
            lists: &self.lists,
            cats: &self.cats,
            filter: &mut self.browser_filter,
            forms: &mut self.forms,
            show_all: &mut self.show_all,
            thumbs: &mut self.thumbs,
            marks: &self.marks,
            maps: &mut self.maps,
            world: &mut self.world,
            graphs: &mut self.graphs,
            link: &mut self.link,
            scripts: &mut self.scripts,
            pages: &mut self.pages,
            help: &mut self.help,
            agents: &mut self.agents,
            prefs: &mut self.prefs,
            play_lang: &self.play_lang,
            news: &mut self.news,
            home: &mut self.home,
            scrub: &mut self.scrub,
            try_next: &mut self.try_next,
            rs,
            asks,
            pinned: &self.pinned,
            window,
            recent: self.layout.recent(),
            log: &self.log,
        }
    }

    /// `toasts`: the toasts that show, a line each (`TEXT (undo)`, `TEXT (refused)`); `toasts
    /// undo` presses the newest's *Undo*.
    pub fn toasts_word(&mut self, args: &[String]) -> Vec<String> {
        self.toasts.frame(&self.ws);
        if args.first().is_some_and(|a| a == "undo") {
            if !self.toasts.undo_newest(&self.ws) {
                return vec!["the newest toast has no Undo".into()];
            }
            let r = self.run("edit.undo");
            return vec![r.unwrap_or_else(|e| format!("failed: {e}"))];
        }
        let list = self.toasts.status(&self.ws);
        if list.is_empty() {
            vec!["none".into()]
        } else {
            list
        }
    }

    /// The window's shortcuts: every command's through the one lookup (`keys::Keymap`, as the
    /// Preferences have them), the mouse's side buttons, Escape for the palette.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        // (A shortcut being given on the Preferences page: the keys are its.)
        if self.prefs.sheet.capturing() {
            return;
        }
        if self.palette.open.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.palette.open = None;
        }
        // A field's menu asks for its help (F1 itself is a command's shortcut).
        if let Some((label, help)) = crate::form::asked_field(ctx) {
            self.open_field_help(&label, &help);
        }
        // Back and forward with the mouse's side buttons, anywhere.
        let (back, forward) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Extra1), i.pointer.button_pressed(egui::PointerButton::Extra2)));
        if back || forward {
            self.go_back(forward);
        }
        if let Some(id) = self.pressed(ctx) {
            self.invoke(Some(ctx), id);
        }
    }

    /// The command whose shortcut was pressed in the window `ctx` is drawing now. While typing
    /// only shortcuts with Ctrl and the function keys count (Alt+Left moves the cursor there);
    /// Ctrl+Z and Ctrl+Y are the text field's own, and the picture's being painted while the
    /// pointer is on it.
    fn pressed(&self, ctx: &egui::Context) -> Option<&'static str> {
        if self.prefs.sheet.capturing() {
            return None;
        }
        let (typing, painting) = (ctx.text_edit_focused(), crate::pixeledit::has_pointer(ctx));
        self.prefs.sheet.keys.pressed(ctx, |id, sc| match id {
            "edit.undo" | "edit.redo" => !typing && !painting,
            _ => !typing || sc.modifiers.command || crate::keys::is_function_key(sc.logical_key),
        })
    }

    /// Does a command as its menu entry or shortcut does: what opens something opens it, a
    /// command that takes words is typed into the palette, the rest runs (`Shell::run`).
    pub fn invoke(&mut self, ctx: Option<&egui::Context>, id: &str) {
        match id {
            "find.search" => self.open_palette(PaletteKind::Search, ""),
            "view.commands" => self.open_palette(PaletteKind::Commands, ""),
            // (A window to tick assets in, not a line to type.)
            "packs.share" => {
                if let Err(e) = self.open_share() {
                    self.ws.set_status(e);
                }
            }
            "defs.new" => {
                if self.ws.project_open {
                    self.new_asset = Some(crate::gallery::NewAsset::of(None));
                }
            }
            // F1: the manual at the chapter for what is in front; with the pointer on a field's
            // label, about that field.
            "help.topic" => match ctx.and_then(crate::form::pointed_field) {
                Some((label, help)) => self.open_field_help(&label, &help),
                None => self.open_help(),
            },
            // The definition in front, asked in its window (with none in front: the palette).
            "defs.delete" | "edit.rename" if matches!(self.front_tab(), Some(Tab::Def(..))) => {
                if let Some(Tab::Def(kind, def)) = self.front_tab() {
                    if id == "defs.delete" {
                        self.ask_delete(kind, &def);
                    } else {
                        self.ask_rename(kind, &def);
                    }
                }
            }
            _ => match editor_core::commands::find(id) {
                Some(c) if !c.params.is_empty() => self.open_palette(PaletteKind::Commands, &format!("{id} ")),
                _ => {
                    let _ = self.run(id);
                }
            },
        }
    }

    /// `keys`: the shortcuts that aren't their default; `keys set COMMAND SHORTCUT|-`, `keys
    /// reset [COMMAND]` change them (kept in the editor's settings).
    pub fn keys_word(&mut self, args: &[String]) -> String {
        self.prefs.keys_word(args)
    }

    /// The *New…* gallery: makes what it asks for and opens it.
    fn gallery_ui(&mut self, ctx: &egui::Context, rs: Option<&eframe::egui_wgpu::RenderState>) {
        let Some(state) = self.new_asset.as_mut() else {
            // (The library asset that was looked at isn't any more.)
            if let (Some(mut look), Some(rs)) = (self.lib_look.take(), rs) {
                look.thumbs.free(rs);
            }
            return;
        };
        // (What the library has of a kind is listed when that kind is picked.)
        self.ws.lib.ensure_loaded();
        // The library asset picked is looked at as a small project of its own: it and what it
        // needs, read when it is picked.
        let picked = state.kind.zip(state.from.clone()).filter(|(k, _)| state.library && crate::thumbs::has_pictures(*k));
        if self.lib_look.as_ref().map(|l| (l.kind, l.id.clone())) != picked {
            if let (Some(mut look), Some(rs)) = (self.lib_look.take(), rs) {
                look.thumbs.free(rs);
            }
            self.lib_look = picked.and_then(|(kind, id)| self.ws.library_look(kind, &id).map(|ws| LibLook { kind, id, ws: Box::new(ws), thumbs: Default::default() }));
        }
        let mut look = self.lib_look.as_mut();
        if let (Some(l), Some(rs)) = (look.as_mut(), rs) {
            l.thumbs.begin_frame(&l.ws, rs);
        }
        let mut library_picture = |kind: RefKind, id: &str| -> Option<crate::thumbs::Thumb> {
            let l = look.as_mut().filter(|l| l.kind == kind && l.id == id)?;
            l.thumbs.of(&l.ws, rs?, kind, id)
        };
        // (The rows of the library's list have the Library tab's pictures, as the pickers'
        // *From library…* have: asked for only while a row is on screen.)
        let pass = ctx.cumulative_pass_nr();
        let lib_pictures = if state.library { rs.and_then(|rs| self.pages.library.form_pictures(&mut self.ws, rs, pass)) } else { None };
        let mut pics = rs.map(|rs| crate::thumbs::Pics { thumbs: &mut self.thumbs, ws: &self.ws, rs, lib: lib_pictures });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let lib = &self.ws.lib;
        let library = |kind: RefKind| lib.lib.as_ref().map_or(Vec::new(), |l| editor_core::defs::list(&l.db, kind));
        // (The maps are a list like the others here: a new one's name must be free.)
        let mut lists = self.lists.clone();
        lists.push((RefKind::Map, self.ws.maps.iter().map(|m| (m.clone(), m.clone())).collect()));
        let outcome = crate::gallery::show(ctx, state, GROUPS, &lists, &library, pictures, &mut library_picture);
        if let Some(crate::gallery::Outcome::Map { name, width, height, ground }) = &outcome {
            match self.ws.create_map(name, *width, *height, Some(ground.as_str())) {
                Ok(said) => {
                    self.new_asset = None;
                    self.log.push(said.clone());
                    self.ws.set_status(said);
                    self.show_tab(Tab::Map(name.clone()));
                }
                Err(e) => {
                    if let Some(state) = self.new_asset.as_mut() {
                        state.error = Some(e);
                    }
                }
            }
            return;
        }
        // Drawn by Meshy: the Generate art page set up for it (a prop is made first: its 3D model
        // is what is drawn). Nothing is started.
        if let Some(crate::gallery::Outcome::Meshy { kind, name }) = &outcome {
            let id = editor_core::defs::id_from_name(name);
            let art = match kind {
                RefKind::Item => Some(editor_core::art::ArtKind::Icon),
                RefKind::Texture => Some(editor_core::art::ArtKind::Image),
                RefKind::Character | RefKind::Model => Some(editor_core::art::ArtKind::Model3d),
                _ => None,
            };
            let made = match art {
                Some(a) => {
                    (self.pages.art.kind, self.pages.art.id, self.pages.art.description) = (a, id, name.clone());
                    Ok(())
                }
                None => self.ws.make_def(*kind, name, None).map(|id| self.pages.art.set_for(*kind, &id, &self.ws)),
            };
            match made {
                Ok(()) => {
                    self.new_asset = None;
                    if self.pages.art.description.trim().is_empty() {
                        self.pages.art.description = name.clone();
                    }
                    self.ws.set_status(format!("Generate art is set up for {name}: describe it and start the job there (it spends Meshy credits)"));
                    self.show_tab(Tab::Art);
                }
                Err(e) => {
                    if let Some(state) = self.new_asset.as_mut() {
                        state.error = Some(e);
                    }
                }
            }
            return;
        }
        let made = match outcome {
            Some(crate::gallery::Outcome::FromLibrary { kind, name, from }) => Some((kind, self.ws.make_from_library(kind, &from, &name))),
            Some(crate::gallery::Outcome::FromFile { kind, name, file }) => Some((kind, self.ws.make_from_file(kind, &file, &name))),
            Some(crate::gallery::Outcome::Create { kind, name, from }) => Some((kind, self.ws.make_def(kind, &name, from.as_deref()))),
            Some(crate::gallery::Outcome::Cancel) => {
                self.new_asset = None;
                None
            }
            Some(crate::gallery::Outcome::Map { .. }) | Some(crate::gallery::Outcome::Meshy { .. }) | None => None,
        };
        if let Some((kind, made)) = made {
            match made {
                Ok(id) => {
                    self.new_asset = None;
                    self.log.push(format!("Made {} \"{id}\"", kind.name()));
                    self.lists.clear();
                    // (The browser shows it: its group opened, scrolled to.)
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("browser reveal"), Some((kind, id.clone()))));
                    self.show_tab(Tab::Def(kind, id));
                }
                Err(e) => {
                    if let Some(state) = self.new_asset.as_mut() {
                        state.error = Some(e);
                    }
                }
            }
        }
    }

    pub fn open_palette(&mut self, kind: PaletteKind, text: &str) {
        self.palette = Palette { open: Some(kind), text: text.to_string(), sel: 0, focus: true, answer: None };
    }

    /// The menu bar: back and forward, a menu per group of the command list, Play and Window.
    /// Menus that don't fit the window's width (a narrow window, a large size of everything) go
    /// into *More* at the end, as submenus: nothing is lost at any size.
    fn menus(&mut self, ui: &mut egui::Ui) {
        // Back and forward first, as a browser has them.
        let to = |p: Option<&crate::nav::Place>, ws: &Workspace| p.map_or_else(String::new, |p| format!(": {}", p.tab.title(ws)));
        let (back_to, forward_to) = (to(self.nav.peek(-1), &self.ws), to(self.nav.peek(1), &self.ws));
        let (back_key, forward_key) = (self.prefs.key("view.back"), self.prefs.key("view.forward"));
        if crate::nav::arrow(ui, false, self.nav.can_back(), &format!("Back{back_to} ({})", if back_key.is_empty() { "the mouse's back button" } else { &back_key })).clicked() {
            self.go_back(false);
        }
        if crate::nav::arrow(ui, true, self.nav.can_forward(), &format!("Forward{forward_to} ({})", if forward_key.is_empty() { "the mouse's forward button" } else { &forward_key })).clicked() {
            self.go_back(true);
        }
        ui.separator();
        let mut menus: Vec<Menu> = Vec::new();
        for c in COMMANDS {
            let g = c.id.split('.').next().unwrap_or_default();
            // (The Play menu is the window's own, below: its commands are in it. The world map
            // document's are its clicks and drags: the palette has them.)
            if g != "play" && g != "world" && !menus.iter().any(|m| matches!(m, Menu::Group(x) if *x == g)) {
                menus.push(Menu::Group(g));
            }
        }
        menus.push(Menu::Play);
        menus.push(Menu::Window);
        // What fits: a button's width is its title's, its padding and the space after it.
        let width = |ui: &egui::Ui, title: &str| egui::WidgetText::from(title).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x + 2.0;
        let widths: Vec<f32> = menus.iter().map(|m| width(ui, &m.title())).collect();
        // (The separator before Play takes a little room too.)
        let shown = fold(&widths, ui.available_width() - 2.0 * ui.spacing().item_spacing.x - 4.0, width(ui, "More"));
        self.menu_fold = menus.iter().enumerate().map(|(k, m)| (m.title(), k >= shown)).collect();
        let mut run = None;
        for (k, m) in menus.iter().enumerate().take(shown) {
            if *m == Menu::Play {
                ui.separator();
            }
            let r = ui.menu_button(m.title(), |ui| self.menu_body(ui, *m, &mut run));
            if *m == Menu::Play {
                crate::tourpanel::mark(ui, "menu:Play", r.response.rect);
            }
            let _ = k;
        }
        if shown < menus.len() {
            let r = ui.menu_button("More", |ui| {
                for m in &menus[shown..] {
                    ui.menu_button(m.title(), |ui| self.menu_body(ui, *m, &mut run));
                }
            });
            r.response.on_hover_text(format!("The menus there is no room for at this width: {}", menus[shown..].iter().map(|m| m.title()).collect::<Vec<_>>().join(", ")));
        }
        if let Some(id) = run {
            self.invoke(None, id);
        }
    }

    /// One menu's entries (`run`: the command one of them asks for).
    fn menu_body(&mut self, ui: &mut egui::Ui, menu: Menu, run: &mut Option<&'static str>) {
        match menu {
            Menu::Group(g) => {
                let subs = submenus(g);
                let mut entry = |ui: &mut egui::Ui, c: &'static editor_core::commands::Command| {
                    let title = if c.params.is_empty() { c.title.to_string() } else { format!("{}…", c.title) };
                    if menu_entry(ui, &title, &self.prefs.key(c.id)).on_hover_text(c.help).clicked() {
                        *run = Some(c.id);
                        ui.close();
                    }
                };
                let of_group = || COMMANDS.iter().filter(|c| c.id.starts_with(g) && c.id[g.len()..].starts_with('.'));
                for c in of_group().filter(|c| !subs.iter().any(|(_, ids)| ids.contains(&c.id))) {
                    entry(ui, c);
                }
                if !subs.is_empty() {
                    ui.separator();
                }
                for (title, ids) in subs {
                    ui.menu_button(*title, |ui| {
                        for c in of_group().filter(|c| ids.contains(&c.id)) {
                            entry(ui, c);
                        }
                    });
                }
            }
            Menu::Play => {
                if menu_entry(ui, "From the title screen", &self.prefs.key("play.title")).on_hover_text("The game as players get it, here in a tab").clicked() {
                    self.play_from(PlayFrom::Title);
                    ui.close();
                }
                if menu_entry(ui, "On this map", &self.prefs.key("play.here")).on_hover_text("On the map in front, where its view looks (right-click the map for an exact spot); without a map in front, on the start map").clicked() {
                    self.play_here();
                    ui.close();
                }
                if ui.button("On the start map").clicked() {
                    self.play_from(PlayFrom::Start);
                    ui.close();
                }
                ui.separator();
                if ui.button("In its own window").on_hover_text("The real game beside the editor, started as the Play tab's was").clicked() {
                    self.play_window();
                    ui.close();
                }
                if ui.button("Show the Play tab").clicked() {
                    self.show_tab(Tab::Play);
                    ui.close();
                }
            }
            Menu::Window => self.window_menu(ui),
        }
    }

    /// *Window*: the layouts (the editor's and the creator's own), keeping this one under a
    /// name, the windows torn off.
    fn window_menu(&mut self, ui: &mut egui::Ui) {
        ui.weak("Layouts");
        let mut picked = None;
        for (name, about) in crate::layout::PRESETS {
            if ui.button(*name).on_hover_text(*about).clicked() {
                picked = Some(name.to_string());
            }
        }
        let own = self.layout.own_presets();
        if !own.is_empty() {
            ui.separator();
            ui.weak("Yours");
            for name in &own {
                ui.horizontal(|ui| {
                    if ui.button(name).on_hover_text("Your layout, with its windows and pinned tabs").clicked() {
                        picked = Some(name.clone());
                    }
                    let forget = ui.small_button("Forget");
                    forget.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Forget the layout {name}")));
                    if forget.clicked() {
                        self.layout.delete_preset(name);
                    }
                });
            }
        }
        ui.separator();
        // (A name typed, Enter keeps it; one of yours picked is kept anew under its name.)
        if let Some(name) = name_menu(ui, "Save this layout…", "a name, then Enter", &own, None) {
            match self.save_layout(&name) {
                Ok(said) => crate::toasts::say(&said),
                Err(e) => crate::toasts::refuse(&e),
            }
            ui.close();
        }
        if let Some(name) = picked {
            match self.use_layout(&name) {
                Ok(said) => self.ws.set_status(said),
                Err(e) => self.ws.set_status(e),
            }
            ui.close();
        }
        ui.separator();
        if let Some(front) = self.in_front().filter(|_| self.windows.front.is_none()) {
            if ui.button("Move the tab in front to a new window").on_hover_text(format!("{} in a window of its own (drag a tab out of the window, or Move to a new window in its menu, does the same)", front.title(&self.ws))).clicked() {
                if let Err(e) = self.tear_off(&front, None) {
                    self.ws.set_status(e);
                }
                ui.close();
            }
        }
        if !self.windows.list.is_empty() {
            ui.weak("Windows");
            let mut raise = None;
            for w in self.windows.list.iter_mut() {
                let title = w.front().map_or_else(String::new, |t| t.title(&self.ws));
                if ui.button(format!("Window {}: {title}", w.id)).on_hover_text("Brings it forward").clicked() {
                    raise = Some(w.id);
                }
            }
            if let Some(id) = raise {
                self.windows.raise = Some(id);
                ui.close();
            }
            if ui.button("Bring all windows back").on_hover_text("Their tabs go back into this window").clicked() {
                self.bring_back(None, None);
                ui.close();
            }
        }
    }

    /// `menubar`: the menus shown, and those folded under *More* after `|`.
    pub fn menubar_status(&self) -> String {
        let shown: Vec<&str> = self.menu_fold.iter().filter(|(_, f)| !f).map(|(t, _)| t.as_str()).collect();
        let folded: Vec<&str> = self.menu_fold.iter().filter(|(_, f)| *f).map(|(t, _)| t.as_str()).collect();
        format!("{} | more=[{}]", shown.join(","), folded.join(","))
    }

    /// `crumbs`: the breadcrumbs of the tab in front, as `Items > Items > Potion`.
    pub fn crumbs_status(&mut self) -> String {
        match self.in_front() {
            Some(t) => crumb_parts(&self.ws, &t).into_iter().map(|(text, _)| text).collect::<Vec<_>>().join(" > "),
            None => "-".into(),
        }
    }

    /// The entries the palette shows for its text: (label, detail, what Enter does).
    pub fn palette_entries(&mut self) -> Vec<(String, String, PaletteHit)> {
        let text = self.palette.text.clone();
        match self.palette.open {
            Some(PaletteKind::Commands) => {
                let word = text.split_whitespace().next().unwrap_or_default().to_lowercase();
                let typed_args = text.contains(' ');
                COMMANDS
                    .iter()
                    .filter(|c| if typed_args { c.id == word } else { word.is_empty() || c.id.contains(&word) || c.title.to_lowercase().contains(&word) })
                    .map(|c| {
                        let params = if c.params.is_empty() { String::new() } else { format!(" <{}>", c.params.join("> <")) };
                        // (With its shortcut as the creator has it.)
                        let keys = self.prefs.key(c.id);
                        let keys = if keys.is_empty() { keys } else { format!("{keys}  ") };
                        (format!("{}{params}", c.title), format!("{}  {keys}{}", c.id, c.help), PaletteHit::Command(c.id, !c.params.is_empty()))
                    })
                    .collect()
            }
            Some(PaletteKind::Search) => self.ws.search(&text).into_iter().map(|h| (h.label.clone(), format!("{} · {}", h.what.name(), h.detail), PaletteHit::Go(h.target))).collect(),
            None => Vec::new(),
        }
    }

    /// Enter on the palette's entry `k`. True when the palette is done.
    pub fn palette_pick(&mut self, k: usize) -> bool {
        let entries = self.palette_entries();
        let Some((_, _, hit)) = entries.into_iter().nth(k) else { return false };
        match hit {
            PaletteHit::Go(target) => {
                self.go_to(&target);
                true
            }
            PaletteHit::Command(id, needs_words) => {
                let typed = self.palette.text.trim().to_string();
                let has_words = typed.split_whitespace().count() > 1 && typed.starts_with(id);
                if needs_words && !has_words {
                    // The command's id goes into the field for its words to follow.
                    self.palette.text = format!("{id} ");
                    self.palette.focus = true;
                    return false;
                }
                let line = if has_words { typed } else { id.to_string() };
                let r = self.run(&line);
                let done = r.is_ok() && r.as_ref().is_ok_and(|m| !m.contains('\n'));
                self.palette.answer = Some(r);
                done
            }
        }
    }

    fn palette_ui(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.palette.open else { return };
        let entries = self.palette_entries();
        let (down, up, enter) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter)));
        if down {
            self.palette.sel = (self.palette.sel + 1).min(entries.len().saturating_sub(1));
        }
        if up {
            self.palette.sel = self.palette.sel.saturating_sub(1);
        }
        self.palette.sel = self.palette.sel.min(entries.len().saturating_sub(1));
        let mut pick = enter.then_some(self.palette.sel);
        egui::Area::new(egui::Id::unique("palette")).anchor(egui::Align2::CENTER_TOP, [0.0, 70.0]).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(620.0);
                let hint = match kind {
                    PaletteKind::Commands => "Do anything: type a command",
                    PaletteKind::Search => "Go to anything: maps, definitions, functions, characters, zones, dialog lines",
                };
                let r = ui.add(egui::TextEdit::singleline(&mut self.palette.text).hint_text(hint).desired_width(f32::INFINITY));
                if std::mem::take(&mut self.palette.focus) {
                    r.request_focus();
                }
                if r.changed() {
                    self.palette.sel = 0;
                    self.palette.answer = None;
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for (k, (label, detail, _)) in entries.iter().enumerate().take(60) {
                        let text = egui::RichText::new(label).strong();
                        let row = ui.selectable_label(k == self.palette.sel, text).on_hover_text(detail);
                        ui.weak(detail);
                        if row.clicked() {
                            pick = Some(k);
                        }
                    }
                    if entries.is_empty() && !self.palette.text.trim().is_empty() {
                        ui.weak("Nothing found");
                    }
                });
                if let Some(a) = &self.palette.answer {
                    ui.separator();
                    match a {
                        Ok(m) => ui.label(m),
                        Err(e) => ui.colored_label(ui.visuals().error_fg_color, e),
                    };
                }
            });
        });
        if let Some(k) = pick {
            if self.palette_pick(k) {
                self.palette.open = None;
            }
        }
    }
}

/// The tab by its script name (`overview`, `play`, `def:item:potion`, `map:village`): `None` when
/// there is no such tab, or what it shows isn't in the project (any more).
pub fn tab_named(ws: &Workspace, name: &str) -> Option<Tab> {
    let mut parts = name.splitn(3, ':');
    Some(match (parts.next()?, parts.next(), parts.next()) {
        ("project", None, _) => Tab::Browser,
        ("overview", None, _) => Tab::Overview,
        ("world", None, _) => Tab::World,
        ("names", None, _) => Tab::Names,
        ("publish", None, _) => Tab::Publish,
        ("library", None, _) => Tab::Library,
        ("art", None, _) => Tab::Art,
        ("help", None, _) => Tab::Help,
        ("agents", None, _) => Tab::Agents,
        ("prefs", None, _) => Tab::Prefs,
        ("play", None, _) => Tab::Play,
        ("problems", None, _) => Tab::Problems,
        ("history", None, _) => Tab::History,
        ("log", None, _) => Tab::Log,
        ("map", Some(m), None) if ws.maps.iter().any(|x| x == m) => Tab::Map(m.to_string()),
        ("graph", Some(m), None) if ws.maps.iter().any(|x| x == m) => Tab::Graph(m.to_string()),
        ("script", Some(f), None) if ws.script_names().iter().any(|(n, _)| n == f) => Tab::Script(f.to_string()),
        ("settings", Some(page), None) => Tab::Settings(editor_core::schema::PAGES.iter().find(|(t, ..)| editor_core::schema::page_slug(t) == page)?.0),
        ("kind", Some(kind), None) => Tab::Kind(RefKind::ALL.iter().copied().find(|k| k.name() == kind && k.is_def())?),
        ("def", Some(kind), Some(id)) => {
            let k = RefKind::ALL.iter().copied().find(|k| k.name() == kind)?;
            ws.project.db.has(k, id).then(|| Tab::Def(k, id.to_string()))?
        }
        _ => return None,
    })
}

/// A menu of the menu bar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    /// A group of the command list (`file`, `edit`…).
    Group(&'static str),
    Play,
    Window,
}

impl Menu {
    fn title(&self) -> String {
        match self {
            Menu::Group(g) => format!("{}{}", g[..1].to_uppercase(), &g[1..]),
            Menu::Play => "Play".into(),
            Menu::Window => "Window".into(),
        }
    }
}

/// How many menus of `widths` stand in the menu bar when `room` is there: all when they fit,
/// else as many as fit beside *More* (`more` wide), which holds the rest.
fn fold(widths: &[f32], room: f32, more: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut used = more;
    widths.iter().take_while(|w| {
        used += **w;
        used <= room
    }).count()
}

/// Where on the screen the pointer was let go this frame, when that is outside the window
/// `ctx` draws now (`None`: not let go, or inside it).
fn released_outside(ctx: &egui::Context) -> Option<egui::Pos2> {
    ctx.input(|i| {
        let at = i.pointer.latest_pos()?;
        (i.pointer.primary_released() && !i.viewport_rect().contains(at)).then(|| i.viewport().inner_rect.map_or(at, |r| r.min + at.to_vec2()))
    })
}

/// Where the pointer is on the screen while an asset is dragged in this window with the pointer
/// outside it (the button still held).
fn dragged_outside(ctx: &egui::Context) -> Option<egui::Pos2> {
    crate::dragref::payload_now(ctx)?;
    ctx.input(|i| {
        let at = i.pointer.latest_pos()?;
        (i.pointer.primary_down() && !i.viewport_rect().contains(at)).then(|| i.viewport().inner_rect.map_or(at, |r| r.min + at.to_vec2()))
    })
}

/// The window of the editor (other than `not`) whose inside holds screen point `at`, and the
/// point in its own points: a torn-off window first (they stand above the main one).
fn window_at(windows: &crate::windows::Windows, main_inner: Option<egui::Rect>, at: egui::Pos2, not: egui::ViewportId) -> Option<(egui::ViewportId, egui::Pos2)> {
    let torn = windows.list.iter().filter(|w| w.viewport() != not && w.at.is_some_and(|r| r.contains(at))).find_map(|w| w.inner.map(|o| (w.viewport(), at - o.to_vec2())));
    let main = main_inner.filter(|m| m.contains(at) && not != egui::ViewportId::ROOT).map(|m| (egui::ViewportId::ROOT, at - m.min.to_vec2()));
    torn.or(main)
}

/// Where the tab being dragged is noted (with the window it is in) from one frame to the next.
fn dragged_tab_id() -> egui::Id {
    egui::Id::unique("tab being dragged")
}

/// What marks a pinned tab's title.
const PIN_MARK: &str = "| ";

/// The words of egui_dock's own menu of a tab, as the editor says them.
fn set_menu_words(dock: &mut DockState<Tab>) {
    let menu = &mut dock.translations.tab_context_menu;
    if menu.eject_button != "Move to a new window" {
        menu.eject_button = "Move to a new window".into();
        menu.close_button = "Close".into();
    }
}

/// Where `tab` is, as links: the Project browser's group, the kind, the thing itself
/// (`Characters > Characters > Elder`); a page of the settings under *Settings*, a script under
/// *Scripts*. A tab that is a place of its own (the Overview, the World view) is its title alone.
fn crumbs(ui: &mut egui::Ui, ws: &Workspace, tab: &Tab, asks: &mut Vec<Ask>) {
    let parts = crumb_parts(ws, tab);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let last = parts.len().saturating_sub(1);
        for (k, (text, ask)) in parts.into_iter().enumerate() {
            if k > 0 {
                ui.weak(">");
            }
            match ask {
                Some(ask) if k < last || matches!(ask, Ask::Reveal(..)) => {
                    let r = ui.link(&text);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Breadcrumb: {text}")));
                    if r.clicked() {
                        asks.push(ask);
                    }
                }
                _ => {
                    ui.label(egui::RichText::new(text).strong());
                }
            }
        }
    });
}

/// The breadcrumbs of a tab: each part's words and where its link leads.
fn crumb_parts(ws: &Workspace, tab: &Tab) -> Vec<(String, Option<Ask>)> {
    let group_of = |kind: RefKind| GROUPS.iter().find(|(_, kinds)| kinds.contains(&kind)).map(|(g, _)| g.to_string());
    match tab {
        Tab::Def(kind, id) => {
            let name = editor_core::defs::list(&ws.project.db, *kind).into_iter().find(|(i, _)| i == id).map_or_else(|| id.clone(), |(_, n)| n);
            let mut out = Vec::new();
            // (A group named as its one kind, Items or Characters, isn't said twice.)
            if let Some(g) = group_of(*kind).filter(|g| *g != plural(kind.label())) {
                out.push((g, Some(Ask::Reveal(*kind, id.clone()))));
            }
            out.push((plural(kind.label()), Some(Ask::Open(Tab::Kind(*kind)))));
            out.push((name, Some(Ask::Reveal(*kind, id.clone()))));
            out
        }
        Tab::Kind(kind) => {
            let mut out: Vec<(String, Option<Ask>)> = group_of(*kind).filter(|g| *g != plural(kind.label())).map(|g| (g, Some(Ask::Open(Tab::Browser)))).into_iter().collect();
            out.push((plural(kind.label()), None));
            out
        }
        Tab::Map(m) => vec![("World".into(), Some(Ask::Open(Tab::World))), ("Maps".into(), Some(Ask::Open(Tab::World))), (m.clone(), Some(Ask::Reveal(RefKind::Map, m.clone())))],
        Tab::Graph(m) => vec![("World".into(), Some(Ask::Open(Tab::World))), (m.clone(), Some(Ask::Open(Tab::Map(m.clone())))), ("Events".into(), None)],
        Tab::Script(f) => vec![("Scripts".into(), Some(Ask::Open(Tab::Settings("Scripts & plugins")))), (f.clone(), None)],
        Tab::Settings(page) => vec![("Settings".into(), Some(Ask::Open(Tab::Settings(editor_core::schema::PAGES[0].0)))), (page.to_string(), None)],
        other => vec![(other.title(ws), None)],
    }
}

/// What Enter does on a palette entry.
pub enum PaletteHit {
    /// A command, and whether it takes words.
    Command(&'static str, bool),
    Go(Target),
}

/// Draws the tabs.
struct Viewer<'a> {
    ws: &'a mut Workspace,
    play: &'a mut Option<PlayView>,
    play_error: &'a mut Option<String>,
    start: &'a rustpg_engine::runtime::StartOptions,
    lists: &'a [(RefKind, Vec<(String, String)>)],
    cats: &'a Cats,
    filter: &'a mut String,
    forms: &'a mut std::collections::HashMap<(RefKind, String), (serde_json::Value, String)>,
    show_all: &'a mut bool,
    thumbs: &'a mut crate::thumbs::Thumbs,
    marks: &'a Marks,
    maps: &'a mut std::collections::HashMap<String, crate::mapview::MapView>,
    world: &'a mut crate::worldview::WorldView,
    graphs: &'a mut std::collections::HashMap<String, crate::graphview::GraphView>,
    link: &'a mut Option<(String, String)>,
    scripts: &'a mut std::collections::HashMap<String, crate::scriptedit::ScriptTab>,
    /// The pages and workshops, whole (`Shell::pages`).
    pages: &'a mut Pages,
    help: &'a mut crate::helpview::HelpView,
    agents: &'a mut crate::agentspage::AgentsPage,
    prefs: &'a mut crate::prefs::Prefs,
    play_lang: &'a Option<String>,
    news: &'a mut bool,
    home: &'a mut Home,
    scrub: &'a mut Option<(String, editor_core::cutscene::Preview, u64)>,
    try_next: &'a mut Option<crate::play::Tried>,
    rs: Option<&'a eframe::egui_wgpu::RenderState>,
    asks: &'a mut Vec<Ask>,
    /// The pinned tabs.
    pinned: &'a [Tab],
    /// The window torn off the tabs are drawn in (`None`: the main window).
    window: Option<u64>,
    /// The documents worked on last, by name (the Overview lists them).
    recent: &'a [String],
    /// What the commands did and said (the Log tab).
    log: &'a [String],
}

impl egui_dock::TabViewer for Viewer<'_> {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::unique(("tab", tab.name()))
    }

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        let title = match tab {
            Tab::Script(f) if self.scripts.get(f).is_some_and(|t| t.dirty()) => format!("{f} *"),
            _ => tab.title(self.ws),
        };
        // (A pinned tab is marked, and has no cross: unpinned first, in its menu.)
        if self.pinned.contains(tab) {
            egui::RichText::new(format!("{PIN_MARK}{title}")).strong().into()
        } else {
            title.into()
        }
    }

    fn is_closeable(&self, tab: &Tab) -> bool {
        !matches!(tab, Tab::Browser) && !self.pinned.contains(tab)
    }

    fn on_tab_button(&mut self, tab: &mut Tab, response: &egui::Response) {
        // (A tab being dragged: let go outside its window, it goes where it was let go.)
        // (Once it is dragged for sure egui_dock draws it apart, with a response of its own: its
        // id is the dragged one's `with("dragged")`.)
        let dragged = response.dragged() || response.ctx.dragged_id().is_some_and(|d| d.with("dragged") == response.id);
        if dragged {
            response.ctx.data_mut(|d| d.insert_temp(dragged_tab_id(), Some((tab.clone(), self.window))));
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Tab, _path: egui_dock::NodePath) {
        let pinned = self.pinned.contains(tab);
        if !matches!(tab, Tab::Browser | Tab::Problems | Tab::History | Tab::Log)
            && ui.button(if pinned { "Unpin" } else { "Pin" }).on_hover_text(if pinned { "It can be closed again, and goes where other tabs go" } else { "It stays at the left of its group, isn't closed by Close others and opens again with the project" }).clicked()
        {
            self.asks.push(Ask::Pin(tab.clone(), !pinned));
            ui.close();
        }
        if ui.button("Close others").on_hover_text("Closes the other tabs of this group, but the pinned ones").clicked() {
            self.asks.push(Ask::CloseOthers(tab.clone()));
            ui.close();
        }
        if self.window.is_some() && ui.button("Back into the main window").on_hover_text("Closing this window puts all of its tabs back").clicked() {
            self.asks.push(Ask::Back(tab.clone()));
            ui.close();
        }
    }

    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] {
        // (The game and a map fill their tabs.)
        if matches!(tab, Tab::Play | Tab::Map(_) | Tab::Script(_) | Tab::Def(RefKind::VisualScript | RefKind::Structure | RefKind::WorldMap, _)) {
            [false, false]
        } else {
            [false, true]
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Tab) {
        // (A tab that is drawn is in view: a tour's step done in it needn't lead there.)
        crate::tourpanel::mark(ui, &format!("tab:{}", tab.name()), ui.max_rect());
        match tab {
            Tab::Browser => self.browser(ui),
            Tab::Overview => self.overview(ui),
            Tab::World => {
                if let Some(target) = self.world.show(ui, self.ws) {
                    self.asks.push(Ask::GoTo(target));
                }
            }
            Tab::Graph(m) => {
                let selected = selected_owner(self.maps, m);
                if let Some(t) = self.graphs.entry(m.clone()).or_default().show(ui, self.ws, m, selected) {
                    self.asks.push(Ask::GoTo(t));
                }
            }
            Tab::Play => self.play_tab(ui),
            Tab::Problems => self.problems(ui),
            Tab::History => self.history(ui),
            Tab::Log => self.pages.log.show(ui, self.ws, self.log),
            Tab::Settings(page) => self.settings(ui, page),
            Tab::Kind(k) => self.kind(ui, *k),
            Tab::Def(RefKind::VisualScript, id) => self.visual_script(ui, id),
            Tab::Def(RefKind::Structure, id) => self.structure(ui, id),
            Tab::Def(RefKind::WorldMap, id) => self.world_map(ui, id),
            Tab::Def(k, id) => self.definition(ui, *k, id),
            Tab::Map(m) => self.map(ui, m),
            Tab::Script(f) => self.script(ui, f),
            Tab::Library => {
                if let Some((kind, id)) = self.pages.library.show(ui, self.ws, self.rs) {
                    self.asks.push(Ask::Open(Tab::Def(kind, id)));
                }
            }
            Tab::Art => {
                if let Some((kind, id)) = self.pages.art.show(ui, self.ws) {
                    self.asks.push(Ask::Open(Tab::Def(kind, id)));
                }
            }
            Tab::Help => self.help.show(ui),
            Tab::Prefs => match self.prefs.show(ui) {
                Some(crate::prefs::Want::ResetLayout) => self.asks.push(Ask::Run("view.reset_layout".into())),
                Some(crate::prefs::Want::Open(tab)) => self.asks.push(Ask::Open(tab)),
                None => {}
            },
            Tab::Agents => {
                if let Some(crate::agentspage::Want::Help) = self.agents.show(ui, self.ws) {
                    self.asks.push(Ask::Help("13-ai-agents.md"));
                }
            }
            Tab::Publish => {
                // (The game is exported from its files: what is in the script tabs is written first.)
                if self.scripts.values().any(|t| t.dirty()) {
                    ui.colored_label(ui.visuals().warn_fg_color, "Scripts have changes that aren't saved yet: Ctrl+S, or they aren't in the export.");
                }
                self.pages.publish.show(ui, self.ws);
                // A note's link: the Languages page, the clean-up.
                match self.pages.publish.lead.take() {
                    Some(editor_core::export::Lead::Languages) => self.asks.push(Ask::Open(Tab::Settings("Languages"))),
                    Some(editor_core::export::Lead::Cleanup) => self.asks.push(Ask::Run("assets.cleanup".into())),
                    None => {}
                }
            }
            Tab::Names => {
                // (Scripts saved from their tabs change what the page shows.)
                let saved = self.scripts.values().filter(|t| !t.dirty()).count().to_string();
                if let Some(target) = self.pages.names.show(ui, self.ws, &saved) {
                    self.go(&target);
                }
            }
        }
    }
}

impl Viewer<'_> {
    fn browser(&mut self, ui: &mut egui::Ui) {
        if !self.ws.project_open {
            ui.weak("No project is open.");
            return;
        }
        ui.add(egui::TextEdit::singleline(self.filter).hint_text("Filter").desired_width(f32::INFINITY)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Filter the project"));
        // Where ready-made assets come from, above the project's own: the Library tab.
        let lib = ui.add_sized([ui.available_width(), ui.spacing().interact_size.y], egui::Button::new("From the library…"));
        lib.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "From the library…"));
        if lib.on_hover_text("The asset library (Assets › Asset library): ready-made characters, props, items, spells, sounds and more, filtered by what each kind is about; tick many and add them with what they need").clicked() {
            self.asks.push(Ask::Library(None));
        }
        let f = self.filter.trim().to_lowercase();
        // (What is typed is looked for in ids and names, and in the creator's tags and folders.)
        let meta = self.ws.meta.clone();
        let fits = |kind: RefKind, id: &str, name: &str| {
            f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f) || meta.of(kind, id).is_some_and(|m| m.folder.to_lowercase().contains(&f) || m.tags.iter().any(|t| t.to_lowercase().contains(&f)))
        };
        // While something is typed, what fits is shown open and the rest is out of the way.
        let filtering = !f.is_empty();
        let word = |words: &str| f.is_empty() || words.contains(&f);
        // The settings' pages (what is typed also finds a page by a setting's name).
        let pages: Vec<(&'static str, &'static str)> = editor_core::schema::PAGES
            .iter()
            .filter(|(page, about, fields)| f.is_empty() || page.to_lowercase().contains(&f) || about.to_lowercase().contains(&f) || fields.split_whitespace().any(|k| editor_core::schema::label(&format!("ProjectConfig.{}", k.trim_start_matches('~')), k.trim_start_matches('~')).to_lowercase().contains(&f)))
            .map(|(page, about, _)| (*page, *about))
            .collect();
        let tabs: Vec<(&str, &str, Tab)> = [
            ("generate art meshy", "Generate art", "Icons, portraits, pictures and 3D models drawn by Meshy with your own account", Tab::Art),
            ("ai agents mcp", "AI agents", "An AI assistant works in the project with you: the agent server and the set-up for its program", Tab::Agents),
            ("publishing export", "Publishing", "The game exported to play without the editor: for Linux, Windows and macOS", Tab::Publish),
        ]
        .into_iter()
        .filter(|(words, ..)| word(words))
        .map(|(_, label, about, tab)| (label, about, tab))
        .collect();
        // (Whether anything at all fits what is typed: said below when nothing does.)
        let mut found_any = word("overview") || !pages.is_empty() || !tabs.is_empty();
        if found_any {
            egui::CollapsingHeader::new("Game").default_open(true).show(ui, |ui| {
                if word("overview") && ui.selectable_label(false, "Overview").clicked() {
                    self.asks.push(Ask::Open(Tab::Overview));
                }
                for (page, about) in pages {
                    if ui.selectable_label(false, page).on_hover_text(about).clicked() {
                        self.asks.push(Ask::Open(Tab::Settings(page)));
                    }
                }
                for (label, about, tab) in tabs {
                    if ui.selectable_label(false, label).on_hover_text(about).clicked() {
                        self.asks.push(Ask::Open(tab));
                    }
                }
            });
        }
        let name_of = |kind: RefKind, id: &str| -> Option<String> {
            if kind == RefKind::Map {
                self.ws.maps.iter().find(|m| *m == id).cloned()
            } else {
                self.lists.iter().find(|(k, _)| *k == kind).and_then(|(_, l)| l.iter().find(|(i, _)| i == id)).map(|(_, name)| name.clone())
            }
        };
        let favourites: Vec<(RefKind, String, String)> = meta
            .assets
            .iter()
            .filter(|(_, m)| m.favorite)
            .filter_map(|(key, _)| {
                let (kind, id) = key.split_once(':')?;
                let kind = RefKind::parse(kind)?;
                Some((kind, id.to_string(), name_of(kind, id)?))
            })
            .filter(|(kind, id, name)| fits(*kind, id, name))
            .collect();
        if !favourites.is_empty() {
            found_any = true;
            egui::CollapsingHeader::new(format!("Favourites ({})", favourites.len())).default_open(true).show(ui, |ui| {
                for (kind, id, name) in &favourites {
                    self.browser_row(ui, *kind, id, name);
                }
            });
        }
        for (group, kinds) in GROUPS {
            let found: Vec<(RefKind, Vec<(String, String)>)> = kinds
                .iter()
                .map(|kind| {
                    let rows = if *kind == RefKind::Map {
                        self.ws.maps.iter().filter(|m| fits(*kind, m, m)).map(|m| (m.clone(), m.clone())).collect()
                    } else {
                        self.lists.iter().find(|(k, _)| k == kind).map(|(_, l)| l.iter().filter(|(id, name)| fits(*kind, id, name)).cloned().collect()).unwrap_or_default()
                    };
                    (*kind, rows)
                })
                .filter(|(_, rows): &(RefKind, Vec<(String, String)>)| !filtering || !rows.is_empty())
                .collect();
            // (What else a group holds: the World view, the flags' page and the scripts.)
            let (world_view, names, scripts) = (*group == "World" && word("world view"), *group == "Story" && word("flags and variables"), *group == "Story" && self.ws.script_names().iter().any(|(n, _)| word(&n.to_lowercase())));
            if filtering && found.is_empty() && !world_view && !names && !scripts {
                continue;
            }
            found_any = true;
            // (A definition just made is shown: its group and kind open.)
            let reveal: Option<(RefKind, String)> = ui.ctx().data(|d| d.get_temp(egui::Id::unique("browser reveal"))).flatten();
            let revealed = reveal.as_ref().filter(|(k, _)| kinds.contains(k)).map(|(k, _)| *k);
            let group_header = egui::CollapsingHeader::new(*group).default_open(*group == "World").open((filtering || revealed.is_some()).then_some(true)).show(ui, |ui| {
                if world_view && ui.selectable_label(false, "World view").on_hover_text("Every map and the ways between them").clicked() {
                    self.asks.push(Ask::Open(Tab::World));
                }
                if *group == "Story" {
                    if names && ui.selectable_label(false, "Flags and variables").on_hover_text("What the game remembers: where each is set and read, a note, rename").clicked() {
                        self.asks.push(Ask::Open(Tab::Names));
                    }
                    self.browser_scripts(ui, &f);
                }
                for (kind, rows) in &found {
                    let open = if filtering { Some(rows.len() <= 40) } else { (revealed == Some(*kind)).then_some(true) };
                    let header = egui::CollapsingHeader::new(format!("{} ({})", plural(kind.label()), rows.len())).id_salt(("kind", kind.name())).open(open).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(format!("+ New {}", lower(kind.label()))).clicked() {
                                self.asks.push(Ask::New(Some(*kind)));
                            }
                            if *kind != RefKind::Map && ui.small_button("Show all").on_hover_text("All of them in a tab, as pictures or a list").clicked() {
                                self.asks.push(Ask::Open(Tab::Kind(*kind)));
                            }
                        });
                        // Nothing typed: the creator's folders first, then the rest by what they
                        // are, where the kind has categories.
                        let folder_of = |id: &str| meta.of(*kind, id).map(|m| m.folder.as_str()).filter(|f| !f.is_empty());
                        let mut folders: Vec<&str> = if filtering { Vec::new() } else { rows.iter().filter_map(|(id, _)| folder_of(id)).collect() };
                        folders.sort_by_key(|f| f.to_lowercase());
                        folders.dedup();
                        // As a tree (`Village/People` inside `Village`); definitions and folders are
                        // dragged onto a folder, or onto the kind's head for none.
                        if !folders.is_empty() {
                            let filed: Vec<(String, String, String)> = rows.iter().filter_map(|(id, name)| Some((id.clone(), name.clone(), folder_of(id)?.to_string()))).collect();
                            self.folder_tree(ui, *kind, "", &filed);
                        }
                        let rest: Vec<(String, String)>;
                        let rows = if folders.is_empty() {
                            rows
                        } else {
                            rest = rows.iter().filter(|(id, _)| folder_of(id).is_none()).cloned().collect();
                            &rest
                        };
                        let cats = self.cats.get(kind);
                        // (Grouped by what they are only when they fill more than a screen: a
                        // few are found at a glance, and one just made isn't hidden in a group.)
                        let groups = if filtering || rows.len() <= SCREENFUL { Vec::new() } else { categories_of(cats, rows) };
                        if groups.len() > 1 {
                            for (_, label, n) in &groups {
                                egui::CollapsingHeader::new(format!("{label} ({n})")).id_salt(("cat", kind.name(), label)).show(ui, |ui| {
                                    for (id, name) in rows.iter().filter(|(id, _)| cats.and_then(|c| c.get(id)).is_some_and(|(_, l)| l == label)) {
                                        self.browser_row(ui, *kind, id, name);
                                    }
                                });
                            }
                        } else {
                            for (id, name) in rows {
                                self.browser_row(ui, *kind, id, name);
                            }
                        }
                    });
                    crate::tourpanel::mark(ui, &format!("browser:{}", kind.name()), header.header_response.rect);
                    // (Dropped on the kind's head: in no folder.)
                    if *kind != RefKind::Map {
                        self.folder_drop(ui, &header.header_response, *kind, "");
                    }
                }
            });
            // (A group that is folded away stands in for its kinds: a tour points at it.)
            for kind in kinds.iter() {
                let name = format!("browser:{}", kind.name());
                if !crate::tourpanel::marked_now(ui.ctx(), &name) {
                    crate::tourpanel::mark(ui, &name, group_header.header_response.rect);
                }
            }
        }
        if !found_any {
            ui.weak(format!("Nothing in the project matches \"{}\".", self.filter.trim()));
        }
        self.library_drop(ui);
    }

    /// An asset dragged from the Library tab onto the Project browser comes into the project
    /// with what it needs (one step); the browser is framed while one is carried over it.
    fn library_drop(&mut self, ui: &mut egui::Ui) {
        let zone = ui.interact(ui.max_rect(), egui::Id::unique("library drop"), egui::Sense::hover());
        if zone.dnd_hover_payload::<crate::librarypage::FromLibrary>().is_some() {
            ui.painter().rect_stroke(zone.rect.shrink(2.0), 4.0, egui::Stroke::new(2.0, crate::prefs::ok_color(ui)), egui::StrokeKind::Inside);
        }
        let Some(d) = crate::dragref::released::<crate::librarypage::FromLibrary>(&zone, |_| true) else { return };
        match self.ws.bring_from_library(d.0, &d.1, &format!("Add {} from the library", d.1)) {
            Ok(true) => {
                let said = format!("Added the {} {} from the library, with what it needs", lower(d.0.label()), d.1);
                crate::toasts::say(said.clone());
                self.ws.set_status(said);
            }
            Ok(false) => self.ws.set_status(format!("The project has the {} {} already", lower(d.0.label()), d.1)),
            Err(e) => crate::toasts::refuse(format!("Not added: {e}")),
        }
    }

    /// The creator's folders below `parent` ("" = the top) as a tree, each with the folders and
    /// then the definitions in it (`filed`: id, name, folder). A folder is dragged by its head
    /// onto another; a definition onto a folder.
    fn folder_tree(&mut self, ui: &mut egui::Ui, kind: RefKind, parent: &str, filed: &[(String, String, String)]) {
        let inside = |folder: &str| -> Option<String> {
            let rest = if parent.is_empty() { Some(folder) } else { folder.strip_prefix(&format!("{parent}/")) }?;
            Some(rest.split('/').next().unwrap_or(rest).to_string())
        };
        let mut here: Vec<String> = filed.iter().filter_map(|(_, _, f)| inside(f)).collect();
        here.sort_by_key(|f| f.to_lowercase());
        here.dedup();
        for name in here {
            let path = if parent.is_empty() { name.clone() } else { format!("{parent}/{name}") };
            let count = filed.iter().filter(|(_, _, f)| *f == path || f.starts_with(&format!("{path}/"))).count();
            let header = egui::CollapsingHeader::new(format!("{name} ({count})")).id_salt(("folder", kind.name(), path.as_str())).default_open(true).show(ui, |ui| {
                self.folder_tree(ui, kind, &path, filed);
                for (id, n, _) in filed.iter().filter(|(_, _, f)| *f == path) {
                    self.browser_row(ui, kind, id, n);
                }
            });
            let head = header.header_response.interact(egui::Sense::click_and_drag());
            head.dnd_set_drag_payload(FolderDrag(path.clone()));
            let head = head.on_hover_text(format!("The folder {path}: drag a definition onto it to put it in, or the folder onto another to move it there"));
            self.folder_drop(ui, &head, kind, &path);
        }
    }

    /// A definition or a folder dragged onto `r` (a folder's head, or the kind's for none) is
    /// put into `folder` there: a step of the history.
    fn folder_drop(&mut self, ui: &egui::Ui, r: &egui::Response, kind: RefKind, folder: &str) {
        let def_here = r.dnd_hover_payload::<(RefKind, String)>().is_some_and(|p| p.0 == kind);
        let folder_here = r.dnd_hover_payload::<FolderDrag>().is_some_and(|f| editor_core::meta::folder_moved(&f.0, folder).is_some());
        if def_here || folder_here {
            ui.painter().rect_stroke(r.rect.expand(1.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Outside);
        }
        // (Taking a payload takes it whatever its type: asked for by type first.)
        let carries_def = egui::DragAndDrop::has_payload_of_type::<(RefKind, String)>(ui.ctx());
        let carries_folder = egui::DragAndDrop::has_payload_of_type::<FolderDrag>(ui.ctx());
        if let Some(p) = carries_def.then(|| r.dnd_release_payload::<(RefKind, String)>()).flatten().filter(|p| p.0 == kind) {
            let what = if folder.is_empty() { "out of its folder".to_string() } else { format!("to {folder}") };
            self.ws.begin(&format!("Move {} {what}", p.1));
            let to = folder.to_string();
            self.ws.meta_edit(kind, &p.1, |m| m.folder = to);
        }
        if let Some(f) = carries_folder.then(|| r.dnd_release_payload::<FolderDrag>()).flatten() {
            match self.ws.meta_move_folder(&f.0, folder) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => self.ws.set_status(format!("Not moved: {e}")),
            }
        }
    }

    /// A definition (or map) in the browser: its picture and name, opened by a click.
    /// The project's script files, in the Story group.
    fn browser_scripts(&mut self, ui: &mut egui::Ui, filter: &str) {
        let files: Vec<String> = self.ws.script_names().into_iter().map(|(n, _)| n).filter(|n| filter.is_empty() || n.to_lowercase().contains(filter)).collect();
        if files.is_empty() && !filter.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(format!("Scripts ({})", files.len())).id_salt("scripts").open((!filter.is_empty()).then_some(true)).show(ui, |ui| {
            for f in &files {
                let dirty = self.scripts.get(f).is_some_and(|t| t.dirty());
                if ui.selectable_label(false, if dirty { format!("{f} *") } else { f.clone() }).on_hover_text("A file of script functions (Rhai): what events run by name").clicked() {
                    self.asks.push(Ask::Open(Tab::Script(f.clone())));
                }
            }
            // A new file: named, with a first function to write in.
            let id = ui.scope_id().with("new script");
            let mut name: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut name).hint_text("new file").desired_width(110.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the new script"));
                let file = format!("{}.rhai", name.trim().trim_end_matches(".rhai"));
                let ok = !name.trim().is_empty() && rustpg_engine::project::safe_rel(&file) && !file.contains('/') && !files.contains(&file);
                if ui.add_enabled(ok, egui::Button::new("+ New script")).clicked() {
                    let path = self.ws.project.scripts_dir().join(&file);
                    let written = std::fs::create_dir_all(self.ws.project.scripts_dir()).and_then(|_| editor_core::files::write_file(&path, format!("// {file}\n\nfn {}() {{\n}}\n", name.trim().trim_end_matches(".rhai").replace(|c: char| !c.is_alphanumeric(), "_"))));
                    match written {
                        Ok(()) => {
                            self.ws.refresh_refs();
                            self.asks.push(Ask::Open(Tab::Script(file)));
                            name.clear();
                        }
                        Err(e) => self.ws.set_status(format!("{file}: {e}")),
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(id, name));
        });
    }

    fn browser_row(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str, name: &str) {
        let label = if name == id { id.to_string() } else { format!("{name}  ({id})") };
        let is = |key: &str| ui.ctx().data(|d| d.get_temp::<Option<(RefKind, String)>>(egui::Id::unique(key))).flatten().is_some_and(|(k, i)| k == kind && i == id);
        let (front, reveal) = (is("browser front"), is("browser reveal"));
        let clicked = ui
            .horizontal(|ui| {
                if let (true, Some(rs)) = (crate::thumbs::has_pictures(kind), self.rs) {
                    crate::thumbs::boxed(ui, 18.0, || self.thumbs.of(self.ws, rs, kind, id));
                }
                let r = ui.selectable_label(front, label);
                if reveal {
                    r.scroll_to_me(Some(egui::Align::Center));
                    ui.ctx().data_mut(|d| d.remove::<Option<(RefKind, String)>>(egui::Id::unique("browser reveal")));
                }
                // Dragged out of the list: onto a form's field that names one of its kind, onto a
                // folder of the creator's, and what can stand on a map onto one.
                let r = r.interact(egui::Sense::click_and_drag());
                r.dnd_set_drag_payload::<crate::dragref::Payload>((kind, id.to_string()));
                let r = if matches!(kind, RefKind::Character | RefKind::Prop | RefKind::Item | RefKind::Structure) {
                    r.on_hover_text("Click to open it; drag it onto a map to put it down there, onto a folder, or onto a field that names one")
                } else if kind != RefKind::Map {
                    r.on_hover_text(format!("Click to open it; drag it onto a folder, or onto a field that names {}", lower(kind.label())))
                } else {
                    r.on_hover_text(format!("Click to open it; drag it onto a field that names {}", lower(kind.label())))
                };
                let clicked = r.clicked();
                r.context_menu(|ui| {
                    if ui.button("Rename…").clicked() {
                        self.asks.push(Ask::Rename(kind, id.to_string()));
                        ui.close();
                    }
                    let delete = ui.button("Delete…");
                    let delete = if kind == RefKind::Map { delete.on_hover_text("Asks first when another map leads to it or something names it, and says where; never the start map") } else { delete };
                    if delete.clicked() {
                        self.asks.push(Ask::Delete(kind, id.to_string()));
                        ui.close();
                    }
                });
                if let Some((error, text)) = self.marks.problems_of(kind, id).first() {
                    let color = if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                    ui.colored_label(color, "!").on_hover_text(text);
                }
                clicked
            })
            .inner;
        if clicked {
            self.asks.push(Ask::Open(if kind == RefKind::Map { Tab::Map(id.to_string()) } else { Tab::Def(kind, id.to_string()) }));
        }
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        if !self.ws.project_open {
            ui.heading("R(ust)PG Studio");
            if !self.ws.status.0.is_empty() {
                ui.weak(&self.ws.status.0);
            }
            ui.add_space(8.0);
            self.news_banner(ui);
            self.home(ui);
            self.learn(ui);
            return;
        }
        self.news_banner(ui);
        let cfg = &self.ws.project.config;
        ui.heading(&cfg.name);
        ui.weak(said_path(&self.ws.project_location()));
        ui.add_space(8.0);
        ui.strong("Learn by doing");
        ui.weak("Three short tours through the editor: each shows its steps and points at what to click.");
        if let Some(k) = self.pages.tour.offer(ui, self.ws) {
            self.pages.tour.start(self.ws, k);
        }
        ui.add_space(8.0);
        ui.strong("To a playable game");
        let db = &self.ws.project.db;
        let (errors, _) = self.ws.problems.counts();
        let steps: [(&str, bool); 5] = [
            ("A map to start on", self.ws.maps.contains(&cfg.start_map)),
            ("A hero", !cfg.player.is_empty() && db.character(&cfg.player).is_some()),
            ("Somebody to talk to", db.characters.len() > 1),
            ("A quest", !db.quests.is_empty()),
            ("No errors in the project check", self.ws.problems.status() != "-" && errors == 0),
        ];
        // (What is still to do leads to where it is done.)
        let hero_page = editor_core::schema::PAGES.iter().map(|(title, ..)| *title).find(|t| *t == "Hero & party");
        for (k, (text, done)) in steps.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(if done { "[x]" } else { "[ ]" });
                if done {
                    ui.label(text);
                    return;
                }
                let (how, tip) = match k {
                    0 => ("Game", "The Game page names the map the game starts on"),
                    1 => ("Hero & party", "The Hero & party page names the player's character: one of the project's characters (the asset library has heroes to start from)"),
                    2 => ("Asset library", "Ready-made characters to add, or New… makes one"),
                    3 => ("New quest", "A quest with its steps and rewards"),
                    _ => ("Check the project", "Looks for what players would run into"),
                };
                // (Named as what is still to do: a tour of the same name is offered above.)
                let r = ui.link(text).on_hover_text(tip);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Still to do: {text}")));
                if r.clicked() {
                    match k {
                        0 => self.asks.push(Ask::Open(Tab::Settings("Game"))),
                        1 => self.asks.extend(hero_page.map(|p| Ask::Open(Tab::Settings(p)))),
                        2 => self.asks.push(Ask::Library(Some(RefKind::Character))),
                        3 => self.asks.push(Ask::New(Some(RefKind::Quest))),
                        _ => {
                            self.asks.push(Ask::Run("check.problems".into()));
                            self.asks.push(Ask::Open(Tab::Problems));
                        }
                    }
                }
                ui.weak(how);
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // (Named apart from the Play menu and the Problems tab's own button.)
            let play = ui.button("Play");
            play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Play the game"));
            if play.clicked() {
                self.asks.push(Ask::Open(Tab::Play));
            }
            let check = ui.button("Check the project");
            check.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Check the project and list the problems"));
            if check.clicked() {
                self.asks.push(Ask::Run("check.problems".into()));
                self.asks.push(Ask::Open(Tab::Problems));
            }
        });
        // What was worked on last (kept with the project), and the notes on its assets.
        let recent: Vec<Tab> = self.recent.iter().filter_map(|n| tab_named(self.ws, n)).collect();
        if !recent.is_empty() {
            ui.add_space(8.0);
            ui.strong("Last worked on");
            ui.horizontal_wrapped(|ui| {
                for tab in recent {
                    let title = tab.title(self.ws);
                    let r = ui.link(&title);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Worked on last: {title}")));
                    if r.clicked() {
                        self.asks.push(Ask::Open(tab));
                    }
                }
            });
        }
        let notes: Vec<(RefKind, String, String)> = self
            .ws
            .meta
            .assets
            .iter()
            .filter(|(_, m)| !m.notes.trim().is_empty())
            .filter_map(|(key, m)| {
                let (kind, id) = key.split_once(':')?;
                let kind = RefKind::parse(kind)?;
                (kind == RefKind::Map && self.ws.maps.iter().any(|x| x == id) || self.ws.project.db.has(kind, id)).then(|| (kind, id.to_string(), m.notes.trim().to_string()))
            })
            .collect();
        if !notes.is_empty() {
            ui.add_space(8.0);
            ui.strong("Notes");
            for (kind, id, text) in notes {
                ui.horizontal(|ui| {
                    let r = ui.link(format!("{}: {id}", kind.label()));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Notes of {} {id}", lower(kind.label()))));
                    if r.clicked() {
                        self.asks.push(Ask::Open(if kind == RefKind::Map { Tab::Map(id.clone()) } else { Tab::Def(kind, id.clone()) }));
                    }
                    let first = text.lines().next().unwrap_or_default().to_string();
                    let more = text.lines().count() > 1;
                    ui.add(egui::Label::new(if more { format!("{first} …") } else { first }).truncate()).on_hover_text(&text);
                });
            }
        }
        // Where ready-made assets are: the asset library, with the ways to it.
        ui.add_space(8.0);
        ui.strong("Ready-made assets");
        ui.horizontal_wrapped(|ui| {
            ui.label("The asset library holds characters and monsters, props, items, spells, sounds and more, to take into this game many at once (all the spells of level 3, say).");
            let r = ui.link("Open the asset library");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Open the asset library"));
            if r.clicked() {
                self.asks.push(Ask::Library(None));
            }
        });
        let key = self.prefs.key("assets.library");
        ui.weak(format!("Also Assets › Asset library{}, From the library… at the top of the Project browser, and Add from the library… on each kind's page.", if key.is_empty() { String::new() } else { format!(" ({key})") }));
        ui.add_space(8.0);
        ui.strong("In this project");
        ui.label(count_of(self.ws.maps.len(), RefKind::Map.label()));
        for (kind, list) in self.lists {
            if !list.is_empty() {
                ui.label(count_of(list.len(), kind.label()));
            }
        }
        // Other projects: another one in this window, or none.
        ui.add_space(8.0);
        egui::CollapsingHeader::new("Another project").id_salt("home").default_open(false).show(ui, |ui| {
            if ui.button("Close this project").on_hover_text("Back to the start, with no project open").clicked() {
                self.asks.push(Ask::CloseProject);
            }
            ui.add_space(6.0);
            self.home(ui);
        });
    }

    /// The home screen's last part: the manual, what is new in this version, the asset library
    /// with the starter library this editor has. (The tours want a project: the Overview
    /// offers them.)
    fn learn(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.strong("Learn");
        ui.horizontal_wrapped(|ui| {
            if ui.link("The Creator's Manual").on_hover_text("Every part of the editor and of the game, in the Help tab (F1 opens the part for the tab in front)").clicked() {
                self.asks.push(Ask::Open(Tab::Help));
            }
            ui.add_space(12.0);
            let news = format!("What's new in {}", editor_core::manual::VERSION);
            if ui.link(&news).on_hover_text("What changed in this version of the editor, in the Help tab").clicked() {
                self.asks.push(Ask::News);
            }
            ui.add_space(12.0);
            if ui.link("The asset library").on_hover_text("Ready-made assets to take into a game, the packs installed and where more come from").clicked() {
                self.asks.push(Ask::Open(Tab::Library));
            }
        });
        // (Where its starter library comes from: it fills a new asset library and is updated as a pack.)
        ui.weak(match editor_core::starter::found() {
            Some((_, version)) => format!("This editor has the starter library {version}: the Library tab installs and updates it."),
            None => "This editor has no starter library: the Library tab downloads it.".to_string(),
        });
    }

    /// After an update: this editor is newer than the one that ran here last.
    fn news_banner(&mut self, ui: &mut egui::Ui) {
        if !*self.news {
            return;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("The editor was updated to {}.", editor_core::manual::VERSION));
                if ui.button("What's new").on_hover_text("What changed, in the Help tab (it stays there to read later)").clicked() {
                    self.asks.push(Ask::News);
                }
                if ui.small_button("Not now").on_hover_text("Puts this away. What's new stays at the end of the Help tab's chapters.").clicked() {
                    self.asks.push(Ask::NewsSeen);
                }
            });
        });
        ui.add_space(8.0);
    }

    fn play_tab(&mut self, ui: &mut egui::Ui) {
        if self.play.is_none() && self.play_error.is_none() && self.ws.project_open {
            // (Making the game takes the pictures and models loaded here (render::shared) and
            // reads its sounds and scripts: the window stands still for a moment. What it does is
            // drawn first, so the wait is explained.)
            let said = egui::Id::unique("play tab: starting");
            if !ui.data(|d| d.get_temp::<bool>(said).unwrap_or(false)) {
                ui.data_mut(|d| d.insert_temp(said, true));
                ui.centered_and_justified(|ui| ui.label(egui::RichText::new("Starting the game…").heading()));
                ui.ctx().request_repaint();
                return;
            }
            ui.data_mut(|d| d.remove::<bool>(said));
            match PlayView::open(&self.ws.project.root, self.start.clone()) {
                Ok(mut p) => {
                    if let Some(tried) = self.try_next.take() {
                        p.raise_soon(tried);
                    }
                    self.ws.seen.started();
                    *self.play = Some(p);
                    self.ws.perf_memory("play_game_made");
                }
                Err(e) => *self.play_error = Some(format!("{e:#}")),
            }
        }
        match (self.play.as_mut(), self.rs) {
            (Some(p), Some(rs)) => {
                let setup = self.ws.test_setup();
                let summary = if setup == Default::default() { String::new() } else { setup.summary() };
                let asks = p.show(ui, rs, &summary);
                // (What the running game shows, for the tours: a dialog, a quest taken.)
                self.ws.seen.frame(p.world());
                for ask in asks {
                    use crate::play::PlayAsk;
                    self.asks.push(match ask {
                        PlayAsk::Again => Ask::Play(PlayFrom::Again),
                        PlayAsk::FromTitle => Ask::Play(PlayFrom::Title),
                        PlayAsk::FromStart => Ask::Play(PlayFrom::Start),
                        PlayAsk::OwnWindow => Ask::PlayWindow,
                        // What was clicked in the game: its place on its map when it is placed
                        // there, else (spawned in play) what it is.
                        PlayAsk::Open(p) => Ask::Open(Tab::Def(editor_core::mapedit::kind_ref(p.kind), p.def)),
                        PlayAsk::Place(p) => Ask::GoTo(Target::Entity(p.map, p.uid)),
                        PlayAsk::ScriptError(e) => match self.ws.script_error_place(&e) {
                            Some((path, at)) => Ask::GoTo(Target::Script(path, at)),
                            None => {
                                self.ws.set_status(format!("That error names no place in the scripts: {}", e.lines().next().unwrap_or("")));
                                continue;
                            }
                        },
                        PlayAsk::KeepSetup(setup) => {
                            self.ws.set_status(format!("The test setup: {}", setup.summary()));
                            self.ws.set_test_setup(*setup);
                            continue;
                        }
                        PlayAsk::ForgetSetup => {
                            self.ws.set_test_setup(Default::default());
                            self.ws.set_status("The test setup is forgotten");
                            continue;
                        }
                        PlayAsk::EditSetup => Ask::TestSetup,
                    });
                }
            }
            _ => {
                ui.colored_label(ui.visuals().error_fg_color, self.play_error.clone().unwrap_or_else(|| "The game can't run here.".into()));
                if ui.button("Try again").clicked() {
                    self.asks.push(Ask::Play(PlayFrom::Again));
                }
            }
        }
    }

    fn problems(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Check the project").clicked() {
                self.asks.push(Ask::Run("check.problems".into()));
            }
            let (e, w) = self.ws.problems.counts();
            ui.label(if self.ws.problems.status() == "-" { "Not checked yet".to_string() } else { format!("{}, {}", count_of(e, "error"), count_of(w, "warning")) });
        });
        // (Checking everything takes a moment: it is done when asked, and what changed since
        // the last check is said, its list dimmed.)
        let outdated = self.ws.problems.built && self.ws.problems.stale;
        if outdated {
            ui.horizontal(|ui| {
                ui.label("The project changed since this check.");
                if ui.button("Check again").clicked() {
                    self.asks.push(Ask::Run("check.problems".into()));
                }
            });
        }
        ui.separator();
        if outdated {
            ui.multiply_opacity(0.5);
        }
        // Nothing listed: why, and what to do.
        if self.ws.problems.list.is_empty() {
            if self.ws.problems.status() == "-" {
                ui.weak("The check looks through everything for what players would run into: a door that leads nowhere, a quest nobody gives, a script that doesn't compile. What it finds is listed here, each with the way to its place.");
            } else {
                ui.label("Nothing was found: the check has nothing to say against this game.");
                ui.weak("It looks for what is broken, not for what is missing in the story: play it too.");
                if ui.button("Play").clicked() {
                    self.asks.push(Ask::Play(PlayFrom::Title));
                }
            }
            return;
        }
        // (What the library has is only known once it is read: when something is missing.)
        if self.ws.problems.list.iter().any(|p| p.missing().is_some()) {
            self.ws.lib.ensure_loaded();
        }
        // (A plugin too new for this engine: the library may have one it runs.)
        let library_apis = if self.ws.problems.list.iter().any(|p| p.text.contains("needs script API")) { self.ws.library_plugin_apis() } else { Vec::new() };
        let mut quick: Option<editor_core::problems::QuickFix> = None;
        let (mut go, mut fix, mut choose, mut unfold) = (None, None, None, None);
        let groups = self.ws.problems.groups();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Errors first, then warnings, each by where they are, with how many; many of a kind
            // are folded after the first ones.
            for (sev, area, of, folded) in groups {
                let total = of.len() + folded.iter().map(|(_, n)| n).sum::<usize>();
                let what = match (sev, total) {
                    (editor_core::problems::Severity::Error, 1) => "1 error".to_string(),
                    (editor_core::problems::Severity::Error, n) => format!("{n} errors"),
                    (_, 1) => "1 warning".to_string(),
                    (_, n) => format!("{n} warnings"),
                };
                egui::CollapsingHeader::new(format!("{}: {what}", area.label())).id_salt(("problems of", area.name(), sev.name())).default_open(true).show(ui, |ui| {
                    for p in of {
                        ui.horizontal_wrapped(|ui| {
                            let color = if p.severity == editor_core::problems::Severity::Error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                            ui.colored_label(color, p.severity.name());
                            if ui.link(&p.place).on_hover_text("Go there").clicked() {
                                go = Some(p.target.clone());
                            }
                            // (Paths in it with the home folder as `~`, as the status line says them.)
                            ui.label(editor_core::files::said_text(&p.text));
                            // A broken reference: what is missing can be made, or taken from the library.
                            if let Some((kind, id)) = p.missing().filter(|(k, _)| k.is_def()) {
                                let what = lower(kind.label());
                                if self.ws.lib.lib.as_ref().is_some_and(|l| l.db.has(kind, &id)) && ui.small_button("Take it from the library").on_hover_text(format!("The library has a {what} \"{id}\": it comes with what it needs")).clicked() {
                                    fix = Some((kind, id.clone(), Fix::Library));
                                }
                                if ui.small_button("Create it").on_hover_text(format!("Makes an empty {what} \"{id}\" and opens it to fill in")).clicked() {
                                    fix = Some((kind, id.clone(), Fix::Create));
                                }
                                // One that exists instead, everywhere the missing one is named.
                                let known: Vec<String> = self.lists.iter().find(|(k, _)| *k == kind).map_or(Vec::new(), |(_, l)| l.iter().map(|(i, _)| i.clone()).collect());
                                if !known.is_empty() {
                                    let picked = ui.push_id(("use another", &p.place, &id), |ui| name_menu(ui, "Use another…", &format!("Search the {}", lower(&plural(kind.label()))), &known, None)).inner;
                                    if let Some(to) = picked {
                                        fix = Some((kind, id, Fix::Another(to)));
                                    }
                                }
                            }
                            // A fix of one step (a spawn point added, a plugin switched off).
                            for q in p.quick_fixes(&library_apis) {
                                if ui.small_button(q.label()).on_hover_text(q.help()).clicked() {
                                    quick = Some(q);
                                }
                            }
                            // A setting to choose (the player character, the start map): from the
                            // project's own.
                            if let Some(c) = p.choice() {
                                let known: Vec<String> = match c.kind() {
                                    RefKind::Map => self.ws.maps.clone(),
                                    k => self.lists.iter().find(|(l, _)| *l == k).map_or(Vec::new(), |(_, l)| l.iter().map(|(i, _)| i.clone()).collect()),
                                };
                                if known.is_empty() {
                                    ui.weak(format!("(the project has no {} to choose yet)", lower(&plural(c.kind().label()))));
                                } else if let Some(to) = ui.push_id(("choose one", &p.text), |ui| name_menu(ui, "Choose one…", &format!("Search the {}", lower(&plural(c.kind().label()))), &known, None)).inner {
                                    choose = Some((c, to));
                                }
                            }
                        });
                    }
                    for (kind, n) in &folded {
                        if ui.push_id(("unfold", kind), |ui| ui.small_button(format!("and {n} more of this kind"))).inner.on_hover_text("Shows them all").clicked() {
                            unfold = Some(kind.clone());
                        }
                    }
                });
            }
        });
        if let Some(kind) = unfold {
            self.ws.problems.unfolded.insert(kind);
        }
        if let Some(target) = go {
            self.go(&target);
        }
        if let Some(q) = quick {
            match self.ws.quick_fix(&q) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => crate::toasts::refuse(format!("Not fixed: {e}")),
            }
        }
        if let Some((c, to)) = choose {
            match self.ws.choose_setting(c, &to) {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                }
                Err(e) => {
                    crate::toasts::refuse(format!("Not fixed: {e}"));
                    self.ws.set_status(format!("Not fixed: {e}"));
                }
            }
        }
        if let Some((kind, id, how)) = fix {
            let (r, open) = match &how {
                Fix::Library => (self.ws.add_missing_from_library(kind, &id), Some(id.clone())),
                Fix::Create => (self.ws.create_missing(kind, &id), Some(id.clone())),
                // (Everything that named the missing one names this one: nothing new to open.)
                Fix::Another(to) => (self.ws.use_another(kind, &id, to), None),
            };
            match r {
                Ok(said) => {
                    crate::toasts::say(&said);
                    self.ws.set_status(said);
                    self.asks.extend(open.map(|id| Ask::Open(Tab::Def(kind, id))));
                }
                Err(e) => {
                    crate::toasts::refuse(format!("Not fixed: {e}"));
                    self.ws.set_status(format!("Not fixed: {e}"));
                }
            }
        }
    }

    fn history(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.ws.can_undo(), egui::Button::new("Undo")).clicked() {
                self.asks.push(Ask::Run("edit.undo".into()));
            }
            if ui.add_enabled(self.ws.can_redo(), egui::Button::new("Redo")).clicked() {
                self.asks.push(Ask::Run("edit.redo".into()));
            }
        });
        ui.separator();
        for c in self.ws.timeline.undone.iter() {
            ui.weak(format!("(undone) {} · {}", c.label, c.at.describe()));
        }
        for c in self.ws.timeline.done.iter().rev() {
            ui.label(format!("{} · {}", c.label, c.at.describe()));
        }
        if self.ws.timeline.done.is_empty() && self.ws.timeline.undone.is_empty() {
            ui.weak("Nothing was changed yet. Every change shows here, newest first, and can be undone.");
        }
    }

    fn definition(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let key = (kind, id.to_string());
        let Some(saved) = self.ws.def_value(kind, id) else {
            self.forms.remove(&key);
            ui.weak(format!("{} \"{id}\" is gone (renamed or deleted).", kind.label()));
            return;
        };
        ui.horizontal(|ui| {
            if let (true, Some(rs)) = (crate::thumbs::has_pictures(kind), self.rs) {
                crate::thumbs::boxed(ui, 56.0, || self.thumbs.of(self.ws, rs, kind, id));
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.heading(saved.get("name").or(saved.get("title")).and_then(|n| n.as_str()).filter(|n| !n.is_empty()).unwrap_or(id));
                    ui.weak(format!("{} · {id}", kind.label()));
                });
                self.definition_buttons(ui, kind, id);
                self.meta_row(ui, kind, id);
            });
        });
        self.notes(ui, kind, id);
        // (A quest's designer below says what the check found of it, with its own worries: once.)
        let listed = if kind == RefKind::Quest { &[][..] } else { self.marks.problems_of(kind, id) };
        for (error, text) in listed.iter().take(6) {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, if *error { "Error" } else { "Warning" });
                ui.label(text);
            });
        }
        if self.marks.is_unused(kind, id) {
            ui.weak("Nothing uses it (no other definition, map, setting or script names it).");
        }
        if self.ws.usages.of.as_ref().is_some_and(|(k, i)| *k == kind && i == id) {
            egui::CollapsingHeader::new("Used by").default_open(true).show(ui, |ui| {
                for u in &self.ws.usages.list {
                    if ui.link(format!("{}: {}", u.target.describe(), u.label)).clicked() {
                        match &u.target {
                            Target::Def(k, i) => self.asks.push(Ask::Open(Tab::Def(*k, i.clone()))),
                            Target::Map(m) | Target::MapTriggers(m) | Target::Entity(m, _) | Target::Zone(m, _) => self.asks.push(Ask::Open(Tab::Map(m.clone()))),
                            _ => {}
                        }
                    }
                }
            });
        }
        ui.separator();
        if crate::iconblock::has_icon(kind) {
            let pages = &mut *self.pages;
            pages.icons.show(ui, self.ws, self.rs.map(|rs| (&mut *self.thumbs, rs)), &mut pages.pixels, kind, id);
            ui.separator();
        }
        if kind == RefKind::Cutscene {
            self.timeline(ui, id);
            ui.separator();
        }
        if kind == RefKind::Prop {
            let stage = self.pages.stages.entry(id.to_string()).or_default();
            stage.show(ui, self.ws, self.rs, self.thumbs, id);
            if std::mem::take(&mut stage.wants_art) {
                self.asks.push(Ask::Art(RefKind::Prop, id.to_string()));
            }
            ui.separator();
        }
        if kind == RefKind::Item {
            self.pages.item_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Quest {
            if let Some(t) = crate::questshop::show(ui, self.ws, id) {
                self.asks.push(Ask::GoTo(t));
            }
            ui.separator();
        }
        if kind == RefKind::Animation {
            self.pages.anim_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Character {
            let figure = self.pages.figures.entry(id.to_string()).or_default();
            figure.show(ui, self.ws, self.rs, self.thumbs, id);
            if let Some((map, uid)) = figure.go_to.take() {
                self.asks.push(Ask::GoTo(Target::Entity(map, uid)));
            }
            ui.separator();
        }
        if kind == RefKind::Model {
            self.pages.model_stages.entry(id.to_string()).or_default().show(ui, self.ws, self.rs, self.thumbs, id);
            ui.separator();
        }
        if kind == RefKind::Material {
            self.pages.pixels.entry(material_key(id)).or_insert_with(crate::pixeledit::PixelEdit::of_material).show(ui, self.ws, id, None);
            ui.separator();
        }
        if kind == RefKind::Sound {
            self.pages.sounds.entry(id.to_string()).or_default().show(ui, self.ws, id);
            ui.separator();
        }
        if kind == RefKind::Spell {
            self.pages.spells.entry(id.to_string()).or_default().show(ui, self.ws, id);
            ui.separator();
        }
        if kind == RefKind::Texture {
            let stage = self.pages.textures.entry(id.to_string()).or_default();
            stage.show(ui, self.ws, self.rs, self.thumbs, id);
            let frame = stage.frame;
            self.pages.pixels.entry(id.to_string()).or_default().show(ui, self.ws, id, frame);
            ui.separator();
        }
        // What the project check found wrong, marked at its fields.
        crate::form::set_problems(self.field_problems(kind, id));
        // (Pickers offer what the asset library has, too: *From library…*.)
        self.ws.lib.ensure_loaded();
        crate::form::library_of(self.ws.lib.lib.as_ref());
        // The form shows what was typed last, also while that isn't a valid definition yet.
        let mut value = self.forms.get(&key).map_or_else(|| saved.clone(), |(v, _)| v.clone());
        let pass = ui.ctx().cumulative_pass_nr();
        let lib = self.rs.and_then(|rs| self.pages.library.form_pictures(self.ws, rs, pass));
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        // (A tab narrower than a form's labels and fields: its rows shrink to it, as the
        // Inspector's do, rather than run off its right edge.)
        let was_narrow = crate::form::is_narrow(ui.ctx());
        crate::form::set_narrow(ui.ctx(), was_narrow || ui.available_width() < crate::form::NARROW_BELOW);
        // (A prop's or a character's events are tried for a placed one of it: *Try it*.)
        let tryable = matches!(kind, RefKind::Prop | RefKind::Character);
        crate::sheet::set_tryable(ui.ctx(), tryable);
        // (Whether the player's class is taken from the hero's form: said where one would add it.)
        let player = kind == RefKind::Character && self.ws.project.config.player == id;
        let creator = self.ws.project.config.creation.enabled;
        crate::form::set_field_note(ui.ctx(), player.then(|| crate::form::FieldNote { key: "class", text: player_class_note(creator) }));
        let changed = match editor_core::schema::of_kind(kind) {
            // (A world map's places and routes are drawn on its picture, each with its own form.)
            Some(node) if kind == RefKind::WorldMap => crate::form::sections_ui(ui, &mut cx, node, &mut value, editor_core::schema::WORLD_MAP_OWN_SECTIONS),
            Some(node) => crate::form::definition_ui(ui, &mut cx, node, &mut value),
            None => crate::form::value_ui(ui, kind.label(), &mut value),
        };
        crate::form::set_field_note(ui.ctx(), None);
        crate::sheet::set_tryable(ui.ctx(), false);
        let tried = crate::sheet::take_tried(ui.ctx()).filter(|_| tryable);
        crate::form::set_narrow(ui.ctx(), was_narrow);
        crate::form::set_problems(Vec::new());
        let said = std::mem::take(&mut cx.said);
        for ask in cx.asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        if changed {
            match crate::form::take(self.ws, kind, id, value.clone(), &said) {
                Ok(()) => {
                    self.forms.remove(&key);
                }
                Err(e) => {
                    self.forms.insert(key.clone(), (value, e));
                }
            }
        }
        if let Some((_, why)) = self.forms.get(&key) {
            ui.separator();
            ui.colored_label(ui.visuals().error_fg_color, format!("Not taken yet: {why}"));
            if ui.button("Back to how it was").clicked() {
                self.forms.remove(&key);
            }
        }
        if let Some((on, k)) = tried {
            self.try_definition(kind, id, on, k);
        }
    }

    /// *Try it* on event `k` of definition `id` (a prop or a character), in its own tab: played
    /// for a placed one of it (on the start map first), the hero beside it, that event alone
    /// raised. Without a placed one, for a stand-in of it put beside the hero on the start map,
    /// in the running game alone.
    fn try_definition(&mut self, kind: RefKind, id: &str, on: serde_json::Value, k: usize) {
        let Some(ek) = editor_core::mapedit::entity_kind(kind) else { return };
        let Ok(trigger) = serde_json::from_value::<rustpg_engine::events::TriggerOn>(on.clone()) else { return };
        let name = self.ws.def_label(ek, id);
        // (The form shows what was typed last: the event tried is the definition's as saved.)
        if self.ws.project.db.def_triggers(ek, id).get(k).is_none_or(|t| t.on != trigger) {
            crate::toasts::refuse("Try it plays the definition as it is: let the change be taken first");
            return;
        }
        let none = |_: RefKind, _: &str| None;
        let when = editor_core::events::trigger_summary(&on, &none);
        let at = Some(rustpg_engine::runtime::EventAt::Definition(k));
        let Some((map, uid, tile)) = self.ws.placed_one(ek, id) else {
            // Placed nowhere: on the start map, a stand-in of it beside the hero (in that game
            // alone: the project doesn't change).
            let Some((map, tile)) = self.ws.start_tile() else {
                let said = format!("{name} isn't placed on any map, and the start map can't be played: Try it needs a map to put a stand-in on");
                crate::toasts::refuse(said.clone());
                self.ws.set_status(said);
                return;
            };
            let what = format!("when {when} ({name}); its definition's event {}, for a stand-in beside the hero on {map} (it is placed nowhere)", k + 1);
            let tried = crate::play::Tried { on: trigger, owner: rustpg_engine::runtime::EventOwner::Map, at, what, stand_in: Some((ek, id.to_string())) };
            self.asks.push(Ask::Try(map, tile, Box::new(tried)));
            return;
        };
        let what = format!("when {when} ({name}); its definition's event {}, for the one on {map}", k + 1);
        let tried = crate::play::Tried { on: trigger, owner: rustpg_engine::runtime::EventOwner::Entity(uid), at, what, stand_in: None };
        self.asks.push(Ask::Try(map, tile, Box::new(tried)));
    }

    /// The problems the project check found in a definition, each at the field it is about
    /// (those no field can be told of stay in the header alone).
    fn field_problems(&self, kind: RefKind, id: &str) -> Vec<crate::form::FieldProblem> {
        let here = Target::Def(kind, id.to_string());
        self.ws
            .problems
            .list
            .iter()
            .filter(|p| p.target == here)
            .filter_map(|p| {
                let pointer = self.ws.problem_field(p)?;
                let missing = p.missing().filter(|(k, _)| k.is_def());
                let library = missing.as_ref().is_some_and(|(k, i)| self.ws.lib.lib.as_ref().is_some_and(|l| l.db.has(*k, i)));
                Some(crate::form::FieldProblem { pointer, error: p.severity == editor_core::problems::Severity::Error, text: editor_core::files::said_text(&p.text), missing, library })
            })
            .collect()
    }

    /// The creator's own order for an asset: favourite, folder, tags.
    fn meta_row(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let m = self.ws.meta.of(kind, id).cloned().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let mut favourite = m.favorite;
            if ui.toggle_value(&mut favourite, "Favourite").on_hover_text("Favourites are listed first in the Project browser").changed() {
                self.ws.meta_edit(kind, id, |m| m.favorite = favourite);
            }
            ui.separator();
            ui.weak("Folder");
            let folder = if m.folder.is_empty() { "none".to_string() } else { m.folder.clone() };
            if let Some(new) = name_menu(ui, &folder, "A folder: Village/People", &self.ws.meta.folders(), Some("No folder")).filter(|f| *f != m.folder) {
                self.ws.meta_edit(kind, id, |m| m.folder = new);
            }
            ui.separator();
            ui.weak("Tags");
            for tag in &m.tags {
                if ui.small_button(format!("{tag}  x")).on_hover_text("Take this tag away").clicked() {
                    self.ws.meta_edit(kind, id, |m| m.tags.retain(|t| t != tag));
                }
            }
            let others: Vec<String> = self.ws.meta.tags().into_iter().filter(|t| !m.tags.iter().any(|x| x.eq_ignore_ascii_case(t))).collect();
            if let Some(tag) = name_menu(ui, "+ Tag", "A tag of your own", &others, None) {
                self.ws.meta_edit(kind, id, |m| m.tags.push(tag));
            }
        });
    }

    /// The creator's notes on an asset (kept when the field is left).
    fn notes(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        let noted = self.ws.meta.of(kind, id).map(|m| m.notes.clone()).unwrap_or_default();
        egui::CollapsingHeader::new(if noted.is_empty() { "Notes".to_string() } else { format!("Notes: {}", noted.lines().next().unwrap_or("").chars().take(60).collect::<String>()) }).id_salt("notes").show(ui, |ui| {
            let bid = ui.scope_id().with("text");
            let mut text: String = ui.data_mut(|d| d.get_temp(bid)).unwrap_or_else(|| noted.clone());
            let r = ui.add(egui::TextEdit::multiline(&mut text).hint_text("Notes for yourself: what it is for, what is still to do. The game doesn't see them.").desired_rows(3).desired_width(520.0));
            if r.lost_focus() {
                self.ws.meta_edit(kind, id, |m| m.notes = text.trim_end().to_string());
                ui.data_mut(|d| d.remove::<String>(bid));
            } else if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(bid, text));
            }
        });
    }

    /// A page of the game's settings: the form of its fields of the project's settings.
    fn settings(&mut self, ui: &mut egui::Ui, page: &str) {
        let Some((title, about, fields)) = editor_core::schema::PAGES.iter().find(|(t, ..)| *t == page) else { return };
        ui.horizontal(|ui| {
            ui.heading(*title);
            ui.weak(*about);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(self.show_all, "Show all fields");
            });
        });
        // *Find a setting*, on any page.
        if let Some(hit) = self.pages.find_setting.show(ui) {
            self.asks.push(Ask::GoTo(Target::Setting(hit.pointer)));
        }
        ui.separator();
        // The Languages page: the translations before the settings.
        if page == "Languages" {
            if let Some(crate::langpage::Want::PlayIn(code, now)) = self.pages.langs.show(ui, self.ws, self.play_lang) {
                self.asks.push(Ask::PlayIn(code, now));
            }
        }
        // Title & menus: the title screen as the game draws it, before its fields.
        if page == "Title & menus" {
            let mut stop = false;
            self.pages.title_preview.show(ui, self.ws, self.rs, self.play.is_some(), &mut stop);
            if stop {
                *self.play = None;
            }
        }
        // Scripts & plugins: the plugins, then the hooks with their functions.
        if page == "Scripts & plugins" {
            self.pages.plugins.show(ui, self.ws, self.lists);
            // (A new hook function goes into hooks.rhai: not while a tab of it has changes of its own.)
            let unsaved: Vec<std::path::PathBuf> = self.scripts.values().filter(|t| t.dirty()).map(|t| t.path.clone()).collect();
            crate::gamepages::hooks(ui, self.ws, &unsaved);
        }
        // Game: where it starts, picked among the start map's spawn points.
        if page == "Game" {
            let mut show = None;
            crate::gamepages::start(ui, self.ws, &mut show);
            if let Some(map) = show {
                self.asks.push(Ask::Open(Tab::Map(map)));
            }
            ui.separator();
        }
        // World: the factions as a table of how they stand to each other.
        if page == "World" {
            crate::gamepages::factions(ui, self.ws);
        }
        // Hero & party: where the hero's class, level and scores come from, and the way there.
        if page == "Hero & party" {
            let player = self.ws.project.config.player.clone();
            ui.horizontal_wrapped(|ui| {
                ui.weak(if self.ws.project.config.creation.enabled {
                    "The character creator gives the hero's race, class and scores. Turned off, a new game takes them (race, class, level, stat block, equipment) from the player's character."
                } else {
                    "The character creator is off: a new game takes the hero's race, class, level, stat block and equipment from the player's character."
                });
                if self.ws.project.db.character(&player).is_some() && ui.button("Open the player's character").clicked() {
                    self.asks.push(Ask::Open(Tab::Def(RefKind::Character, player.clone())));
                }
            });
            ui.separator();
        }
        let mut value = self.ws.config_value();
        let pass = ui.ctx().cumulative_pass_nr();
        let lib = self.rs.and_then(|rs| self.pages.library.form_pictures(self.ws, rs, pass));
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        let changed = crate::form::page_ui(ui, &mut cx, editor_core::schema::project(), &mut value, fields);
        let step = cx.said.words().map_or_else(|| "Game settings changed".to_string(), |w| format!("Game settings: {w}"));
        for ask in cx.asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        if changed {
            self.ws.begin(&step);
            if let Err(e) = self.ws.set_config_value(value) {
                self.ws.set_status(e);
            }
        }
    }

    /// What can be done with a definition as a whole.
    fn definition_buttons(&mut self, ui: &mut egui::Ui, kind: RefKind, id: &str) {
        // (Beside a canvas the form is narrow: the buttons wrap.)
        let wide = ui.available_width() > 620.0;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Rename…").on_hover_text("Its name, and under More its id (every place that names it follows)").clicked() {
                self.asks.push(Ask::Rename(kind, id.to_string()));
            }
            if ui.button("Duplicate…").clicked() {
                self.asks.push(Ask::Palette(format!("defs.duplicate {} {id} ", kind.name())));
            }
            if ui.button("Delete…").on_hover_text("Asks first when something uses it, and says where").clicked() {
                self.asks.push(Ask::Delete(kind, id.to_string()));
            }
            if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Share…").on_hover_text("Writes it as a pack file with what it needs (pictures, sounds, models, the script functions its events call), under your name and a licence: to give to others, or to offer from a web address").clicked() {
                self.asks.push(Ask::Share(vec![(kind, id.to_string())]));
            }
            if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Send to library").on_hover_text("Puts it into the asset library with what it needs (pictures, sounds, models, the script functions its events call), for your other projects. When the library has it, or something it needs, in another version, you are asked whether to replace that or add copies.").clicked() {
                self.pages.library.send(self.ws, vec![(kind, id.to_string())]);
            }
            if ui.button("Find usages").clicked() {
                self.asks.push(Ask::Run(format!("find.usages {} {id}", kind.name())));
            }
            let art = match kind {
                RefKind::Prop => Some("A 3D model of this prop, made by Meshy from its picture and a description"),
                RefKind::Item => Some("A 3D model of this item for characters' hands, made by Meshy from its icon"),
                RefKind::Character => Some("A dialog portrait of this character, drawn by Meshy"),
                RefKind::Model if self.ws.project.db.model(id).is_some_and(|m| m.part.is_none() && m.rig.is_none()) => Some("More animations for this model from Meshy's library"),
                _ => None,
            };
            if let Some(tip) = art {
                if ui.button("Generate art…").on_hover_text(format!("{tip}. Opens Generate art with it filled in: nothing is spent before you say so there.")).clicked() {
                    self.asks.push(Ask::Art(kind, id.to_string()));
                }
            }
            if self.ws.usages.of.as_ref().is_some_and(|(k, i)| *k == kind && i == id) {
                ui.label(count_of(self.ws.usages.list.len(), "usage"));
            }
            let hint = "Also the fields that are rarely needed: values from before the SRD rules, data other tools edit";
            if wide {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(self.show_all, "Show all fields").on_hover_text(hint);
                });
            } else {
                ui.checkbox(self.show_all, "Show all fields").on_hover_text(hint);
            }
        });
    }

    /// Everything of a kind: cards with pictures (or a plain list), filtered by what is typed.
    fn kind(&mut self, ui: &mut egui::Ui, kind: RefKind) {
        let all: &[(String, String)] = self.lists.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, l)| l.as_slice());
        let (fid, lid) = (ui.scope_id().with("filter"), egui::Id::unique(("kind as list", kind.name())));
        let mut filter: String = ui.data_mut(|d| d.get_temp(fid).unwrap_or_default());
        let pictures = crate::thumbs::has_pictures(kind) && self.rs.is_some();
        // 0 = cards with pictures, 1 = a list, 2 = a table with a column per field.
        let mut view: u8 = ui.data_mut(|d| d.get_persisted(lid).unwrap_or(if pictures { 0 } else { 1 }));
        if view == 0 && !pictures {
            view = 1;
        }
        ui.horizontal(|ui| {
            ui.heading(plural(kind.label()));
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Filter").desired_width(220.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Filter the {}", lower(&plural(kind.label())))));
            if pictures {
                ui.selectable_value(&mut view, 0, "Pictures");
            }
            ui.selectable_value(&mut view, 1, "List");
            ui.selectable_value(&mut view, 2, "Table").on_hover_text("A column per field: compare, sort and change many at once");
            if ui.button(format!("+ New {}", lower(kind.label()))).clicked() {
                self.asks.push(Ask::New(Some(kind)));
            }
            if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Add from the library…").on_hover_text(format!("The asset library's {}: filtered by what they are about, many ticked at once, added with what they need", lower(&plural(kind.label())))).clicked() {
                self.asks.push(Ask::Library(Some(kind)));
            }
        });
        // Only the ones something is wrong with, or the ones nothing uses.
        let with_problems = all.iter().filter(|(id, _)| !self.marks.problems_of(kind, id).is_empty()).count();
        let wid = ui.scope_id().with("which");
        let mut which: u8 = ui.data_mut(|d| d.get_temp(wid).unwrap_or(0));
        ui.horizontal_wrapped(|ui| {
            ui.weak("Show");
            ui.selectable_value(&mut which, 0, "all");
            let checked = self.ws.problems.built;
            let label = if checked { format!("with problems ({with_problems})") } else { "with problems…".to_string() };
            if ui.selectable_value(&mut which, 1, label).on_hover_text("What the project check found wrong").clicked() && !checked {
                self.asks.push(Ask::Run("check.problems".into()));
            }
            // (The kinds with files of their own, what the clean-up of unused files looks at, and
            // what is placed on maps.)
            if matches!(kind, RefKind::Texture | RefKind::Model | RefKind::Sound | RefKind::Material | RefKind::Font | RefKind::Item | RefKind::Prop | RefKind::Character) {
                let label = match &self.marks.unused {
                    Some(_) => format!("unused ({})", all.iter().filter(|(id, _)| self.marks.is_unused(kind, id)).count()),
                    None => "unused…".to_string(),
                };
                if ui.selectable_value(&mut which, 2, label).on_hover_text("What no other definition, map, setting or script names").clicked() && self.marks.unused.is_none() {
                    self.asks.push(Ask::FindUnused);
                }
            } else if which == 2 {
                which = 0;
            }
        });
        let marks = self.marks;
        let shown = |id: &str| match which {
            1 => !marks.problems_of(kind, id).is_empty(),
            2 => marks.is_unused(kind, id),
            _ => true,
        };
        // What they are: one category at a time, or all.
        let cats = self.cats.get(&kind);
        let groups = categories_of(cats, all);
        let cid = ui.scope_id().with("category");
        let mut category: String = ui.data_mut(|d| d.get_temp(cid).unwrap_or_default());
        if groups.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(category.is_empty(), format!("All ({})", all.len())).clicked() {
                    category.clear();
                }
                for (_, label, n) in &groups {
                    if ui.selectable_label(category == *label, format!("{label} ({n})")).clicked() {
                        category = label.clone();
                    }
                }
            });
        }
        // The creator's tags among them: one at a time, or none.
        let meta = self.ws.meta.clone();
        let mut tags: Vec<(String, usize)> = Vec::new();
        for tag in meta.tags() {
            let n = all.iter().filter(|(id, _)| meta.has_tag(kind, id, &tag)).count();
            if n > 0 {
                tags.push((tag, n));
            }
        }
        let tid = ui.scope_id().with("tag");
        let mut tag: String = ui.data_mut(|d| d.get_temp(tid).unwrap_or_default());
        if !tags.iter().any(|(t, _)| *t == tag) {
            tag.clear();
        }
        if !tags.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Tags");
                for (t, n) in &tags {
                    if ui.selectable_label(tag == *t, format!("{t} ({n})")).clicked() {
                        tag = if tag == *t { String::new() } else { t.clone() };
                    }
                }
            });
        }
        // The packs they came from (`editor/meta.ron`): one at a time, or all.
        let pack_of = |id: &str| meta.of(kind, id).and_then(|m| m.origin.as_ref()).map(|o| o.pack.clone());
        let mut packs: Vec<(String, String, usize)> = Vec::new();
        for (id, _) in all {
            if let Some(p) = pack_of(id) {
                match packs.iter_mut().find(|(x, ..)| *x == p) {
                    Some(e) => e.2 += 1,
                    None => {
                        let title = meta.packs.get(&p).map(|c| c.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| p.clone());
                        packs.push((p, title, 1));
                    }
                }
            }
        }
        packs.sort_by_key(|(_, t, _)| t.to_lowercase());
        let pid = ui.scope_id().with("pack");
        let mut pack: String = ui.data_mut(|d| d.get_temp(pid).unwrap_or_default());
        if !packs.iter().any(|(p, ..)| *p == pack) {
            pack.clear();
        }
        if !packs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("From pack");
                for (p, title, n) in &packs {
                    let r = ui.selectable_label(pack == *p, format!("{title} ({n})")).on_hover_text("Only what came from this pack (the Library tab installs packs)");
                    if r.clicked() {
                        pack = if pack == *p { String::new() } else { p.clone() };
                    }
                }
            });
        }
        let f = filter.trim().to_lowercase();
        let in_category = |id: &str| category.is_empty() || cats.and_then(|c| c.get(id)).is_some_and(|(_, l)| *l == category);
        let tagged = |id: &str| tag.is_empty() || meta.has_tag(kind, id, &tag);
        let from_pack = |id: &str| pack.is_empty() || pack_of(id).as_deref() == Some(pack.as_str());
        let rows: Vec<&(String, String)> = all.iter().filter(|(id, name)| shown(id) && in_category(id) && tagged(id) && from_pack(id) && (f.is_empty() || id.to_lowercase().contains(&f) || name.to_lowercase().contains(&f))).collect();
        // Several chosen at once (Ctrl+click a card, a row's box): tagged, moved, deleted together.
        let sid = ui.scope_id().with("chosen");
        let mut chosen: std::collections::BTreeSet<String> = ui.data_mut(|d| d.get_temp(sid).unwrap_or_default());
        chosen.retain(|id| all.iter().any(|(i, _)| i == id));
        if chosen.is_empty() {
            // (The row is always there: choosing the first doesn't push everything down.)
            ui.horizontal(|ui| {
                ui.set_min_height(ui.spacing().interact_size.y);
                ui.weak("Choose several (Ctrl+click a card, a row's box; Shift+click for all from the one before) to tag, move, change or delete them together.");
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{} chosen", chosen.len()));
                let what = count_of(chosen.len(), kind.label());
                if let Some(t) = name_menu(ui, "Tag…", "A tag of your own", &meta.tags(), None) {
                    self.ws.begin(&format!("Tag {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.tags.push(t.clone()));
                    }
                }
                if let Some(t) = name_menu(ui, "Untag…", "", &tags.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>(), None) {
                    self.ws.begin(&format!("Untag {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.tags.retain(|x| !x.eq_ignore_ascii_case(&t)));
                    }
                }
                if let Some(folder) = name_menu(ui, "Move to folder…", "A folder: Village/People", &meta.folders(), Some("No folder")) {
                    self.ws.begin(&format!("Move {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.folder = folder.clone());
                    }
                }
                if ui.button("Favourite").clicked() {
                    self.ws.begin(&format!("Favourite {what}"));
                    for id in &chosen {
                        self.ws.meta_edit(kind, id, |m| m.favorite = true);
                    }
                }
                if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Share…").on_hover_text("Writes those chosen as one pack file, each with what it needs").clicked() {
                    self.asks.push(Ask::Share(chosen.iter().map(|id| (kind, id.clone())).collect()));
                }
                if ui.button("Delete").on_hover_text("Each is refused while something still uses it").clicked() {
                    for id in &chosen {
                        self.asks.push(Ask::Run(format!("defs.delete {} {id}", kind.name())));
                    }
                    chosen.clear();
                }
                if ui.button("Choose all shown").clicked() {
                    chosen.extend(rows.iter().map(|(id, _)| id.clone()));
                }
                if ui.button("Choose none").clicked() {
                    chosen.clear();
                }
            });
        }
        ui.weak(if rows.len() == all.len() { format!("{}", all.len()) } else { format!("{} of {}", rows.len(), all.len()) });
        ui.separator();
        // Nothing of this kind yet: what belongs here, and the ways to the first one.
        if all.is_empty() {
            let (one, many) = (lower(kind.label()), lower(&plural(kind.label())));
            ui.add_space(6.0);
            ui.label(format!("This game has no {many} yet."));
            ui.weak(editor_core::defs::about(kind));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(format!("New {one}…")).on_hover_text("Blank, or from a file where the kind takes one").clicked() {
                    self.asks.push(Ask::New(Some(kind)));
                }
                if rustpg_engine::library::KINDS.contains(&kind) && ui.button("Take some from the asset library").on_hover_text("Ready-made ones: tick what you want, they come with what they need").clicked() {
                    self.asks.push(Ask::Library(Some(kind)));
                }
            });
        } else if rows.is_empty() {
            ui.add_space(6.0);
            ui.weak(format!("None of the {} fits what is typed and picked above.", all.len()));
        }
        let mut open = None;
        if view == 2 {
            let ids: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            open = self.kind_table(ui, kind, &ids, &mut chosen);
        } else if view == 1 {
            let order: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            for (id, name) in &rows {
                ui.horizontal(|ui| {
                    let mut on = chosen.contains(id);
                    let r = ui.checkbox(&mut on, "").on_hover_text("Choose it, to tag, move or delete several at once (Shift+click: all from the one before)");
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Choose {id}")));
                    if r.changed() {
                        crate::bulkbar::choose(ui, kind, &order, id, on, &mut chosen);
                    }
                    if let (true, Some(rs)) = (pictures, self.rs) {
                        crate::thumbs::boxed(ui, 22.0, || self.thumbs.of(self.ws, rs, kind, id));
                    }
                    if ui.selectable_label(false, name.as_str()).clicked() {
                        open = Some(id.clone());
                    }
                    if name != id {
                        ui.weak(id.as_str());
                    }
                    if let Some((error, text)) = marks.problems_of(kind, id).first() {
                        ui.colored_label(if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color }, text);
                    } else if marks.is_unused(kind, id) {
                        ui.weak("unused");
                    }
                    if let Some(m) = meta.of(kind, id) {
                        if !m.folder.is_empty() {
                            ui.weak(format!("in {}", m.folder));
                        }
                        for t in &m.tags {
                            ui.weak(format!("#{t}"));
                        }
                    }
                });
            }
        } else if let Some(rs) = self.rs {
            let order: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
            // (A name several have doesn't say which one it is: those cards show their ids too.)
            let mut named: std::collections::HashMap<&str, usize> = Default::default();
            all.iter().for_each(|(_, name)| *named.entry(name.as_str()).or_default() += 1);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (id, name) in &rows {
                    let mark = marks.color(ui, kind, id);
                    let r = crate::thumbs::card_with_id(ui, name, id, named.get(name.as_str()).is_some_and(|n| *n > 1), chosen.contains(id), mark, || self.thumbs.of(self.ws, rs, kind, id));
                    // Ctrl+click chooses (several at once), Shift+click all from the one before; a plain click opens.
                    if r.clicked() && ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                        let on = !chosen.contains(id);
                        crate::bulkbar::choose(ui, kind, &order, id, on, &mut chosen);
                    } else if r.clicked() {
                        open = Some(id.clone());
                    }
                }
            });
        }
        if let Some(id) = open {
            self.asks.push(Ask::Open(Tab::Def(kind, id)));
        }
        ui.data_mut(|d| {
            d.insert_temp(fid, filter);
            d.insert_temp(cid, category);
            d.insert_temp(wid, which);
            d.insert_temp(tid, tag);
            d.insert_temp(pid, pack);
            d.insert_temp(sid, chosen);
            d.insert_persisted(lid, view);
        });
    }

    /// A kind as a table: a row per definition, a column per field that fits into a cell (the
    /// *Columns* menu picks which), cells changed in place. A click on a column's head sorts by
    /// it. A change in a chosen row is made in every chosen row. Returns the id to open.
    fn kind_table(&mut self, ui: &mut egui::Ui, kind: RefKind, ids: &[String], chosen: &mut std::collections::BTreeSet<String>) -> Option<String> {
        use editor_core::schema::{self, Shape};
        let node = schema::of_kind(kind)?;
        let Shape::Struct(fields) = node.shape() else { return None };
        let cells: Vec<&schema::Field> = fields.iter().filter(|f| f.key != "id" && crate::form::fits_cell(f)).collect();
        // The columns: as chosen before, else the first section's fields.
        let col_id = egui::Id::unique(("columns", kind.name()));
        let first: Vec<String> = schema::sections(node.ty).first().map(|(_, list)| list.split_whitespace().filter(|k| !k.starts_with('~')).map(str::to_string).collect()).unwrap_or_default();
        let mut columns: Vec<String> = ui.data_mut(|d| d.get_persisted(col_id)).unwrap_or_else(|| cells.iter().filter(|f| first.is_empty() || first.iter().any(|k| k == f.key)).take(7).map(|f| f.key.to_string()).collect());
        let sort_id = ui.scope_id().with("sort");
        let mut sort: (String, bool) = ui.data_mut(|d| d.get_temp(sort_id).unwrap_or_default());
        ui.horizontal(|ui| {
            ui.menu_button("Columns", |ui| {
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for f in &cells {
                        let mut on = columns.iter().any(|c| c == f.key);
                        if ui.checkbox(&mut on, f.label()).changed() {
                            if on {
                                columns.push(f.key.to_string());
                            } else {
                                columns.retain(|c| c != f.key);
                            }
                        }
                    }
                });
            });
            if !chosen.is_empty() {
                ui.weak(format!("A change in a chosen row is made in all {} chosen.", chosen.len()));
            }
        });
        // A field of all the chosen rows at once: set, added to, by a percentage or a formula.
        crate::bulkbar::show(ui, self.ws, kind, chosen, &columns, &sort.0);
        // (In the definition's order, whatever order they were ticked in.)
        let shown: Vec<&schema::Field> = cells.iter().copied().filter(|f| columns.iter().any(|c| c == f.key)).collect();
        // Sorted by a column: the order is worked out again when something changed.
        let mut order: Vec<String> = ids.to_vec();
        if !sort.0.is_empty() {
            let stamp = format!("{}|{}|{}|{}|{}", sort.0, sort.1, self.ws.timeline.status(), ids.len(), ids.first().map_or("", String::as_str));
            let cache_id = ui.scope_id().with("order");
            let cached: Option<(String, Vec<String>)> = ui.data_mut(|d| d.get_temp(cache_id));
            order = match cached {
                Some((s, o)) if s == stamp => o,
                _ => {
                    let blank = shown.iter().find(|f| f.key == sort.0).map(|f| f.node.blank()).unwrap_or(serde_json::Value::Null);
                    let mut keyed: Vec<(serde_json::Value, String)> = ids.iter().map(|id| (self.ws.def_value(kind, id).and_then(|v| v.get(&sort.0).cloned()).unwrap_or_else(|| blank.clone()), id.clone())).collect();
                    keyed.sort_by(|(a, _), (b, _)| {
                        let by_number = a.as_f64().zip(b.as_f64()).map(|(x, y)| x.total_cmp(&y));
                        let o = by_number.unwrap_or_else(|| a.as_str().map(str::to_lowercase).unwrap_or_else(|| a.to_string()).cmp(&b.as_str().map(str::to_lowercase).unwrap_or_else(|| b.to_string())));
                        if sort.1 {
                            o.reverse()
                        } else {
                            o
                        }
                    });
                    let o: Vec<String> = keyed.into_iter().map(|(_, id)| id).collect();
                    ui.data_mut(|d| d.insert_temp(cache_id, (stamp, o.clone())));
                    o
                }
            };
        }
        let row_height = ui.spacing().interact_size.y + 2.0;
        let name_width = 250.0;
        let mut open = None;
        let mut edits: Vec<(String, String, serde_json::Value)> = Vec::new();
        let mut asks = Vec::new();
        let pictures = crate::thumbs::has_pictures(kind);
        let names: std::collections::HashMap<&str, &str> = self.lists.iter().find(|(k, _)| *k == kind).map(|(_, l)| l.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect()).unwrap_or_default();
        egui::ScrollArea::horizontal().id_salt("table").show(ui, |ui| {
            // The heads: a click sorts by the column, another turns the order round.
            let mut heads: Vec<egui::Id> = Vec::new();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(name_width + 26.0, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(name_width + 26.0);
                    if ui.selectable_label(sort.0.is_empty(), kind.label()).on_hover_text("In the order of the project's file").clicked() {
                        sort = Default::default();
                    }
                });
                for f in &shown {
                    ui.allocate_ui_with_layout(egui::vec2(crate::form::cell_width(f), row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(crate::form::cell_width(f));
                        let mark = if sort.0 == f.key { if sort.1 { "  v" } else { "  ^" } } else { "" };
                        let r = ui.selectable_label(sort.0 == f.key, format!("{}{mark}", f.label()));
                        heads.push(r.id);
                        let help = f.node.help();
                        if r.clicked() {
                            sort = if sort.0 == f.key { (sort.0.clone(), !sort.1) } else { (f.key.to_string(), false) };
                        }
                        if !help.is_empty() {
                            r.on_hover_text(help);
                        }
                    });
                }
            });
            ui.separator();
            let height = (ui.available_height() - 4.0).max(row_height * 6.0);
            egui::ScrollArea::vertical().id_salt("rows").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, order.len(), |ui, range| {
                let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib: None });
                let pictures_for = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
                let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: true, compact: true, pictures: pictures_for, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
                for id in &order[range] {
                    let Some(mut value) = self.ws.def_value(kind, id) else { continue };
                    ui.push_id(id.as_str(), |ui| {
                        ui.horizontal(|ui| {
                            let mut on = chosen.contains(id);
                            let r = ui.checkbox(&mut on, "");
                            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Choose {id}")));
                            if r.changed() {
                                // (Shift+click: every row from the one before, as the table is sorted.)
                                crate::bulkbar::choose(ui, kind, &order, id, on, chosen);
                            }
                            ui.allocate_ui_with_layout(egui::vec2(name_width, row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(name_width);
                                if pictures {
                                    crate::thumbs::boxed(ui, row_height - 2.0, || cx.pictures.as_mut().and_then(|p| p.of(kind, id)));
                                }
                                let name = names.get(id.as_str()).copied().unwrap_or(id.as_str());
                                if ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click())).on_hover_text(format!("Open {name}  ({id})")).clicked() {
                                    open = Some(id.clone());
                                }
                            });
                            let Some(map) = value.as_object_mut() else { return };
                            for (f, head) in shown.iter().zip(&heads) {
                                ui.allocate_ui_with_layout(egui::vec2(crate::form::cell_width(f), row_height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_width(crate::form::cell_width(f));
                                    ui.push_id(f.key, |ui| {
                                        if crate::form::cell(ui, &mut cx, f, map, *head) {
                                            edits.push((id.clone(), f.key.to_string(), map.get(f.key).cloned().unwrap_or(serde_json::Value::Null)));
                                        }
                                    });
                                });
                            }
                        });
                    });
                }
                asks.append(&mut cx.asks);
            });
        });
        // A change: in its row, and in every chosen row when the row is one of them.
        for (id, key, new) in edits {
            let targets: Vec<String> = if chosen.contains(&id) { chosen.iter().cloned().collect() } else { vec![id] };
            if targets.len() > 1 {
                let step = format!("Change {} of {}", key.replace('_', " "), count_of(targets.len(), kind.label()));
                crate::toasts::say(&step);
                self.ws.begin(&step);
            }
            for target in targets {
                let Some(mut value) = self.ws.def_value(kind, &target) else { continue };
                value[key.as_str()] = new.clone();
                if let Err(e) = self.ws.set_def_value(kind, &target, value) {
                    self.ws.set_status(format!("{target}: {e}"));
                }
            }
        }
        for ask in asks {
            match ask {
                crate::form::Ask::Open(RefKind::Map, map) => self.asks.push(Ask::Open(Tab::Map(map))),
                crate::form::Ask::Open(k, i) => self.asks.push(Ask::Open(Tab::Def(k, i))),
                crate::form::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
            }
        }
        ui.data_mut(|d| {
            d.insert_persisted(col_id, columns);
            d.insert_temp(sort_id, sort);
        });
        open
    }

    /// The home screen: a new project, one opened by where it is, the ones worked on lately.
    /// With a project open it is the Overview's last section.
    fn home(&mut self, ui: &mut egui::Ui) {
        let h = &mut *self.home;
        ui.strong("A new game");
        ui.horizontal(|ui| {
            let l = ui.label("Its name");
            ui.add(egui::TextEdit::singleline(&mut h.new.name).hint_text("My game").desired_width(220.0)).labelled_by(l.id);
        });
        // Where it goes: beside the others, named after it, until another place is typed.
        if !h.new_at_typed {
            let base = rustpg_engine::paths::home().map(|d| d.join("rustpg")).unwrap_or_default();
            let slug = rustpg_engine::release::slug(if h.new.name.trim().is_empty() { "my-game" } else { h.new.name.trim() });
            let file = if editor_core::project_file::folders_allowed() { slug } else { format!("{slug}.{}", editor_core::project_file::EXT) };
            h.new_at = said_path(&base.join(file));
        }
        ui.horizontal(|ui| {
            let l = ui.label("Kept in");
            if ui.add(egui::TextEdit::singleline(&mut h.new_at).desired_width(520.0)).labelled_by(l.id).changed() {
                h.new_at_typed = true;
            }
            // A project file is asked for by its name; a project folder by the folder it goes into.
            let folders = editor_core::project_file::folders_allowed();
            let at = editor_core::files::typed_path(&h.new_at);
            let offered = at.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let want = || if folders { crate::pick::Want::Folder } else { crate::pick::Want::Save("R(ust)PG project", editor_core::project_file::EXT, offered.clone()) };
            if let Some(picked) = crate::pick::browse(ui, crate::pick::Key::NewProject, "Browse…", if folders { "The folder the new game's folder goes into" } else { "Where the new game is kept" }, want, at.parent().map(PathBuf::from)) {
                let picked = if folders {
                    picked.join(&offered)
                } else if picked.extension().is_none() {
                    picked.with_extension(editor_core::project_file::EXT)
                } else {
                    picked
                };
                h.new_at = picked.display().to_string();
                h.new_at_typed = true;
            }
        });
        // What the 0.35 wizard also asked; each is a setting later (Hero & party, a map's size).
        ui.checkbox(&mut h.new.basics, "Start with the basics from the asset library").on_hover_text("Ground to paint with (grass, dirt, water, cobblestone…), forest and rock scatter sets, a wall and a fence, a hero who is the player's character (a level 1 fighter), a few items and props, grass on the first map: Play works at once. Off: an empty project, everything of your own.");
        ui.checkbox(&mut h.new.creator, "Players make their own character").on_hover_text("A new game starts in the character creator: name, look, race, class, abilities. Off: the game starts with the hero as made here. (Hero & party, later)");
        ui.horizontal(|ui| {
            use rustpg_engine::project::SexChoice;
            ui.label("The hero").on_hover_text("Whether the hero is a man or a woman (Hero & party, later)");
            for (sex, label, hover) in [
                (SexChoice::Both, "Chosen by the player", "In the character creator; without it the hero is male"),
                (SexChoice::Male, "Always male", "Every player's hero is a man"),
                (SexChoice::Female, "Always female", "Every player's hero is a woman: with the basics, the hero has the heroine's figure"),
            ] {
                if ui.radio(h.new.sex == sex, label).on_hover_text(hover).clicked() {
                    h.new.sex = sex;
                }
            }
            if h.new.sex == SexChoice::Both && !h.new.creator {
                ui.weak("(male, without the creator)");
            }
        });
        ui.horizontal(|ui| {
            let max = rustpg_engine::map::MAX_MAP_SIZE;
            let min = editor_core::library::NewGame::MAP_MIN;
            ui.label("The first map").on_hover_text("Its size in tiles, across and down (a map's Inspector changes it later)");
            ui.add(egui::DragValue::new(&mut h.new.map.0).range(min..=max)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "The first map's width"));
            ui.label("x");
            ui.add(egui::DragValue::new(&mut h.new.map.1).range(min..=max)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "The first map's height"));
            ui.label("tiles");
        });
        let ok = !h.new.name.trim().is_empty() && !h.new_at.trim().is_empty();
        if ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Make it").strong())).on_hover_text("A project with one map to start on and a script file. Everything else comes from the asset library or is made here.").on_disabled_hover_text("Give it a name first").clicked() {
            let game = editor_core::library::NewGame { name: h.new.name.trim().to_string(), ..h.new.clone() };
            self.asks.push(Ask::NewProject(editor_core::files::typed_path(&h.new_at), game));
        }
        ui.add_space(10.0);
        ui.strong("Open a project");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut h.open_path).hint_text("a .rpgproject file, or a project's folder").desired_width(520.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Where the project is"));
            if ui.add_enabled(!h.open_path.trim().is_empty(), egui::Button::new("Open")).clicked() {
                self.asks.push(Ask::OpenProject(PathBuf::from(h.open_path.trim())));
            }
            // Picked in a dialog, it opens at once.
            let start = Some(PathBuf::from(h.open_path.trim())).filter(|p| !p.as_os_str().is_empty()).or_else(|| rustpg_engine::paths::home().map(|d| d.join("rustpg")));
            let file = crate::pick::browse(ui, crate::pick::Key::OpenProject, "Browse…", "Open a project file", || crate::pick::Want::File("R(ust)PG project", &[editor_core::project_file::EXT]), start.clone());
            let folder = crate::pick::browse(ui, crate::pick::Key::OpenFolder, "A folder…", "Open a project's folder (the one with project.ron in it)", || crate::pick::Want::Folder, start);
            if let Some(picked) = file.or(folder) {
                h.open_path = picked.display().to_string();
                self.asks.push(Ask::OpenProject(picked));
            }
        });
        let here = editor_core::project_file::canonical(&self.ws.project_location());
        let recent: Vec<PathBuf> = editor_core::files::recent_projects().into_iter().filter(|p| !self.ws.project_open || *p != here).collect();
        if !recent.is_empty() {
            ui.add_space(6.0);
            ui.weak("Worked on lately");
            for p in recent {
                let name = p.file_stem().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
                ui.horizontal(|ui| {
                    // (Its start map, as it was when it was left last; a blank card before.)
                    let size = egui::vec2(120.0, 68.0);
                    let (rect, card) = ui.allocate_exact_size(size, egui::Sense::click());
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
                    let card = match h.pictures.of(ui.ctx(), &p) {
                        Some(t) => {
                            let s = t.resolution_vec2();
                            let fit = (size.x / s.x).min(size.y / s.y);
                            egui::Image::new(&t).paint_at(ui, egui::Rect::from_center_size(rect.center(), s * fit));
                            card.on_hover_text(format!("Open {name}"))
                        }
                        None => {
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "no picture yet", egui::FontId::proportional(11.0), ui.visuals().weak_text_color());
                            card.on_hover_text("A picture of its start map is made when the project is left or saved")
                        }
                    };
                    card.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Picture of {name}")));
                    if card.clicked() {
                        self.asks.push(Ask::OpenProject(p.clone()));
                    }
                    ui.vertical(|ui| {
                        if ui.link(&name).clicked() {
                            self.asks.push(Ask::OpenProject(p.clone()));
                        }
                        ui.weak(said_path(&p));
                    });
                });
            }
        }
        if let Some(example) = editor_core::files::bundled_example() {
            ui.add_space(6.0);
            if ui.link("The example game").on_hover_text(format!("{}: a small finished game to look into and change (your own copy of it)", said_path(&example))).clicked() {
                match editor_core::files::example_copy() {
                    Ok(copy) => self.asks.push(Ask::OpenProject(copy)),
                    Err(e) => self.ws.set_status(format!("{e:#}")),
                }
            }
        }
    }

    /// Opens the place a problem, a use or a search hit is at.
    fn go(&mut self, target: &Target) {
        match target {
            Target::Def(k, id) => self.asks.push(Ask::Open(Tab::Def(*k, id.clone()))),
            Target::Map(m) | Target::MapTriggers(m) => self.asks.push(Ask::Open(Tab::Map(m.clone()))),
            Target::Entity(m, uid) => {
                self.maps.entry(m.clone()).or_default().go_to(editor_core::workspace::Selection::Entity(*uid));
                self.asks.push(Ask::Open(Tab::Map(m.clone())));
            }
            Target::Zone(m, uid) => {
                self.maps.entry(m.clone()).or_default().go_to(editor_core::workspace::Selection::Zone(*uid));
                self.asks.push(Ask::Open(Tab::Map(m.clone())));
            }
            Target::Script(path, at) => {
                let file = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.scripts.entry(file.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path.clone())).reveal(*at);
                self.asks.push(Ask::Open(Tab::Script(file)));
            }
            Target::Project => self.asks.push(Ask::Open(Tab::Overview)),
            Target::Setting(_) => self.asks.push(Ask::GoTo(target.clone())),
        }
    }

    /// A cut-scene's timeline, above its form.
    fn timeline(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(pos) = self.ws.project.db.cutscenes.iter().position(|d| d.id == id) else { return };
        // (Changed on a copy: the form's helpers read the project while the timeline is shown.)
        let mut def = self.ws.project.db.cutscenes[pos].clone();
        let tl = self.pages.timelines.entry(id.to_string()).or_default();
        let mut pics = self.rs.map(|rs| crate::thumbs::Pics { thumbs: &mut *self.thumbs, ws: &*self.ws, rs, lib: None });
        let pictures = pics.as_mut().map(|p| p as &mut dyn crate::form::Pictures);
        let mut cx = crate::form::Cx { lists: self.lists, maps: &self.ws.maps, show_all: *self.show_all, compact: false, pictures, refs: Some(&self.ws.refs), asks: Vec::new(), said: Default::default() };
        let (changed, ask) = tl.show(ui, &mut cx, &mut def, &self.ws.refs.targets);
        let time = tl.time;
        if changed {
            self.ws.begin(&format!("Change the cut-scene {}", if def.name.is_empty() { id } else { &def.name }));
            self.ws.project.db.cutscenes[pos] = def;
            self.ws.stale = true;
        }
        // Where everyone is at the playhead, for the map's tab.
        if let (Some(map), Some(preview)) = (self.ws.cutscene_map(id), self.ws.cutscene_preview(id, time)) {
            *self.scrub = Some((map, preview, ui.ctx().cumulative_frame_nr()));
        }
        match ask {
            Some(crate::timeline::Ask::Play(at)) => self.asks.push(Ask::Play(PlayFrom::Cutscene(id.to_string(), at))),
            Some(crate::timeline::Ask::ShowMap) => {
                if let Some(map) = self.ws.cutscene_map(id) {
                    self.asks.push(Ask::Above(Tab::Map(map), Tab::Def(RefKind::Cutscene, id.to_string())));
                }
            }
            None => {}
        }
    }

    /// A structure's tab: the structure as a small map of its own, worked on with the map's
    /// tools; what is done there goes into the definition (`editor_core::structdoc`).
    fn structure(&mut self, ui: &mut egui::Ui, id: &str) {
        let name = match self.ws.open_structure(id) {
            Ok(name) => name,
            Err(_) => {
                ui.weak(format!("Structure \"{id}\" is gone (renamed or deleted)."));
                return;
            }
        };
        egui::Panel::top(egui::Id::unique(("structure head", id))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(rs) = self.rs {
                    crate::thumbs::boxed(ui, 44.0, || self.thumbs.of(self.ws, rs, RefKind::Structure, id));
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let d = self.ws.project.db.structure(id);
                        ui.heading(d.map(|d| d.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(id));
                        ui.weak(format!("Structure · {id}"));
                    });
                    self.definition_buttons(ui, RefKind::Structure, id);
                });
            });
            ui.add_space(2.0);
        });
        self.map(ui, &name);
    }

    /// A visual script's tab: what it is called and takes on the left, its nodes on the canvas.
    fn visual_script(&mut self, ui: &mut egui::Ui, id: &str) {
        egui::Panel::left(egui::Id::unique(("visual script form", id))).default_size((ui.available_width() * 0.3).clamp(220.0, 330.0)).resizable(true).show(ui, |ui| {
            // (A narrow panel: short labels, and fields as wide as it is.)
            crate::form::set_narrow(ui.ctx(), true);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.definition(ui, RefKind::VisualScript, id));
            crate::form::set_narrow(ui.ctx(), false);
        });
        if !self.ws.project.db.has(RefKind::VisualScript, id) {
            self.pages.nodes.remove(id);
            return;
        }
        match self.pages.nodes.entry(id.to_string()).or_default().show(ui, self.ws, id) {
            Some(crate::nodesview::Ask::Open(other)) => self.asks.push(Ask::Open(Tab::Def(RefKind::VisualScript, other))),
            None => {}
        }
    }

    /// A world map's tab: its picture with the places and routes (`worlddoc.rs`), the Outliner
    /// and the selected one's form beside it; the world map's own form there while nothing is
    /// selected.
    fn world_map(&mut self, ui: &mut egui::Ui, id: &str) {
        if !self.ws.project.db.has(RefKind::WorldMap, id) {
            self.pages.world_docs.remove(id);
            self.definition(ui, RefKind::WorldMap, id);
            return;
        }
        let mut doc = self.pages.world_docs.remove(id).unwrap_or_default();
        let mut asks = Vec::new();
        egui::Panel::right(egui::Id::unique(("world map side", id))).default_size((ui.available_width() * 0.34).clamp(260.0, 420.0)).resizable(true).show(ui, |ui| {
            crate::form::set_narrow(ui.ctx(), true);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut parts = crate::worlddoc::Parts { ws: &mut *self.ws, rs: self.rs, lists: self.lists, thumbs: &mut *self.thumbs, show_all: *self.show_all, asks: Vec::new() };
                let own = doc.side(ui, &mut parts, id);
                asks.append(&mut parts.asks);
                if own {
                    self.definition(ui, RefKind::WorldMap, id);
                }
            });
            crate::form::set_narrow(ui.ctx(), false);
        });
        let mut parts = crate::worlddoc::Parts { ws: &mut *self.ws, rs: self.rs, lists: self.lists, thumbs: &mut *self.thumbs, show_all: *self.show_all, asks: Vec::new() };
        doc.show(ui, &mut parts, id);
        asks.append(&mut parts.asks);
        self.pages.world_docs.insert(id.to_string(), doc);
        for ask in asks {
            self.asks.push(match ask {
                crate::worlddoc::Ask::OpenDef(k, i) => Ask::Open(Tab::Def(k, i)),
                crate::worlddoc::Ask::OpenMap(m) => Ask::Open(Tab::Map(m)),
                crate::worlddoc::Ask::New(k) => Ask::New(Some(k)),
                crate::worlddoc::Ask::World => Ask::Open(Tab::World),
            });
        }
    }

    /// A script's tab.
    fn script(&mut self, ui: &mut egui::Ui, file: &str) {
        let Some(path) = self.ws.script_names().into_iter().find(|(n, _)| n == file).map(|(_, p)| p).or_else(|| self.scripts.get(file).map(|t| t.path.clone())) else {
            ui.weak(format!("There is no script {file} in this project."));
            return;
        };
        let tab = self.scripts.entry(file.to_string()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path));
        let asked = tab.show(ui, self.ws);
        // *Run in the game*: in the Play tab's game, started from the start map when none runs
        // (the script saved first, as playing does).
        if let Some(crate::scriptedit::Ask::Run(line)) = &asked {
            crate::play::call_soon(ui.ctx(), line.clone());
            self.asks.push(if self.play.is_some() { Ask::Open(Tab::Play) } else { Ask::Play(PlayFrom::Start) });
        }
        // A hit of *In all scripts* in another file: its tab, at the hit, looking for the same.
        if let Some(crate::scriptedit::Ask::Found(path, at, query)) = &asked {
            let n = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            self.scripts.entry(n.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(path.clone())).find_at(query, *at);
            self.asks.push(Ask::Open(Tab::Script(n)));
        }
        if let Some(crate::scriptedit::Ask::Function(name)) = asked {
            // Defined in another file: that file's tab, at the function.
            let found = self.ws.script_names().into_iter().find_map(|(n, p)| {
                let src = std::fs::read_to_string(&p).ok()?;
                let at = src.find(&format!("fn {name}"))?;
                Some((n, p, src[..at].chars().count()))
            });
            if let Some((n, p, at)) = found {
                self.scripts.entry(n.clone()).or_insert_with(|| crate::scriptedit::ScriptTab::open(p)).reveal(at);
                self.asks.push(Ask::Open(Tab::Script(n)));
            }
        }
    }

    fn map(&mut self, ui: &mut egui::Ui, name: &str) {
        // (The Inspector's pickers offer the asset library's too, as a definition's form does.)
        self.ws.lib.ensure_loaded();
        let view = self.maps.entry(name.to_string()).or_default();
        // (A cut-scene's moment, while its timeline was in view this frame or the last.)
        let frame = ui.ctx().cumulative_frame_nr();
        let scrub = self.scrub.as_ref().filter(|(map, _, seen)| map == name && frame.saturating_sub(*seen) <= 2).map(|(_, p, _)| p);
        let mut parts = crate::mapview::Parts { ws: &mut *self.ws, rs: self.rs, lists: self.lists, thumbs: &mut *self.thumbs, show_all: *self.show_all, link: &mut *self.link, scrub, library: Some(&mut self.pages.library), encounter: Some(&mut self.pages.encounter), asks: Vec::new() };
        view.show(ui, &mut parts, name);
        for ask in parts.asks {
            match ask {
                crate::mapview::Ask::OpenDef(k, id) => self.asks.push(Ask::Open(Tab::Def(k, id))),
                crate::mapview::Ask::OpenMap(m) => self.asks.push(Ask::Open(Tab::Map(m))),
                crate::mapview::Ask::Graph => self.asks.push(Ask::Open(Tab::Graph(name.to_string()))),
                crate::mapview::Ask::TestSetup => self.asks.push(Ask::TestSetup),
                crate::mapview::Ask::New(k) => self.asks.push(Ask::New(Some(k))),
                crate::mapview::Ask::PlayHere(tile, setup) => self.asks.push(Ask::Play(PlayFrom::Tile(name.to_string(), tile, setup))),
                crate::mapview::Ask::Usages(k, id) => {
                    self.asks.push(Ask::Run(format!("find.usages {} {id}", k.name())));
                    self.asks.push(Ask::Open(Tab::Def(k, id)));
                }
                crate::mapview::Ask::Try(tile, on, whose, at, what) => {
                    use editor_core::workspace::Selection;
                    use rustpg_engine::runtime::EventOwner;
                    let owner = match whose {
                        Selection::Entity(uid) => EventOwner::Entity(uid),
                        Selection::Zone(uid) => EventOwner::Zone(uid),
                        _ => EventOwner::Map,
                    };
                    self.asks.push(Ask::Try(name.to_string(), tile, Box::new(crate::play::Tried { on, owner, at, what, stand_in: None })));
                }
            }
        }
    }
}

pub(crate) fn held_step_id() -> egui::Id {
    egui::Id::unique("a step of the history held over frames")
}

/// A drag that changes definitions frame after frame is one step of the history: call this in
/// every frame it changed something, with what is dragged as the key (as typing on in one
/// field is one step).
pub fn hold_step(ctx: &egui::Context, key: impl std::hash::Hash + std::fmt::Debug) {
    ctx.data_mut(|d| d.insert_temp(held_step_id(), egui::Id::unique(key).value()));
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    /// A window around a new project whose game's name was changed and not saved.
    fn changed(dir: &std::path::Path) -> Shell {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        editor_core::files::create_project(dir).unwrap();
        let mut shell = Shell::around(Workspace::new(dir.to_path_buf(), Gpu::No).unwrap(), Default::default());
        shell.ws.project.config.name = "Changed".into();
        shell.ws.defs_dirty = true;
        shell
    }

    fn name_on_disk(dir: &std::path::Path) -> String {
        rustpg_engine::project::Project::load(dir).unwrap().config.name
    }

    fn harness(shell: Shell) -> Harness<'static, Shell> {
        Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut Shell| {
                s.leaving_ui(ui.ctx());
                s.cleanup_ui(ui.ctx());
            },
            shell,
        )
    }

    /// The Map menu stays short: the commands that work on what is on a map are in its
    /// submenus, each of them a command.
    #[test]
    fn the_map_menu_keeps_its_commands_in_submenus() {
        let map: Vec<&str> = COMMANDS.iter().map(|c| c.id).filter(|id| id.starts_with("map.")).collect();
        let in_subs: Vec<&str> = MAP_SUBMENUS.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        for id in &in_subs {
            assert!(map.contains(id), "MAP_SUBMENUS names {id}, which is no command");
        }
        let top: Vec<&&str> = map.iter().filter(|id| !in_subs.contains(id)).collect();
        assert!(top.len() <= 8, "the Map menu has {} entries of its own ({top:?}): put the new ones into a submenu of MAP_SUBMENUS", top.len());
    }

    #[test]
    fn counts_of_a_kind_read_as_words() {
        assert_eq!(count_of(1, RefKind::Disease.label()), "1 contagion");
        assert_eq!(count_of(2, RefKind::Cutscene.label()), "2 cut-scenes");
        assert_eq!(count_of(3, RefKind::Model.label()), "3 3D models");
        assert_eq!(count_of(1, RefKind::Skin.label()), "1 UI skin");
        assert_eq!(count_of(12, RefKind::Class.label()), "12 classes");
        assert_eq!(count_of(4, RefKind::Scatter.label()), "4 scatter sets");
        assert_eq!(plural("Proficiency"), "Proficiencies");
        assert_eq!(plural("Day"), "Days");
    }

    #[test]
    fn no_two_controls_of_the_overview_share_a_name_and_menus_are_named_by_their_titles() {
        let base = std::env::temp_dir().join(format!("rustpg-overview-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let mut h = window(Shell::around(Workspace::new(dir, Gpu::No).unwrap(), Default::default()));
        h.run_steps(2);
        // (A new game: its checklist still wants a quest, and a tour of that name is offered.)
        h.get_by_label("Still to do: A quest");
        // Every usable control's name once. Left aside: egui_dock's own buttons (one per tab and
        // panel) and the Project browser's groups, named as the page in them (Game, Rules, World).
        let aside = ["Close tab", "Collapse leaf", "Close all tabs", "Game", "Rules", "World", "Overview"];
        let mut seen = std::collections::HashMap::<String, usize>::new();
        for n in h.query_all(egui_kittest::kittest::By::new().predicate(|n| {
            use egui::accesskit::Role as R;
            !n.is_disabled() && matches!(n.role(), R::Button | R::Link | R::CheckBox | R::TextInput | R::ComboBox | R::Tab | R::RadioButton | R::Slider | R::SpinButton)
        })) {
            if let Some(name) = n.accesskit_node().label().filter(|l| !aside.contains(&l.as_str())) {
                *seen.entry(name).or_default() += 1;
            }
        }
        let doubles: Vec<&String> = seen.iter().filter(|(_, n)| **n > 1).map(|(name, _)| name).collect();
        assert!(doubles.is_empty(), "named twice: {doubles:?}");
        assert!(seen.contains_key("Play the game") && seen.contains_key("Check the project and list the problems"), "{seen:?}");
        // A menu's entries are named by their titles; the shortcut beside is not part of it.
        h.get_by_label("File").click();
        h.run();
        h.get_by_label("Save all");
        assert!(h.query_all_by_label_contains("Ctrl+S").next().is_none(), "the shortcut shows, but isn't in the name");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_problems_and_history_panel_comes_with_a_project() {
        let none = Shell::around(Workspace::empty(), Default::default());
        assert!(none.dock.find_tab(&Tab::Problems).is_none() && none.dock.find_tab(&Tab::History).is_none());
        let dir = std::env::temp_dir().join(format!("rustpg-bottom-panel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let open = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        assert!(open.dock.find_tab(&Tab::Problems).is_some() && open.dock.find_tab(&Tab::History).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_status_bar_counts_problems_and_says_saved_only_with_a_project() {
        let base = std::env::temp_dir().join(format!("rustpg-status-bar-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let said = |h: &Harness<Shell>| (h.query_all_by_label_contains("errors, ").count().min(1), h.query_by_label("saved").is_some());
        let mut h = window(Shell::around(Workspace::empty(), Default::default()));
        h.run();
        assert_eq!(said(&h), (0, false), "no project: nothing to count or save");
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let mut h = window(Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default()));
        h.run();
        // Before the first check: no counts, a button that checks.
        assert_eq!(said(&h), (0, true));
        h.get_by_label("not checked").click();
        h.run();
        assert!(h.state().ws.problems.built);
        assert_eq!(said(&h), (1, true));
        // The window checks a project by itself a few frames after it opened.
        let mut shell = Shell::around(Workspace::new(dir, Gpu::No).unwrap(), Default::default());
        shell.checks_itself = true;
        let mut h = window(shell);
        h.run_steps(6);
        assert!(h.state().ws.problems.built && h.query_by_label("not checked").is_none());
        assert_eq!(said(&h), (1, true));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_script_the_editor_writes_is_taken_by_its_tab_or_asked_about() {
        let base = std::env::temp_dir().join(format!("rustpg-script-reconcile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let hooks = dir.join("scripts/hooks.rhai");
        std::fs::write(&hooks, "fn helper() {\n}\n").unwrap();
        let mut ws = Workspace::new(dir.clone(), Gpu::No).unwrap();
        ws.refresh_refs();
        let mut shell = Shell::around(ws, Default::default());
        shell.show_tab(Tab::Script("hooks.rhai".into()));
        let mut h = window(shell);
        h.run();
        assert!(h.state().scripts.contains_key("hooks.rhai"));
        // Its tab behind another: a hook's new function is written; the tab takes it unseen.
        h.state_mut().show_tab(Tab::Overview);
        h.run();
        let unsaved = h.state().unsaved_scripts();
        h.state_mut().ws.hook_new_function("heal", &unsaved).unwrap();
        h.run();
        assert!(h.state().scripts["hooks.rhai"].text.contains("fn on_heal(m)"));
        assert!(!h.state().scripts["hooks.rhai"].dirty());
        // With changes of its own: asked about, and a save doesn't write over the file meanwhile.
        h.state_mut().scripts.get_mut("hooks.rhai").unwrap().text.push_str("// mine\n");
        // (*+ New function* refuses then: the tab's own state counts, shown or not.)
        let unsaved = h.state().unsaved_scripts();
        assert!(h.state_mut().ws.hook_new_function("damage", &unsaved).unwrap_err().contains("save it first"));
        // (Another write of the editor, as a rename's, while it has changes.)
        h.state_mut().ws.hook_new_function("damage", &[]).unwrap();
        h.run();
        assert_eq!(h.state_mut().watch_word(&[]), "changed:scripts/hooks.rhai");
        assert_eq!(h.state_mut().save_scripts(), 0);
        assert!(std::fs::read_to_string(&hooks).unwrap().contains("fn on_damage(m)"), "the editor's write stays");
        // Kept: what was typed is what a save writes.
        assert_eq!(h.state_mut().watch_word(&["keep".into()]), "clean");
        assert_eq!(h.state_mut().save_scripts(), 1);
        assert!(std::fs::read_to_string(&hooks).unwrap().ends_with("// mine\n"));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn what_a_load_left_out_is_said_until_dismissed() {
        let base = std::env::temp_dir().join(format!("rustpg-notices-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        // An item that can't be read: the load leaves it out, the file is backed up.
        std::fs::write(dir.join("defs/items.ron"), "[\n    (id: \"broken_one\", name: 5),\n]\n").unwrap();
        let mut h = window(Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default()));
        h.run();
        assert_eq!(h.state().ws.notices.len(), 1);
        assert!(h.state_mut().status().ends_with(" notices=1"), "{}", h.state_mut().status());
        let said = h.query_all_by_label_contains("Not all of it could be read: defs/items.ron").count();
        assert_eq!(said, 1, "the bar says it");
        h.get_by_label("Dismiss").click();
        h.run();
        assert!(h.state().ws.notices.is_empty());
        assert!(h.query_all_by_label_contains("Not all of it could be read").next().is_none());
        assert!(dir.join("defs/items.ron.bak").exists() || std::fs::read_dir(dir.join("defs")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".bak")), "backed up first");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn leaving_with_unsaved_changes_asks_and_each_answer_does_what_it_says() {
        let base = std::env::temp_dir().join(format!("rustpg-leaving-{}", std::process::id()));
        // (The editor's settings are the test's own.)
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        let before = name_on_disk(&dir);
        // Stay: nothing saved, nothing dropped.
        shell.leave(Leaving::Close);
        assert_eq!(shell.leave_word(&[]), "close");
        let mut h = harness(shell);
        h.run();
        h.get_by_label("There are changes that aren't saved.");
        h.get_by_label("Stay").click();
        h.run();
        assert!(h.state().leaving.is_none() && h.state().ws.project_open && h.state().unsaved());
        // Don't save: the project is closed and its files are as they were.
        h.state_mut().leave(Leaving::Close);
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert!(!h.state().ws.project_open && !h.state().unsaved());
        assert_eq!(name_on_disk(&dir), before);
        // Save and go on: written, then closed.
        let mut h = harness(changed(&dir));
        h.state_mut().leave(Leaving::Close);
        h.run();
        h.get_by_label("Save and go on").click();
        h.run();
        assert!(!h.state().ws.project_open);
        assert_eq!(name_on_disk(&dir), "Changed");
        // Quitting: answered, the window may close; nothing is asked when all is saved.
        let mut h = harness(changed(&dir));
        h.state_mut().leave(Leaving::Quit);
        h.run();
        h.get_by_label("Don't save").click();
        h.run();
        assert!(h.state().quit_now && h.state().ws.project_open);
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.leave(Leaving::Close);
        assert!(shell.leaving.is_none() && !shell.ws.project_open, "saved: closed at once");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_problems_list_says_when_the_project_changed_since_its_check() {
        let base = std::env::temp_dir().join(format!("rustpg-problems-outdated-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.ws.project.config.start_map = "nowhere".into();
        shell.ws.history_frame(None);
        // (The whole window: egui_dock's splitters have no names of their own. The Problems tab
        // is shown below the documents.)
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        h.state_mut().run("check.problems").unwrap();
        h.run_steps(2);
        let start_map = |h: &Harness<Shell>| h.state().ws.problems.list.iter().any(|p| p.choice() == Some(editor_core::problems::Choice::StartMap));
        assert!(start_map(&h), "{:?}", h.state().ws.problems.list.iter().map(|p| p.line()).collect::<Vec<_>>());
        assert!(h.query_by_label("The project changed since this check.").is_none());
        // Mended by hand (not with the list's buttons): the list says it may be out of date.
        h.state_mut().set_setting("/start_map", "\"start\"").unwrap();
        h.run();
        h.get_by_label("The project changed since this check.");
        assert!(start_map(&h), "listed until checked again");
        h.get_by_label("Check again").click();
        h.run_steps(2);
        assert!(!start_map(&h) && h.query_by_label("The project changed since this check.").is_none());
        // A fix from the list checks again by itself: nothing said.
        h.state_mut().set_setting("/start_map", "\"nowhere\"").unwrap();
        h.state_mut().run("check.problems").unwrap();
        h.run();
        h.state_mut().ws.choose_setting(editor_core::problems::Choice::StartMap, "start").unwrap();
        h.run_steps(2);
        assert!(!start_map(&h) && h.query_by_label("The project changed since this check.").is_none());
        // An undo is a change too.
        h.state_mut().run("edit.undo").unwrap();
        h.run();
        h.get_by_label("The project changed since this check.");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// The whole window around `shell` (the dock, the menu bar, the status bar).
    fn window(shell: Shell) -> Harness<'static, Shell> {
        Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell)
    }

    /// The home screen writes the home folder as `~`: *Worked on lately* under a project's name,
    /// the place a new game is *Kept in*, and the status line's messages; the field reads back
    /// as the home folder.
    #[test]
    fn the_home_screen_writes_the_home_folder_as_a_tilde() {
        if cfg!(windows) {
            return;
        }
        let base = std::env::temp_dir().join(format!("rustpg-tilde-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        // (Under test the home folder is a scratch one: `paths::home`.)
        let home = rustpg_engine::paths::home().unwrap();
        let game = home.join("rustpg").join("tilde_game");
        editor_core::files::create_project(&game).unwrap();
        editor_core::files::remember_recent(&game);
        let mut h = window(Shell::around(Workspace::empty(), Default::default()));
        h.run();
        h.get_by_label("~/rustpg/tilde_game");
        let kept = h.get_by_label("Kept in").accesskit_node().value().unwrap_or_default();
        assert!(kept.starts_with("~/rustpg/my-game"), "{kept}");
        assert_eq!(editor_core::files::typed_path(&kept), home.join("rustpg").join(kept.trim_start_matches("~/rustpg/")));
        h.state_mut().ws.set_status(format!("Opened {}", game.display()));
        h.run();
        h.get_by_label("Opened ~/rustpg/tilde_game");
        drop(h);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&game);
        let _ = std::fs::remove_dir_all(base);
    }

    /// The Problems list writes the home folder as `~` in what it found, as the status line does
    /// (the problem itself keeps the path: agents read it).
    #[test]
    fn the_problems_list_writes_the_home_folder_as_a_tilde() {
        if cfg!(windows) {
            return;
        }
        let base = std::env::temp_dir().join(format!("rustpg-tilde-problems-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let game = rustpg_engine::paths::home().unwrap().join("rustpg").join("tilde_problems");
        let _ = std::fs::remove_dir_all(&game);
        editor_core::files::create_project(&game).unwrap();
        let mut h = window(Shell::around(Workspace::new(game.clone(), Gpu::No).unwrap(), Default::default()));
        h.run();
        h.state_mut().run("check.problems").unwrap();
        let text = format!("can't read {}", game.join("models/broken.glb").display());
        let problem = editor_core::problems::Problem { severity: editor_core::problems::Severity::Error, area: editor_core::problems::Area::Project, place: "model broken".into(), text: text.clone(), target: Target::Def(RefKind::Model, "broken".into()) };
        h.state_mut().ws.problems.list.push(problem);
        h.run_steps(2);
        h.get_by_label("can't read ~/rustpg/tilde_problems/models/broken.glb");
        assert!(h.query_by_label(&text).is_none());
        assert_eq!(h.state().ws.problems.list.last().unwrap().text, text);
        drop(h);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(&game);
        let _ = std::fs::remove_dir_all(base);
    }

    fn front(h: &mut Harness<Shell>) -> Option<Tab> {
        h.state_mut().dock.find_active_focused().map(|(_, t)| t.clone())
    }

    #[test]
    fn back_and_forward_go_through_the_documents_looked_at() {
        let base = std::env::temp_dir().join(format!("rustpg-nav-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut h = window(changed(&base.join("game")));
        h.run();
        for t in [Tab::World, Tab::Names, Tab::Kind(RefKind::Item)] {
            h.state_mut().show_tab(t);
            h.run();
        }
        assert_eq!(h.state().nav.status(), "4/4", "the Overview and three documents");
        assert!(h.get_by_label("Go forward").accesskit_node().is_disabled() && !h.get_by_label("Go back").accesskit_node().is_disabled());
        // The World view is closed: going back to it opens it again.
        let world = h.state().dock.find_tab(&Tab::World).unwrap();
        h.state_mut().dock.remove_tab(world);
        h.run();
        h.get_by_label("Go back").click();
        h.run();
        assert_eq!(front(&mut h), Some(Tab::Names));
        h.get_by_label("Go back").click();
        h.run();
        assert_eq!((front(&mut h), h.state().nav.status()), (Some(Tab::World), "2/4".to_string()));
        h.get_by_label("Go forward").click();
        h.run();
        assert_eq!((front(&mut h), h.state().nav.status()), (Some(Tab::Names), "3/4".to_string()));
        // Somewhere new: what was ahead (the items) is gone.
        h.state_mut().show_tab(Tab::Settings(editor_core::schema::PAGES[0].0));
        h.run();
        h.run();
        assert_eq!(h.state().nav.status(), "4/4");
        assert!(h.get_by_label("Go forward").accesskit_node().is_disabled());
        assert!(h.state_mut().run("view.forward").is_err());
        // The script's words and the command do the same.
        assert!(h.state_mut().nav_word(&["back".into()]).starts_with("3/4 at=names"));
        assert!(h.state_mut().run("view.back").unwrap().contains("World"));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// What fits nothing is said instead of an empty heading, and the filter has a name (E9 and E3
    /// of the editor's complete test).
    #[test]
    fn the_browsers_filter_says_when_nothing_fits() {
        let base = std::env::temp_dir().join(format!("rustpg-filter-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        std::fs::create_dir_all(shell.ws.project.scripts_dir()).unwrap();
        std::fs::write(shell.ws.project.scripts_dir().join("harbour.rhai"), "fn a() {}\n").unwrap();
        shell.ws.refresh_refs();
        let mut h = window(shell);
        h.run();
        let mut filter = |text: &str| {
            h.state_mut().browser_filter = text.to_string();
            h.run_steps(3);
            let there = |label: &str| h.query_all_by_label(label).next().is_some();
            (there("Game"), there("Story"), there("harbour.rhai"), h.query_all_by_label_contains("Nothing in the project matches").count())
        };
        assert_eq!(filter(""), (true, true, false, 0));
        assert_eq!(filter("zzzz"), (false, false, false, 1));
        assert_eq!(filter("harbour"), (false, true, true, 0), "a script alone keeps its group");
        assert_eq!(filter("lanter").3, 0);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Filter the project");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// F1 on each settings page: a part of the manual that is about it, never the top of a
    /// chapter (E10 of the editor's complete test); `help open` brings the Help tab in front (E20).
    #[test]
    fn every_settings_page_has_its_help() {
        let base = std::env::temp_dir().join(format!("rustpg-page-help-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        for (page, ..) in editor_core::schema::PAGES {
            shell.show_tab(Tab::Settings(page));
            let (file, words) = shell.help_topic();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let (chapter, anchor) = editor_core::manual::topic(file, &words);
            let (_, top) = editor_core::manual::topic(file, &[]);
            assert!(!words.is_empty() && anchor != top, "{page}: the top of {file} ({chapter})");
        }
        shell.show_tab(Tab::Overview);
        shell.help_word(&["open".into(), "01-getting-started.md".into()]);
        assert_eq!(shell.dock.find_active_focused().map(|(_, t)| t.clone()), Some(Tab::Help));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_definitions_tab_follows_its_rename_and_closes_when_it_is_deleted() {
        let base = std::env::temp_dir().join(format!("rustpg-gone-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        shell.run("defs.new item torch").unwrap();
        let tab = |s: &Shell, id: &str| s.dock.find_tab(&Tab::Def(RefKind::Item, id.into())).is_some();
        assert!(tab(&shell, "lantern") && tab(&shell, "torch"));
        // Renamed: the tab follows, and back again with the undo.
        shell.run("edit.rename item lantern lamp").unwrap();
        assert!(tab(&shell, "lamp") && !tab(&shell, "lantern"));
        shell.run("edit.undo").unwrap();
        assert!(tab(&shell, "lantern") && !tab(&shell, "lamp"));
        // Deleted: the tab closes; the undo brings the definition back, not its tab.
        shell.run("defs.delete item torch").unwrap();
        assert!(!tab(&shell, "torch"));
        shell.run("edit.undo").unwrap();
        assert!(shell.ws.project.db.has(RefKind::Item, "torch") && !tab(&shell, "torch"));
        // A definition gone another way (its file changed outside): the tab stays and says so.
        shell.ws.project.db.items.retain(|i| i.id != "lantern");
        let mut h = window(shell);
        h.run();
        assert!(tab(h.state(), "lantern"));
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_deletion_is_said_in_a_toast_whose_undo_brings_it_back() {
        let base = std::env::temp_dir().join(format!("rustpg-toasts-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        let mut h = window(shell);
        h.run();
        h.state_mut().run("defs.delete item lantern").unwrap();
        h.run();
        let said = "Deleted item \"lantern\"";
        // Two toasts; only the newest step can be undone from its toast.
        assert_eq!(h.state_mut().toasts_word(&[]), vec!["New item \"lantern\"".to_string(), format!("{said} (undo)")]);
        assert!(h.query_by_label("Undo: New item \"lantern\"").is_none());
        h.get_by_label(&format!("Undo: {said}")).click();
        h.run();
        assert!(h.state().ws.project.db.has(RefKind::Item, "lantern"), "brought back");
        assert!(h.query_by_label(&format!("Undo: {said}")).is_none());
        assert!(!h.state_mut().toasts_word(&[]).iter().any(|t| t.starts_with("Deleted")), "the toast went");
        // (The New one's toast offers no Undo: a step came after it, even if it is undone now.)
        assert_eq!(h.state_mut().toasts_word(&[]), vec!["New item \"lantern\"".to_string()]);
        // A refusal: in red, without Undo. A form's field makes none.
        let _ = h.state_mut().run("defs.delete item nothing");
        h.state_mut().set_field(RefKind::Item, "lantern", "/name", "\"Lamp\"").unwrap();
        h.run_steps(2);
        let list = h.state_mut().toasts_word(&[]);
        assert!(list.last().unwrap().starts_with("Delete definition: ") && list.last().unwrap().contains("nothing") && list.last().unwrap().ends_with("(refused)"), "{list:?}");
        assert_eq!(list.len(), 2, "{list:?}");
        // Closed by its cross.
        h.query_all_by_label("Close the message").next().unwrap().click();
        h.run();
        assert_eq!(h.state_mut().toasts_word(&[]).len(), 1);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_preferences_set_the_theme_and_the_size_and_keep_them() {
        let base = std::env::temp_dir().join(format!("rustpg-prefs-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        // (As the window's: what is chosen is written into the editor's settings, the test's own.)
        shell.prefs.kept = true;
        let mut h = window(shell);
        h.run();
        // Ctrl+Comma opens the page.
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
        h.run();
        assert_eq!(front(&mut h), Some(Tab::Prefs));
        h.get_by_label("Light").click();
        h.run_steps(2);
        assert!(h.state().prefs.theme == crate::prefs::Theme::Light && !h.ctx.global_style().visuals.dark_mode);
        h.get_by_label("Dark").click();
        h.run_steps(2);
        assert!(h.ctx.global_style().visuals.dark_mode);
        // The size: Ctrl+Plus, the script's word.
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Plus);
        h.run_steps(2);
        assert!((h.state().prefs.scale - 1.1).abs() < 0.001 && (h.ctx.zoom_factor() - 1.1).abs() < 0.001, "{}", h.state().prefs.scale);
        assert_eq!(h.state_mut().prefs.word(&["scale".into(), "900".into()]), "theme=dark scale=200% keys=0", "at most 200 %");
        assert_eq!(h.state_mut().prefs.word(&["scale".into(), "150".into()]), "theme=dark scale=150% keys=0");
        h.run_steps(2);
        h.get_by_label("Back to 100 %").click();
        // (egui takes a new zoom with the frame after it was asked for.)
        h.run_steps(3);
        assert!((h.ctx.zoom_factor() - 1.0).abs() < 0.001, "{} {}", h.state().prefs.scale, h.ctx.zoom_factor());
        h.state_mut().prefs.word(&["scale".into(), "125".into()]);
        // Kept, and read again as the next start reads them.
        let s = editor_core::files::load_settings();
        assert_eq!((s.theme.as_str(), s.ui_scale), ("dark", 1.25));
        let again = crate::prefs::Prefs::restored();
        assert!(again.theme == crate::prefs::Theme::Dark && again.scale == 1.25);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_shortcut_given_on_the_preferences_works_at_once_and_clashes_are_asked() {
        let base = std::env::temp_dir().join(format!("rustpg-keys-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.prefs.kept = true;
        shell.show_tab(Tab::Prefs);
        // (A tall window: every row of the sheet is in view.)
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 2800.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run();
        let key = |h: &Harness<Shell>, id: &str| h.state().prefs.key(id);
        let give = |h: &mut Harness<Shell>, key: egui::Key| {
            h.get_by_label("Shortcut of Check the project").click();
            h.run();
            h.key_press_modifiers(egui::Modifiers::COMMAND, key);
            h.run();
        };
        // Ctrl+K: Check the project, at once.
        give(&mut h, egui::Key::K);
        assert_eq!(key(&h, "check.problems"), "Ctrl+K", "{} {}", h.state().prefs.sheet.said, h.state().prefs.sheet.capturing());
        assert!(!h.state().ws.problems.built);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        h.run();
        assert!(h.state().ws.problems.built, "the new shortcut checks the project");
        // Ctrl+S is Save all's: asked, and kept.
        give(&mut h, egui::Key::S);
        h.get_by_label("Ctrl+S is the shortcut of Save all.");
        h.get_by_label("Keep").click();
        h.run();
        assert_eq!((key(&h, "check.problems"), key(&h, "file.save_all")), ("Ctrl+K".to_string(), "Ctrl+S".to_string()));
        // Escape leaves it as it is.
        h.get_by_label("Shortcut of Check the project").click();
        h.run();
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(!h.state().prefs.sheet.capturing() && key(&h, "check.problems") == "Ctrl+K");
        // Replaced: Save all has none after; kept in the editor's settings.
        give(&mut h, egui::Key::S);
        h.get_by_label("Replace").click();
        h.run();
        assert_eq!((key(&h, "check.problems"), key(&h, "file.save_all")), ("Ctrl+S".to_string(), String::new()));
        let kept = editor_core::files::load_settings().shortcuts;
        assert_eq!((kept.get("check.problems").map(String::as_str), kept.get("file.save_all").map(String::as_str)), (Some("Ctrl+S"), Some("")));
        // The menus show it.
        assert!(h.state_mut().palette_entries().is_empty());
        h.state_mut().open_palette(PaletteKind::Commands, "check");
        assert!(h.state_mut().palette_entries().iter().any(|(_, detail, _)| detail.contains("Ctrl+S")));
        h.state_mut().palette.open = None;
        // Save all reset: Check the project loses Ctrl+S.
        h.get_by_label("Reset the shortcut of Save all").click();
        h.run();
        assert_eq!((key(&h, "check.problems"), key(&h, "file.save_all")), (String::new(), "Ctrl+S".to_string()));
        // The script's words.
        assert_eq!(h.state_mut().keys_word(&["set".into(), "check.problems".into(), "Ctrl+K".into()]), "[check.problems=Ctrl+K]");
        assert_eq!(h.state_mut().keys_word(&["reset".into()]), "[]");
        assert!(editor_core::files::load_settings().shortcuts.is_empty());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_layout_is_found_again_after_a_restart_and_reset() {
        let base = std::env::temp_dir().join(format!("rustpg-layout-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        // A window as the editor makes it (its layout kept), with the browser made wider.
        let started = |dir: &std::path::Path| {
            let mut shell = Shell::around(Workspace::new(dir.to_path_buf(), Gpu::No).unwrap(), Default::default());
            shell.layout = crate::layout::Keeper::restored();
            shell.restore_layout();
            shell
        };
        let browser_share = |shell: &Shell| match &shell.dock.main_surface()[egui_dock::NodeIndex::root()] {
            egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) => split.fraction,
            _ => 0.0,
        };
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        shell.show_tab(Tab::World);
        let mut h = window(shell);
        h.run();
        if let egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) = &mut h.state_mut().dock.main_surface_mut()[egui_dock::NodeIndex::root()] {
            split.fraction = 0.35;
        }
        // (The dock is looked at once a second.)
        for _ in 0..80 {
            h.step();
        }
        assert!(!editor_core::files::load_settings().layout.is_empty(), "kept");
        // Started again: the browser as wide, the documents' place holds the Overview, not the World view.
        let again = started(&dir);
        assert!((browser_share(&again) - 0.35).abs() < 0.001, "{}", browser_share(&again));
        assert!(again.dock.find_tab(&Tab::World).is_none() && again.dock.find_tab(&Tab::Overview).is_some() && again.dock.find_tab(&Tab::Problems).is_some());
        // Reset layout: as at first, and forgotten.
        let mut again = again;
        again.show_tab(Tab::World);
        again.run("view.reset_layout").unwrap();
        assert!((browser_share(&again) - 0.2).abs() < 0.001 && again.dock.find_tab(&Tab::World).is_some(), "the documents stay");
        assert!(editor_core::files::load_settings().layout.is_empty());
        // A layout that can't be read is the first one, without a word.
        editor_core::files::save_settings(&editor_core::files::EditorSettings { layout: "{\"surfaces\": 3}".into(), ..editor_core::files::load_settings() });
        let third = started(&dir);
        assert!((browser_share(&third) - 0.2).abs() < 0.001 && third.dock.find_tab(&Tab::Problems).is_some());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// A window as the editor makes it (its layout kept in the test's settings) around the
    /// project at `dir`.
    fn kept(dir: &std::path::Path) -> Shell {
        let mut shell = Shell::around(Workspace::new(dir.to_path_buf(), Gpu::No).unwrap(), Default::default());
        shell.layout = crate::layout::Keeper::restored();
        shell.restore_layout();
        shell
    }

    /// Frames enough for the layout to be looked at and kept (once a second).
    fn keep_layout(h: &mut Harness<Shell>) {
        for _ in 0..80 {
            h.step();
        }
    }

    /// The tab node of that title (the tab bar's, not the browser's row of the same name).
    fn tab_node<'a>(h: &'a Harness<Shell>, title: &'a str) -> egui_kittest::Node<'a> {
        h.get_by_role_and_label(egui::accesskit::Role::Tab, title)
    }

    #[test]
    fn a_tab_torn_off_is_a_window_of_its_own_comes_back_and_is_kept_with_the_layout() {
        let base = std::env::temp_dir().join(format!("rustpg-torn-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        shell.show_tab(Tab::World);
        shell.show_tab(Tab::Names);
        let mut h = window(shell);
        h.run();
        // *Move to a new window* in the tab's menu (egui_dock's): a window of its own. (Here, in a
        // test, egui shows the window inside the main one: kittest has no windows of the system.)
        tab_node(&h, "World").click_secondary();
        h.run();
        h.get_by_label("Move to a new window").click();
        h.run_steps(2);
        assert_eq!(h.state().windows.status(), "[1:world]");
        assert!(h.state().dock.find_tab(&Tab::World).is_none() && h.state().has_tab(&Tab::World));
        h.get_by_label("World - R(ust)PG Studio");
        // The tab in front is the window's; showing it again brings that window forward.
        assert_eq!(h.state_mut().in_front(), Some(Tab::World));
        h.state_mut().show_tab(Tab::Names);
        assert_eq!(h.state_mut().in_front(), Some(Tab::Names));
        h.state_mut().show_tab(Tab::World);
        assert_eq!((h.state().windows.front, h.state().windows.raise), (Some(1), Some(1)));
        // The script's words do the same: another tab torn off, where it was asked.
        assert!(h.state_mut().windows_word("tearoff", &["names".into(), "1600".into(), "80".into(), "700".into(), "500".into()]).starts_with("windows=[1:world 2:names]"));
        h.run();
        keep_layout(&mut h);
        // Kept: started again, both windows are back with what they showed.
        let again = kept(&dir);
        assert_eq!(again.windows.status(), "[1:world 2:names]");
        assert_eq!(again.windows.list[1].at.map(|r| (r.min, r.size())), Some((egui::pos2(1600.0, 80.0), egui::vec2(700.0, 500.0))));
        // *Back into the main window* in a tab's menu of the window.
        let mut h = window(again);
        h.run_steps(2);
        tab_node(&h, "World").click_secondary();
        h.run();
        h.get_by_label("Back into the main window").click();
        h.run_steps(2);
        assert_eq!(h.state().windows.status(), "[2:names]");
        assert!(h.state().dock.find_tab(&Tab::World).is_some());
        // A window closed: its tabs come back too.
        h.state_mut().windows.list[0].closing = true;
        h.run_steps(2);
        assert_eq!(h.state().windows.status(), "[]");
        assert!(h.state().dock.find_tab(&Tab::Names).is_some());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_pinned_tab_stays_left_isnt_closed_by_close_others_and_opens_again_with_the_project() {
        let base = std::env::temp_dir().join(format!("rustpg-pinned-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        for t in [Tab::World, Tab::Names, Tab::Kind(RefKind::Item)] {
            shell.show_tab(t);
        }
        let mut h = window(shell);
        h.run();
        tab_node(&h, "Flags and variables").click_secondary();
        h.run();
        h.get_by_label("Pin").click();
        h.run_steps(2);
        assert_eq!(h.state().pinned, vec![Tab::Names]);
        // At the left of its group, marked, without a cross.
        let at = h.state().dock.find_tab(&Tab::Names).unwrap();
        assert_eq!(at.tab.0, 0, "the pinned tab stands first");
        let pinned = format!("{PIN_MARK}Flags and variables");
        tab_node(&h, &pinned);
        // *Close others* from another tab: the pinned one stays.
        tab_node(&h, "Items").click_secondary();
        h.run();
        h.get_by_label("Close others").click();
        h.run_steps(2);
        let docs: Vec<Tab> = h.state().dock.iter_all_tabs().map(|(_, t)| t.clone()).filter(|t| !matches!(t, Tab::Browser | Tab::Problems | Tab::History)).collect();
        assert_eq!(docs, vec![Tab::Names, Tab::Kind(RefKind::Item)]);
        keep_layout(&mut h);
        // Opened again: the pinned tab is open and pinned, the others aren't.
        let again = kept(&dir);
        assert_eq!(again.pinned, vec![Tab::Names]);
        assert!(again.dock.find_tab(&Tab::Names).is_some() && again.dock.find_tab(&Tab::Kind(RefKind::Item)).is_none());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_breadcrumbs_say_where_the_document_is_and_lead_there() {
        let base = std::env::temp_dir().join(format!("rustpg-crumbs-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.run("defs.new item lantern").unwrap();
        shell.run("defs.new structure hut").unwrap();
        shell.show_tab(Tab::Def(RefKind::Item, "lantern".into()));
        let mut h = window(shell);
        h.run();
        let name = editor_core::defs::list(&h.state().ws.project.db, RefKind::Item).into_iter().find(|(i, _)| i == "lantern").unwrap().1;
        assert_eq!(h.state_mut().crumbs_status(), format!("Items > {name}"), "the group Items is the kind's own: not said twice");
        // The kind leads to all of them.
        h.get_by_label("Breadcrumb: Items").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Kind(RefKind::Item)));
        // A structure: its group, its kind, its name.
        h.state_mut().show_tab(Tab::Def(RefKind::Structure, "hut".into()));
        h.run_steps(2);
        assert!(h.state_mut().crumbs_status().starts_with("World > Structures > "), "{}", h.state_mut().crumbs_status());
        h.get_by_label("Breadcrumb: World").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Browser), "the group: the Project browser, the structure shown in it");
        h.state_mut().show_tab(Tab::Map("start".into()));
        h.run_steps(3);
        assert_eq!(h.state_mut().crumbs_status(), "World > Maps > start");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_overview_lists_the_documents_worked_on_last_and_the_notes() {
        let base = std::env::temp_dir().join(format!("rustpg-overview-recent-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        shell.layout = crate::layout::Keeper::restored();
        shell.run("defs.new item lantern").unwrap();
        shell.ws.meta_edit(RefKind::Item, "lantern", |m| m.notes = "Brighter at night\nfor the mine".into());
        shell.save_scripts();
        shell.ws.save_all().unwrap();
        let mut h = window(shell);
        h.run();
        for t in [Tab::World, Tab::Map("start".into())] {
            h.state_mut().show_tab(t);
            h.run_steps(3);
        }
        h.state_mut().show_tab(Tab::Overview);
        h.run_steps(2);
        // Newest first; the item made opened its tab, so it was worked on too.
        assert_eq!(h.state().layout.recent()[..3], ["map:start".to_string(), "world".into(), "def:item:lantern".into()]);
        h.get_by_label("Worked on last: World");
        h.get_by_label("Notes of item lantern").click();
        h.run_steps(2);
        assert_eq!(front(&mut h), Some(Tab::Def(RefKind::Item, "lantern".into())));
        // Kept with the project: listed again when it is opened again.
        keep_layout(&mut h);
        let again = kept(&dir);
        assert!(again.layout.recent().contains(&"map:start".to_string()), "{:?}", again.layout.recent());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_menu_bar_folds_the_menus_without_room_into_more() {
        assert_eq!(fold(&[50.0, 50.0, 50.0], 200.0, 40.0), 3, "all fit");
        assert_eq!(fold(&[50.0, 50.0, 50.0, 50.0], 160.0, 40.0), 2, "two beside More");
        let base = std::env::temp_dir().join(format!("rustpg-menubar-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        shell.prefs.set_scale(1.5);
        // (900 px at 150 %: what the walkthrough found losing Help and Play.)
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).with_accessibility_check(false).build_ui_state(|ui, s: &mut Shell| s.ui(ui, None, 60.0), shell);
        h.run_steps(3);
        let status = h.state().menubar_status();
        assert!(status.contains("more=[") && status.contains("Help") && status.contains("Window") && !status.ends_with("more=[]"), "{status}");
        h.get_by_label("More").click();
        h.run();
        h.get_by_label("Help").hover();
        h.run();
        h.get_by_label("Help for what is in front");
        // Wide enough: nothing is folded.
        h.state_mut().prefs.set_scale(1.0);
        h.set_size(egui::vec2(1600.0, 600.0));
        h.run_steps(3);
        assert!(h.state().menubar_status().ends_with("more=[]"), "{}", h.state().menubar_status());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn layouts_are_chosen_from_the_window_menu_and_kept_under_a_name_per_project() {
        let base = std::env::temp_dir().join(format!("rustpg-layouts-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let (one, two) = (base.join("one"), base.join("two"));
        let mut shell = changed(&one);
        shell.ws.defs_dirty = false;
        shell.layout = crate::layout::Keeper::restored();
        shell.show_tab(Tab::World);
        let mut h = window(shell);
        h.run();
        h.get_by_label("Window").click();
        h.run();
        h.get_by_label("Writing").click();
        h.run_steps(2);
        // The manual at the right of the documents, the World view still open.
        assert!(h.state().dock.find_tab(&Tab::Help).is_some() && h.state().dock.find_tab(&Tab::World).is_some());
        // Kept under a name.
        h.get_by_label("Window").click();
        h.run();
        h.get_by_label("Save this layout…").click();
        h.run();
        // (Its field has the keys at once: typed, then Enter.)
        h.event(egui::Event::Text("Mine".into()));
        h.run();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert!(h.state_mut().layout_word(&[]).contains("own=[Mine]"), "{}", h.state_mut().layout_word(&[]));
        assert!(h.state_mut().layout_word(&["save".into(), "Wide".into()]).contains("failed"), "the editor's names are taken");
        h.state_mut().use_layout("Standard").unwrap();
        h.run();
        h.state_mut().use_layout("Wide").unwrap();
        keep_layout(&mut h);
        // Each project its own: another project starts from the editor's last, and keeps its own.
        let mut other = changed(&two);
        other.ws.defs_dirty = false;
        other.layout = crate::layout::Keeper::restored();
        other.restore_layout();
        let wide = |s: &Shell| s.dock.iter_leaves().any(|(_, l)| l.tabs().contains(&Tab::Browser) && l.tabs().contains(&Tab::Problems));
        assert!(wide(&other), "the editor's last layout is the start of a project without one");
        other.use_layout("Maps").unwrap();
        let mut h = window(other);
        keep_layout(&mut h);
        assert!(wide(&kept(&one)), "the first project kept its own");
        assert!(!wide(&kept(&two)));
        // Yours: the windows and pins come with it.
        let mut again = kept(&one);
        assert_eq!(again.use_layout("Mine").unwrap(), "Your layout Mine");
        assert!(again.dock.find_tab(&Tab::Help).is_some());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn an_asset_dropped_on_a_field_of_its_kind_names_it_and_another_kind_is_refused() {
        let base = std::env::temp_dir().join(format!("rustpg-dropref-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = changed(&base.join("game"));
        for line in ["defs.new character elder", "defs.new item lantern", "defs.new quest errand"] {
            shell.run(line).unwrap();
        }
        let mut h = window(shell);
        h.run_steps(2);
        let steps = h.state().ws.timeline.status();
        let drop = |h: &mut Harness<Shell>, kind: RefKind, id: &str| {
            let at = h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Giver").rect().center();
            egui::DragAndDrop::set_payload(&h.ctx, (kind, id.to_string()));
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
            h.run_steps(2);
        };
        let giver = |h: &Harness<Shell>| h.state().ws.def_value(RefKind::Quest, "errand").unwrap()["giver"].as_str().unwrap_or_default().to_string();
        drop(&mut h, RefKind::Item, "lantern");
        assert_eq!(giver(&h), "", "an item is no giver");
        assert!(h.state_mut().toasts_word(&[]).iter().any(|t| t == "This field names a character, not an item (refused)"), "{:?}", h.state_mut().toasts_word(&[]));
        drop(&mut h, RefKind::Character, "elder");
        assert_eq!(giver(&h), "elder");
        assert_ne!(h.state().ws.timeline.status(), steps, "a step of the history");
        h.state_mut().run("edit.undo").unwrap();
        assert_eq!(giver(&h), "", "one step: one undo");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_clean_up_is_offered_once_on_leaving_and_keep_all_is_not_asked_again() {
        let base = std::env::temp_dir().join(format!("rustpg-leaving-cleanup-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let dir = base.join("game");
        let mut shell = changed(&dir);
        // Sounds nothing plays (enough to be worth asking about), saved with the rest.
        let sounds = |shell: &mut Shell, name: &str| {
            for k in 0..editor_core::cleanup::OFFER_FROM {
                let file = base.join(format!("{name}_{k}.ogg"));
                std::fs::write(&file, b"OggS").unwrap();
                shell.ws.make_from_file(RefKind::Sound, &file, &format!("{name} {k}")).unwrap();
            }
            shell.ws.history_frame(None);
            shell.ws.save_all().unwrap();
        };
        sounds(&mut shell, "old_bell");
        // A project made in this window isn't offered the clean-up when it is left.
        shell.made_here = Some(shell.ws.project_location());
        shell.leave(Leaving::Close);
        assert_eq!(shell.cleanup_word(&[]), "closed", "made here: not offered");
        assert!(!shell.ws.project_open, "closed at once");
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        // Closing: the clean-up first, then the project is closed.
        shell.leave(Leaving::Close);
        let n = editor_core::cleanup::OFFER_FROM;
        assert!(shell.cleanup_word(&[]).starts_with(&format!("{n}/{n}:leaving\n[cleanup] x sound:old_bell_0 1 KB sounds/old_bell_0.ogg")), "{}", shell.cleanup_word(&[]));
        let mut h = harness(shell);
        h.run();
        h.get_by_label("Before you go: this project has files nothing uses.");
        h.get_by_label("Keep all").click();
        h.run();
        assert!(h.state().cleanup.is_none() && !h.state().ws.project_open, "kept, then closed");
        // Opened again and closed: not asked again.
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        shell.leave(Leaving::Close);
        assert!(shell.cleanup.is_none() && !shell.ws.project_open);
        // Unsaved changes are asked about first, the clean-up after: a second sound, unsaved name.
        let mut shell = Shell::around(Workspace::new(dir.clone(), Gpu::No).unwrap(), Default::default());
        sounds(&mut shell, "old_horn");
        shell.ws.project.config.name = "Dropped".into();
        shell.ws.defs_dirty = true;
        shell.leave(Leaving::Quit);
        assert_eq!(shell.leave_word(&[]), "quit");
        assert!(shell.leave_word(&["discard".into()]).starts_with("- "));
        assert!(shell.cleanup_word(&[]).starts_with(&format!("{n}/{n}:leaving")), "offered after the answer");
        assert!(!shell.quit_now, "not yet");
        // Deleted: then the editor may quit.
        assert_eq!(shell.cleanup_word(&["delete".into()]), "closed");
        assert!(shell.quit_now && !dir.join("sounds/old_horn_0.ogg").exists());
        assert_eq!(rustpg_engine::project::Project::load(&dir).unwrap().config.name, "Changed", "the dropped name wasn't written");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    /// *A new game* asks what the 0.35 wizard asked, with the defaults that make what a new game
    /// was before: the basics, no character creator, the player choosing the sex, 40 x 30
    /// tiles. What is chosen goes with *Make it* and the project is made so (here without the
    /// basics: no asset library in a test). The home screen also leads to the manual, what is
    /// new and the asset library.
    #[test]
    fn a_new_game_on_the_home_screen_asks_what_the_wizard_asked() {
        use editor_core::library::NewGame;
        use egui::accesskit::Role;
        use rustpg_engine::project::SexChoice;
        let base = std::env::temp_dir().join(format!("rustpg-home-new-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        editor_core::files::config_dir_here(Some(base.join("config")));
        let mut shell = Shell::around(Workspace::empty(), Default::default());
        // (Kept in the test's folder, not beside the person's games.)
        let at = base.join("her-game");
        shell.home.new_at = at.display().to_string();
        shell.home.new_at_typed = true;
        // (The home screen is drawn by the dock's viewer; what it asks is kept here.)
        struct S {
            shell: Shell,
            asks: Vec<Ask>,
        }
        let draw = |ui: &mut egui::Ui, s: &mut S| {
            let mut v = s.shell.viewer(None, &mut s.asks, None);
            v.home(ui);
            v.learn(ui);
        };
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(draw, S { shell, asks: Vec::new() });
        h.run();
        assert_eq!(h.state().shell.home.new, NewGame::default());
        assert_eq!((NewGame::default().basics, NewGame::default().creator, NewGame::default().sex, NewGame::default().map), (true, false, SexChoice::Both, (40, 30)));
        h.get_by_label("(male, without the creator)");
        let name = h.get_by_role_and_label(Role::TextInput, "Its name");
        name.focus();
        name.type_text("Her game");
        h.run();
        h.get_by_label("Always female").click();
        h.get_by_label("Players make their own character").click();
        h.get_by_label("Start with the basics from the asset library").click();
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "The first map's width").set_value_accesskit(24.0);
        h.run();
        h.get_by_role_and_label(Role::SpinButton, "The first map's height").set_value_accesskit(16.0);
        h.run();
        assert!(h.query_by_label("(male, without the creator)").is_none());
        h.get_by_label("Make it").click();
        h.run();
        let want = NewGame { name: "Her game".into(), basics: false, sex: SexChoice::Female, creator: true, map: (24, 16) };
        let asked: Vec<(PathBuf, NewGame)> = h.state_mut().asks.drain(..).filter_map(|a| if let Ask::NewProject(p, g) = a { Some((p, g)) } else { None }).collect();
        assert_eq!(asked, [(at.clone(), want.clone())]);
        // Made as asked, and opened.
        h.state_mut().shell.new_project(&at, &want).unwrap();
        let ws = &h.state().shell.ws;
        assert!(ws.project_open && ws.project.config.name == "Her game");
        assert!(ws.project.config.creation.enabled && ws.project.config.creation.sex == SexChoice::Female);
        let map = rustpg_engine::map::io::load(&ws.project.map_path(&ws.project.config.start_map)).unwrap();
        assert_eq!((map.width, map.height), (24, 16));
        // The way on from the home screen.
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(draw, S { shell: Shell::around(Workspace::empty(), Default::default()), asks: Vec::new() });
        h.run();
        h.get_by_label("The Creator's Manual").click();
        h.run();
        h.get_by_label(&format!("What's new in {}", editor_core::manual::VERSION)).click();
        h.run();
        h.get_by_label("The asset library").click();
        h.run();
        let asks: Vec<String> = h.state_mut().asks.drain(..).map(|a| match a {
            Ask::Open(t) => t.name(),
            Ask::News => "news".into(),
            _ => "other".into(),
        }).collect();
        assert_eq!(asks, ["help", "news", "library"]);
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }
}
