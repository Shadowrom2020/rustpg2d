//! What the game's screens do to one another, pinned as tables (A11 of `Documentation/architecture.md`): which one is
//! asked first when several are open, which lies over which, what counts as open where, and what goes on beneath each.
//! The tables are behaviour a player sees: a line changes only with a decision, never because code moved.
//!
//! A real game (the example project, a small room made here) in this thread, every screen opened through the function the
//! game opens it with. What is drawn is told by its texts, in the order they were drawn (`text::drawn`). Skipped without
//! a graphics device, as every test that draws.

use super::input::{self, inject};
use super::*;
use crate::entity::EntityInstance;
use crate::routes::RouteStep;
use crate::script_ui::{ScriptWindow, WindowRequest, WindowRow};

/// The screens that stop the world, in the order [`Game::update`] asks them, the topmost first: while one is open those
/// after it are not asked, and the world beneath stands. A dialog comes before the rest and what follows it, the game's own windows before
/// the travel screen ([`UNDER_DIALOG`], [`UNDER_WINDOWS`]).
const ASKED: [&str; 21] = [
    "console", "photo", "sleep", "minigame", "image", "scroll text", "rest", "input box", "script window", "creator", "party builder", "menu", "level-up", "heal pick", "orders", "lock menu", "attack ask", "chasm menu",
    "world map", "travel", "action bar",
];
/// Not asked while a dialog is open over them.
const UNDER_DIALOG: [&str; 15] = ["rest", "input box", "script window", "creator", "party builder", "menu", "level-up", "heal pick", "orders", "lock menu", "attack ask", "chasm menu", "world map", "travel", "action bar"];
/// Nor while one of the game's own windows is.
const UNDER_WINDOWS: [&str; 2] = ["travel", "action bar"];

/// The windows of play, which take the keys within the world's update (dialogs and the game's own windows).
const IN_PLAY: [&str; 8] = ["dialog", "formation", "shop", "crafting", "journal", "skills", "companion", "inventory"];

/// What is drawn over what, the lowest first. `own window` is one of [`OWN_WINDOWS`], `front` one of [`FRONT`]; `toasts`
/// and `defeat` are no screens (the game's messages, the red of a defeat) and pin what lies between. Photo mode is drawn
/// alone, under the console.
const DRAWN: [&str; 21] = [
    "travel", "own window", "world map", "chasm menu", "attack ask", "lock menu", "orders", "heal pick", "toasts", "level-up", "defeat", "front", "script window", "input box", "rest", "dialog", "scroll text", "image",
    "minigame", "sleep", "console",
];
/// The game's own windows share one place: of several open the first is drawn alone (the action bar when none is).
const OWN_WINDOWS: [&str; 7] = ["formation", "shop", "crafting", "journal", "skills", "companion", "action bar"];
/// So do the creator, its party page and the menu.
const FRONT: [&str; 3] = ["creator", "party builder", "menu"];
/// The windows that step aside while someone is chosen to heal or to order (the others of [`OWN_WINDOWS`] stay).
const ASIDE: [&str; 4] = ["skills", "companion", "inventory", "action bar"];

