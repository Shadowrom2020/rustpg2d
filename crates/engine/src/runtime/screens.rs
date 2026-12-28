//! The game's screens: everything that opens over the world, one entry each in the list below. The lists that were kept
//! by hand before 0.45 are read from it: who is asked for the keys first ([`Game::update_screens`]), what lies over what
//! ([`Game::draw_screens`]), and what each one holds back while it is open ([`Rule`], [`Keys`]).
//!
//! **What goes on beneath a screen.** The world's time stands under every one ([`Game::time_stands`]): the clock, the
//! timers, the move routes, what a fight's rounds gave the world. What is only shown or heard goes on: the sounds and the
//! music, screen shake and tints, the pictures of events, the camera, rolls and captions said. A screen that stops the
//! world ([`Asked::Stopping`]) ends the frame's update where it is asked: nothing else goes on. Under a window of play
//! ([`Asked::InPlay`]) the frame goes on: the play time counts and the running event plays, the world's people stand still
//! while [`Rule::StopsPlay`] says so (who is in the middle of a step or a jump ends it). A move route the running scene
//! started goes on under that scene's dialogs ([`Game::scene_talks`]).
//!
//! The behaviour is pinned by tables in `screens_tests.rs`.

use std::ops::RangeInclusive;

use super::Game;

/// The windows and choices that are open or not (each drawn and updated by its own file, their order in the list below).
/// The large ones (menu, inventory, shop, crafting, journal, world map, creator) are fields of the game themselves.
#[derive(Default)]
pub(super) struct Windows {
    /// The level-up window (`levelup.rs`).
    pub(super) levelup: Option<super::levelup::LevelUpWin>,
    /// Lockpicking / fishing in progress (pauses the world).
    pub(super) minigame: Option<super::minigame::Minigame>,
    /// A picture of *Show image* (not saved).
    pub(super) image: Option<super::image::ImageView>,
    /// The open "Heal whom?" choice.
    pub(super) heal_pick: Option<super::healing::HealPick>,
    /// The open companion orders menu (B).
    pub(super) orders: Option<super::orders::OrderMenu>,
    /// The open formation window (`formwin.rs`).
    pub(super) formation: Option<super::formwin::FormWin>,
    /// A shape waiting for the hero's choice of beast.
    pub(super) shape_pick: Option<super::shapes::ShapePick>,
    /// A travel spell's places waiting for the hero's choice (`SpellPart::Travel`: `travel.rs`).
    pub(super) spell_places: Option<Vec<super::travel::SpellTrip>>,
    /// The travel screen of a world map, while it is open (`travel.rs`).
    pub(super) travel: Option<super::travel::Travel>,
    /// The window a script opened (`window_open`), not saved.
    pub(super) script: Option<super::script_hud::WindowUi>,
    /// The window of *Input number* / *Input text* (the event waits for it).
    pub(super) input: Option<super::input_box::InputBox>,
    /// The short rest's window (spending hit dice).
    pub(super) rest: Option<super::rest::ShortRest>,
    /// *Scroll text* rolling (the event waits).
    pub(super) scroll: Option<super::scroll_text::ScrollText>,
    /// A companion window to open once the running event is over (`Action::OpenCompanion`).
    pub(super) pending_companion: Option<u32>,
    /// The windows' long texts that scroll in their boxes (`ui::Scrolls`).
    pub(super) scrolls: super::ui::Scrolls,
}

/// What a frame gives the screens.
pub(super) struct Frame {
    /// The frame's seconds.
    pub dt: f32,
    /// Whether Esc may open the pause menu now.
    pub can_pause: bool,
}

/// How a screen takes the keys.
enum Asked {
    /// Before the world's update: the function handles it (and opens it, where a key or the game's state does) and says
    /// whether it is open, which ends the frame's update.
    Stopping(fn(&mut Game, &Frame) -> bool),
    /// Within the world's update ([`Game::update`] hands the keys from one to the next).
    InPlay,
}

