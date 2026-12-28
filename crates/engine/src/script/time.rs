//! Script functions: time of day and weather (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    engine.register_fn("hour", with!(ctx, |c| c.world.clock.hour as f64));
    engine.register_fn("day", with!(ctx, |c| c.world.clock.day as i64));
    // Weather: set_weather("rain" | "snow" | "fog" | "none" | "default", [intensity]) on the
    // current map, set_map_weather(map, kind, intensity) on another one; weather() reads it.
    engine.register_fn("set_weather", with!(ctx, |c, kind: &str| c.actions.push(weather_action("", kind, 0.6))));
    engine.register_fn("set_weather", with!(ctx, |c, kind: &str, i: Dynamic| c.actions.push(weather_action("", kind, num(&i)))));
    engine.register_fn("set_map_weather", with!(ctx, |c, map: &str, kind: &str, i: Dynamic| c.actions.push(weather_action(map, kind, num(&i)))));
    engine.register_fn("weather", with!(ctx, |c| c.player.weather.kind.id().to_string()));
    engine.register_fn("weather_intensity", with!(ctx, |c| c.player.weather.intensity as f64));
    engine.register_fn("set_wind", with!(ctx, |c, toward: Dynamic, strength: Dynamic| c.actions.push(wind_action("", &toward, &strength))));
    engine.register_fn("set_map_wind", with!(ctx, |c, map: &str, toward: Dynamic, strength: Dynamic| c.actions.push(wind_action(map, &toward, &strength))));
    engine.register_fn("reset_wind", with!(ctx, |c| c.actions.push(Action::SetWind { map: String::new(), wind: None })));
    engine.register_fn("wind_toward", with!(ctx, |c| c.player.wind.toward as f64));
    engine.register_fn("wind_strength", with!(ctx, |c| c.player.wind.strength as f64));
    engine.register_fn("is_night", with!(ctx, |c| crate::light::is_night(c.world.clock.hour)));
    engine.register_fn("pass_time", with!(ctx, |c, hours: Dynamic| c.actions.push(Action::PassTime { hours: num(&hours) })));
    engine.register_fn("set_hour", with!(ctx, |c, h: f64| c.actions.push(Action::SetTime { hour: h as f32 })));
    engine.register_fn("set_hour", with!(ctx, |c, h: i64| c.actions.push(Action::SetTime { hour: h as f32 })));
}