/// Each screen alone. The columns:
/// - `keys`: where the plugins' keys are said to be (`-`: not asked, the screen comes before them);
/// - what counts it as open: `modal` ([`Game::modal`]), `window` ([`Game::inventory_open`]), `full`
///   ([`Game::full_window_open`]: toasts wait), `holds` (the running event waits: `ActionHost::blocked`), `road` (the event
///   on a journey is still on), `hud` (it keeps the HUD over a map change's black);
/// - what can be opened over it: `P` photo mode ([`Game::can_photo`]; under a screen that stops the world its key is not
///   asked), `M` the map, `E` the pause menu by Esc;
/// - what goes on beneath it in a frame. The world: `c` its clock (and with it hunger, respawns, corpses, crops…), `l` the
///   seconds of play a spell's minute counts (Revivify), `t` the timers of scripts and events, `r` the move routes, `o` the
///   time a fight's rounds gave the world is used up, `w` the world's people and things: none does under any screen. `e` is a
///   route the running event started, while that event runs: it goes on under the event's own dialogs, and under a window of
///   the game's that waits for the event (as all the world's time then does). What is
///   only shown, heard or counted: `p` the play time a save shows (it counts in the windows of play), `b` the battle's hold
///   on the music, `s` the screen's tint (as its shake, the pictures of events, the camera and the captions);
/// - `title`: drawn on the title screen too.
const TABLE: &str = "\
nothing       | exploring |                                   | PME | cltroewpbs | -
console       | -         |                                   | P   | --------bs | title
photo         | -         |                                   | P   | --------bs | title
sleep         | none      | holds                             | P   | --------bs | title
minigame      | none      | holds road                        | P   | --------bs | title
image         | none      | holds road                        | P   | --------bs | title
scroll text   | none      | modal holds road                  | P   | --------bs | title
rest          | window    | modal holds road                  | P   | --------bs | title
input box     | none      | modal holds road                  | P   | --------bs | title
script window | window    | modal road                        | P   | --------bs | title
creator       | none      |                                   |     | --------bs | title
party builder | none      |                                   | P   | --------bs | title
menu          | none      | full                              | P   | --------bs | title
level-up      | window    |                                   |     | --------bs | -
heal pick     | window    | hud                               |     | --------bs | -
orders        | window    | hud                               |     | --------bs | -
lock menu     | window    |                                   |     | --------bs | -
attack ask    | window    |                                   |     | --------bs | -
chasm menu    | window    |                                   |     | --------bs | -
world map     | window    | full                              |     | --------bs | -
travel        | window    |                                   |     | --------bs | -
action bar    | window    | modal road                        |     | --------bs | -
dialog        | none      | modal holds road                  |     | -----e-pbs | title
formation     | window    | modal window full road hud        |     | -----e-pbs | -
shop          | window    | modal window full road hud        |     | -----e-pbs | -
crafting      | window    | modal window full road hud        |     | -----e-pbs | -
journal       | window    | modal window full road hud        |     | -----e-pbs | -
skills        | window    | modal window full road hud        |     | -----e-pbs | -
companion     | window    | modal window full road hud        |     | -----e-pbs | -
inventory     | window    | modal window full road hud        |     | -----e-pbs | -
";

/// Everything a screen keeps while it is open: taken out of the game to close it, put back to open it again.
#[derive(Default)]
struct Kept {
    photo: photo::Photo,
    console: bool,
    creator: Option<creator::Creator>,
    party_builder: Option<party_builder::Builder>,
    image: Option<image::ImageView>,
    minigame: Option<minigame::Minigame>,
    sleeping: Option<furniture::Sleeping>,
    heal_pick: Option<healing::HealPick>,
    orders: Option<orders::OrderMenu>,
    lock_menu: Option<lockmenu::LockMenu>,
    attack_ask: Option<attackask::AttackAsk>,
    chasm_menu: Option<chasms::ChasmMenu>,
    bar: actionbar::ActionBar,
    script_window: Option<script_hud::WindowUi>,
    input_box: Option<input_box::InputBox>,
    rest: Option<rest::ShortRest>,
    levelup: Option<levelup::LevelUpWin>,
    scroll: Option<scroll_text::ScrollText>,
    menu: menu::Menu,
    travel: Option<travel::Travel>,
    worldmap: worldmap::WorldMap,
    dialog: Option<ui::Dialog>,
    formation: Option<formwin::FormWin>,
    crafting: crafting_ui::CraftingUi,
    shop: shop_ui::ShopUi,
    journal: journal::Journal,
    skills: bool,
    companion: inventory_ui::InvUi,
    inventory: inventory_ui::InvUi,
}

