//! Assets dragged from the Project browser onto a form's field that names one (an item's sound,
//! a quest's giver): the payload is the asset's kind and id, as a map takes it to put it down.
//! A field of the right kind lights up green while one hovers over it and takes it when it is
//! let go (a step of the history, as a pick from its list); one of another kind lights up red,
//! says why beside the pointer, and is refused in a toast when let go.

use eframe::egui;
use rustpg2d_engine::refactor::RefKind;

/// What is dragged: an asset of the project.
pub type Payload = (RefKind, String);

/// What is let go on `r` when it is a `T` that `accept` takes; anything else is left for
/// whatever else is under the pointer. (egui's `dnd_release_payload` takes the payload whatever
/// its type, so a drop zone asking for another type would eat the drop.)
pub fn released<T: std::any::Any + Send + Sync>(r: &egui::Response, accept: impl Fn(&T) -> bool) -> Option<std::sync::Arc<T>> {
    let fits = egui::DragAndDrop::payload::<T>(&r.ctx).is_some_and(|p| accept(&p));
    if fits {
        if let Some(p) = r.dnd_release_payload::<T>() {
            return Some(p);
        }
    }
    take_carried(r, accept)
}

/// How long (seconds) a drop handed to another window, or a drag said to be over it, counts: the
/// windows' next frames. (A test's frames on a slow machine may take longer: there it counts until
/// taken or said gone, so the test doesn't depend on the clock.)
const MOMENT: f32 = if cfg!(test) { f32::INFINITY } else { 0.5 };

/// A drop let go over another window of the editor (a window torn off, or the main one): the
/// window it was dragged in gets the button's release, wherever the pointer is (the system
/// keeps the pointer with the window the drag began in), so it is handed to the window under
/// the pointer, to be taken there as if it was let go there.
#[derive(Clone)]
struct Carried {
    viewport: egui::ViewportId,
    /// Where it was let go, in that window's points.
    at: egui::Pos2,
    payload: std::sync::Arc<dyn std::any::Any + Send + Sync>,
    since: std::time::Instant,
}

fn carried_id() -> egui::Id {
    egui::Id::unique("a drop carried to another window")
}

/// What is dragged now that a field or a map of another window could take: an asset of the
/// project or of the library.
pub fn payload_now(ctx: &egui::Context) -> Option<std::sync::Arc<dyn std::any::Any + Send + Sync>> {
    let project = egui::DragAndDrop::payload::<Payload>(ctx).map(|p| p as std::sync::Arc<dyn std::any::Any + Send + Sync>);
    project.or_else(|| egui::DragAndDrop::payload::<crate::librarypage::FromLibrary>(ctx).map(|p| p as std::sync::Arc<dyn std::any::Any + Send + Sync>))
}

/// Hands `payload`, let go at `at` (in the points of window `viewport`), to that window: what
/// lies there takes it in its next frames as a drop of its own ([`released`]).
pub fn carry(ctx: &egui::Context, viewport: egui::ViewportId, at: egui::Pos2, payload: std::sync::Arc<dyn std::any::Any + Send + Sync>) {
    ctx.data_mut(|d| d.insert_temp(carried_id(), Some(Carried { viewport, at, payload, since: std::time::Instant::now() })));
}

/// A drop handed to this window that `r` lies under and takes (once; gone after a moment).
fn take_carried<T: std::any::Any + Send + Sync>(r: &egui::Response, accept: impl Fn(&T) -> bool) -> Option<std::sync::Arc<T>> {
    let c = r.ctx.data(|d| d.get_temp::<Option<Carried>>(carried_id())).flatten()?;
    if c.since.elapsed().as_secs_f32() > MOMENT {
        r.ctx.data_mut(|d| d.remove_temp::<Option<Carried>>(carried_id()));
        return None;
    }
    if r.ctx.viewport_id() != c.viewport || !r.rect.contains(c.at) {
        return None;
    }
    let p = c.payload.downcast::<T>().ok().filter(|p| accept(p))?;
    r.ctx.data_mut(|d| d.remove_temp::<Option<Carried>>(carried_id()));
    Some(p)
}

/// A drag going on in another window while the pointer is over this one: the system gives the
/// pointer's moves to the window the drag began in, so that window says where it is in this
/// one's points ([`over`]), and what lies there shows the drag as hovering it ([`hover_payload`]).
#[derive(Clone, Copy)]
struct Over {
    viewport: egui::ViewportId,
    at: egui::Pos2,
    since: std::time::Instant,
}

fn over_id() -> egui::Id {
    egui::Id::unique("a drag over another window")
}

/// Tells window `viewport` that a drag of another window is over it at `at` (in its points); said
/// again each frame while it is (gone after a moment when it isn't).
pub fn over(ctx: &egui::Context, viewport: egui::ViewportId, at: egui::Pos2) {
    ctx.data_mut(|d| d.insert_temp(over_id(), Some(Over { viewport, at, since: std::time::Instant::now() })));
}

