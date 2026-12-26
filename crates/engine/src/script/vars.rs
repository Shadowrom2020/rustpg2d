//! Script functions: flags, variables, text variables, questions that fill them, timers (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // World state (immediate).
    engine.register_fn("flag", with!(ctx, |c, n: &str| c.world.flag(n)));
    engine.register_fn("set_flag", with!(ctx, |c, n: &str, v: bool| c.world.set_flag(n, v)));
    engine.register_fn("get_var", with!(ctx, |c, n: &str| c.world.var(n)));
    engine.register_fn("set_var", with!(ctx, |c, n: &str, v: i64| c.world.set_var(n, v)));
    engine.register_fn("add_var", with!(ctx, |c, n: &str, v: i64| {
        let cur = c.world.var(n);
        c.world.set_var(n, cur + v)
    }));
    // random(n): integer in 0..n
    engine.register_fn("random", |n: i64| if n <= 0 { 0 } else { gfx::rand::gen_range(0, n) });
    // Text variables (immediately) and asking the player (queued).
    engine.register_fn("get_text", with!(ctx, |c, name: &str| c.world.text(name).to_string()));
    engine.register_fn("set_text", with!(ctx, |c, name: &str, value: &str| {
        c.world.story.texts.insert(name.to_string(), value.to_string());
    }));
    engine.register_fn("input_number", with!(ctx, |c, text: &str, var: &str, min: Dynamic, max: Dynamic| c.actions.push(Action::InputNumber {
        text: text.into(),
        var: var.into(),
        digits: 0,
        min: num(&min) as i64,
        max: num(&max) as i64,
    })));
    engine.register_fn("input_text", with!(ctx, |c, text: &str, var: &str, max_len: Dynamic| c.actions.push(Action::InputText { text: text.into(), var: var.into(), max_len: num(&max_len).max(1.0) as u32 })));
    // Timers (immediately).
    engine.register_fn("timer_start", with!(ctx, |c, name: &str, secs: Dynamic| {
        c.world.story.timers.insert(name.to_string(), crate::timers::Timer::new(num(&secs), false, "", ""));
    }));
    engine.register_fn("timer_start", with!(ctx, |c, name: &str, secs: Dynamic, o: rhai::Map| {
        let s = |k: &str| o.get(k).map(|v| v.to_string()).unwrap_or_default();
        let shown = o.get("shown").and_then(|v| v.as_bool().ok()).unwrap_or(false);
        c.world.story.timers.insert(name.to_string(), crate::timers::Timer::new(num(&secs), shown, &s("run"), &s("event")));
    }));
    engine.register_fn("timer_left", with!(ctx, |c, name: &str| c.world.story.timers.get(name).map_or(0.0, |t| t.left as rhai::FLOAT)));
    engine.register_fn("timer_stop", with!(ctx, |c, name: &str| {
        c.world.story.timers.remove(name);
    }));
    // Queued variant of set_var, for ordering relative to dialogs.
    engine.register_fn("queue_set_var", with!(ctx, |c, n: &str, v: i64| c.actions.push(Action::SetVar {
        name: n.into(),
        op: VarOp::Set,
        value: v
    })));
}
