//! The line of talk being written, in the game's own dialog box: the event sheet asks for it
//! under a *Dialog* or *Choice* row (`ask`, which keeps a place for it), and the window draws
//! it there once the tabs are drawn (`paint`): a small game of its own, silent, draws the box
//! with the project's skin, fonts, message codes and the speaker's portrait
//! (`Game::draw_dialog_preview`), as the title screen's preview is drawn by the game.
//!
//! Making a game installs the project's look in the engine's globals (skin, fonts, language):
//! made while the Play tab's game runs, it would change that game's look, so it waits for it
//! (as the title screen's preview does). One made before is used meanwhile.

use std::cell::RefCell;

use eframe::egui;
use gfx::input::Input;
use rustpg_engine::project::Project;
use rustpg_engine::runtime::{Game, StartOptions};

/// The size the line is drawn at (the lower part of a game's screen): shown smaller.
const SIZE: (u32, u32) = (960, 240);

/// What a row asked for this frame: the line, and where it is to be shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub speaker: String,
    pub text: String,
    /// The answers of a question (`None`: a plain line).
    pub options: Option<Vec<String>>,
    rect: egui::Rect,
    clip: egui::Rect,
    layer: Option<egui::LayerId>,
}

fn asked_id() -> egui::Id {
    egui::Id::unique("dialog preview asked")
}

/// Keeps a place under the row for the line in the game's dialog box and asks the window to
/// draw it there (without a graphics device: the place says so).
pub fn ask(ui: &mut egui::Ui, speaker: &str, text: &str, options: Option<&[String]>) {
    let width = ui.available_width().clamp(160.0, 480.0);
    let size = egui::vec2(width, width * SIZE.1 as f32 / SIZE.0 as f32);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The line in the game's dialog box"));
    ui.painter().rect_filled(rect, 4.0, egui::Color32::from_gray(40));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "The game's dialog box", egui::FontId::proportional(12.0), egui::Color32::GRAY);
    let asked = Asked { speaker: speaker.to_string(), text: text.to_string(), options: options.map(<[String]>::to_vec), rect, clip: ui.clip_rect(), layer: Some(ui.layer_id()) };
    ui.ctx().data_mut(|d| d.insert_temp(asked_id(), Some(asked)));
}

/// What was asked for this frame, if anything (taken: the next frame asks again).
pub fn take(ctx: &egui::Context) -> Option<Asked> {
    ctx.data_mut(|d| d.remove_temp::<Option<Asked>>(asked_id())).flatten()
}

#[derive(Default)]
struct Preview {
    game: Option<Game>,
    screen: Option<gfx::Screen>,
    input: Option<Input>,
    texture: Option<crate::thumbs::Registered>,
    /// What the game was made from (the project and its look), and what was drawn last.
    made_for: String,
    drawn: Option<Asked>,
    /// Made, how many times; why it could not be.
    made: u32,
    error: Option<String>,
}

thread_local! {
    static PREVIEW: RefCell<Preview> = RefCell::new(Preview::default());
}

/// `shown|waiting|none made=N[ error=…]` for the script's status: whether a line is drawn.
pub fn status() -> String {
    PREVIEW.with(|p| {
        let p = p.borrow();
        let state = if p.drawn.is_some() && p.texture.is_some() { "shown" } else if p.made == 0 { "none" } else { "waiting" };
        let line = p.drawn.as_ref().map_or(String::new(), |a| format!(" line={}:{}", a.speaker, a.text.chars().take(40).collect::<String>()));
        format!("{state} made={}{line}{}", p.made, p.error.as_ref().map_or(String::new(), |e| format!(" error={e}")))
    })
}

/// Lets go of the preview's game and its picture (the project was closed): the next line asked
/// for makes one for the project open then.
pub fn forget() {
    // (Taken out first: its game and texture are dropped with no borrow of the preview held.)
    let gone = PREVIEW.with(|p| std::mem::take(&mut *p.borrow_mut()));
    drop(gone);
}

