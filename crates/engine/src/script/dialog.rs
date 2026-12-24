//! Script functions: dialogs and flow: lines, choices, barks, emotions, waiting, calling on (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Queued world actions.
    engine.register_fn("say", with!(ctx, |c, text: &str| c.actions.push(Action::Dialog {
        speaker: String::new(),
        text: text.into()
    })));
    engine.register_fn("say", with!(ctx, |c, speaker: &str, text: &str| c.actions.push(Action::Dialog {
        speaker: speaker.into(),
        text: text.into()
    })));
    // say(SELF, "...") / say(uid, "..."): the entity's name as speaker (resolved by the game).
    engine.register_fn("say", with!(ctx, |c, entity: i64, text: &str| c.actions.push(Action::Dialog {
        speaker: if entity < 0 { String::new() } else { format!("{{uid:{entity}}}") },
        text: text.into()
    })));
    // say_at("top", ...): the box at the top / middle / bottom of the screen.
    engine.register_fn("say_at", with!(ctx, |c, at: &str, text: &str| c.actions.push(Action::Dialog {
        speaker: String::new(),
        text: crate::dialog_codes::set_box_at(text, crate::dialog_codes::BoxAt::parse(at).unwrap_or_default())
    })));
    engine.register_fn("say_at", with!(ctx, |c, at: &str, speaker: &str, text: &str| c.actions.push(Action::Dialog {
        speaker: speaker.into(),
        text: crate::dialog_codes::set_box_at(text, crate::dialog_codes::BoxAt::parse(at).unwrap_or_default())
    })));
    // say(speaker, "...", #{ mood: "worried" }): the line with a mood portrait of the speaker.
    fn say_with(c: &mut Ctx, speaker: String, text: &str, opts: &rhai::Map) {
        // An emotion over the speaker's head while the line is up (the dialog takes it away).
        let emote = opts.get("emote").map(|m| m.to_string()).unwrap_or_default();
        if !emote.is_empty() {
            c.actions.push(Action::Emote { target: speaker.clone(), emotion: emote, seconds: -1.0, wait: false });
        }
        let mood = opts.get("mood").map(|m| m.to_string()).unwrap_or_default();
        if !mood.is_empty() {
            c.actions.push(Action::Mood { target: speaker.clone(), mood });
        }
        c.actions.push(Action::Dialog { speaker: speaker.clone(), text: text.into() });
        if opts.contains_key("emote") {
            c.actions.push(Action::ClearEmote { target: speaker.clone() });
        }
        if opts.contains_key("mood") {
            c.actions.push(Action::Mood { target: speaker, mood: String::new() });
        }
    }
    engine.register_fn("say", with!(ctx, |c, speaker: &str, text: &str, opts: rhai::Map| say_with(&mut c, speaker.into(), text, &opts)));
    engine.register_fn("say", with!(ctx, |c, entity: i64, text: &str, opts: rhai::Map| say_with(&mut c, if entity < 0 { String::new() } else { format!("{{uid:{entity}}}") }, text, &opts)));
    engine.register_fn("call_common", with!(ctx, |c, id: &str| c.actions.push(Action::CallCommon { id: id.to_string() })));
    // emote(target, "joy"[, #{ seconds, wait }]) / clear_emote(target): an emotion over the head.
    engine.register_fn("emote", with!(ctx, |c, t: &str, e: &str| c.actions.push(Action::Emote { target: t.into(), emotion: e.into(), seconds: 0.0, wait: false })));
    engine.register_fn("self_name", with!(ctx, |c| c.self_name.clone()));
    engine.register_fn("self_text", with!(ctx, |c| c.self_text.clone()));
    engine.register_fn("bark", with!(ctx, |c, t: &str, text: &str| c.actions.push(Action::Bark { target: t.into(), lines: vec![text.into()], seconds: 0.0 })));
    engine.register_fn("bark", with!(ctx, |c, t: &str, text: &str, seconds: f64| c.actions.push(Action::Bark { target: t.into(), lines: vec![text.into()], seconds: seconds as f32 })));
    engine.register_fn("bark", with!(ctx, |c, t: &str, text: &str, seconds: i64| c.actions.push(Action::Bark { target: t.into(), lines: vec![text.into()], seconds: seconds as f32 })));
    engine.register_fn("emote", with!(ctx, |c, t: &str, e: &str, opts: rhai::Map| {
        let seconds = opts.get("seconds").and_then(|v| v.as_float().ok().or_else(|| v.as_int().ok().map(|i| i as f64))).unwrap_or(0.0) as f32;
        let wait = opts.get("wait").and_then(|v| v.as_bool().ok()).unwrap_or(false);
        c.actions.push(Action::Emote { target: t.into(), emotion: e.into(), seconds, wait })
    }));
    engine.register_fn("clear_emote", with!(ctx, |c, t: &str| c.actions.push(Action::ClearEmote { target: t.into() })));
    // mood(name, "worried"): the character's portrait shows that mood until changed ("" = usual).
    engine.register_fn("mood", with!(ctx, |c, t: &str, m: &str| c.actions.push(Action::Mood { target: t.into(), mood: m.into() })));
    engine.register_fn("choice", with!(ctx, |c, text: &str, options: Array, var: &str| {
        let options = options.into_iter().map(|o| o.to_string()).collect();
        c.actions.push(Action::Choice { speaker: String::new(), text: text.into(), options, var: var.into(), shown_if: Vec::new() })
    }));
    // choice_shown(text, options, shown, var): only the options whose `shown` entry is true are
    // offered (a missing entry: shown); the variable gets the option's own number.
    engine.register_fn("choice_shown", with!(ctx, |c, text: &str, options: Array, shown: Array, var: &str| {
        let options: Vec<String> = options.into_iter().map(|o| o.to_string()).collect();
        let shown: Vec<usize> = (0..options.len()).filter(|k| shown.get(*k).is_none_or(|v| v.as_bool().unwrap_or(true))).collect();
        c.actions.extend(Action::choice_of_shown("", text, &options, var, &shown))
    }));
    // Placeholders like in dialog texts: "{player}", "{sir|madam}", "{var}".
    engine.register_fn("text", with!(ctx, |c, t: &str| c.world.expand_text(t)));
    engine.register_fn("wait", with!(ctx, |c, s: Dynamic| c.actions.push(Action::Wait { seconds: num(&s) })));
    engine.register_fn("emit", with!(ctx, |c, n: &str| c.actions.push(Action::Emit { name: n.into() })));
    // Continue in another function after the queued actions (e.g. after a choice).
    engine.register_fn("then_call", with!(ctx, |c, f: &str| c.actions.push(Action::RunScript {
        function: f.into()
    })));
}
