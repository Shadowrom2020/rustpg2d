//! Texture detail follows the view (0.42): a texture goes to the graphics card from the mipmap
//! level the map view can show, never with fewer than one texel to a screen pixel at the view's
//! scale now; the finer levels stay off the card. The view's scale grows with the window up to
//! 1440 lines (`iso::normal_scale`) and with the player's *View size*, so a small window holds
//! much less than a large one.
//!
//! The game says what it shows each frame ([`Plan`]: the player's *Texture detail* and the view's
//! scale in steps, [`set`]); what makes a texture asks how many top levels it may leave out for its
//! kind ([`Plan::ground`] for the ground's atlas, [`Plan::standing`] for models). The editor, its
//! Play tab and tests draw everything ([`Plan::FULL`], the plan until a game says another).

use std::sync::Mutex;

use crate::settings::{Settings, TextureDetail};

/// The view's scale is taken in steps of an eighth of an octave, rounded up (at most 9 % more than
/// it is: a little detail to spare, and a window dragged a few pixels changes no plan).
const STEPS_PER_OCTAVE: f32 = 8.0;
/// The most top levels the ground's atlas leaves out (its frames are multiples of 8 px: whole
/// for its three halvings, `ground::LEVELS`).
pub const GROUND_MAX: u32 = 2;
/// The most top levels a model's texture leaves out.
pub const MODEL_MAX: u32 = 3;
/// Screen pixels across per projected pixel of something standing, at most, per pixel of the
/// ground (`iso::View::upright_scale`): the larger footprint decides the mipmap level.
const UPRIGHT: f32 = std::f32::consts::SQRT_2;
/// A little more scale than the plan's (2 %): the shader's footprint, measured by its derivatives,
/// and a window's odd size never fall on the wrong side of a level's border.
const MARGIN: f32 = 1.02;

/// What the levels are chosen by: the player's option and the map view's scale (physical screen
/// pixels per world pixel of the ground, in eighth octaves rounded up: `2^(step / 8)` is at least
/// the scale).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Plan {
    pub option: TextureDetail,
    pub step: i32,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan::FULL
    }
}

impl Plan {
    /// Everything on the card (the editor, tests, the option *Full*).
    pub const FULL: Plan = Plan { option: TextureDetail::Full, step: 64 };

    /// The plan of `option` at a view of `scale` screen pixels per world pixel.
    pub fn of(option: TextureDetail, scale: f32) -> Plan {
        if option == TextureDetail::Full {
            return Plan::FULL;
        }
        let step = (scale.max(1.0 / 64.0).log2() * STEPS_PER_OCTAVE - 1e-4).ceil().clamp(-64.0, 64.0) as i32;
        Plan { option, step }
    }

    /// The scale the levels are chosen for (at least the view's).
    pub fn scale(&self) -> f32 {
        (self.step as f32 / STEPS_PER_OCTAVE).exp2()
    }

    /// Everything on the card.
    pub fn full(&self) -> bool {
        self.option == TextureDetail::Full
    }

    /// The option's floor (Half 1, Quarter 2) where a texture of `density` texels per world pixel
    /// keeps at least one texel per world pixel with it.
    fn floor(&self, density: f32) -> u32 {
        self.option.floor().min(density.max(1.0).log2().floor() as u32)
    }

    /// Top levels a ground picture of `density` texels per world pixel leaves out: as many as the
    /// ground's shader would never pick at this view (it rounds to the nearest level:
    /// `floor(log2(density / scale) + 0.5)`, `ground.rs`), so the ground looks the same; at most
    /// [`GROUND_MAX`].
    pub fn ground(&self, density: f32) -> u32 {
        if self.full() || density <= 0.0 {
            return 0;
        }
        let auto = ((density / (self.scale() * MARGIN)).log2() + 0.5).floor().max(0.0) as u32;
        auto.max(self.floor(density)).min(GROUND_MAX)
    }

    /// Top levels the texture of something standing (a model) of `texels` texels per world pixel
    /// leaves out: as many as keep at least one texel per screen pixel where the view shows it
    /// largest; at most [`MODEL_MAX`].
    pub fn standing(&self, texels: f32) -> u32 {
        if self.full() || texels <= 0.0 {
            return 0;
        }
        let auto = (texels / (UPRIGHT * self.scale() * MARGIN)).log2().floor().max(0.0) as u32;
        auto.max(self.floor(texels)).min(MODEL_MAX)
    }

    /// Whether `self` needs some texture finer than `before` does (taken at once; a coarser plan
    /// waits a little: `runtime`'s `follow_detail`).
    pub fn finer_than(&self, before: &Plan) -> bool {
        (self.full() && !before.full()) || (!before.full() && (self.option.floor() < before.option.floor() || self.step > before.step))
    }

    /// `auto:s1.54` (the option and the scale), `full`.
    pub fn said(&self) -> String {
        if self.full() {
            return "full".into();
        }
        format!("{}:s{:.2}", self.option.word(), self.scale())
    }
}

