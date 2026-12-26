//! What belongs to a game and not to the thread it runs on: its [`Look`] (the skin, the fonts, the
//! language and its units, high contrast, the text's size), what it said ([`say::List`]), its keys ([`keys::Keys`]: the player's and
//! the plugins'), its dice and other random numbers, the swing of its figures' cloth and its 3D scene
//! ([`scene3d::Own`]: *Shadows*, *Smoothing* and *Water reflections*, the meshes, what the last frame drew).
//!
//! The drawing functions, `lang::tr`, `keys::act_pressed` and `dice::die` take no game: they use what is in
//! place on the thread. A game puts its own in place while it runs ([`Game::put_in_place`]; every function of
//! [`Game`] that is called from outside does, `frame`, `update` and `draw` first of all) and takes it out
//! again at the end, as `gfx::with_screen` does with a view. So two games in one process (the editor's Play
//! tab and its previews) keep their own. Outside a game's turn the thread's own is in place: English, the
//! built-in look without fonts, the default keys, dice of its own.

use std::cell::RefCell;
use std::rc::Rc;

use super::{skin, text, ui, Game};
use crate::render::{moving, scene3d, sway};
use crate::srd::dice;
use crate::{dialog_codes, keys, lang, say};

/// The languages a game is offered in, and its texts before any of them.
pub(super) struct Languages {
    /// The database as written (`project.db` is it translated into the current language).
    pub(super) original: crate::defs::Database,
    /// The languages the game offers (code, name) and the current one.
    pub(super) offered: Vec<(String, String)>,
    pub(super) code: String,
}

/// How a game looks and speaks.
#[derive(Default)]
struct Look {
    skin: Rc<skin::Active>,
    /// The colour names the skin adds to the message codes.
    colors: Vec<(String, [u8; 3])>,
    fonts: text::FontSet,
    language: lang::Spoken,
    /// High contrast and the size of what players read.
    reading: ui::Reading,
}

impl Look {
    fn exchange(&mut self) {
        skin::exchange(&mut self.skin);
        dialog_codes::exchange_skin_colors(&mut self.colors);
        text::exchange(&mut self.fonts);
        lang::exchange(&mut self.language);
        ui::exchange(&mut self.reading);
    }
}

/// A game's own of all that; while it is in place, the thread's.
pub(super) struct Own {
    look: Look,
    keys: keys::Keys,
    dice: dice::Dice,
    picks: gfx::rand::RandGenerator,
    cloth: sway::Cloth,
    figures: moving::Figures,
    /// The 3D scene: the player's choices for it, its passes and meshes, what the last frame drew.
    scene: scene3d::Own,
    /// What it said (`say!`), and while it is in place the list that was there before.
    said: say::List,
    said_outside: Option<say::List>,
    in_place: bool,
}

impl Own {
    /// A new game's: a plain look and default keys (the game sets its own up while they are in place), and
    /// the random numbers of the thread from where they are now, so what was seeded before a game is made
    /// (`RUSTPG_SEED`, a test's `dice::seed`) holds for it. The thread goes on with others: the next game
    /// made on it rolls differently. A list of what is said that is in place on the thread becomes the game's: it has
    /// what was said while the game's project was read.
    pub(super) fn new() -> Rc<RefCell<Own>> {
        let dice = dice::Dice::take();
        let mut picks = gfx::rand::RandGenerator::new();
        picks.srand(dice.next_seed());
        gfx::rand::exchange(&mut picks);
        Rc::new(RefCell::new(Own { look: Look::default(), keys: Default::default(), dice, picks, cloth: Default::default(), figures: Default::default(), scene: Default::default(), said: say::here().unwrap_or_default(), said_outside: None, in_place: false }))
    }

    fn exchange(&mut self) {
        self.look.exchange();
        keys::exchange(&mut self.keys);
        dice::exchange(&mut self.dice);
        gfx::rand::exchange(&mut self.picks);
        sway::exchange(&mut self.cloth);
        moving::exchange(&mut self.figures);
        scene3d::exchange(&mut self.scene);
        if !self.in_place {
            self.said_outside = Some(self.said.clone());
        }
        say::exchange(&mut self.said_outside);
        self.in_place = !self.in_place;
    }

    /// Puts `own` in place until the returned guard is dropped (nothing to do when it is already).
    pub(super) fn place(own: &Rc<RefCell<Own>>) -> InPlace {
        let mut o = own.borrow_mut();
        if o.in_place {
            return InPlace(None);
        }
        o.exchange();
        InPlace(Some(own.clone()))
    }
}

/// A game's look, keys and dice are in place while this lives ([`Game::put_in_place`]).
#[must_use = "the game's look, keys and dice are in place only while the guard lives"]
pub struct InPlace(Option<Rc<RefCell<Own>>>);

impl Drop for InPlace {
    fn drop(&mut self) {
        if let Some(own) = &self.0 {
            own.borrow_mut().exchange();
        }
    }
}

impl Game {
    /// Puts the game's look, language, keys and dice in place on this thread until the returned guard is
    /// dropped. The game's own functions do it themselves; needed around code outside the game that asks
    /// for them (`lang::tr_ui`, `keys::keys_of`, `dice::seed`: the autoplay's words, tests).
    pub fn put_in_place(&self) -> InPlace {
        let placed = Own::place(&self.own);
        if placed.0.is_some() {
            self.said_list().now(self.world.clock.play_time, &self.loaded.map.name);
        }
        placed
    }

    /// The list of what the game said.
    pub(super) fn said_list(&self) -> say::List {
        self.own.borrow().said.clone()
    }

    /// What the game said (`say!`: bad data, an event that did nothing and why), the newest last: the last
    /// [`say::KEPT`] lines, with their kind, play time and place.
    pub fn said(&self) -> Vec<say::Line> {
        self.said_list().lines()
    }

    /// Forgets what the game said until now.
    pub fn clear_said(&self) {
        self.said_list().clear();
    }

    /// `status()`: how often each kind of message was said, of the lines kept (`events:2,travel:1`; `-`: none).
    pub(super) fn said_status(&self) -> String {
        self.said_list().counts()
    }

    /// Makes the game's random numbers repeat from here on, both kinds: the dice, and those of loot, where
    /// monsters stand, who wanders where (autoplay `seed N`).
    pub fn seed(&self, n: u64) {
        let _in = self.put_in_place();
        dice::seed(n);
        gfx::rand::srand(n);
    }
}
