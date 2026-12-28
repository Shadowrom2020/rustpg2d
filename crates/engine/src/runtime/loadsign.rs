//! The sign on the black of a long map change: when the screen stays black after the fade-out
//! longer than the project's [`crate::project::LoadingSign::after`] while the map ahead is made
//! ready (`arrival.rs`, [`super::arrival::ARRIVAL_WAIT`]), the name of the map being entered and a
//! quietly moving mark fade in over the black, and fade out with it once the map is entered. A map
//! ready sooner shows nothing. `RUSTPG_ARRIVAL_HOLD=SECONDS` holds every map change's black at
//! least that long (scripted runs that show the sign; [`Game::hold_arrival`]).

use gfx::prelude::*;

use super::text::{draw_plain, measure_plain, role, Role};
use super::{skin, Fade, Game, FADE_TIME};

/// Seconds the sign takes to fade in.
const FADE_IN: f32 = 0.3;

impl Game {
    /// The black of every map change lasts at least `seconds` (tests and scripted runs that show
    /// the loading sign; `RUSTPG_ARRIVAL_HOLD`). 0: as long as the map ahead takes.
    pub fn hold_arrival(&mut self, seconds: f32) {
        self.map_change.hold = seconds.max(0.0);
    }

    /// The hold asked for by `RUSTPG_ARRIVAL_HOLD` (seconds; 0 without it).
    pub(super) fn arrival_hold_from_env() -> f32 {
        std::env::var("RUSTPG_ARRIVAL_HOLD").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|s| s.is_finite()).map_or(0.0, |s| s.max(0.0))
    }

    /// How long the screen has been black in the fade-out of a map change (seconds; None while
    /// no fade-out has reached black).
    fn black_for(&self) -> Option<f32> {
        match &self.map_change.fade {
            Fade::Out { t, .. } if *t >= FADE_TIME => Some(*t - FADE_TIME),
            _ => None,
        }
    }

    /// A frame of the sign: fading in once the black has lasted the project's time, kept while the
    /// next map fades in (drawn with that fade), gone with it.
    pub(super) fn update_loading_sign(&mut self, dt: f32) {
        let sign = self.project.config.loading_sign;
        match (&self.map_change.fade, self.black_for()) {
            (Fade::Out { .. }, Some(black)) if sign.shown && black > sign.after => self.map_change.sign = (self.map_change.sign + dt / FADE_IN).min(1.0),
            (Fade::In { .. }, _) => {}
            _ => self.map_change.sign = 0.0,
        }
    }

    /// The name the sign shows: the map ahead while the screen is black, the map entered while it
    /// fades in.
    fn sign_map(&self) -> &str {
        match &self.map_change.fade {
            Fade::Out { map, .. } if !map.is_empty() => map,
            _ => &self.loaded.map.name,
        }
    }

    /// Draws the sign over the fade's black (`cover`: how black the screen is, 0..1), at the
    /// interface's size: the map's title as players read it and, under it, three dots lit one
    /// after the other.
    pub(super) fn draw_loading_sign(&self, cover: f32) {
        let a = self.map_change.sign * cover;
        if a <= 0.0 {
            return;
        }
        let _font = role(Role::Hud);
        let with = |c: Color, k: f32| Color::new(c.r, c.g, c.b, c.a * a * k);
        let title = self.map_title(self.sign_map());
        let size = 26.0;
        let (w, h) = (screen_width(), screen_height());
        let y = h * 0.62;
        let tw = measure_plain(&title, size).width;
        draw_plain(&title, (w - tw) / 2.0, y, size, with(skin::title(), 1.0));
        // The mark: three dots, the lit one going round (no glyph: the fonts may lack one).
        let now = get_time() as f32;
        let lit = (now * 2.5).rem_euclid(3.0);
        for k in 0..3 {
            let near = 1.0 - ((k as f32 - lit).abs().min(3.0 - (k as f32 - lit).abs())).min(1.0);
            let c = if near > 0.5 { skin::highlight() } else { skin::dim() };
            draw_circle(w / 2.0 + (k as f32 - 1.0) * 16.0, y + 22.0, 3.5, with(c, 0.45 + 0.55 * near));
        }
    }

    /// `loading_sign=`: `-` while none is shown, else `{MAP}:A` (the map it names and how much
    /// of it shows, 0..1, the fade's black counted in).
    pub(super) fn loading_sign_status(&self) -> String {
        let a = self.map_change.sign * self.fade_cover();
        if a <= 0.0 {
            return "-".into();
        }
        format!("{}:{a:.2}", self.sign_map())
    }
}
