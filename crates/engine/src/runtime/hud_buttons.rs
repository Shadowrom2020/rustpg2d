//! The buttons in the HUD's bottom-right corner: the character window and the map.

use gfx::prelude::*;

use super::input;
use super::inventory_ui::Side;
use super::text::draw_text;
use super::{skin, Game};

/// Where the HUD was drawn last, and whether it is hidden.
pub(super) struct Hud {
    /// Bottom of the player's HUD panel as last drawn (the companions' rows go below it).
    pub(super) bottom: std::cell::Cell<f32>,
    /// Right edge of the player's HUD panel as last drawn (0 = none drawn): the fight's turn order bar stays
    /// right of it.
    pub(super) right: std::cell::Cell<f32>,
    /// Where the HUD's parts were drawn last frame (screen rectangles in the interface's points):
    /// the pointer over one of them belongs to the HUD ([`Game::hud_has_pointer`]).
    pub(super) parts: std::cell::RefCell<Vec<Rect>>,
    /// The HUD's parts of the last whole frame (what a popup placed beside a creature keeps clear of
    /// the same way in the update and in the drawing).
    pub(super) seen: std::cell::RefCell<Vec<Rect>>,
    /// The HUD is hidden (H, or a script / action); not saved.
    pub(super) hidden: bool,
    /// The player hid the interface themselves (H): the speech bubbles go with it then. Hidden by a
    /// script or a cut-scene, the scene's people still speak.
    pub(super) hidden_by_key: bool,
}

impl Hud {
    pub(super) fn new() -> Hud {
        Hud {
            bottom: std::cell::Cell::new(80.0),
            right: std::cell::Cell::new(0.0),
            parts: Default::default(),
            seen: Default::default(),
            hidden: false,
            hidden_by_key: false,
        }
    }
}

/// Buttons in the bottom-right corner: the character window (character, inventory, skills,
/// spells) and the map.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HudButton {
    Window,
    Map,
}

impl Game {
    /// The HUD buttons with their screen rects, right to left.
    fn hud_buttons(&self) -> Vec<(HudButton, Rect)> {
        let (sw, sh) = (screen_width(), screen_height());
        [HudButton::Window, HudButton::Map].into_iter().enumerate().map(|(k, b)| (b, Rect::new(sw - 64.0 - k as f32 * 60.0, sh - 64.0, 52.0, 52.0))).collect()
    }

    /// A click on a HUD button opens its window. True when one was hit.
    pub(super) fn click_hud_button(&mut self, m: Vec2) -> bool {
        let Some((b, _)) = self.hud_buttons().into_iter().find(|(_, r)| r.contains(m)) else { return false };
        match b {
            HudButton::Window => {
                self.open_tab(super::charwin::WinTab::Character);
                self.inv.sel = Some((Side::Gear, 0));
            }
            HudButton::Map => self.open_world_map(),
        }
        true
    }

    /// The left edge of the HUD buttons in the bottom-right corner: bars centred at the bottom
    /// stay narrower than the room between them and the screen's middle.
    pub(super) fn hud_buttons_left(&self) -> f32 {
        self.hud_buttons().iter().map(|(_, r)| r.x).fold(screen_width(), f32::min)
    }

    /// Screen position of a HUD button ("window" - also "character", "bag", "skills" - or
    /// "map") for automated play-throughs.
    pub fn hud_button_pos(&self, name: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let want = if name == "map" { HudButton::Map } else { HudButton::Window };
        self.hud_buttons().into_iter().find(|(b, _)| *b == want).map(|(_, r)| r.center())
    }

    /// Whether the character window reaches down over the action bar: it isn't drawn then, its cut labels would stick out below.
    pub(super) fn window_over_bar(&self) -> bool {
        self.win_tab().is_some() && self.window_rect().bottom() > self.bar_top()
    }

    /// The action bar and the HUD's buttons, while no window is open: not while a dialog is up
    /// or the interface is hidden, the bar not in a cut-scene either.
    pub(super) fn draw_bar_and_buttons(&self) {
        if !self.ui.dialog_open() && !self.hud.hidden && !self.cutscene_active() && !self.window_over_bar() {
            self.draw_action_bar();
        }
        if !self.ui.dialog_open() && !self.skills_open() && !self.hud.hidden {
            self.draw_hud_buttons();
        }
    }

    fn draw_hud_buttons(&self) {
        let _font = super::text::role(super::text::Role::Hud);
        let m = input::mouse_pos();
        for (b, r) in self.hud_buttons() {
            let hover = r.contains(m);
            self.hud_part(r);
            if !skin::button_picture(r, hover) {
                draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(hover, Color::new(0.06, 0.06, 0.12, if hover { 0.95 } else { 0.7 })));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, skin::line(1.0));
            }
            let key = match b {
                HudButton::Window => {
                    // Head and shoulders with a bag at the side: character, inventory, skills.
                    let c = skin::line(1.0);
                    draw_circle(r.x + 22.0, r.y + 18.0, 8.0, c);
                    // Shoulders: the upper half of a disc, ending at the button's bottom edge.
                    let (cx, cy, rad) = (r.x + 22.0, r.y + 46.0, 15.0);
                    let n = 16;
                    for k in 0..n {
                        let a0 = std::f32::consts::PI * (1.0 + k as f32 / n as f32);
                        let a1 = std::f32::consts::PI * (1.0 + (k + 1) as f32 / n as f32);
                        draw_triangle(vec2(cx, cy), vec2(cx + a0.cos() * rad, cy + a0.sin() * rad), vec2(cx + a1.cos() * rad, cy + a1.sin() * rad), c);
                    }
                    let bag = Color::new(0.65, 0.45, 0.25, 1.0);
                    draw_circle(r.x + 38.0, r.y + 30.0, 7.0, bag);
                    draw_rectangle(r.x + 34.5, r.y + 20.0, 7.0, 5.0, bag);
                    "C"
                }
                HudButton::Map => {
                    // A folded parchment map with a red cross.
                    let paper = Color::new(0.88, 0.8, 0.6, 1.0);
                    let fold = Color::new(0.7, 0.6, 0.42, 1.0);
                    let (x, y) = (r.x + 9.0, r.y + 12.0);
                    for k in 0..3 {
                        let fx = x + k as f32 * 11.0;
                        let (top, bottom) = if k % 2 == 0 { (0.0, 3.0) } else { (3.0, 0.0) };
                        draw_triangle(vec2(fx, y + top), vec2(fx + 11.0, y + bottom), vec2(fx, y + 26.0 + top), if k == 1 { fold } else { paper });
                        draw_triangle(vec2(fx + 11.0, y + bottom), vec2(fx + 11.0, y + 26.0 + bottom), vec2(fx, y + 26.0 + top), if k == 1 { fold } else { paper });
                    }
                    let brown = Color::new(0.45, 0.3, 0.15, 1.0);
                    draw_line(x + 4.0, y + 20.0, x + 14.0, y + 12.0, 1.5, brown);
                    draw_line(x + 14.0, y + 12.0, x + 22.0, y + 16.0, 1.5, brown);
                    let red = Color::new(0.85, 0.15, 0.1, 1.0);
                    draw_line(x + 22.0, y + 6.0, x + 28.0, y + 12.0, 2.0, red);
                    draw_line(x + 28.0, y + 6.0, x + 22.0, y + 12.0, 2.0, red);
                    "M"
                }
            };
            draw_text(key, r.x + 40.0, r.y + 48.0, 16.0, skin::dim());
        }
    }
}
