//! Plays animation assets (`animations.rs`, `defs/animations.ron`) at a point: their cels and
//! particles drawn over the scene, their flashes (the target's figure or the screen) and sounds
//! started at their moments. Spells' impacts, *Play effect* and `effect()` play one where they
//! would play a sheet; weapon and stat-block attack hits, items used and class actions play
//! their own.

use gfx::prelude::*;

use super::who::Who;
use super::Game;
use crate::defs::LightSpec;
use crate::light::Light;

/// An animation playing.
pub(super) struct AnimRun {
    id: String,
    /// World pixels: the point it plays at.
    pos: Vec2,
    target: Option<Who>,
    age: f32,
    len: f32,
    next_flash: usize,
    next_sound: usize,
}

/// A target's figure shining in a colour (an animation's flash).
pub(super) struct TintFlash {
    target: Who,
    color: [f32; 4],
    left: f32,
    len: f32,
}

impl Game {
    fn sheet_frames(&self, sheet: &str) -> u32 {
        self.assets.sheets.get(sheet).map_or(1, |s| s.count.max(1))
    }

    /// Plays animation `id` at `pos` (world pixels), about `target`; false when there is no
    /// such animation.
    pub(super) fn play_animation(&mut self, id: &str, pos: Vec2, target: Option<Who>) -> bool {
        let Some(d) = self.project.db.animation(id) else { return false };
        let len = d.length(|s| self.sheet_frames(s));
        self.effects.anims.push(AnimRun { id: id.to_string(), pos, target, age: 0.0, len, next_flash: 0, next_sound: 0 });
        true
    }

    /// Where an animation about a character plays: the middle of its body.
    pub(super) fn anim_point(&self, feet: Vec2) -> Vec2 {
        feet - vec2(0.0, self.ts() * 0.6)
    }

    /// Plays animation `id` on `target` (nothing for "").
    pub(super) fn animate_on(&mut self, id: &str, target: Who) {
        if id.is_empty() {
            return;
        }
        let feet = self.body(target).map(|b| b.pos);
        if let Some(feet) = feet {
            let at = self.anim_point(feet);
            if !self.play_animation(id, at, Some(target)) {
                crate::say!(Fx, "no animation '{id}'");
            }
        }
    }

    pub(super) fn update_animations(&mut self, dt: f32) {
        for f in &mut self.effects.tint_flashes {
            f.left -= dt;
        }
        self.effects.tint_flashes.retain(|f| f.left > 0.0);
        let mut flashes = Vec::new();
        let mut sounds = Vec::new();
        for run in &mut self.effects.anims {
            run.age += dt;
            let Some(d) = self.project.db.animation(&run.id) else {
                run.age = f32::INFINITY;
                continue;
            };
            let (fl, so) = d.moments();
            while let Some(f) = fl.get(run.next_flash).filter(|f| f.at <= run.age) {
                flashes.push(((*f).clone(), run.target));
                run.next_flash += 1;
            }
            while let Some(s) = so.get(run.next_sound).filter(|s| s.at <= run.age) {
                sounds.push(s.sound.clone());
                run.next_sound += 1;
            }
        }
        self.effects.anims.retain(|r| r.age <= r.len);
        for (f, target) in flashes {
            if f.screen {
                self.flash_screen(f.color, f.seconds);
            } else if let Some(t) = target {
                let len = f.seconds.max(0.05);
                self.effects.tint_flashes.retain(|x| x.target != t);
                self.effects.tint_flashes.push(TintFlash { target: t, color: f.color.map(|v| v as f32 / 255.0), left: len, len });
            }
        }
        for s in sounds {
            self.audio.play(&s);
        }
    }

    /// The colour a target's figure shines in now (an animation's flash), if any.
    pub(super) fn tint_flash_of(&self, target: Who) -> Option<Color> {
        self.effects.tint_flashes.iter().find(|f| f.target == target).map(|f| {
            let k = (f.left / f.len).clamp(0.0, 1.0);
            Color::new(f.color[0], f.color[1], f.color[2], f.color[3] * k)
        })
    }

    /// Draws the animations playing (world space, over the scene).
    pub(super) fn draw_animations(&self) {
        let additive = super::pictures::additive();
        for run in &self.effects.anims {
            // (Standing at its point: `render::iso`.)
            set_camera(&self.view().upright(run.pos));
            let Some(d) = self.project.db.animation(&run.id) else { continue };
            for c in &d.cels {
                let Some(p) = c.pose(run.age, self.sheet_frames(&c.texture)) else { continue };
                let mat = if c.additive { additive.as_ref() } else { None };
                if let Some(m) = mat {
                    gl_use_material(m);
                }
                let at = run.pos + vec2(p.offset[0], p.offset[1]);
                self.assets.draw_frame_scaled(&c.texture, p.frame, at, p.rotation.to_radians(), p.scale, Color::new(1.0, 1.0, 1.0, p.opacity));
                if mat.is_some() {
                    gl_use_default_material();
                }
            }
            for e in &d.emitters {
                let parts = e.particles(run.age);
                if parts.is_empty() {
                    continue;
                }
                let mat = if e.additive { additive.as_ref() } else { None };
                if let Some(m) = mat {
                    gl_use_material(m);
                }
                for p in parts {
                    let c = Color::new(p.color[0], p.color[1], p.color[2], p.color[3]);
                    draw_circle(run.pos.x + p.pos[0], run.pos.y + p.pos[1], (p.size / 2.0).max(0.5), c);
                }
                if mat.is_some() {
                    gl_use_default_material();
                }
            }
        }
        set_camera(&self.camera());
    }

    /// The lights of the animations' cels (fading with their opacity).
    pub(super) fn animation_lights(&self) -> Vec<Light> {
        let mut out = Vec::new();
        for run in &self.effects.anims {
            let Some(d) = self.project.db.animation(&run.id) else { continue };
            for c in d.cels.iter().filter(|c| c.light > 0.0) {
                if let Some(p) = c.pose(run.age, self.sheet_frames(&c.texture)) {
                    let spec = LightSpec { intensity: p.opacity, ..LightSpec::new(c.light, c.glow, true) };
                    out.push(Light::new(run.pos + vec2(p.offset[0], p.offset[1]), &spec));
                }
            }
        }
        out
    }

    /// For `status` (`fx=`): `anim:ID@x,y:SECONDS` (tiles) per animation playing.
    pub(super) fn animation_status(&self) -> Vec<String> {
        let ts = self.ts();
        self.effects.anims.iter().map(|r| format!("anim:{}@{:.1},{:.1}:{:.2}", r.id, r.pos.x / ts, r.pos.y / ts, r.age)).collect()
    }
}