/// Where a screen is drawn, the lowest first: the list goes from the highest layer down (a test). Screens in one layer are
/// drawn from the list's last up, all that are open; of [`Layer::Window`] and [`Layer::Front`] only the first open one is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Layer {
    /// A part of the HUD: drawn with it, not by [`Game::draw_screens`].
    Hud,
    /// The travel screen: a merchant met on the way opens a shop over it.
    Journey,
    /// The game's own windows.
    Window,
    Map,
    /// Small menus and choices beside what they are about. (The captions and toasts lie over them.)
    Choice,
    LevelUp,
    /// The creator's pages, the title screen and the pause menu. (The red of a defeat lies under them.)
    Front,
    /// What a script or the game asks: also over the title screen, whose entries run scripts.
    Ask,
    /// A line of talk, a question: a button of a script's window or an entry of the title screen says one.
    Dialog,
    /// Text rolling up over black: a script's window has a button for it.
    Roll,
    /// The picture an event waits for, over whatever asked for it.
    Picture,
    /// Fishing, and the dark of a night's sleep.
    Scene,
    /// Photo mode's bar: nothing but the console is drawn with it.
    Photo,
    /// (The achievements' cards lie under it.)
    Console,
}

impl Layer {
    pub(super) const ALL: [Layer; 14] = [
        Layer::Hud, Layer::Journey, Layer::Window, Layer::Map, Layer::Choice, Layer::LevelUp, Layer::Front, Layer::Ask, Layer::Dialog, Layer::Roll, Layer::Picture, Layer::Scene, Layer::Photo, Layer::Console,
    ];
}

/// Whether plugins' keys count while a screen is open (`plugin_keys.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Keys {
    /// None do.
    None,
    /// Those that count while a window is open.
    Window,
    /// As without the screen.
    AsBefore,
}

/// What an open screen holds back or changes elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Rule {
    /// The world's people, spells and fights stand still ([`Game::modal`]).
    StopsPlay,
    /// The event that opened it waits until it is closed (`ActionHost::blocked`).
    EventWaits,
    /// An event on a journey is still going on (with [`Rule::StopsPlay`]'s: `Game::road_event_busy`).
    RoadWaits,
    /// Toasts and achievements' cards wait: it covers their place ([`Game::full_window_open`]).
    ToastsWait,
    /// The HUD stays over a map change's black, with it ([`Game::hud_under_fade`]).
    HudStays,
    /// Neither the pause menu, the map nor photo mode opens over it.
    KeepsKeys,
    /// The windows that say [`Rule::StepsAside`] are not drawn: someone in the world is chosen.
    ClearsView,
    /// Not drawn while a screen with [`Rule::ClearsView`] is open.
    StepsAside,
}

/// A screen's entry.
pub(super) struct Entry {
    /// Whether it is open.
    open: fn(&Game) -> bool,
    asked: Asked,
    pub layer: Layer,
    /// Draws it (nothing when it is closed).
    draw: fn(&mut Game),
    keys: Keys,
    rules: &'static [Rule],
}