/// Changes what the game holds of `screen` for what is kept of it: closes an open one, opens a kept one.
fn swap(g: &mut Game, k: &mut Kept, screen: &str) {
    use std::mem::swap;
    match screen {
        "console" => swap(&mut g.dev.open, &mut k.console),
        "photo" => swap(&mut g.photo, &mut k.photo),
        "creator" => swap(&mut g.creator, &mut k.creator),
        "party builder" => swap(&mut g.your_party.builder, &mut k.party_builder),
        "image" => swap(&mut g.windows.image, &mut k.image),
        "minigame" => swap(&mut g.windows.minigame, &mut k.minigame),
        "sleep" => swap(&mut g.furniture.sleeping, &mut k.sleeping),
        "heal pick" => swap(&mut g.windows.heal_pick, &mut k.heal_pick),
        "orders" => swap(&mut g.windows.orders, &mut k.orders),
        "lock menu" => swap(&mut g.locks.menu, &mut k.lock_menu),
        "attack ask" => swap(&mut g.nerves.ask, &mut k.attack_ask),
        "chasm menu" => swap(&mut g.chasms.menu, &mut k.chasm_menu),
        "action bar" => swap(&mut g.bar, &mut k.bar),
        "script window" => swap(&mut g.windows.script, &mut k.script_window),
        "input box" => swap(&mut g.windows.input, &mut k.input_box),
        "rest" => swap(&mut g.windows.rest, &mut k.rest),
        "level-up" => {
            swap(&mut g.windows.levelup, &mut k.levelup);
            // (A pending level-up opens the window by itself: it goes with it.)
            g.world.party.levelups.clear();
            if g.windows.levelup.is_some() {
                g.world.party.levelups.push(crate::state::PendingLevel { who: "player".into(), level: 3, ..Default::default() });
            }
        }
        "scroll text" => swap(&mut g.windows.scroll, &mut k.scroll),
        "menu" => swap(&mut g.menu, &mut k.menu),
        "travel" => swap(&mut g.windows.travel, &mut k.travel),
        "world map" => swap(&mut g.worldmap, &mut k.worldmap),
        "dialog" => {
            let open = g.ui.take_dialog();
            g.ui.put_back_dialog(std::mem::replace(&mut k.dialog, open));
        }
        "formation" => swap(&mut g.windows.formation, &mut k.formation),
        "crafting" => swap(&mut g.crafting, &mut k.crafting),
        "shop" => swap(&mut g.shop, &mut k.shop),
        "journal" => swap(&mut g.journal, &mut k.journal),
        "skills" => {
            let open = g.skills_open();
            g.close_skills();
            if std::mem::replace(&mut k.skills, open) {
                g.show_skills(0);
            }
        }
        "companion" => swap(&mut g.inv, &mut k.companion),
        "inventory" => swap(&mut g.inv, &mut k.inventory),
        _ => panic!("no screen {screen}"),
    }
}

/// `screen` opened as the game opens it.
pub(super) fn open(g: &mut Game, screen: &str) {
    let at = |g: &Game, def: &str| g.loaded.entities.iter().position(|e| e.def == def).unwrap_or_else(|| panic!("no {def} in the room"));
    match screen {
        "console" => g.dev.open = true,
        "photo" => g.start_photo(),
        "creator" => g.open_creator(),
        "party builder" => g.open_party_builder(None),
        "image" => assert!(g.show_image("tilda_full", true, true, 0.0, 100.0)),
        "minigame" => g.start_fishing(1, vec2(200.0, 200.0)),
        // (Into the falling asleep, where its Z's show.)
        "sleep" => {
            assert!(g.start_sleep(8.0));
            for _ in 0..12 {
                tick(g, &[]);
            }
        }
        "heal pick" => assert!(g.start_heal_pick(who::Who::HERO, healing::HealSource::Spell("cure-wounds".into()))),
        "orders" => g.open_order_menu(),
        "lock menu" => {
            let i = at(g, "locked_chest");
            assert!(!g.use_locked(i));
        }
        "attack ask" => {
            let i = at(g, "merchant_f");
            g.ask_attack(i);
        }
        "chasm menu" => g.open_chasm_menu(chasms::Offer::Leap { path: vec![(3, 3)], leap: chasms::Leap { edge: (3, 3), land: (5, 3), goal: (5, 3), jumped: false }, feet: 10 }),
        "action bar" => {
            let row = |label: &str| actionbar::BarRow { label: label.into(), detail: String::new(), why: None, pick: actionbar::BarPick::Act("camp".into()) };
            g.open_bar_list(crate::menus::BarEntry::Rest, vec![row("A row of the bar"), row("Another row")]);
        }
        "script window" => {
            let rows = vec![WindowRow::Text("A script's words".into()), WindowRow::Button { label: "A script's button".into(), call: String::new() }];
            g.world.asks.window = Some(WindowRequest::Open(ScriptWindow { id: "test".into(), title: "A script's window".into(), rows }));
            g.take_window_request();
        }
        "input box" => g.open_input(input_box::Ask::Number { min: 0, max: 9, digits: 1 }, "Tell a number", "n"),
        "rest" => g.open_short_rest(),
        "level-up" => {
            g.world.party.levelups.push(crate::state::PendingLevel { who: "player".into(), level: 3, ..Default::default() });
            tick(g, &[]);
        }
        "scroll text" => g.open_scroll_text(&"A line that rolls up the screen\n".repeat(30), 400.0, [0, 0, 0, 255]),
        "menu" => tick(g, &[KeyCode::Escape]),
        "travel" => assert!(g.open_travel("emberbrook_region", "", None)),
        "world map" => tick(g, &[KeyCode::M]),
        "dialog" => g.ui.show_dialog("Somebody", "Said something."),
        "formation" => assert!(g.open_formation_window()),
        "crafting" => {
            g.open_crafting("alchemy", "A bench", None);
            tick(g, &[]);
        }
        "shop" => {
            let i = at(g, "merchant_f");
            assert!(g.try_open_shop(i, false));
            tick(g, &[]);
        }
        "journal" => tick(g, &[KeyCode::J]),
        "skills" => g.open_tab(charwin::WinTab::Skills),
        "companion" => {
            let i = at(g, "guard_f");
            g.open_companion_window(i);
        }
        "inventory" => g.open_inventory(inventory_ui::Side::Bag),
        _ => panic!("no screen {screen}"),
    }
}

