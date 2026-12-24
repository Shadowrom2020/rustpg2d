//! Two games in one process, as the editor's Play tab and its previews: each keeps its own look (skin, fonts,
//! language, units, contrast, the text's size), its own keys and its own dice (`runtime::look`), however their
//! frames alternate. One is the example in English; the other has the wooden skin with red text, German, large text
//! and the journal on another key. What each does with the other running is what it does alone.

use rustpg_engine::gfx::{self, prelude::KeyCode};
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{input, Game, StartOptions};
use rustpg_engine::settings::Settings;
use rustpg_engine::skin::SkinColor;
use rustpg_engine::{dialog_codes, keys, lang};

use crate::common::{example_copy, field, Scratch};

/// A line of the example with a German translation, and a key's name in a line of its own.
const LINES: [&str; 2] = ["Welcome back, friend of the elves. Have a look at my herbs.", "{key:journal} {c:ours}red or not{/c}"];

/// One of the two with its screen, and what it did.
struct One {
    game: Game,
    screen: gfx::Screen,
    input: gfx::input::Input,
    did: Vec<String>,
}

impl One {
    fn new(tmp: &Scratch, second: bool) -> One {
        let mut project = Project::load(&tmp.join("proj")).expect("the example loads");
        project.config.creation.enabled = false;
        project.config.progression.enabled = false;
        if second {
            project.config.name = "The second game".into();
            project.config.skin = "wood".into();
            let skin = project.db.skins.iter_mut().find(|s| s.id == "wood").expect("the example's wooden skin");
            skin.text.normal = Some(SkinColor([255, 0, 0, 255]));
            skin.colors.push(("ours".into(), SkinColor([255, 0, 0, 255])));
            let journal = [("journal".to_string(), vec!["f7".to_string()])].into();
            Settings { language: Some("de".into()), keys: journal, text_size: 2, high_contrast: false, ..Default::default() }.save(&project.config.name).expect("the settings are written");
        }
        let (mut screen, mut input) = (gfx::Screen::new(960, 540, 1.0), gfx::input::Input::new());
        let start = StartOptions { title: false, dev: true, silent: true, lang: (!second).then(|| "en".into()), map: Some("house".into()), spawn: Some("start".into()), ..Default::default() };
        let game = gfx::with_screen(&mut screen, &mut input, || Game::new(project, start)).expect("the game starts");
        game.seed(if second { 5 } else { 11 });
        One { game, screen, input, did: Vec::new() }
    }

    /// A frame of it, and what its random numbers say then: a roll of its scripts', and where someone would wander.
    fn frame(&mut self) {
        let game = &mut self.game;
        gfx::with_screen(&mut self.screen, &mut self.input, || {
            game.frame();
            game.console_command("roll(\"4d100\")");
        });
        self.input.end_frame();
        let pick: u32 = {
            let _in = self.game.put_in_place();
            gfx::rand::gen_range(0, 1_000_000)
        };
        self.did.push(format!("{} {pick} journal={}", self.game.console_lines().last().expect("the roll"), field(&self.game, "journal")));
    }

    /// The picture of `line` in its dialog box (over a plain ground: nothing in it moves with the clock).
    fn says(&mut self, line: &str) -> Vec<u8> {
        let game = &mut self.game;
        gfx::with_screen(&mut self.screen, &mut self.input, || game.draw_dialog_preview("Elder", line, None));
        self.screen.texture().get_texture_data().bytes
    }

    /// What its look and keys are, asked while they are in place.
    fn own(&self) -> (String, String, String, bool, Vec<KeyCode>, Option<[u8; 3]>) {
        let _in = self.game.put_in_place();
        (lang::tr_ui("Save game").into_owned(), lang::feet(30.0), field(&self.game, "skin"), lang::metric(), keys::keys_of(keys::Act::Journal), dialog_codes::color("ours"))
    }
}