/// Makes [`Screen`] and [`SCREENS`] of one list.
macro_rules! screens {
    ($($(#[$doc:meta])* $name:ident: $entry:expr,)*) => {
        /// Everything that opens over the world, the topmost first: in this order they are asked for the keys (while one
        /// is open, those after it are not asked), and each is drawn over those after it.
        ///
        /// **A new screen is one entry of this list**, at the place where it is to lie, and its state in a field of
        /// [`Game`]. The entry says: `open`, whether it is; `asked`, [`Asked::Stopping`] with its update (which returns
        /// whether it is open) or [`Asked::InPlay`]; `layer` and `draw`, what it lies over ([`Layer`]) and its drawing;
        /// `keys`, whether plugins' keys count; `rules`, what it holds back ([`Rule`], none: `&[]`). (A window of play
        /// is also asked in [`Game::update`], where the keys are handed from one to the next: a call there.) Then
        /// `screens_tests.rs` gets it too: how it is opened, its place in the orders, its row of the table.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(super) enum Screen {
            $($(#[$doc])* $name,)*
        }

        /// The screens with their entries.
        pub(super) static SCREENS: &[(Screen, Entry)] = &[$((Screen::$name, $entry),)*];
    };
}

use Asked::{InPlay, Stopping};
use Rule::*;

screens! {
    /// The developer console (F4 with `--dev`).
    Console: Entry { open: |g| g.dev.open, asked: Stopping(|g, f| g.update_dev(f.dt)), layer: Layer::Console, draw: |g| g.draw_console(), keys: Keys::AsBefore, rules: &[] },
    /// Photo mode: only the camera moves.
    Photo: Entry {
        open: Game::photo_on,
        asked: Stopping(|g, f| {
            let on = g.photo_on();
            if on {
                g.update_photo(f.dt);
            }
            on
        }),
        layer: Layer::Photo,
        draw: |g| g.draw_photo_hint(),
        keys: Keys::AsBefore,
        rules: &[],
    },
    /// The night passes behind a dark screen.
    Sleep: Entry { open: Game::sleeping, asked: Stopping(|g, f| g.update_sleep(f.dt)), layer: Layer::Scene, draw: |g| g.draw_sleep(), keys: Keys::None, rules: &[EventWaits] },
    /// Fishing (Esc gives up).
    Minigame: Entry { open: Game::minigame_open, asked: Stopping(|g, f| g.update_minigame(f.dt)), layer: Layer::Scene, draw: |g| g.draw_minigame(), keys: Keys::None, rules: &[EventWaits, RoadWaits] },
    /// A picture an event waits for. (One that doesn't wait lies under the dialogs and holds nothing: [`Game::draw_image`]
    /// in `drawing.rs`.)
    Image: Entry { open: Game::image_waiting, asked: Stopping(|g, f| g.update_image(f.dt)), layer: Layer::Picture, draw: |g| g.draw_image(true), keys: Keys::None, rules: &[EventWaits, RoadWaits] },
    /// Text rolling up the screen (over the title screen too).
    ScrollText: Entry { open: Game::scroll_open, asked: Stopping(|g, f| g.update_scroll_text(f.dt)), layer: Layer::Roll, draw: |g| g.draw_scroll_text(), keys: Keys::None, rules: &[StopsPlay, EventWaits] },
    /// A line of talk or a question: over a script's window whose button says it, and over the title screen, where an entry
    /// of its own does ([`Game::update_title_dialog`]).
    Dialog: Entry { open: |g| g.ui.dialog_open(), asked: InPlay, layer: Layer::Dialog, draw: |g| g.draw_dialog(), keys: Keys::None, rules: &[StopsPlay, EventWaits, KeepsKeys] },
    /// The short rest.
    Rest: Entry { open: Game::rest_open, asked: Stopping(|g, _| g.update_rest()), layer: Layer::Ask, draw: |g| g.draw_rest(), keys: Keys::Window, rules: &[StopsPlay, EventWaits] },
    /// *Input number*, *Input text*.
    InputBox: Entry { open: Game::input_open, asked: Stopping(|g, _| g.update_input_box()), layer: Layer::Ask, draw: |g| g.draw_input_box(), keys: Keys::None, rules: &[StopsPlay, EventWaits] },
    /// A script's window.
    ScriptWindow: Entry {
        open: Game::script_window_open,
        asked: Stopping(|g, _| {
            g.take_window_request();
            g.update_script_window()
        }),
        layer: Layer::Ask,
        draw: |g| g.draw_script_window(),
        keys: Keys::Window,
        rules: &[StopsPlay],
    },
    /// The character creator.
    Creator: Entry { open: |g| g.creator.is_some(), asked: Stopping(|g, f| g.update_creator(f.dt)), layer: Layer::Front, draw: |g| g.draw_creator(), keys: Keys::None, rules: &[KeepsKeys] },
    /// Its step *Your party*.
    PartyBuilder: Entry { open: |g| g.your_party.builder.is_some(), asked: Stopping(|g, f| g.update_party_builder(f.dt)), layer: Layer::Front, draw: |g| g.draw_party_builder(), keys: Keys::None, rules: &[] },
    /// The pause menu, the title screen, the defeat menu.
    Menu: Entry { open: Game::menu_open, asked: Stopping(|g, f| {
            let open = g.update_menu(f.can_pause);
            g.update_title_event(f.dt);
            open
        }), layer: Layer::Front, draw: |g| g.draw_menu(), keys: Keys::None, rules: &[ToastsWait] },
    /// A level-up's choices (it opens by itself, between fights and dialogs).
    LevelUp: Entry { open: |g| g.windows.levelup.is_some(), asked: Stopping(|g, _| g.update_levelup()), layer: Layer::LevelUp, draw: |g| g.draw_levelup(), keys: Keys::Window, rules: &[KeepsKeys] },
    /// *Heal whom?*
    HealPick: Entry { open: Game::heal_picking, asked: Stopping(|g, _| g.update_heal_pick()), layer: Layer::Choice, draw: |g| g.draw_heal_pick(), keys: Keys::Window, rules: &[HudStays, ClearsView, KeepsKeys] },
    /// The companions' orders (B).
    Orders: Entry { open: Game::order_menu_open, asked: Stopping(|g, _| g.update_order_menu()), layer: Layer::Choice, draw: |g| g.draw_order_menu(), keys: Keys::Window, rules: &[HudStays, ClearsView, KeepsKeys] },
    /// What can be tried on a locked door or chest.
    LockMenu: Entry { open: Game::lock_menu_open, asked: Stopping(|g, _| g.update_lock_menu()), layer: Layer::Choice, draw: |g| g.draw_lock_menu(), keys: Keys::Window, rules: &[KeepsKeys] },
    /// Whether to attack someone friendly.
    AttackAsk: Entry { open: Game::attack_ask_open, asked: Stopping(|g, _| g.update_attack_ask()), layer: Layer::Choice, draw: |g| g.draw_attack_ask(), keys: Keys::Window, rules: &[KeepsKeys] },
    /// A jump across a chasm, a climb out of one.
    ChasmMenu: Entry { open: Game::chasm_menu_open, asked: Stopping(|g, _| g.update_chasm_menu()), layer: Layer::Choice, draw: |g| g.draw_chasm_menu(), keys: Keys::Window, rules: &[KeepsKeys] },
    /// The map (M).
    WorldMap: Entry { open: Game::world_map_open, asked: Stopping(|g, f| g.update_world_map(f.dt)), layer: Layer::Map, draw: |g| g.draw_world_map(), keys: Keys::Window, rules: &[ToastsWait, KeepsKeys] },
    /// The party's formation.
    Formation: Entry { open: Game::formation_win_open, asked: InPlay, layer: Layer::Window, draw: |g| g.draw_formation_window(), keys: Keys::Window, rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys] },
    /// Buying and selling.
    Shop: Entry { open: |g| g.shop.is_open(), asked: InPlay, layer: Layer::Window, draw: |g| g.draw_shop_ui(), keys: Keys::Window, rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys] },
    /// A workbench's recipes.
    Crafting: Entry { open: Game::crafting_open, asked: InPlay, layer: Layer::Window, draw: |g| g.draw_crafting_ui(), keys: Keys::Window, rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys] },
    /// The journal (J).
    Journal: Entry { open: Game::journal_open, asked: InPlay, layer: Layer::Window, draw: |g| g.draw_journal(), keys: Keys::Window, rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys] },
    /// The character window's skills and spells.
    Skills: Entry {
        open: Game::skills_open,
        asked: InPlay,
        layer: Layer::Window,
        draw: |g| {
            g.draw_window_frame();
            g.draw_skills_ui();
        },
        keys: Keys::Window,
        rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys, StepsAside],
    },
    /// The hero's bag and gear, a container's or a party member's beside it.
    Inventory: Entry {
        open: |g| g.inv.is_open(),
        asked: InPlay,
        layer: Layer::Window,
        draw: |g| {
            g.draw_window_frame();
            g.draw_inventory_ui();
        },
        keys: Keys::Window,
        rules: &[StopsPlay, ToastsWait, HudStays, KeepsKeys, StepsAside],
    },
    /// The travel screen of a world map (a journey loaded with a game opens it).
    Travel: Entry { open: Game::travel_open, asked: Stopping(|g, f| g.update_travel(f.dt)), layer: Layer::Journey, draw: |g| g.draw_travel(), keys: Keys::Window, rules: &[KeepsKeys] },
    /// The action bar while it has the focus or a list of it is open.
    ActionBar: Entry { open: |g| g.bar.focus.is_some() || g.bar.list.is_some(), asked: Stopping(|g, _| g.update_action_bar_modal()), layer: Layer::Hud, draw: |_| {}, keys: Keys::Window, rules: &[StopsPlay, KeepsKeys] },
}

