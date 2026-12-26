//! Script functions: cut-scenes: move routes, the camera, tints and fades, pictures, scrolling text (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Move routes (queued).
    fn route_of(steps: &rhai::Array) -> Vec<crate::routes::RouteStep> {
        steps
            .iter()
            .filter_map(|s| {
                let t = s.to_string();
                let step = crate::routes::RouteStep::parse(&t);
                if step.is_none() {
                    crate::say!(Script, "move_route: '{t}' is not a step (move up 2, toward 1, away 1, turn left, turn random, face player, wait 0.5, jump 1,0, speed 2, anim wave 1, sound blip, through on, script name)");
                }
                step
            })
            .collect()
    }
    engine.register_fn("move_route", with!(ctx, |c, target: &str, steps: rhai::Array| c.actions.push(Action::MoveRoute { target: target.into(), steps: route_of(&steps), repeat: false, skip_blocked: true, wait: true })));
    engine.register_fn("move_route", with!(ctx, |c, target: &str, steps: rhai::Array, o: rhai::Map| {
        let b = |k: &str, d: bool| o.get(k).and_then(|v| v.as_bool().ok()).unwrap_or(d);
        c.actions.push(Action::MoveRoute { target: target.into(), steps: route_of(&steps), repeat: b("repeat", false), skip_blocked: b("skip", true), wait: b("wait", true) })
    }));
    // Screen tint, flash and fades (queued).
    fn rgba_of(v: &Dynamic, alpha: u8) -> [u8; 4] {
        if let Some(a) = v.clone().try_cast::<rhai::Array>() {
            let c = |k: usize, d: f32| a.get(k).map_or(d, num).clamp(0.0, 255.0) as u8;
            return [c(0, 255.0), c(1, 255.0), c(2, 255.0), c(3, alpha as f32)];
        }
        let s = v.to_string();
        if let Some(c) = crate::skin::SkinColor::parse(&s).filter(|_| s.trim().starts_with('#')) {
            return if s.trim().len() == 9 { c.0 } else { [c.0[0], c.0[1], c.0[2], alpha] };
        }
        crate::dialog_codes::color(&s).map_or([0, 0, 0, alpha], |[r, g, b]| [r, g, b, alpha])
    }
    engine.register_fn("tint_screen", with!(ctx, |c, color: Dynamic, secs: Dynamic| c.actions.push(Action::TintScreen { color: rgba_of(&color, 90), seconds: num(&secs), wait: false })));
    engine.register_fn("clear_tint", with!(ctx, |c, secs: Dynamic| c.actions.push(Action::TintScreen { color: [0, 0, 0, 0], seconds: num(&secs), wait: false })));
    engine.register_fn("flash_screen", with!(ctx, |c, color: Dynamic, secs: Dynamic| c.actions.push(Action::FlashScreen { color: rgba_of(&color, 200), seconds: num(&secs) })));
    engine.register_fn("fade_out", with!(ctx, |c, secs: Dynamic| c.actions.push(Action::FadeOut { seconds: num(&secs), color: [0, 0, 0], wait: true })));
    engine.register_fn("fade_out", with!(ctx, |c, secs: Dynamic, color: Dynamic| {
        let [r, g, b, _] = rgba_of(&color, 255);
        c.actions.push(Action::FadeOut { seconds: num(&secs), color: [r, g, b], wait: true })
    }));
    engine.register_fn("fade_in", with!(ctx, |c, secs: Dynamic| c.actions.push(Action::FadeIn { seconds: num(&secs), wait: true })));
    // The camera and scrolling text (queued).
    fn cam(c: &mut Ctx, aim: crate::camera::CameraAim, o: &rhai::Map, seconds: f32) {
        let f = |k: &str, d: f32| o.get(k).map_or(d, num);
        c.actions.push(Action::Camera {
            aim,
            seconds: f("seconds", seconds),
            easing: o.get("easing").and_then(|e| crate::pictures::Easing::parse(&e.to_string())).unwrap_or(crate::pictures::Easing::InOut),
            zoom: f("zoom", 1.0),
            wait: o.get("wait").and_then(|v| v.as_bool().ok()).unwrap_or(true),
        });
    }
    let tile_aim = |x: &Dynamic, y: &Dynamic| crate::camera::CameraAim::Tile { x: num(x).floor() as i32, y: num(y).floor() as i32 };
    engine.register_fn("camera_to", with!(ctx, |c, x: Dynamic, y: Dynamic| cam(&mut c, tile_aim(&x, &y), &rhai::Map::new(), 1.0)));
    engine.register_fn("camera_to", with!(ctx, |c, x: Dynamic, y: Dynamic, o: rhai::Map| cam(&mut c, tile_aim(&x, &y), &o, 1.0)));
    engine.register_fn("camera_follow", with!(ctx, |c, target: &str| cam(&mut c, crate::camera::CameraAim::Follow { target: target.into() }, &rhai::Map::new(), 1.0)));
    engine.register_fn("camera_follow", with!(ctx, |c, target: &str, o: rhai::Map| cam(&mut c, crate::camera::CameraAim::Follow { target: target.into() }, &o, 1.0)));
    engine.register_fn("camera_reset", with!(ctx, |c| cam(&mut c, crate::camera::CameraAim::Player, &rhai::Map::new(), 0.8)));
    engine.register_fn("camera_reset", with!(ctx, |c, secs: Dynamic| cam(&mut c, crate::camera::CameraAim::Player, &rhai::Map::new(), num(&secs))));
    fn scroll(c: &mut Ctx, text: &str, o: &rhai::Map) {
        c.actions.push(Action::ScrollText {
            text: text.to_string(),
            speed: o.get("speed").map_or(40.0, num),
            background: o.get("background").map_or([0, 0, 0, 255], |v| rgba_of(v, 255)),
        });
    }
    engine.register_fn("scroll_text", with!(ctx, |c, text: &str| scroll(&mut c, text, &rhai::Map::new())));
    engine.register_fn("scroll_text", with!(ctx, |c, text: &str, o: rhai::Map| scroll(&mut c, text, &o)));
    // Picture layers (queued).
    fn pic_tint(v: &Dynamic) -> Option<[u8; 3]> {
        if let Some(a) = v.clone().try_cast::<rhai::Array>() {
            let c = |k: usize| a.get(k).map_or(255.0, num).clamp(0.0, 255.0) as u8;
            return Some([c(0), c(1), c(2)]);
        }
        crate::dialog_codes::color(&v.to_string())
    }
    fn pic_show(c: &mut Ctx, layer: &Dynamic, sheet: &str, x: &Dynamic, y: &Dynamic, o: &rhai::Map) {
        let f = |k: &str, d: f32| o.get(k).map_or(d, num);
        c.actions.push(Action::ShowPicture {
            layer: num(layer).max(0.0) as u32,
            texture: sheet.to_string(),
            frame: f("frame", 0.0).max(0.0) as u32,
            anchor: o.get("anchor").and_then(|a| crate::script_ui::Anchor::parse(&a.to_string())).unwrap_or_default(),
            on_map: o.get("on_map").and_then(|v| v.as_bool().ok()).unwrap_or(false),
            x: num(x),
            y: num(y),
            scale: f("scale", 1.0),
            opacity: f("opacity", 1.0),
            rotation: f("rotation", 0.0),
            tint: o.get("tint").and_then(pic_tint).unwrap_or([255, 255, 255]),
            blend: if o.get("blend").is_some_and(|b| b.to_string().starts_with("add")) { crate::pictures::Blend::Additive } else { crate::pictures::Blend::Normal },
        });
    }
    engine.register_fn("picture_show", with!(ctx, |c, layer: Dynamic, sheet: &str, x: Dynamic, y: Dynamic| pic_show(&mut c, &layer, sheet, &x, &y, &rhai::Map::new())));
    engine.register_fn("picture_show", with!(ctx, |c, layer: Dynamic, sheet: &str, x: Dynamic, y: Dynamic, o: rhai::Map| pic_show(&mut c, &layer, sheet, &x, &y, &o)));
    engine.register_fn("picture_move", with!(ctx, |c, layer: Dynamic, o: rhai::Map| {
        let f = |k: &str| o.get(k).map(num);
        let to = crate::pictures::PictureTargets { x: f("x"), y: f("y"), scale: f("scale"), opacity: f("opacity"), rotation: f("rotation"), tint: o.get("tint").and_then(pic_tint) };
        c.actions.push(Action::MovePicture {
            layer: num(&layer).max(0.0) as u32,
            to,
            seconds: f("seconds").unwrap_or(1.0),
            easing: o.get("easing").and_then(|e| crate::pictures::Easing::parse(&e.to_string())).unwrap_or_default(),
            wait: o.get("wait").and_then(|v| v.as_bool().ok()).unwrap_or(false),
        });
    }));
    engine.register_fn("picture_erase", with!(ctx, |c, layer: Dynamic| c.actions.push(Action::ErasePicture { layer: num(&layer).max(0.0) as u32 })));
    // Screen shake (scenes: earthquakes, a boss landing).
    engine.register_fn("shake", with!(ctx, |c, s: Dynamic| c.actions.push(Action::Shake { seconds: num(&s), strength: 1.0 })));
    engine.register_fn("shake", with!(ctx, |c, s: Dynamic, st: Dynamic| c.actions.push(Action::Shake { seconds: num(&s), strength: num(&st) })));
    // The HUD (status frame, clock, action bar, buttons), e.g. for cut-scenes.
    engine.register_fn("hide_ui", with!(ctx, |c| c.actions.push(Action::SetUiVisible { visible: false })));
    // Pictures over the game: a texture drawn whole (the event waits until the player closes
    // it, unless `wait: false`).
    engine.register_fn("show_image", with!(ctx, |c, sheet: &str| c.actions.push(show_image(sheet, &Map::new()))));
    engine.register_fn("show_image", with!(ctx, |c, sheet: &str, o: Map| c.actions.push(show_image(sheet, &o))));
    engine.register_fn("hide_image", with!(ctx, |c| c.actions.push(Action::HideImage)));
    // Cut-scenes and scripted walking (tile coordinates; fractional ones are rounded down).
    engine.register_fn("cutscene", with!(ctx, |c, f: &str| c.actions.push(Action::Cutscene { function: f.into() })));
    engine.register_fn("dim", with!(ctx, |c, amount: Dynamic, seconds: Dynamic| c.actions.push(Action::Dim {
        amount: num(&amount).clamp(0.0, 1.0),
        seconds: num(&seconds).max(0.0),
    })));
    engine.register_fn("walk_to", with!(ctx, |c, t: &str, x: Dynamic, y: Dynamic| c.actions.push(Action::WalkTo {
        target: t.into(),
        x: num(&x).floor() as i32,
        y: num(&y).floor() as i32,
    })));
    engine.register_fn("approach", with!(ctx, |c, t: &str, to: &str| c.actions.push(Action::Approach { target: t.into(), to: to.into() })));
    engine.register_fn("place", with!(ctx, |c, t: &str, x: Dynamic, y: Dynamic| c.actions.push(Action::Place {
        target: t.into(),
        x: num(&x).floor() as i32,
        y: num(&y).floor() as i32,
    })));
    engine.register_fn("show_ui", with!(ctx, |c| c.actions.push(Action::SetUiVisible { visible: true })));
}
