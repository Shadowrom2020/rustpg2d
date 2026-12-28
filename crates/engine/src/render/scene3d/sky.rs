//! The sun and the moon of a frame ([`Sky`], [`sun`]) and how strong the ground patches under what stands are beside its shadows.

use super::*;

/// The sky of the frame: the clock and the map's light.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub hour: f32,
    /// The map follows the clock (outdoors); else a fixed light (indoors, dungeons).
    pub outdoor: bool,
    /// The map's sun stands still (`MapLighting::fixed_sun`): the fixed sun at every hour.
    pub fixed: bool,
    /// How soft the shadows' edges are (`ProjectConfig::shadow_softness`: 1 as the engine draws them).
    pub softness: f32,
    /// How hard it rains (0..1): rings on the water, a greyer sky in it.
    pub rain: f32,
    /// Inside a building (a map lit *Indoors*): no sun at all, so no sun shadows (the nearest
    /// lamps and windows cast instead: [`indoor`]).
    pub indoors: bool,
    /// The wind (0.42): still water drifts and ruffles with it, the trees sway with it.
    pub wind: crate::map::Wind,
}

impl Sky {
    /// The sky of a map lit `l` at `hour`, the project's shadows `softness` soft.
    pub fn of(l: crate::map::MapLighting, hour: f32, softness: f32) -> Sky {
        Sky { hour, outdoor: l.mode == crate::map::LightMode::Outdoor, fixed: l.fixed_sun, softness, rain: 0.0, indoors: l.mode == crate::map::LightMode::Indoors, wind: crate::map::Wind::default() }
    }

    /// Outdoors at `hour`, the sun moving, the shadows as soft as the engine draws them.
    pub fn outdoor(hour: f32) -> Sky {
        Sky { hour, outdoor: true, fixed: false, softness: 1.0, rain: 0.0, indoors: false, wind: crate::map::Wind::default() }
    }
}

/// When the sun rises and sets on a map that follows the clock (hours).
const SUN_RISE: f32 = 6.0;
const SUN_SET: f32 = 20.0;
/// How strong the moon's shadow is (the sun's at its height: 1).
const MOON: f32 = 0.35;
/// How high the sun stands at noon (degrees; due south): low enough that what stands casts a
/// shadow beside it, as the pictures before 0.39 did, where a higher sun put it short and behind things
/// (62° was tried, and 55°; `target/3d-light/noon-sheet.png` of the main checkout).
const NOON: f32 = 50.0;
/// How dark the sun's shadow makes the ground at its full strength (the models' ground shadow
/// before 0.39 was 0.8 dark: a lighter one read flat at noon).
pub(super) const GROUND_SHADE: f32 = 0.78;