impl Game {
    /// Asks the screens in order: whether one that stops the world is open (the frame's update ends with it). An open
    /// window of play ends the asking too: the frame goes on and gives it the keys.
    pub(super) fn update_screens(&mut self, frame: &Frame) -> bool {
        for (screen, e) in SCREENS {
            match e.asked {
                Stopping(update) if update(self, frame) => return true,
                // (On the title screen there is no world to go on with.)
                InPlay if (e.open)(self) => return self.on_title() && self.update_title_dialog(frame.dt),
                _ => {}
            }
            // The plugins' keys (`plugin_keys.rs`), before the first screen of play takes the keys.
            if *screen == Screen::Photo {
                self.update_plugin_keys();
            }
        }
        false
    }

    /// Draws the open screens of `layers`, the lowest first.
    pub(super) fn draw_screens(&mut self, layers: RangeInclusive<Layer>) {
        for layer in Layer::ALL.into_iter().filter(|l| layers.contains(l)) {
            let mut here = SCREENS.iter().map(|(_, e)| e).filter(|e| e.layer == layer);
            match layer {
                Layer::Window => {
                    let aside = self.screen_says(ClearsView);
                    match here.find(|e| (e.open)(self)) {
                        Some(e) if !(aside && e.rules.contains(&StepsAside)) => (e.draw)(self),
                        // (Under a map change's black they were drawn before it: `Game::draw_hud_layer`.)
                        None if !aside && !self.hud_under_fade() => self.draw_bar_and_buttons(),
                        _ => {}
                    }
                }
                Layer::Front => {
                    if let Some(e) = here.find(|e| (e.open)(self)) {
                        (e.draw)(self);
                    }
                }
                _ => here.rev().for_each(|e| (e.draw)(self)),
            }
        }
    }

