//! Light sources of the running game and the HUD clock.

use gfx::prelude::*;

use super::{Game, RtEntity};
use crate::defs::{EquipSlot, LightSpec, SpriteRef};
use crate::entity::EntityKind;
use crate::map::LightMode;
use crate::render::lighting::{self, Light, LitPane};
use super::text::{draw_text, measure_text};

impl Game {
    /// Light of a placed entity: its own, else its definition's (props: of the current state).
    fn entity_light(&self, e: &RtEntity) -> Option<LightSpec> {
        if let Some(l) = &e.light {
            return Some(l.clone());
        }
        let db = &self.project.db;
        match e.kind {
            EntityKind::Prop => db.prop(&e.def).and_then(|d| d.state_light(e.state)).cloned(),
            EntityKind::Character => db.character(&e.def).and_then(|d| d.light.clone()),
            EntityKind::Item => db.item(&e.def).and_then(|d| d.light.clone()),
        }
    }

    /// Light carried by the player: every equipped item that gives light.
    pub(super) fn player_light(&self) -> Option<LightSpec> {
        EquipSlot::ALL
            .iter()
            .filter_map(|s| self.world.equipment.item(*s))
            .filter_map(|id| self.project.db.item(id)?.light.clone())
            .chain(self.spell_light())
            .max_by(|a, b| a.radius.total_cmp(&b.radius))
    }

    /// All light sources on the current map this frame.
    pub(super) fn lights(&self) -> Vec<Light> {
        let ts = self.ts();
        let mut out = self.loaded.tile_lights.clone();
        out.extend(self.loaded.hours.lights.iter().cloned());
        if !self.on_title() {
            if let Some(l) = self.player_light() {
                out.push(Light::of(self.player.pos, ts * 0.6, &l));
            }
        }
        let indoors = self.indoors();
        for e in self.loaded.entities.iter().filter(|e| e.active) {
            // (Inside, a window's own light is not used: daylight comes through it.)
            if indoors && e.kind == EntityKind::Prop && self.project.db.prop(&e.def).is_some_and(|p| p.window > 0.0) {
                continue;
            }
            let Some(l) = self.entity_light(e) else { continue };
            // Roughly the middle of the sprite (the flame of a tall lamp is near its top).
            let lift = match e.kind {
                EntityKind::Prop => {
                    let sprite = self.project.db.prop(&e.def).map(|d| d.state_look(e.state).0.clone());
                    sprite.map_or(ts * 0.5, |s| self.assets.sprite_size(&s, ts).y * 0.65)
                }
                EntityKind::Character => ts * 0.6,
                EntityKind::Item => ts * 0.35,
            };
            out.push(Light::of(e.body.pos, lift, &l));
        }
        out.extend(self.fx_lights());
        out.extend(self.animation_lights());
        let strength = self.window_strength();
        if strength > 0.0 {
            self.each_window(|l, _| out.extend(l.map(|l| Light { spec: LightSpec { intensity: l.spec.intensity * strength, ..l.spec.clone() }, ..l.clone() })));
        }
        out
    }

    /// How brightly the windows of lived-in buildings glow now ([`lighting::window_light`]).
    pub(super) fn window_strength(&self) -> f32 {
        lighting::window_light(self.loaded.map.lighting, self.world.hour)
    }

    /// Every lit window on the map at full strength: its light and, on a wall the view shows, its
    /// pane ([`crate::building::glows`]): the scenery's found when the map was entered
    /// ([`crate::building::map_glows`]), placed buildings' now.
    fn each_window(&self, mut f: impl FnMut(Option<&Light>, Option<&([Vec2; 4], SpriteRef)>)) {
        for (l, pane) in &self.loaded.window_glows {
            f(l.as_ref(), pane.as_ref());
        }
        for e in self.loaded.entities.iter().filter(|e| e.active && e.kind == EntityKind::Prop) {
            let Some(p) = self.project.db.prop(&e.def).filter(|p| p.building.is_some()) else { continue };
            for (l, pane) in crate::building::glows(p, e.body.facing, e.body.pos, false) {
                f(l.as_ref(), pane.as_ref());
            }
        }
    }

    /// The panes of the lit windows on walls the view shows, for the light pass to light where
    /// they show (none by day).
    pub(super) fn window_panes(&self) -> Vec<LitPane> {
        let mut out = Vec::new();
        if self.window_strength() > 0.0 {
            self.each_window(|_, pane| out.extend(pane.and_then(|(corners, picture)| self.assets.lit_pane(*corners, picture))));
        }
        out
    }

    /// Sets the time of day (automated play-throughs, debugging).
    pub fn set_hour(&mut self, hour: f32) {
        self.world.hour = hour.rem_euclid(24.0);
    }

    /// "Hh:mm" of the in-game clock.
    pub fn clock_text(&self) -> String {
        crate::entity::hour_text(self.world.hour)
    }

    /// `clock=`: the world's clock to the second, `DAY:HH:MM:SS` (days passed), and in a fight
    /// `+Ns`: the seconds the rounds' ends gave the world outside it that it hasn't played yet.
    pub(super) fn clock_status(&self) -> String {
        let secs = (self.world.hour as f64 * 3600.0).round() as u64;
        let owed = if self.fight.is_some() { format!("+{:.1}s", self.round_clock.owed) } else { String::new() };
        format!("{}:{:02}:{:02}:{:02}{owed}", self.world.day, secs / 3600, secs / 60 % 60, secs % 60)
    }

    /// Small clock (top right) on maps with day and night.
    pub(super) fn draw_clock(&self) {
        let _font = super::text::role(super::text::Role::Hud);
        if !matches!(self.loaded.map.lighting.mode, LightMode::Outdoor | LightMode::Indoors) {
            return;
        }
        let night = crate::render::lighting::is_night(self.world.hour);
        let text = format!("{} {}", if night { "Night" } else { "Day" }, self.clock_text());
        let size = 20.0;
        let w = measure_text(&text, None, size as u16, 1.0).width;
        let (x, y) = (screen_width() - w - 18.0, 30.0);
        self.hud_part(Rect::new(x - 8.0, y - 20.0, w + 16.0, 28.0));
        if super::ui::contrast() {
            draw_rectangle(x - 8.0, y - 20.0, w + 16.0, 28.0, BLACK);
            draw_rectangle_lines(x - 8.0, y - 20.0, w + 16.0, 28.0, 2.0, Color::new(1.0, 0.85, 0.2, 1.0));
        } else {
            draw_rectangle(x - 8.0, y - 20.0, w + 16.0, 28.0, Color::new(0.04, 0.04, 0.08, 0.6));
        }
        draw_text(&text, x, y, size, if night { Color::new(0.7, 0.8, 1.0, 1.0) } else { Color::new(1.0, 0.92, 0.6, 1.0) });
    }
}