/// Every screen opened once, alone, by the game's own way, and kept.
fn opened(g: &mut Game, every: &[&str]) -> Kept {
    let mut k = Kept::default();
    for s in every {
        open(g, s);
        assert!(is_open(g, s), "{s} opens: {}", g.status());
        let others: Vec<&&str> = every.iter().filter(|o| o != &s && is_open(g, o)).collect();
        assert!(others.is_empty(), "{s} open alone, not {others:?}");
        swap(g, &mut k, s);
        assert!(!is_open(g, s), "{s} is closed again");
        g.ui.drop_toasts_after(0);
    }
    k
}

/// Whether `screen` is open now.
pub(super) fn is_open(g: &Game, screen: &str) -> bool {
    match screen {
        "console" => g.dev.open,
        "photo" => g.photo.on,
        "creator" => g.creator.is_some(),
        "party builder" => g.your_party.builder.is_some(),
        "image" => g.windows.image.is_some(),
        "minigame" => g.windows.minigame.is_some(),
        "sleep" => g.furniture.sleeping.is_some(),
        "heal pick" => g.windows.heal_pick.is_some(),
        "orders" => g.windows.orders.is_some(),
        "lock menu" => g.locks.menu.is_some(),
        "attack ask" => g.nerves.ask.is_some(),
        "chasm menu" => g.chasms.menu.is_some(),
        "action bar" => g.bar.focus.is_some() || g.bar.list.is_some(),
        "script window" => g.windows.script.is_some(),
        "input box" => g.windows.input.is_some(),
        "rest" => g.windows.rest.is_some(),
        "level-up" => g.windows.levelup.is_some(),
        "scroll text" => g.windows.scroll.is_some(),
        "menu" => g.menu_open(),
        "travel" => g.windows.travel.is_some(),
        "world map" => g.world_map_open(),
        "dialog" => g.ui.dialog_open(),
        "formation" => g.windows.formation.is_some(),
        "crafting" => g.crafting.is_open(),
        "shop" => g.shop.is_open(),
        "journal" => g.journal.is_open(),
        "skills" => g.skills_open(),
        "companion" => g.companion_win_open(),
        "inventory" => g.inv.is_open() && !g.companion_win_open(),
        _ => panic!("no screen {screen}"),
    }
}