    /// Whether a screen of `layers` is open.
    pub(super) fn layer_open(&self, layers: RangeInclusive<Layer>) -> bool {
        SCREENS.iter().any(|(_, e)| layers.contains(&e.layer) && (e.open)(self))
    }

    /// Whether an open screen says `rule`.
    pub(super) fn screen_says(&self, rule: Rule) -> bool {
        SCREENS.iter().any(|(_, e)| e.rules.contains(&rule) && (e.open)(self))
    }

    /// Whether an open screen says `keys` of the plugins' keys.
    pub(super) fn screen_keys(&self, keys: Keys) -> bool {
        SCREENS.iter().any(|(_, e)| e.keys == keys && (e.open)(self))
    }

    /// Whether one of the game's own windows is open ([`Layer::Window`]: the character window, a container, a shop,
    /// crafting, the journal, the formation).
    pub(super) fn inventory_open(&self) -> bool {
        SCREENS.iter().any(|(_, e)| e.layer == Layer::Window && (e.open)(self))
    }

    /// Gameplay is paused while a dialog or a window is open.
    pub(super) fn modal(&self) -> bool {
        self.screen_says(StopsPlay)
    }

    /// Whether the world's time stands, as it does under every screen: the clock, timers, move routes and what a fight's
    /// rounds gave the world wait until it is closed.
    ///
    /// Not while an event plays that would wait for them for ever: one on a journey (the travel screen stays open under it),
    /// and one begun from one of the game's own windows (a thing used, bought or made there), which takes no key until the
    /// event is over.
    pub(super) fn time_stands(&self) -> bool {
        SCREENS.iter().any(|(_, e)| {
            let event_plays = match e.layer {
                Layer::Journey => self.road_event_running(),
                Layer::Window => self.events.runner.busy(),
                _ => false,
            };
            (e.open)(self) && !event_plays
        })
    }

    /// Whether the world's time stands only because a line of the running scene is read: the move routes the scene itself
    /// started go on (someone walks off while another speaks), every other one stands ([`Game::update_routes`]).
    pub(super) fn scene_talks(&self) -> bool {
        self.events.runner.busy() && self.ui.dialog_open() && SCREENS.iter().all(|(_, e)| e.layer == Layer::Dialog || !(e.open)(self))
    }

    /// Whether a window that covers the screen's middle is open: what the game has to say there (toasts, an
    /// achievement's card) waits until it is closed.
    pub(super) fn full_window_open(&self) -> bool {
        self.screen_says(ToastsWait)
    }
}