/// Frames of the games in turn; in the 20th the journal's usual key is pressed, in the 30th the other one's.
fn play(games: &mut [&mut One]) {
    for k in 0..40 {
        let pressed: &[KeyCode] = match k {
            20 => &[KeyCode::J],
            30 => &[KeyCode::F7],
            _ => &[],
        };
        input::inject(pressed, pressed);
        gfx::begin_frame();
        for g in games.iter_mut() {
            g.frame();
        }
        gfx::end_frame();
    }
    input::inject(&[], &[]);
}

fn reds(picture: &[u8]) -> usize {
    picture.as_chunks::<4>().0.iter().filter(|p| p[0] > 180 && p[1] < 60 && p[2] < 60).count()
}

/// Where two pictures differ by more than the glyphs' edges: how many pixels, the box around them, by how much at most.
/// (A font's glyph atlas packs its glyphs anew in the order of a `HashMap` when it grows: it ends 1024, 2048 or 4096
/// wide by chance, and in the widest the top row of the letters is rounded otherwise, by 92 of 255 at most: also of a game alone.)
fn differs(a: &[u8], b: &[u8]) -> Option<String> {
    let (mut n, mut most, mut min, mut max) = (0, 0, (usize::MAX, usize::MAX), (0, 0));
    for (k, (p, q)) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).enumerate().filter(|(_, (p, q))| p != q) {
        let (x, y) = (k % 960, k / 960);
        (n, min, max) = (n + 1, (min.0.min(x), min.1.min(y)), (max.0.max(x), max.1.max(y)));
        most = p.iter().zip(q).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0).max(most);
    }
    (most > 100).then(|| format!("{n} pixels from {min:?} to {max:?}, by {most} at most"))
}

#[test]
fn two_games_keep_their_own_look_keys_and_dice() {
    if !crate::common::start_whole("two_games::two_games_keep_their_own_look_keys_and_dice", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("two_games");
    example_copy(&tmp.join("proj"));
    // Each alone.
    let alone: Vec<(Vec<String>, Vec<Vec<u8>>)> = [false, true]
        .map(|second| {
            let mut one = One::new(&tmp, second);
            play(&mut [&mut one]);
            let pictures = LINES.iter().map(|l| one.says(l)).collect();
            (one.did, pictures)
        })
        .into();
    // (`RUSTPG_TWO_GAMES_SHOT=DIR`: the pictures, to look at.)
    if let Some(dir) = std::env::var_os("RUSTPG_TWO_GAMES_SHOT") {
        for (g, (_, pictures)) in alone.iter().enumerate() {
            for (l, px) in pictures.iter().enumerate() {
                let _ = std::fs::write(std::path::Path::new(&dir).join(format!("game{g}-line{l}.png")), rustpg_engine::imageio::Rgba { w: 960, h: 540, px: px.clone() }.encode().unwrap());
            }
        }
    }
    assert_ne!(alone[0].0, alone[1].0, "other seeds, other rolls");
    // Both, the second made after the first and their frames in turn.
    let (mut a, mut b) = (One::new(&tmp, false), One::new(&tmp, true));
    play(&mut [&mut a, &mut b]);
    assert_eq!(a.did, alone[0].0, "the first rolls and answers its keys as alone");
    assert_eq!(b.did, alone[1].0, "the second rolls and answers its keys as alone");
    // Its journal opened by its own key, not by the other's.
    let open = |one: &One, k: usize| !one.did[k].ends_with("journal=closed");
    assert_eq!((open(&a, 18), open(&a, 22), open(&b, 28), open(&b, 32)), (false, true, false, true), "{:?} {:?}", a.did, b.did);
    // The language, units, skin, keys and colour names of each.
    assert_eq!(a.own(), ("Save game".into(), "30 ft".into(), "leather".into(), false, vec![KeyCode::J], None));
    assert_eq!(b.own(), ("Spiel speichern".into(), "9 m".into(), "wood".into(), true, vec![KeyCode::F7], Some([255, 0, 0])));
    // Their dialog boxes, drawn in turn, are those drawn alone.
    for _ in 0..2 {
        for (k, line) in LINES.iter().enumerate() {
            assert_eq!(differs(&a.says(line), &alone[0].1[k]), None, "the first's box: {line}");
            assert_eq!(differs(&b.says(line), &alone[1].1[k]), None, "the second's box: {line}");
        }
    }
    assert!(reds(&alone[1].1[1]) > reds(&alone[0].1[1]) + 100, "the second's red words: {} and {}", reds(&alone[0].1[1]), reds(&alone[1].1[1]));
    // Outside them nothing of theirs is left: English, the default keys, no colour names of a skin.
    let nobody = || (lang::tr_ui("Save game").into_owned(), lang::metric(), keys::keys_of(keys::Act::Journal), dialog_codes::color("ours"));
    assert_eq!(nobody(), ("Save game".to_string(), false, vec![KeyCode::J], None));
    // One goes, the other stays as it was.
    drop(a);
    assert_eq!(differs(&b.says(LINES[0]), &alone[1].1[0]), None, "the second's box after the first has gone");
    // A panic in a game's turn puts the thread's own back too.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _in = b.game.put_in_place();
        panic!("a failing script, say");
    }));
    assert_eq!(nobody(), ("Save game".to_string(), false, vec![KeyCode::J], None));
}