/// What a screen was asked to do shows in this: its state in words, `closed` when it isn't open.
fn state(g: &Game, screen: &str) -> String {
    if !is_open(g, screen) {
        return "closed".into();
    }
    match screen {
        "console" => format!("{:?}", g.console_lines()),
        "creator" => format!("{:?}", g.creator_status()),
        "party builder" => format!("{:?}", g.party_builder_status()),
        "image" => g.image_status(),
        "minigame" => g.minigame_status(),
        "sleep" => format!("{:?}", g.furniture.sleeping),
        "level-up" => format!("{:?}", g.windows.levelup),
        "rest" => g.rest_status(),
        "input box" => g.input_status(),
        "scroll text" => g.scroll_status(),
        "menu" => g.menu_status(),
        "travel" => g.travel_status(),
        _ => "open".into(),
    }
}

/// An update of a twentieth of a second with `keys` pressed; nothing is saved (this is the repository's example).
pub(super) fn tick(g: &mut Game, keys: &[KeyCode]) {
    g.saving.autosave_pending = false;
    inject(keys, keys);
    g.update(0.05);
    inject(&[], &[]);
}

/// One frame drawn: the texts in the order they were drawn.
pub(super) fn drawn(g: &mut Game) -> Vec<String> {
    gfx::begin_frame();
    text::drawn();
    g.draw();
    gfx::end_frame();
    text::drawn()
}

/// Its map: a merchant, a locked chest and Kit on grass.
pub(super) fn room_map() -> Map {
    let mut m = Map::new("screensroom", 16, 12);
    let grass = m.material_value("grass").unwrap();
    m.ground.paint_rect((0.0, 0.0), (16.0 * 32.0, 12.0 * 32.0), grass);
    for (kind, def, x, y) in [(EntityKind::Character, "guard_f", 5.0, 6.0), (EntityKind::Character, "merchant_f", 9.0, 4.0), (EntityKind::Prop, "locked_chest", 4.0, 7.0)] {
        let uid = m.alloc_uid();
        m.entities.push(EntityInstance::new(uid, kind, def, x * 32.0 + 16.0, y * 32.0 + 31.0));
    }
    m
}

/// The room: a merchant, a locked chest and Kit, who is in the party; the hero a level 3 fighter.
pub(super) fn room() -> Game {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project");
    crate::srd::dice::seed(7);
    let mut project = Project::load(&root).expect("the example loads");
    project.config.creation.enabled = false;
    for c in project.db.characters.iter_mut().filter(|c| c.id == "guard_f") {
        c.class = Some(crate::classes::HeroClass { class: "fighter".into(), ..Default::default() });
    }
    let start = StartOptions { map: Some("farmhouse_cellar".into()), dev: true, silent: true, ..Default::default() };
    let mut g = Game::new(project, start).expect("the game starts");
    let m = room_map();
    g.events.runner = Default::default();
    g.events.pending.clear();
    g.map_change.fade = Fade::None;
    g.world.hero.class = Some(crate::classes::HeroClass { class: "fighter".into(), ..Default::default() });
    g.world.hero.level = 3;
    g.enter_map(m, Arrival::Pos(vec2(3.0 * 32.0 + 16.0, 6.0 * 32.0 + 16.0)));
    g.map_change.fade = Fade::None;
    for _ in 0..5 {
        tick(&mut g, &[]);
    }
    let kit = g.loaded.entities.iter().position(|e| e.def == "guard_f").expect("Kit");
    g.recruit(kit);
    // (Who joins comes to the hero's level: its choices are not this test's.)
    g.world.party.levelups.clear();
    for _ in 0..20 {
        tick(&mut g, &[]);
    }
    assert!(!g.events.runner.busy() && !g.modal() && g.windows.levelup.is_none() && g.world.party.members.len() == 1, "nothing goes on in the room: {}", g.status());
    g
}

/// What the plugins' keys were told, `-` when they were not asked.
fn keys_place() -> &'static str {
    match input::plugin_place() {
        input::place::EXPLORING => "exploring",
        input::place::FIGHT => "fight",
        input::place::WINDOW => "window",
        input::place::NONE => "none",
        _ => "-",
    }
}

