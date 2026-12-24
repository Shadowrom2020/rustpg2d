//! Script functions: sound, saving, plugins (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Plugins' parameters: () when the plugin or the parameter isn't there.
    engine.register_fn("plugin_param", with!(ctx, |c, plugin: &str, name: &str| c.plugin_params.get(plugin).and_then(|m| m.get(name)).map_or(Dynamic::UNIT, |v| v.to_dynamic())));
    // A plugin's key (`plugin/name` or its name): held now where it counts; what it is called.
    engine.register_fn("plugin_key_down", |name: &str| crate::runtime::input::plugin_key_down(name));
    engine.register_fn("plugin_key_label", |name: &str| crate::runtime::input::plugin_key_label(name));
    engine.register_fn("autosave", with!(ctx, |c| c.actions.push(Action::Autosave)));
    engine.register_fn("api_version", || crate::script_api::API_VERSION.to_string());
    engine.register_fn("play_sound", with!(ctx, |c, id: &str| c.actions.push(Action::PlaySound { sound: id.into(), volume: 1.0, pitch: 1.0, pan: 0.0 })));
    engine.register_fn("play_sound", with!(ctx, |c, id: &str, o: rhai::Map| {
        let f = |k: &str, d: f32| o.get(k).map_or(d, num);
        c.actions.push(Action::PlaySound { sound: id.into(), volume: f("volume", 1.0), pitch: f("pitch", 1.0), pan: f("pan", 0.0) })
    }));
    engine.register_fn("play_music", with!(ctx, |c, id: &str| c.actions.push(Action::PlayMusic { sound: id.into(), fade: 0.0 })));
    engine.register_fn("play_music", with!(ctx, |c, id: &str, secs: Dynamic| c.actions.push(Action::PlayMusic { sound: id.into(), fade: num(&secs).max(0.0) })));
    engine.register_fn("play_music_effect", with!(ctx, |c, id: &str| c.actions.push(Action::PlayMusicEffect { sound: id.into(), wait: false })));
    engine.register_fn("play_music_effect", with!(ctx, |c, id: &str, o: rhai::Map| c.actions.push(Action::PlayMusicEffect { sound: id.into(), wait: o.get("wait").and_then(|v| v.as_bool().ok()).unwrap_or(false) })));
}