/// 0..1 eased (smoothstep over 0..1).
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The sun of `sky` as the `status` line says it: `day`, `moon`, `fixed` (the map's sun stands
/// still) or `inside` (a map that doesn't follow the clock), the compass direction toward it and
/// its height in degrees (`day@135/41`).
pub fn sun_said(sky: Sky) -> String {
    let (d, ..) = sun(sky);
    let kind = if !sky.outdoor {
        "inside"
    } else if sky.fixed {
        "fixed"
    } else if (SUN_RISE..SUN_SET).contains(&sky.hour.rem_euclid(24.0)) {
        "day"
    } else {
        "moon"
    };
    let az = d.x.atan2(-d.z).to_degrees().rem_euclid(360.0);
    format!("{kind}@{az:.0}/{:.0}", d.y.clamp(-1.0, 1.0).asin().to_degrees())
}

/// Whether the sun casts the shadows (*Shadows* on): the ground patches under figures, props and
/// items (`iso::blob_shadow`, `contact_shadow`) are kept faint then ([`contact_share`]); without
/// the sun's shadows the patches ground what stands at their full strength.
pub fn casts() -> bool {
    options().shadows
}

thread_local! {
    /// The frame is inside a building ([`set_indoors`]).
    pub(super) static INDOORS: Cell<bool> = const { Cell::new(false) };
}

/// Says whether the coming frame is inside a building (a map lit *Indoors*): no sun casts there,
/// so the ground patches under what stands keep their full strength ([`contact_share`]).
pub fn set_indoors(on: bool) {
    INDOORS.with(|i| i.set(on));
}

/// How strong the ground patches under what stands are drawn (of their strength without the sun's
/// shadows): with the sun's shadows a faint contact shadow is kept, which grounds a thing where the
/// high noon sun puts its shadow behind it.
pub const CONTACT_WITH_SUN: f32 = 0.45;

/// The share of the ground patches' strength drawn this frame: [`CONTACT_WITH_SUN`] when the sun
/// casts ([`casts`]; never inside a building), else all of it.
pub fn contact_share() -> f32 {
    if casts() && !INDOORS.with(|i| i.get()) {
        CONTACT_WITH_SUN
    } else {
        1.0
    }
}

/// The direction toward the sun that stands still (inside, and on a map whose sun is fixed): high
/// in the west-south-west, 57° up (compass 257°), as the pictures before 0.39 laid their shadows
/// (x east, y up, z south; length 1).
const FIXED_SUN: Vec3 = Vec3::new(-0.533_114, 0.837_708, 0.118_470);

/// The sun of `sky`: the direction toward it (x east, y up, z south), how strong its shadows are
/// (0..1), the key light's direction and colour. From the clock it rises in the east, stands high
/// in the south at noon and sets in the west; inside and on a map whose sun is fixed it is
/// [`FIXED_SUN`]. By night the moon casts a faint shadow and the key light is the fixed one (the
/// light map makes the night: the moon lighting walls of its own made it brighter and bluer);
/// toward the evening the key light goes over to it and the shadows fade to the moon's, and back
/// in the morning.
pub fn sun(sky: Sky) -> (Vec3, f32, Vec3, Vec3) {
    let today_key = Mat3::from_rotation_y(-model::ISO_TURN) * vec3(-0.45, 0.75, 0.55).normalize();
    let today_color = vec3(0.78, 0.72, 0.60);
    // (Inside a building no sun casts: its strength 0, no shadow pass for it.)
    if sky.indoors {
        return (FIXED_SUN, 0.0, today_key, today_color);
    }
    if !sky.outdoor || sky.fixed {
        return (FIXED_SUN, 1.0, today_key, today_color);
    }
    let h = sky.hour.rem_euclid(24.0);
    if (SUN_RISE..SUN_SET).contains(&h) {
        // East (x+) at sunrise, south (z+) at midday, west at sunset; highest at noon.
        let t = (h - SUN_RISE) / (SUN_SET - SUN_RISE) * std::f32::consts::PI;
        let elevation = (NOON.to_radians() * t.sin()).max(5f32.to_radians());
        let flat = vec3(t.cos(), 0.0, t.sin());
        let dir = (flat * elevation.cos() + Vec3::Y * elevation.sin()).normalize();
        // Warmer and weaker near the horizon.
        let low = 1.0 - (elevation / NOON.to_radians()).clamp(0.0, 1.0);
        let color = today_color.lerp(vec3(0.95, 0.62, 0.38), low * 0.8) * (0.75 + 0.25 * (1.0 - low));
        // The key light no lower than 20° (walls facing away would go black at dusk).
        let key = (flat * 20f32.to_radians().cos().min(elevation.cos()) + Vec3::Y * elevation.sin().max(20f32.to_radians().sin())).normalize();
        // Two hours from rising or setting the light goes over to the night's, the shadows to the moon's.
        let ends = (h - SUN_RISE).min(SUN_SET - h);
        let night = 1.0 - smooth(ends / 2.0);
        let strength = MOON + (1.0 - MOON) * smooth(ends / 1.5);
        (dir, strength, key.lerp(today_key, night).normalize(), color.lerp(today_color, night))
    } else {
        // The moon: from the south-west, a faint shadow.
        let dir = vec3(-0.5, 1.1, 0.6).normalize();
        (dir, MOON, today_key, today_color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sun's camera holds the region it was fitted to, and the sun rises in the east, stands
    /// south and high at noon, sets in the west; at night the moon casts a faint shadow.
    #[test]
    fn the_sun_follows_the_clock() {
        let sky = Sky::outdoor;
        let (morning, ..) = sun(sky(7.0));
        let (noon, s, noon_key, _) = sun(sky(13.0));
        let (evening, ..) = sun(sky(19.0));
        let (_, night, night_key, night_color) = sun(sky(1.0));
        assert!(morning.x > 0.5 && evening.x < -0.5 && noon.z > 0.0, "{morning} {noon} {evening}");
        assert!(noon.y > morning.y && noon.y > evening.y && s == 1.0 && night < 0.5);
        // The sun that stands still: a point h high lies (0.636, -0.141) h aside on the ground
        // (east, a little north), as the pictures before 0.39 laid their shadows; 257° and 57°.
        let (fixed, _, fixed_key, fixed_color) = sun(Sky { fixed: true, ..sky(18.0) });
        assert!((fixed.length() - 1.0).abs() < 1e-5 && fixed.distance(vec3(-0.636_396, 1.0, 0.141_421).normalize()) < 1e-5, "{fixed}");
        assert_eq!(sun_said(Sky { outdoor: false, ..sky(9.0) }), "inside@257/57");
        // By night the key light is the fixed one (the light map makes the night); the shadows
        // fade to the moon's and the light goes over to the night's without a jump. (At noon the
        // sun stands about where the fixed light comes from; in the morning it doesn't.)
        let (_, _, morning_key, _) = sun(sky(9.0));
        assert!(night_key == fixed_key && night_color == fixed_color && morning_key.distance(fixed_key) > 0.1 && noon_key.distance(morning_key) > 0.1);
        for (a, b) in [(19.99, 20.01), (5.99, 6.01)] {
            let ((_, sa, ka, ca), (_, sb, kb, cb)) = (sun(sky(a)), sun(sky(b)));
            assert!((sa - sb).abs() < 0.01 && ka.distance(kb) < 0.01 && ca.distance(cb) < 0.01, "{a}: {sa} {ka} {ca} / {sb} {kb} {cb}");
        }
        // A map whose sun stands still has the fixed one at every hour.
        assert_eq!(sun(Sky { fixed: true, ..sky(7.0) }).0, fixed);
        let region = Rect::new(100.0, 200.0, 800.0, 600.0);
        let (l, _) = light_matrix(noon, region, 0.0, 300.0);
        for p in [vec3(100.0, 0.0, 200.0), vec3(900.0, 300.0, 800.0), vec3(500.0, 150.0, 500.0)] {
            let q = l * p.extend(1.0);
            assert!(q.x.abs() <= 1.0001 && q.y.abs() <= 1.0001 && (-0.0001..=1.0001).contains(&q.z), "{p} -> {q}");
        }
    }
}