/// No drag of another window is over any window now.
pub fn over_gone(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<Option<Over>>(over_id()));
}

/// Where a drag of another window is over this window (in its points), while one is; else where
/// a drop of another window was just let go here. What lies there takes it as if the pointer were
/// there (the map puts it down on that tile).
pub fn elsewhere(ctx: &egui::Context) -> Option<egui::Pos2> {
    let here = ctx.viewport_id();
    let over = ctx.data(|d| d.get_temp::<Option<Over>>(over_id())).flatten().filter(|o| o.viewport == here && o.since.elapsed().as_secs_f32() < MOMENT).map(|o| o.at);
    over.or_else(|| ctx.data(|d| d.get_temp::<Option<Carried>>(carried_id())).flatten().filter(|c| c.viewport == here && c.since.elapsed().as_secs_f32() <= MOMENT).map(|c| c.at))
}

/// The `T` dragged over `r`: by the pointer here (egui's own hover), or by a drag of another
/// window whose pointer is over `r` in this one ([`over`]).
pub fn hover_payload<T: std::any::Any + Send + Sync>(r: &egui::Response) -> Option<std::sync::Arc<T>> {
    if let Some(p) = r.dnd_hover_payload::<T>() {
        return Some(p);
    }
    let here = r.ctx.viewport_id();
    let o = r.ctx.data(|d| d.get_temp::<Option<Over>>(over_id())).flatten()?;
    if o.viewport != here || o.since.elapsed().as_secs_f32() >= MOMENT || !r.interact_rect.contains(o.at) {
        return None;
    }
    egui::DragAndDrop::payload::<T>(&r.ctx)
}

/// Whether a field naming `kinds` takes an asset of `kind`.
pub fn fits(kinds: &[RefKind], kind: RefKind) -> bool {
    kinds.contains(&kind)
}

/// Why a field naming `kinds` doesn't take a `kind`: "This field names a sound, not an item".
pub fn refusal(kinds: &[RefKind], kind: RefKind) -> String {
    let wanted: Vec<String> = kinds.iter().map(|k| crate::shell::lower(k.label())).collect();
    format!("This field names {}, not {}", a(&wanted.join(" or ")), a(&crate::shell::lower(kind.label())))
}

/// "a sound", "an item".
fn a(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article} {noun}")
}

