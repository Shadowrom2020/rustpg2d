//! Script functions: the script UI: HUD elements and windows (`script_api.rs` describes each).

use super::*;

pub(super) fn register(engine: &mut Engine, ctx: &Rc<RefCell<Ctx>>) {
    // Script UI: HUD elements (saved with the game) and windows.
    fn hud_opts(e: &mut crate::script_ui::HudElement, opts: &rhai::Map) {
        if let Some(a) = opts.get("anchor").and_then(|a| crate::script_ui::Anchor::parse(&a.to_string())) {
            e.anchor = a;
        }
        if let Some(v) = opts.get("size").or(opts.get("scale")) {
            e.size = num(v);
        }
        if let Some(v) = opts.get("color").or(opts.get("colour")) {
            e.color = v.to_string();
        }
        if let (Some(l), crate::script_ui::HudKind::Bar { label, .. }) = (opts.get("label"), &mut e.kind) {
            *label = l.to_string();
        }
    }
    fn hud_set(c: &mut Ctx, id: &str, kind: crate::script_ui::HudKind, x: &Dynamic, y: &Dynamic, opts: &rhai::Map) {
        let mut e = crate::script_ui::HudElement::new(kind, num(x), num(y));
        hud_opts(&mut e, opts);
        c.world.on_screen.hud.insert(id.to_string(), e);
    }
    let text_of = |t: &str| crate::script_ui::HudKind::Text { text: t.to_string() };
    engine.register_fn("hud_text", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, t: &str| hud_set(&mut c, id, text_of(t), &x, &y, &rhai::Map::new())));
    engine.register_fn("hud_text", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, t: &str, o: rhai::Map| hud_set(&mut c, id, text_of(t), &x, &y, &o)));
    let image_of = |sheet: &str, frame: &Dynamic| crate::script_ui::HudKind::Image { texture: sheet.to_string(), frame: num(frame).max(0.0) as u32 };
    engine.register_fn("hud_image", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, sheet: &str, f: Dynamic| hud_set(&mut c, id, image_of(sheet, &f), &x, &y, &rhai::Map::new())));
    engine.register_fn("hud_image", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, sheet: &str, f: Dynamic, o: rhai::Map| hud_set(&mut c, id, image_of(sheet, &f), &x, &y, &o)));
    // A minimap: `size` pixels square; options #{ anchor, tiles } (tiles across).
    let minimap_of = |o: &rhai::Map| crate::script_ui::HudKind::Minimap { tiles: o.get("tiles").map_or(0.0, num).max(0.0) };
    engine.register_fn("hud_minimap", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, size: Dynamic| {
        let o: rhai::Map = [("size".into(), size)].into_iter().collect();
        hud_set(&mut c, id, minimap_of(&o), &x, &y, &o)
    }));
    engine.register_fn("hud_minimap", with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, size: Dynamic, o: rhai::Map| {
        let mut o = o;
        o.insert("size".into(), size);
        hud_set(&mut c, id, minimap_of(&o), &x, &y, &o)
    }));
    let bar_of = |w: &Dynamic, v: &Dynamic, m: &Dynamic| crate::script_ui::HudKind::Bar { value: v.to_string(), max: m.to_string(), w: num(w).max(1.0), label: String::new() };
    engine.register_fn("hud_bar",
        with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, w: Dynamic, v: Dynamic, m: Dynamic, col: &str| {
            let o: rhai::Map = [("color".into(), Dynamic::from(col.to_string()))].into_iter().collect();
            hud_set(&mut c, id, bar_of(&w, &v, &m), &x, &y, &o)
        }),
    );
    engine.register_fn("hud_bar",
        with!(ctx, |c, id: &str, x: Dynamic, y: Dynamic, w: Dynamic, v: Dynamic, m: Dynamic, col: &str, o: rhai::Map| {
            let mut o = o;
            o.entry("color".into()).or_insert_with(|| Dynamic::from(col.to_string()));
            hud_set(&mut c, id, bar_of(&w, &v, &m), &x, &y, &o)
        }),
    );
    engine.register_fn("hud_remove", with!(ctx, |c, id: &str| {
        c.world.on_screen.hud.remove(id);
    }));
    engine.register_fn("hud_clear", with!(ctx, |c| c.world.on_screen.hud.clear()));
    engine.register_fn("window_open", with!(ctx, |c, id: &str, title: &str, rows: rhai::Array| {
        use crate::script_ui::{ScriptWindow, WindowRequest, WindowRow};
        let rows = rows
            .into_iter()
            .map(|r| match r.clone().try_cast::<rhai::Map>() {
                Some(m) if m.contains_key("button") => WindowRow::Button { label: m["button"].to_string(), call: m.get("run").or(m.get("call")).map(|f| f.to_string()).unwrap_or_default() },
                Some(m) if m.contains_key("image") => WindowRow::Image { texture: m["image"].to_string(), frame: m.get("frame").map_or(0.0, num).max(0.0) as u32 },
                Some(m) => WindowRow::Text(m.get("text").map(|t| t.to_string()).unwrap_or_default()),
                None => WindowRow::Text(r.to_string()),
            })
            .collect();
        c.world.asks.window = Some(WindowRequest::Open(ScriptWindow { id: id.to_string(), title: title.to_string(), rows }));
    }));
    engine.register_fn("window_close", with!(ctx, |c| c.world.asks.window = Some(crate::script_ui::WindowRequest::Close)));
}