/// Two games drawing the harbour's water, their frames in turn: each with its own *Shadows*, *Smoothing* and *Water
/// reflections*, and each `status` with what its own last frame drew.
#[test]
fn two_games_keep_their_own_scene() {
    if !crate::common::start_whole("two_games::two_games_keep_their_own_scene", 960, 540, 1.0 / 20.0) {
        return;
    }
    let tmp = Scratch::new("two_scenes");
    example_copy(&tmp.join("proj"));
    let new = |name: &str, on: bool, map: &str| {
        let mut project = Project::load(&tmp.join("proj")).expect("the example loads");
        project.config.creation.enabled = false;
        project.config.name = name.into();
        Settings { shadows: Some(on), smoothing: Some(on), reflections: Some(on), ..Default::default() }.save(name).expect("the settings are written");
        let (mut screen, mut input) = (gfx::Screen::new(960, 540, 1.0), gfx::input::Input::new());
        let start = StartOptions { title: false, dev: true, silent: true, map: Some(map.into()), ..Default::default() };
        let game = gfx::with_screen(&mut screen, &mut input, || Game::new(project, start)).expect("the game starts");
        One { game, screen, input, did: Vec::new() }
    };
    let (mut full, mut plain, mut dry) = (new("All on", true, "harbour"), new("All off", false, "harbour"), new("Indoors", true, "house"));
    play(&mut [&mut full, &mut plain, &mut dry]);
    let said = |one: &One| ["shadows", "smoothing", "water"].map(|f| field(&one.game, f)).join(" ");
    assert_eq!((said(&full), said(&plain), said(&dry)), ("on msaa reflections".into(), "off none plain".into(), "on msaa -".into()));
    // What a frame drew stays the game's while the others draw theirs.
    let drew = |one: &One| {
        let _in = one.game.put_in_place();
        format!("{:?}", rustpg_engine::render::scene3d::last_stats())
    };
    let before = drew(&full);
    plain.frame();
    dry.frame();
    assert!(drew(&full) == before && drew(&plain) != before && drew(&dry) != before, "{before}\n{}\n{}", drew(&plain), drew(&dry));
    // An option changed in one is not changed in the other, nor outside.
    let on = |one: &One| {
        let _in = one.game.put_in_place();
        rustpg_engine::render::scene3d::options().reflections
    };
    {
        let _in = full.game.put_in_place();
        rustpg_engine::render::scene3d::set_reflections(Some(false));
    }
    assert_eq!((on(&full), on(&plain), on(&dry), rustpg_engine::render::scene3d::options().reflections), (false, false, true, true));
}