/// Draws the line a row asked for this frame where it asked, with the game's own drawing.
/// `playing`: a game runs in the Play tab (a preview game isn't made meanwhile).
pub fn paint(ctx: &egui::Context, rs: Option<&eframe::egui_wgpu::RenderState>, ws: &editor_core::Workspace, playing: bool) {
    let Some(asked) = take(ctx) else { return };
    let Some(rs) = rs else { return };
    PREVIEW.with(|p| {
        let mut p = p.borrow_mut();
        // Made again for another project, or another look (skin, fonts, language, portraits).
        let key = format!("{}|{}", ws.project.root.display(), crate::titlepreview::heavy_key(&ws.project.config));
        if p.made_for != key && !playing {
            let project = Project { root: ws.project.root.clone(), config: ws.project.config.clone(), db: ws.project.db.clone() };
            let mut screen = gfx::Screen::new(SIZE.0, SIZE.1, 1.0);
            let mut input = Input::new();
            match gfx::with_screen(&mut screen, &mut input, || Game::new(project, StartOptions { title: true, silent: true, ..Default::default() })) {
                Ok(game) => {
                    p.game = Some(game);
                    p.screen = Some(screen);
                    p.input = Some(input);
                    p.error = None;
                }
                Err(e) => p.error = Some(format!("{e:#}")),
            }
            p.made_for = key;
            p.made += 1;
            p.drawn = None;
        }
        let p = &mut *p;
        let (Some(game), Some(screen), Some(input)) = (p.game.as_mut(), p.screen.as_mut(), p.input.as_mut()) else {
            let painter = ctx.layer_painter(asked.layer.unwrap_or(egui::LayerId::background())).with_clip_rect(asked.clip);
            let why = if playing { "The dialog box shows once the game in the Play tab ends" } else { "The dialog box can't be shown" };
            painter.rect_filled(asked.rect, 4.0, egui::Color32::from_gray(40));
            painter.text(asked.rect.center(), egui::Align2::CENTER_CENTER, why, egui::FontId::proportional(12.0), egui::Color32::GRAY);
            return;
        };
        // (Drawn again only when the line changes.)
        let line = |a: &Asked| (a.speaker.clone(), a.text.clone(), a.options.clone());
        if p.drawn.as_ref().map(line) != Some(line(&asked)) {
            gfx::with_screen(screen, input, || game.draw_dialog_preview(&asked.speaker, &asked.text, asked.options.as_deref()));
            p.drawn = Some(asked.clone());
        }
        let id = p.texture.get_or_insert_with(|| crate::thumbs::Registered::new(rs, screen.texture().view(), eframe::wgpu::FilterMode::Linear)).id;
        let painter = ctx.layer_painter(asked.layer.unwrap_or(egui::LayerId::background())).with_clip_rect(asked.clip);
        painter.image(id, asked.rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }

    /// The preview's picture: the game's dialog box with the line in it, over a plain ground.
    /// Needs a graphics adapter (skipped without one, unless `RUSTPG_GPU_TESTS=1`).
    #[test]
    fn the_line_is_drawn_by_the_games_own_dialog_box() {
        let required = std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1");
        if let Err(e) = gfx::init_headless(1280, 720) {
            assert!(!required, "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rustpg-dialogpreview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example_project"), &dir);
        let project = Project::load(&dir).unwrap();
        let (mut screen, mut input) = (gfx::Screen::new(SIZE.0, SIZE.1, 1.0), Input::new());
        let mut game = gfx::with_screen(&mut screen, &mut input, || Game::new(project, StartOptions { title: true, silent: true, ..Default::default() })).unwrap();
        let mut draw = |speaker: &str, text: &str, options: Option<&[String]>| {
            gfx::with_screen(&mut screen, &mut input, || game.draw_dialog_preview(speaker, text, options));
            screen.texture().get_texture_data().bytes
        };
        // The plain ground is (40, 44, 52); the box and its text cover a good part of it.
        let ground = |px: &[u8]| px.as_chunks::<4>().0.iter().filter(|p| p[0].abs_diff(40) < 4 && p[1].abs_diff(44) < 4 && p[2].abs_diff(52) < 4).count();
        let blank = draw("", "", None);
        let line = draw("Elder", "Welcome, traveller.", None);
        let all = line.len() / 4;
        assert!(ground(&line) < all * 9 / 10, "the box covers the ground: {} of {all}", ground(&line));
        assert_ne!(line, blank, "the line is written in it");
        // A question has its answers under it; a colour code colours the text (no braces shown).
        let question = draw("Elder", "Will you help?", Some(&["Yes".to_string(), "No".to_string()]));
        assert_ne!(question, line);
        // (`RUSTPG_DIALOG_SHOT=FILE.png`: the question's picture, to look at.)
        if let Some(path) = std::env::var_os("RUSTPG_DIALOG_SHOT") {
            let _ = std::fs::write(path, rustpg_engine::imageio::Rgba { w: SIZE.0, h: SIZE.1, px: question.clone() }.encode().unwrap());
        }
        let red = |px: &[u8]| px.as_chunks::<4>().0.iter().filter(|p| p[0] > 180 && p[1] < 90 && p[2] < 90).count();
        let coloured = draw("Elder", "Beware the {c:#ff2020}red{/c} door.", None);
        assert!(red(&coloured) > red(&draw("Elder", "Beware the red door.", None)) + 20, "the code colours its words");
        let _ = std::fs::remove_dir_all(dir);
    }
}