/// The field `r` (naming `kinds`) while an asset is dragged over it: marked green when it takes
/// it, red with the reason beside the pointer when not. Returns the id of the asset let go on
/// it when it takes it (a wrong one is refused in a toast).
pub fn onto(ui: &egui::Ui, r: &egui::Response, kinds: &[RefKind]) -> Option<String> {
    if let Some(p) = hover_payload::<Payload>(r) {
        let ok = fits(kinds, p.0);
        let color = if ok { crate::prefs::ok_color(ui) } else { ui.visuals().error_fg_color };
        ui.painter().rect_stroke(r.rect.expand(2.0), 3.0, egui::Stroke::new(2.0, color), egui::StrokeKind::Outside);
        if !ok {
            // (A drag of another window: where its pointer is over this one.)
            if let Some(at) = elsewhere(ui.ctx()).or_else(|| ui.ctx().pointer_latest_pos()) {
                let text = refusal(kinds, p.0);
                egui::Area::new(egui::Id::unique("refused drop")).fixed_pos(at + egui::vec2(16.0, 12.0)).order(egui::Order::Tooltip).interactable(false).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.colored_label(ui.visuals().error_fg_color, text);
                    });
                });
            }
        }
    }
    let dropped = released::<Payload>(r, |_| true)?;
    if fits(kinds, dropped.0) {
        Some(dropped.1.clone())
    } else {
        crate::toasts::refuse(refusal(kinds, dropped.0));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An asset let go over another window is handed to it: what lies at that place there takes
    /// it, once.
    #[test]
    fn a_drop_handed_from_another_window_is_taken_where_it_was_let_go() {
        use egui_kittest::Harness;
        let mut h = Harness::builder().with_size(egui::vec2(300.0, 200.0)).build_ui_state(
            |ui, got: &mut Vec<String>| {
                let (_, top) = ui.allocate_exact_size(egui::vec2(200.0, 50.0), egui::Sense::hover());
                let (_, below) = ui.allocate_exact_size(egui::vec2(200.0, 50.0), egui::Sense::hover());
                for (name, r) in [("top", top), ("below", below)] {
                    if let Some(p) = released::<Payload>(&r, |_| true) {
                        got.push(format!("{name}:{}", p.1));
                    }
                }
            },
            Vec::new(),
        );
        h.run();
        // (As the window a drag began in does when it is let go over this one.)
        let below = egui::pos2(40.0, 80.0);
        carry(&h.ctx, egui::ViewportId::ROOT, below, std::sync::Arc::new((RefKind::Item, "bread".to_string())));
        h.run();
        h.run();
        assert_eq!(h.state(), &vec!["below:bread".to_string()], "taken once, where it was let go");
        // For another window: not taken here.
        carry(&h.ctx, egui::ViewportId::from_hash_of("another"), below, std::sync::Arc::new((RefKind::Item, "salt".to_string())));
        h.run();
        assert_eq!(h.state().len(), 1);
    }

    /// A drag going on in another window, its pointer over this one: the field under that point
    /// here shows it as hovering (green for its kind, red for another), the others don't; a
    /// drag said to be over another window, or over none any more, shows nowhere.
    #[test]
    fn a_drag_of_another_window_lights_up_the_field_under_its_pointer_here() {
        use egui_kittest::Harness;
        let mut h = Harness::builder().with_size(egui::vec2(300.0, 200.0)).build_ui_state(
            |ui, seen: &mut Vec<String>| {
                seen.clear();
                for name in ["sound", "item"] {
                    let r = ui.add(egui::Button::new(name).min_size(egui::vec2(200.0, 50.0)));
                    if let Some(p) = hover_payload::<Payload>(&r) {
                        seen.push(format!("{name}:{}", if fits(&[if name == "sound" { RefKind::Sound } else { RefKind::Item }], p.0) { "takes" } else { "refuses" }));
                    }
                    let _ = onto(ui, &r, &[RefKind::Sound]);
                }
                // (Where a drop let go there would be taken: the map puts it on that tile.)
                if let Some(at) = elsewhere(ui.ctx()) {
                    seen.push(format!("at:{:.0},{:.0}", at.x, at.y));
                }
            },
            Vec::new(),
        );
        h.run();
        assert!(h.state().is_empty());
        // (As the window the drag goes on in says each frame: the pointer is here, over the second field.)
        egui::DragAndDrop::set_payload(&h.ctx, (RefKind::Item, "bread".to_string()));
        let second = egui::pos2(40.0, 80.0);
        over(&h.ctx, egui::ViewportId::ROOT, second);
        h.run();
        assert_eq!(h.state(), &vec!["item:takes".to_string(), "at:40,80".to_string()], "only the field under it");
        over(&h.ctx, egui::ViewportId::ROOT, egui::pos2(40.0, 20.0));
        h.run();
        assert_eq!(h.state()[0], "sound:refuses");
        // Over another window: nothing here.
        over(&h.ctx, egui::ViewportId::from_hash_of("another"), second);
        h.run();
        assert!(h.state().is_empty(), "{:?}", h.state());
        // Gone (let go, or back over its own window).
        over(&h.ctx, egui::ViewportId::ROOT, second);
        over_gone(&h.ctx);
        h.run();
        assert!(h.state().is_empty(), "{:?}", h.state());
    }

    /// A drop zone asking for another type leaves the drop for the one under it that takes it.
    #[test]
    fn a_drop_of_another_type_is_left_for_the_zone_that_takes_it() {
        use egui_kittest::Harness;
        #[derive(Default)]
        struct Got {
            folder: usize,
            asset: Option<String>,
            /// Let go here and still carried after both zones looked.
            left: bool,
        }
        struct Folder;
        let mut h = Harness::builder().with_size(egui::vec2(300.0, 200.0)).build_ui_state(
            |ui, got: &mut Got| {
                let (_, r) = ui.allocate_exact_size(egui::vec2(200.0, 100.0), egui::Sense::hover());
                // (A zone that takes folders, drawn first, then one that takes assets.)
                if released::<Folder>(&r, |_| true).is_some() {
                    got.folder += 1;
                }
                if let Some(p) = released::<Payload>(&r, |p| p.0 == RefKind::Item) {
                    got.asset = Some(p.1.clone());
                }
                if ui.input(|i| i.pointer.any_released()) {
                    got.left = egui::DragAndDrop::has_payload_of_type::<Payload>(ui.ctx());
                }
            },
            Got::default(),
        );
        h.run();
        let at = egui::pos2(50.0, 40.0);
        egui::DragAndDrop::set_payload(&h.ctx, (RefKind::Item, "bread".to_string()));
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        assert_eq!((h.state().folder, h.state().asset.as_deref()), (0, Some("bread")));
        // One the zone doesn't accept stays where it was.
        egui::DragAndDrop::set_payload(&h.ctx, (RefKind::Sound, "bell".to_string()));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
        assert!(h.state().left, "not taken");
        assert_eq!(h.state().asset.as_deref(), Some("bread"));
    }

    #[test]
    fn a_field_takes_its_kind_and_says_why_not_another() {
        assert!(fits(&[RefKind::Sound], RefKind::Sound) && !fits(&[RefKind::Sound], RefKind::Item));
        assert_eq!(refusal(&[RefKind::Sound], RefKind::Item), "This field names a sound, not an item");
        assert_eq!(refusal(&[RefKind::Character, RefKind::Prop], RefKind::Achievement), "This field names a character or prop, not an achievement");
    }
}
