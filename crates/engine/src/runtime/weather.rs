//! Weather in the game: the map's weather (or the save game's override from *Set weather* /
//! `set_weather`), its particles over the lit scene, the darker ambient light of rain and the
//! built-in rain sound.

use gfx::prelude::*;

use super::Game;
use crate::map::{Weather, WeatherKind};
use crate::render;

impl Game {
    /// The weather on the current map now.
    pub(super) fn weather(&self) -> Weather {
        self.world.maps.weather.get(&self.loaded.map.name).copied().unwrap_or(self.loaded.map.weather)
    }

    /// The map's own wind, or the save game's override (*Set wind*, `set_wind`; 0.42).
    pub(super) fn set_wind(&self) -> crate::map::Wind {
        self.world.maps.wind.get(&self.loaded.map.name).copied().unwrap_or(self.loaded.map.wind)
    }

    /// The wind blowing now: the map's (or the override), made stronger by heavy rain; calm inside a
    /// building and in caves (`Wind::blowing`).
    pub(super) fn wind(&self) -> crate::map::Wind {
        self.set_wind().blowing(self.loaded.map.lighting, self.weather())
    }

    /// `status()`: `wind=125deg:0.25(map)` (`(set)` for an override).
    pub(super) fn wind_status(&self) -> String {
        let from = if self.world.maps.wind.contains_key(&self.loaded.map.name) { "set" } else { "map" };
        format!("{}({from})", self.wind().said())
    }

    /// Particles and the rain sound (runs while the world runs).
    pub(super) fn update_weather(&mut self, dt: f32) {
        let w = self.weather();
        let view = render::camera_view(&self.camera());
        let scale = self.ts() / 32.0;
        self.painters.weather.update(dt, w, self.wind(), view, scale);
        let rain = if w.kind == WeatherKind::Rain && !self.on_title() { 0.1 + 0.2 * w.intensity } else { 0.0 };
        // (Inside a building it rains outside: heard on the roof, quieter.)
        let rain = if self.indoors() { rain * 0.5 } else { rain };
        self.audio.set_rain(rain);
    }

    /// Whether rain falls on whoever stands on this map: where it is drawn falling (not inside a building). It puts out fires.
    pub(super) fn rained_on(&self) -> bool {
        self.rain() > 0.0 && !self.indoors()
    }

    /// The ambient light with the weather's tint (rain darkens the scene).
    /// Inside a building the weather is outside: it dims only what comes in through the windows
    /// (`render::interior`), not the lamps and the fill.
    pub(super) fn weather_ambient(&self, ambient: Option<Color>) -> Option<Color> {
        if self.indoors() {
            return ambient;
        }
        render::weather::tint_ambient(ambient, self.weather())
    }

    /// The particle layer, after the light pass (camera set to the world). `ambient`: the light
    /// the scene got (dims the particles at night).
    pub(super) fn draw_weather(&mut self, view: Rect, ambient: Option<Color>) {
        let w = self.weather();
        // (Nothing falls inside a building.)
        if !w.active() || self.on_title() || self.indoors() {
            return;
        }
        let brightness = ambient.map_or(1.0, |c| (c.r + c.g + c.b) / 3.0);
        let scale = self.ts() / 32.0;
        self.painters.weather.draw(w, view, scale, brightness);
    }

    /// `status()`: `weather=rain:0.60(map)` (or `(set)` for an override), `none` when clear.
    pub(super) fn weather_status(&self) -> String {
        let w = self.weather();
        if !w.active() {
            return "none".into();
        }
        let from = if self.world.maps.weather.contains_key(&self.loaded.map.name) { "set" } else { "map" };
        format!("{}:{:.2}({from}) particles={} rain_sound={:.2}", w.kind.id(), w.intensity, self.painters.weather.count(), self.audio.rain_volume())
    }
}