#[test]
fn the_screens_keep_their_order_and_what_goes_on_beneath_them() {
    if let Err(e) = gfx::init_headless(1280, 720) {
        assert!(std::env::var("RUSTPG_GPU_TESTS").map_or(true, |v| v != "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
        eprintln!("skipped (no graphics adapter): {e}");
        return;
    }
    gfx::time::set_fixed_step(Some(0.05));
    let mut g = room();
    let _in = g.put_in_place();
    let g = &mut g;
    let every: Vec<&str> = ASKED.iter().chain(&IN_PLAY).copied().collect();

    // ---- the order they are asked in
    let mut k = opened(g, &every);
    for s in &ASKED {
        swap(g, &mut k, s);
    }
    for s in &ASKED {
        let before: Vec<String> = ASKED.iter().map(|s| state(g, s)).collect();
        // (Most close with Esc. The console answers a typed line, the creator writes the hero's name.)
        let (typed, key) = match *s {
            "console" => ("help", KeyCode::Enter),
            "creator" => ("x", KeyCode::F24),
            "party builder" | "level-up" => ("", KeyCode::Down),
            "input box" => ("", KeyCode::Up),
            _ => ("", KeyCode::Escape),
        };
        input::inject_text(typed);
        tick(g, &[key]);
        let answered: Vec<&str> = ASKED.iter().enumerate().filter(|(i, s)| state(g, s) != before[*i]).map(|(_, s)| *s).collect();
        assert_eq!(answered, [*s], "of all open from {s} on, the first alone is asked");
        if is_open(g, s) {
            swap(g, &mut k, s);
        }
        g.ui.drop_toasts_after(0);
    }

    // A window of play over screens that stop the world: it is asked, they are not.
    let mut k = opened(g, &every);
    for (window, under) in std::iter::once(("dialog", &UNDER_DIALOG[..])).chain(IN_PLAY[1..].iter().map(|w| (*w, &UNDER_WINDOWS[..]))) {
        for s in under {
            swap(g, &mut k, s);
            swap(g, &mut k, window);
            let before = state(g, s);
            // (A dialog's line is shown whole first, then closed.)
            for _ in 0..3 {
                if is_open(g, window) {
                    tick(g, &[if window == "dialog" { KeyCode::E } else { KeyCode::Escape }]);
                    assert_eq!(state(g, s), before, "{s} is not asked under {window}");
                }
            }
            assert!(!is_open(g, window), "{window} has the keys over {s}");
            swap(g, &mut k, s);
            assert!(!is_open(g, s));
            g.ui.drop_toasts_after(0);
            k = opened(g, &every);
        }
    }

    // Two of the game's own windows: the one drawn is asked, the other keeps. (The journal and the skills never open with a
    // character's bag open, nor a bag over them.)
    for (top, under) in [("formation", "shop"), ("formation", "crafting"), ("formation", "companion"), ("shop", "crafting"), ("shop", "companion"), ("crafting", "companion")] {
        swap(g, &mut k, under);
        swap(g, &mut k, top);
        tick(g, &[KeyCode::Escape]);
        assert!(!is_open(g, top) && is_open(g, under), "Esc closes {top} alone, not {under} under it");
        swap(g, &mut k, under);
        k = opened(g, &every);
    }

    // ---- each alone: what counts it as open, what goes on beneath
    let mut k = opened(g, &every);
    let mut table = String::new();
    let mut marks: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    let plain = drawn(g);
    for s in std::iter::once(&"nothing").chain(&every) {
        let on = |g: &mut Game, k: &mut Kept| {
            if *s != "nothing" {
                swap(g, k, s);
            }
        };
        on(g, &mut k);
        let mut counts = Vec::new();
        for (name, yes) in [
            ("modal", g.modal()),
            ("window", g.inventory_open()),
            ("full", g.full_window_open()),
            ("holds", g.blocked()),
            ("road", g.road_event_busy()),
            ("hud", {
                let was = std::mem::replace(&mut g.map_change.fade, Fade::Out { t: FADE_TIME * 0.5, map: String::new(), arrival: Arrival::Spawn(String::new()) });
                let under = g.hud_under_fade();
                g.map_change.fade = was;
                !under
            }),
        ] {
            if yes {
                counts.push(name);
            }
        }
        let photo = g.can_photo();
        if *s != "nothing" {
            let words = drawn(g);
            marks.insert(s, words.into_iter().filter(|w| !plain.contains(w)).collect());
        }
        let title = {
            g.set_on_title(true);
            let words = drawn(g);
            g.set_on_title(false);
            marks.get(s).is_some_and(|m| m.iter().any(|w| words.contains(w)))
        };
        // A frame beneath it.
        g.world.story.timers.insert("t".into(), crate::timers::Timer { left: 100.0, total: 100.0, shown: false, function: String::new(), event: String::new() });
        g.loaded.entities.hero.fighter.combat_t = 5.0;
        g.turns.clock.owed = 6.0;
        g.world.on_screen.screen.tint_to([1.0, 0.0, 0.0, 0.5], 9.0);
        let kit = g.loaded.entities.iter().position(|e| e.def == "guard_f").map(|i| g.loaded.entities[i].who()).expect("Kit");
        g.start_route_for(kit, &[RouteStep::Wait { seconds: 0.01 }, RouteStep::Wait { seconds: 100.0 }], false, true, false);
        input::set_plugin_place(99);
        let was = (g.world.clock.play_time, g.world.total_hours(), g.gathering.regrow_timer, g.world.clock.play_clock, g.routes_status(), format!("{:?}", g.world.on_screen.screen));
        tick(g, &[]);
        let keys = keys_place();
        let went = [
            ('c', g.world.total_hours() != was.1),
            ('l', g.world.clock.play_clock != was.3),
            ('t', g.world.story.timers["t"].left != 100.0),
            ('r', g.routes_status() != was.4),
            ('o', g.turns.clock.owed != 6.0),
            ('w', g.gathering.regrow_timer != was.2),
            ('p', g.world.clock.play_time != was.0),
            ('b', g.loaded.entities.hero.fighter.combat_t != 5.0),
            ('s', format!("{:?}", g.world.on_screen.screen) != was.5),
        ];
        // (After the frame above: the clock goes on under a window while an event plays.)
        let of_scene = {
            g.events.runner.push(&[Action::Wait { seconds: 100.0 }], &Default::default());
            g.events.scene_acts = true;
            g.start_route_for(kit, &[RouteStep::Wait { seconds: 0.01 }, RouteStep::Wait { seconds: 100.0 }], false, true, false);
            g.events.scene_acts = false;
            let was = g.routes_status();
            tick(g, &[]);
            let on = g.routes_status() != was;
            g.events.runner.clear();
            on
        };
        let mut went = went.to_vec();
        went.insert(5, ('e', of_scene));
        let went: String = went.iter().map(|(c, yes)| if *yes { *c } else { '-' }).collect();
        g.world.story.timers.clear();
        g.clear_routes();
        g.turns.clock.owed = 0.0;
        g.world.on_screen.screen = Default::default();
        g.loaded.entities.hero.fighter.combat_t = 0.0;
        on(g, &mut k);
        // What a key opens over it (asked on a copy opened anew: the key may close it).
        let mut opens = |key: KeyCode, over: &str| {
            if *s == over {
                return false;
            }
            if *s != "nothing" {
                open(g, s);
            }
            tick(g, &[key]);
            let opened = is_open(g, over);
            let mut away = Kept::default();
            for o in every.iter().filter(|o| is_open(g, o)).copied().collect::<Vec<_>>() {
                swap(g, &mut away, o);
            }
            g.world.party.levelups.clear();
            g.bar = Default::default();
            opened
        };
        let (m, e) = (opens(KeyCode::M, "world map"), opens(KeyCode::Escape, "menu"));
        let over: String = [(photo, 'P'), (m, 'M'), (e, 'E')].iter().map(|(yes, c)| if *yes { *c } else { ' ' }).collect();
        table.push_str(&format!("{s:<13} | {keys:<9} | {:<33} | {over} | {went} | {}\n", counts.join(" "), if title { "title" } else { "-" }));
        g.ui.drop_toasts_after(0);
    }
    assert_eq!(table, TABLE, "the table is now:\n{table}");

    // ---- what is drawn over what
    // (A screen's own texts: those no other screen draws, opened anew.)
    let mut k = opened(g, &every);
    let plain = drawn(g);
    for s in &every {
        swap(g, &mut k, s);
        marks.insert(s, drawn(g).into_iter().filter(|w| !plain.contains(w)).collect());
        swap(g, &mut k, s);
    }
    let own: std::collections::BTreeMap<&str, Vec<String>> =
        marks.iter().map(|(s, words)| (*s, words.iter().filter(|w| marks.iter().all(|(o, others)| o == s || !others.contains(w))).cloned().collect())).collect();
    let words_of = |s: &str| -> Vec<String> {
        match s {
            "toasts" => vec!["A toast".into()],
            "defeat" => vec!["You were defeated".into()],
            s => own[s].clone(),
        }
    };
    let shown = |g: &mut Game, k: &mut Kept, screens: &[&str]| -> Vec<String> {
        for s in screens {
            match *s {
                "toasts" => g.ui.toast("A toast".into()),
                "defeat" => g.game_over = Some(1.0),
                s => swap(g, k, s),
            }
        }
        let words = drawn(g);
        for s in screens {
            match *s {
                "toasts" => g.ui.drop_toasts_after(0),
                "defeat" => g.game_over = None,
                s => swap(g, k, s),
            }
        }
        let mut seen: Vec<(usize, &str)> = screens.iter().filter_map(|s| words.iter().position(|w| words_of(s).contains(w)).map(|at| (at, *s))).collect();
        seen.sort();
        seen.into_iter().map(|(_, s)| s.to_string()).collect()
    };
    for s in &every {
        assert!(!own[s].is_empty(), "{s} draws a text of its own: {:?}", marks[s]);
    }
    // (With each own window and each front page in its place; the windows that step aside without the choices they step
    // aside for, the bar without a dialog, the toasts without a window that holds them.)
    let choices = ["heal pick", "orders"];
    for (n, w) in OWN_WINDOWS.iter().chain(&["inventory"]).enumerate() {
        for toasts in [false, true] {
            let left_out = |s: &str| {
                (choices.contains(&s) && ASIDE.contains(w)) || (*w == "action bar" && s == "dialog") || (toasts && ["own window", "world map"].contains(&s)) || (s == "toasts" && !toasts)
            };
            let front = if toasts { FRONT[n % 2] } else { FRONT[n % 3] };
            let want: Vec<&str> = DRAWN.iter().filter(|s| !left_out(s)).map(|s| if *s == "own window" { *w } else if *s == "front" { front } else { *s }).collect();
            // (Opened in another order than they are drawn.)
            let mut open: Vec<&str> = want.clone();
            open.reverse();
            assert_eq!(shown(g, &mut k, &open), want, "drawn from the lowest up with {w}, {front}");
        }
    }
    // Of several in one place the first alone.
    for list in [&OWN_WINDOWS[..], &FRONT[..]] {
        for (n, s) in list.iter().enumerate() {
            // (The companion's window and the hero's are one: the bar's place is open without them.)
            assert_eq!(shown(g, &mut k, &list[n..]), [*s], "of {:?} the first alone is drawn", &list[n..]);
        }
    }
    for w in OWN_WINDOWS.iter().chain(&["inventory"]) {
        for c in choices {
            let want: Vec<&str> = if ASIDE.contains(w) { vec![c] } else { vec![*w, c] };
            assert_eq!(shown(g, &mut k, &[*w, c]), want, "{w} while {c} is open");
        }
    }
    // Photo mode alone, the console over it.
    let rest: Vec<&str> = every.iter().filter(|s| **s != "companion").copied().collect();
    assert_eq!(shown(g, &mut k, &rest), ["photo", "console"]);
}

/// The list is one order for both: from the topmost layer down, as they are asked.
#[test]
fn who_is_drawn_on_top_is_asked_first() {
    for w in screens::SCREENS.windows(2) {
        assert!(w[0].1.layer >= w[1].1.layer, "{:?} is asked before {:?} and lies under it", w[0].0, w[1].0);
    }
    assert!(Layer::ALL.is_sorted(), "the layers are drawn from the lowest up");
}