static PLAN: Mutex<Plan> = Mutex::new(Plan::FULL);

/// The plan textures are made with now.
pub fn plan() -> Plan {
    *PLAN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Makes `p` the plan; whether it changed (`RUSTPG_PERF` says it: `[perf] detail plan=…`).
pub fn set(p: Plan) -> bool {
    let before = std::mem::replace(&mut *PLAN.lock().unwrap_or_else(|e| e.into_inner()), p);
    if before != p && crate::perf::on() {
        crate::perf::say(&format!("detail plan={} was={} ground4={} standing8={} standing18={}", p.said(), before.said(), p.ground(4.0), p.standing(8.0), p.standing(18.0)));
    }
    before != p
}

/// How long a coarser plan is asked for on end before it is taken (seconds): a window dragged
/// smaller, photo mode left or the camera zoomed out remakes nothing until the view has settled
/// (a finer plan is taken at once: the view must never show fewer texels than pixels).
pub const COARSER_AFTER: f64 = 2.0;

/// The plan to take now, when it changes: `wanted` at once when it is finer than `current`, after
/// [`COARSER_AFTER`] seconds of being asked for on end when it is coarser (`since`: when that began,
/// kept by the caller; `t`: now, in seconds).
pub fn next(current: Plan, wanted: Plan, since: &mut Option<f64>, t: f64) -> Option<Plan> {
    if wanted == current {
        *since = None;
        return None;
    }
    if wanted.finer_than(&current) {
        *since = None;
        return Some(wanted);
    }
    let began = *since.get_or_insert(t);
    if t - began >= COARSER_AFTER {
        *since = None;
        return Some(wanted);
    }
    None
}

/// Since when a coarser plan has been asked for ([`next`]).
static COARSER_SINCE: Mutex<Option<f64>> = Mutex::new(None);

/// Follows `wanted` each frame (at time `t`, seconds): a finer plan at once, a coarser one once it
/// has been asked for a while ([`next`]).
pub fn follow(wanted: Plan, t: f64) {
    let mut since = COARSER_SINCE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = next(plan(), wanted, &mut since, t) {
        set(p);
    }
}

/// Takes `wanted` whatever it is (a map change: everything of the map ahead is made anew anyway).
pub fn settle(wanted: Plan) {
    *COARSER_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    set(wanted);
}

/// Whether the game runs on a fixed clock (`RUSTPG_FIXED_STEP`, scripted runs comparing pictures):
/// what a change of plan makes again is made in the frame then, not on a thread whose work would
/// arrive in another frame each run.
pub fn fixed_clock() -> bool {
    static FIXED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FIXED.get_or_init(|| std::env::var("RUSTPG_FIXED_STEP").is_ok_and(|s| s.parse::<f32>().is_ok_and(|s| s > 0.0)))
}

/// The option a game uses: `RUSTPG_TEXTURE_DETAIL` (`auto`, `full`, `half`, `quarter`) for scripted
/// runs, else *Full* in the editor's Play tab ([`super::shared::enabled`]) and in tests (their
/// pictures are kept at full detail), else the player's.
pub fn option(settings: &Settings) -> TextureDetail {
    if super::shared::enabled() {
        return TextureDetail::Full;
    }
    if let Some(o) = std::env::var("RUSTPG_TEXTURE_DETAIL").ok().and_then(|v| TextureDetail::parse(&v)) {
        return o;
    }
    if crate::paths::under_test().is_some() {
        return TextureDetail::Full;
    }
    settings.texture_detail
}

/// The plan for `settings` at a view of `scale` physical screen pixels per world pixel.
pub fn wanted(settings: &Settings, scale: f32) -> Plan {
    Plan::of(option(settings), scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::iso::normal_scale;
    use crate::settings::ViewSize;

    /// The view's scale of a window at a view size, as the game takes it (`Game::view_scale`).
    fn scale(w: f32, h: f32, v: ViewSize) -> f32 {
        normal_scale(w, h) * v.factor()
    }

    #[test]
    fn the_rule_by_window_view_size_and_option() {
        let auto = TextureDetail::Automatic;
        // (window, view size) -> (the ground's 4-texel pictures, a body of 18.5 texels per world
        // pixel, a prop of 6.3, one of 7).
        let table = [
            ((1280.0, 720.0, ViewSize::Normal), [1, 3, 1, 1]),
            ((1280.0, 720.0, ViewSize::Wider), [2, 3, 1, 1]),
            ((1280.0, 720.0, ViewSize::Closer), [1, 2, 1, 1]),
            ((1920.0, 1080.0, ViewSize::Normal), [1, 2, 0, 1]),
            ((1920.0, 1080.0, ViewSize::Closer), [0, 2, 0, 0]),
            ((2560.0, 1440.0, ViewSize::Normal), [0, 2, 0, 0]),
            ((3840.0, 2160.0, ViewSize::Normal), [0, 2, 0, 0]),
            ((2560.0, 1440.0, ViewSize::Closer), [0, 1, 0, 0]),
        ];
        for ((w, h, v), want) in table {
            let p = Plan::of(auto, scale(w, h, v));
            let got = [p.ground(4.0), p.standing(18.5), p.standing(6.3), p.standing(7.0)];
            assert_eq!(got, want, "{w}x{h} {v:?}: {}", p.said());
        }
        // Full: nothing left out, anywhere.
        let full = Plan::of(TextureDetail::Full, scale(1280.0, 720.0, ViewSize::Wider));
        assert_eq!((full.ground(4.0), full.standing(18.5), full.standing(100.0)), (0, 0, 0));
        // Half and Quarter: at least one or two levels where the texture keeps a texel per world
        // pixel; the most stays the most.
        let half = Plan::of(TextureDetail::Half, scale(2560.0, 1440.0, ViewSize::Closer));
        assert_eq!((half.ground(4.0), half.standing(18.5), half.standing(1.5), half.ground(0.5)), (1, 1, 0, 0));
        let quarter = Plan::of(TextureDetail::Quarter, scale(2560.0, 1440.0, ViewSize::Closer));
        assert_eq!((quarter.ground(4.0), quarter.standing(18.5), quarter.standing(3.0), quarter.standing(100.0)), (2, 2, 1, 3));
    }

    /// Automatic never shows fewer than one texel per screen pixel of something standing, and
    /// leaves out of the ground only levels its shader never picks, at any window and view size.
    #[test]
    fn automatic_never_goes_below_a_texel_per_pixel() {
        for h in (360..=2400).step_by(7) {
            for v in ViewSize::ALL {
                let s = scale(h as f32 * 16.0 / 9.0, h as f32, v);
                let p = Plan::of(TextureDetail::Automatic, s);
                assert!(p.scale() >= s && p.scale() < s * 1.1, "{h} {v:?}: {} for {s}", p.scale());
                for t in (1..400).map(|t| t as f32 * 0.1) {
                    let k = p.standing(t);
                    assert!(t / (1u32 << k) as f32 / (UPRIGHT * s) >= 1.0 || k == 0, "{h} {v:?} {t}: {k}");
                    let g = p.ground(t);
                    let shader = |density: f32| ((density / s).log2() + 0.5).floor().clamp(0.0, 3.0);
                    assert!(g == 0 || shader(t) >= g as f32, "{h} {v:?} {t}: the shader picks {} of {g} left out", shader(t));
                }
            }
        }
    }

    /// Finer at once, coarser only once asked for [`COARSER_AFTER`] seconds on end; a wish that
    /// comes back to the plan in between starts the wait again.
    #[test]
    fn coarser_plans_wait_finer_ones_do_not() {
        let auto = TextureDetail::Automatic;
        let (small, big) = (Plan::of(auto, 1.5), Plan::of(auto, 3.0));
        let mut since = None;
        assert_eq!(next(small, big, &mut since, 10.0), Some(big));
        assert_eq!(next(big, small, &mut since, 10.0), None);
        assert_eq!(next(big, small, &mut since, 11.5), None);
        assert_eq!(next(big, big, &mut since, 11.9), None, "back to the plan");
        assert_eq!(next(big, small, &mut since, 12.0), None, "the wait begins again");
        assert_eq!(next(big, small, &mut since, 13.9), None);
        assert_eq!(next(big, small, &mut since, 14.0), Some(small));
        assert!(since.is_none());
        // The option made finer: at once; Full is finer than any plan of the others.
        assert_eq!(next(Plan::of(TextureDetail::Half, 3.0), big, &mut since, 20.0), Some(big));
        assert_eq!(next(small, Plan::FULL, &mut since, 20.0), Some(Plan::FULL));
        assert_eq!(next(Plan::FULL, small, &mut since, 20.0), None);
    }

    #[test]
    fn finer_plans_come_at_once() {
        let at = |s: f32| Plan::of(TextureDetail::Automatic, s);
        assert!(at(3.0).finer_than(&at(1.5)) && !at(1.5).finer_than(&at(3.0)));
        assert!(Plan::FULL.finer_than(&at(3.0)) && !at(3.0).finer_than(&Plan::FULL));
        assert!(at(1.5).finer_than(&Plan::of(TextureDetail::Half, 1.5)));
        assert_eq!(at(1.5), at(1.52), "a few pixels change no plan");
        assert_eq!((at(1.5).said(), Plan::FULL.said()), ("auto:s1.54".to_string(), "full".to_string()));
    }

    #[test]
    fn tests_and_the_editor_use_full() {
        // (A test binary: under_test.)
        if std::env::var("RUSTPG_TEXTURE_DETAIL").is_err() {
            assert_eq!(option(&Settings::default()), TextureDetail::Full);
        }
        assert_eq!(plan(), Plan::FULL, "nothing set it in this process");
    }
}
