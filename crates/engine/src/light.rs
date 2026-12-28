//! A light of the world (a lamp, a fire, a lit window) and the daylight by the clock, as buildings,
//! decks and scripts know them; `render::lighting` draws them.

use gfx::prelude::{vec2, Vec2};

use crate::defs::LightSpec;

/// 0..1 daylight at `hour`: 1 from 7 to 18, 0 from 21 to 5, ramping at dawn and dusk.
pub fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    let ramp = |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
    if h < 12.0 {
        ramp(5.0, 7.0, h)
    } else {
        1.0 - ramp(18.0, 21.0, h)
    }
}

/// Night by the clock (used by scripts and the HUD).
pub fn is_night(hour: f32) -> bool {
    daylight(hour) < 0.5
}

/// A light source in world pixels.
#[derive(Clone, Debug)]
pub struct Light {
    /// Where its circle lies on the ground (the light map's).
    pub pos: Vec2,
    pub spec: LightSpec,
    /// Varies the flicker between sources.
    pub seed: f32,
    /// Where it shines from in three dimensions (`render::scene3d::lamps`): the ground point under
    /// it and its height (world pixels). The circle lies north of a lamp's foot by about its
    /// height, so that it is drawn round the flame; the 3D light stands over the foot.
    pub under: Vec2,
    pub height: f32,
}

/// How high a light without a height of its own shines from (world pixels).
const LOW_LIGHT: f32 = 16.0;

impl Light {
    pub fn new(pos: Vec2, spec: &LightSpec) -> Self {
        Light { pos, spec: spec.clone(), seed: (pos.x * 0.37 + pos.y * 0.71).fract() * 100.0, under: pos, height: LOW_LIGHT }
    }

    /// The light of something standing at `feet`: where its spec puts it, else `lift` pixels
    /// to the north (the rule for that kind of thing).
    pub fn of(feet: Vec2, lift: f32, spec: &LightSpec) -> Self {
        let off = Vec2::from(spec.offset_or(lift));
        let l = Light::new(feet + off, spec);
        // (Lifted north: as high over the feet; else low where its circle is.)
        if off.y < 0.0 {
            return Light { under: vec2(l.pos.x, feet.y), height: -off.y, ..l };
        }
        l
    }

    /// Its radius (world pixels) and strength at time `t` (seconds), flickering as its spec says,
    /// for tiles `ts` pixels wide.
    pub fn now(&self, ts: f32, t: f64) -> (f32, f32) {
        let mut r = self.spec.radius.max(0.1) * ts;
        let mut i = self.spec.intensity.clamp(0.0, 1.0);
        if self.spec.flicker {
            let t = t as f32 + self.seed;
            r *= 1.0 + 0.05 * (t * 9.1).sin() + 0.03 * (t * 23.7).sin();
            i *= 0.92 + 0.08 * (t * 15.3).sin();
        }
        (r, i)
    }
}
