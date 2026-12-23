//! A guided tour while it is followed: a small window with its steps (done, to do, the one at
//! hand with how it is done), and a frame around the control to use next. Controls say where
//! they are with [`mark`]; a tour's steps name them (`editor_core::tours`).

use std::collections::{BTreeSet, HashMap};

use eframe::egui::{self, Color32, RichText};
use editor_core::tours::{Kept, TourRun, TOURS};
use editor_core::Workspace;

fn marks_id() -> egui::Id {
    egui::Id::unique("tour marks")
}

fn wanted_id() -> egui::Id {
    egui::Id::unique("tour wanted")
}

/// A control a tour may point at says where it is this frame (`tool:Terrain`, `menu:Play`…).
/// Only what is really in view counts, and only the part in view: one scrolled out of view, or
/// all but a sliver of it, says nothing (there is nothing to point at), but the control the
/// step at hand wants is scrolled into view once.
pub fn mark(ui: &egui::Ui, name: &str, rect: egui::Rect) {
    let Some(seen) = visible_part(rect, ui.clip_rect()) else {
        // (Once a step: the creator may scroll it away again.)
        let ask = ui.ctx().data_mut(|d| {
            let (step, names, scrolled): &mut (String, Vec<&'static str>, BTreeSet<String>) = d.get_temp_mut_or_default(wanted_id());
            names.contains(&name) && scrolled.insert(format!("{step}|{name}"))
        });
        if ask {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
        }
        return;
    };
    let rect = seen;
    let ctx = ui.ctx();
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let marks: &mut HashMap<String, (egui::Rect, u64)> = d.get_temp_mut_or_default(marks_id());
        marks.insert(name.to_string(), (rect, frame));
    });
}

/// The part of `rect` inside `clip`, when enough of it is to point at (at least 12 points
/// each way, or all of it where it is smaller).
fn visible_part(rect: egui::Rect, clip: egui::Rect) -> Option<egui::Rect> {
    let seen = rect.intersect(clip);
    (seen.is_positive() && seen.width() >= rect.width().min(12.0) - 0.5 && seen.height() >= rect.height().min(12.0) - 0.5).then_some(seen)
}

/// Whether a control said where it is in this very frame (a list that is folded away lets
/// what holds it stand in: the group's header for a kind's).
pub fn marked_now(ctx: &egui::Context, name: &str) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<HashMap<String, (egui::Rect, u64)>>(marks_id())).is_some_and(|m| m.get(name).is_some_and(|(_, f)| *f == frame))
}

/// Where a marked control was in this frame or the one before.
fn marked(ctx: &egui::Context, name: &str) -> Option<egui::Rect> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<HashMap<String, (egui::Rect, u64)>>(marks_id())).and_then(|m| m.get(name).copied()).filter(|(_, f)| frame.saturating_sub(*f) <= 1).map(|(r, _)| r)
}

/// What is shown from here on belongs to this (`thing:` = the Inspector of a thing placed
/// on a map; "" = nothing in particular): its controls say where they are under that name
/// ([`mark_here`]), so a tour can point at the *Add an event* of the thing and not of the map.
pub fn set_scope(ctx: &egui::Context, scope: &'static str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("tour scope"), scope));
}

/// [`mark`] under the scope set by [`set_scope`] (`add:event` in the scope `thing:` is
/// `thing:add:event`).
pub fn mark_here(ui: &egui::Ui, name: &str, rect: egui::Rect) {
    let scope: &'static str = ui.ctx().data(|d| d.get_temp(egui::Id::unique("tour scope"))).unwrap_or("");
    mark(ui, &format!("{scope}{name}"), rect);
}

/// What the panel asks the shell for.
pub enum Want {
    /// The manual at this chapter's section.
    Help(&'static str, &'static [&'static str]),
    /// This tab in front (its script name: `map:forest`).
    Show(String),
}

/// The first of a step's controls that is in view: its name and where it is.
fn pointed(ctx: &egui::Context, anchors: &[&'static str]) -> Option<(&'static str, egui::Rect)> {
    anchors.iter().find_map(|a| marked(ctx, a).map(|r| (*a, r)))
}

#[derive(Default)]
pub struct TourPanel {
    pub run: Option<TourRun>,
    /// The tours of this project followed to the end (by id).
    pub done: BTreeSet<String>,
    /// The project the tours are of (its folder), and what the editor's settings hold of them:
    /// another project brings its own; a change is written there.
    project: Option<std::path::PathBuf>,
    kept: Kept,
}

impl TourPanel {
    pub fn start(&mut self, ws: &Workspace, tour: usize) {
        self.sync(ws);
        self.run = Some(TourRun::start(ws, tour));
        self.keep(ws);
    }

    /// The tours of the project open now: those kept in the editor's settings when it is
    /// another project than before (a tour followed goes on after a restart).
    pub fn sync(&mut self, ws: &Workspace) {
        let now = ws.project_open.then(|| ws.project.root.clone());
        if now == self.project {
            return;
        }
        self.project = now;
        self.kept = if ws.project_open { ws.kept_tours() } else { Kept::default() };
        self.run = self.kept.run();
        self.done = self.kept.done.clone();
    }

    /// Looks again at the tour followed (steps done now are ticked for good, one followed to the
    /// end is done) and writes what changed to the editor's settings.
    pub fn update(&mut self, ws: &Workspace) {
        self.sync(ws);
        if let Some(run) = &mut self.run {
            run.update(ws);
            if run.current(ws).is_none() {
                self.done.insert(run.tour().id.to_string());
            }
        }
        self.keep(ws);
    }

    fn keep(&mut self, ws: &Workspace) {
        if !ws.project_open {
            return;
        }
        let kept = Kept { running: self.run.as_ref().map(|r| (r.tour().id.to_string(), r.clone())), done: self.done.clone() };
        // (Compared as written: the step at hand, which isn't, changes often.)
        let written = |k: &Kept| (k.done.clone(), k.running.as_ref().map(|(i, r)| (i.clone(), serde_json::to_string(r).ok())));
        if written(&kept) != written(&self.kept) {
            ws.keep_tours(&kept);
            self.kept = kept;
        }
    }

    /// The game was started from the editor.
    pub fn played(&mut self) {
        if let Some(run) = &mut self.run {
            run.played = true;
        }
    }

    /// The script's line: `-`, or the tour's (`first-map 2/5 [x x . . .] now=…`) with where the
    /// control it points at is (`at=X,Y`), and ` outside` when its step happens in a game the
    /// editor can't see (its own window); ` finished=ID,…` the tours followed to the end.
    pub fn status(&self, ctx: &egui::Context, ws: &Workspace) -> String {
        let finished = if self.done.is_empty() { String::new() } else { format!(" finished={}", self.done.iter().cloned().collect::<Vec<_>>().join(",")) };
        let Some(run) = &self.run else { return format!("-{finished}") };
        let at = run.current(ws).and_then(|k| pointed(ctx, run.tour().steps[k].anchors)).map(|(a, r)| format!(" at={:.0},{:.0} ({a})", r.center().x, r.center().y)).unwrap_or_default();
        // (The step's tab isn't in view: the window leads there first.)
        let wait = run.tab(ws).filter(|t| marked(ctx, &format!("tab:{t}")).is_none()).map(|t| format!(" wait={t}")).unwrap_or_default();
        let outside = if run.current(ws).is_some_and(|k| run.tour().steps[k].check.in_play()) && ws.seen.outside { " outside" } else { "" };
        format!("{}{at}{wait}{outside}{finished}", run.status(ws))
    }

    /// The script's words: `start ID`, `skip` (the step at hand), `did` (*I did it*: the step at
    /// hand was done in the game's own window), `end`.
    pub fn word(&mut self, ws: &Workspace, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        self.sync(ws);
        match arg(0) {
            "" => {}
            "start" => self.start(ws, editor_core::tours::tour_named(arg(1)).ok_or_else(|| format!("tours: {}", TOURS.iter().map(|t| t.id).collect::<Vec<_>>().join(", ")))?),
            "skip" => {
                let run = self.run.as_mut().ok_or("no tour is followed")?;
                if let Some(k) = run.current(ws) {
                    run.skipped.insert(k);
                }
            }
            "did" => self.run.as_mut().ok_or("no tour is followed")?.did_it(ws),
            "end" => self.run = None,
            other => return Err(format!("tour {other}: start, skip, did, end")),
        }
        self.update(ws);
        Ok(())
    }

    /// The tours to choose from (the Overview's *Learn by doing*). Returns the one clicked.
    /// A tour followed to the end says so, and is started again by its button.
    pub fn offer(&mut self, ui: &mut egui::Ui, ws: &Workspace) -> Option<usize> {
        self.sync(ws);
        let mut picked = None;
        for (k, t) in TOURS.iter().enumerate() {
            // (Wrapped: in a narrow window what a tour is about goes on below its button.)
            ui.horizontal_wrapped(|ui| {
                let running = self.run.as_ref().is_some_and(|r| r.tour == k);
                let done = self.done.contains(t.id);
                let hover = if done { "Done. Once more: its steps start again on the project as it is now" } else { "The editor shows each step and points at what to click; nothing is done for you" };
                if ui.add_enabled(!running, egui::Button::new(t.title)).on_hover_text(hover).on_disabled_hover_text("This tour is being followed").clicked() {
                    picked = Some(k);
                }
                if done && !running {
                    ui.strong("Done").on_hover_text("You followed this tour to the end");
                }
                ui.weak(t.about);
            });
        }
        picked
    }

    /// The tour's window and the frame around the control to use. Nothing while no tour is followed.
    pub fn show(&mut self, ctx: &egui::Context, ws: &Workspace) -> Option<Want> {
        self.update(ws);
        let run = self.run.as_mut()?;
        let tour = run.tour();
        // (A map's tab is in view: a map was opened where the creator sees it.)
        if ws.doc.as_ref().is_some_and(|d| marked(ctx, &format!("tab:map:{}", d.map.name)).is_some()) {
            run.map_seen = true;
        }
        let done = run.done(ws);
        let mut did = false;
        let current = run.current(ws);
        // (What the step at hand points at: scrolled into view once when it is out of it.)
        ctx.data_mut(|d| {
            let (step, names, _): &mut (String, Vec<&'static str>, BTreeSet<String>) = d.get_temp_mut_or_default(wanted_id());
            *step = format!("{}:{}", tour.id, current.map_or(-1, |k| k as i64));
            *names = current.map_or_else(Vec::new, |k| tour.steps[k].anchors.to_vec());
        });
        // The tab the step is done in, when it isn't in view.
        let away = run.tab(ws).filter(|t| marked(ctx, &format!("tab:{t}")).is_none());
        let (mut want, mut end, mut skip, mut next) = (None, false, false, None);
        // (It starts at the bottom, left of where a map's Inspector is, and is moved by its title.)
        let corner = ctx.content_rect().right_bottom() - egui::vec2(372.0, 34.0);
        egui::Window::new(format!("Tour: {}", tour.title)).id(egui::Id::unique("tour window")).collapsible(true).resizable(false).pivot(egui::Align2::RIGHT_BOTTOM).default_pos(corner).show(ctx, |ui| {
            ui.set_width(330.0);
            for (k, step) in tour.steps.iter().enumerate() {
                let state = if done[k] { "[x]" } else if run.skipped.contains(&k) { "[-]" } else { "[ ]" };
                if current == Some(k) {
                    ui.horizontal(|ui| {
                        ui.label(state);
                        ui.label(RichText::new(step.title).strong());
                    });
                    ui.label(step.how);
                    // (The game in its own window: the editor can't see what happens there.)
                    if step.check.in_play() && ws.seen.outside {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(ui.visuals().warn_fg_color, "The game runs in its own window: the editor can't see it there. Play it in the Play tab (F6), or say when it is done.");
                            if ui.button("I did it").on_hover_text("Ticks this step").clicked() {
                                did = true;
                            }
                        });
                    }
                    if let Some(tab) = &away {
                        let what = match tab.split_once(':') {
                            Some(("map", name)) => format!("the map {name}"),
                            Some(("def", rest)) => format!("the {}", rest.replacen(':', " ", 1)),
                            _ => tab.clone(),
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(ui.visuals().warn_fg_color, "This is done in another tab.");
                            if ui.button(format!("Show {what}")).clicked() {
                                want = Some(Want::Show(tab.clone()));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("Read about it").on_hover_text("Opens the manual at this (F1 does that anywhere)").clicked() {
                            want = Some(Want::Help(step.help.0, step.help.1));
                        }
                        if ui.small_button("Skip this step").clicked() {
                            skip = true;
                        }
                    });
                    ui.add_space(4.0);
                } else {
                    ui.horizontal(|ui| {
                        ui.label(state);
                        ui.weak(step.title);
                    });
                }
            }
            ui.separator();
            if current.is_none() {
                ui.label(RichText::new("That was it.").strong());
                ui.horizontal_wrapped(|ui| {
                    for (k, t) in TOURS.iter().enumerate().filter(|(k, _)| *k != run.tour) {
                        if ui.button(format!("Next: {}", t.title)).clicked() {
                            next = Some(k);
                        }
                    }
                });
            }
            if ui.small_button(if current.is_none() { "Close" } else { "End the tour" }).clicked() {
                end = true;
            }
        });
        // A frame around the control the step at hand uses (while it is in view).
        if let Some((_, rect)) = current.and_then(|k| pointed(ctx, tour.steps[k].anchors)) {
            let pulse = ((ctx.input(|i| i.time) * 3.0).sin() * 0.5 + 0.5) as f32;
            let color = Color32::from_rgb(255, 210, 90).gamma_multiply(0.55 + 0.45 * pulse);
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("tour pointer")));
            painter.rect_stroke(rect.expand(3.0 + 2.0 * pulse), 5.0, egui::Stroke::new(2.5_f32, color), egui::StrokeKind::Outside);
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        if skip {
            if let Some(k) = current {
                run.skipped.insert(k);
            }
        }
        if did {
            run.did_it(ws);
        }
        if let Some(k) = next {
            self.start(ws, k);
        } else if end {
            self.run = None;
        }
        self.update(ws);
        want
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        panel: TourPanel,
        asked: Vec<String>,
        map_in_view: bool,
    }

    #[test]
    fn a_tour_shows_its_steps_points_at_the_control_and_ticks_what_is_done() {
        let dir = std::env::temp_dir().join(format!("rustpg-tourpanel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        // (A tour is kept in the editor's settings: the test's own.)
        editor_core::files::config_dir_here(Some(dir.join("cfg")));
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.close_map("start");
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                // (A control that says where it is, as the map's tool bar does.)
                let r = ui.button("Terrain");
                mark(ui, "tool:Terrain", r.rect);
                if let Some(picked) = s.panel.offer(ui, &s.ws) {
                    s.panel.start(&s.ws, picked);
                }
                // (And a tab that says it is in view, as the window's tabs do.)
                if s.map_in_view {
                    mark(ui, "tab:map:start", ui.max_rect());
                }
                match s.panel.show(ui.ctx(), &s.ws) {
                    Some(Want::Help(file, _)) => s.asked.push(file.to_string()),
                    Some(Want::Show(tab)) => s.asked.push(tab),
                    None => {}
                }
            },
            State { ws, panel: TourPanel::default(), asked: Vec::new(), map_in_view: true },
        );
        h.run();
        // The three tours are offered; one is begun.
        h.get_by_label("A character who talks");
        h.get_by_label("Your first map").click();
        h.run_steps(3);
        assert!(h.state().panel.run.is_some());
        h.get_by_label("Open a map");
        assert!(h.query_all_by_label_contains("In the Project browser at the left").next().is_some(), "the step at hand says how");
        // Its manual page is a click away.
        h.get_by_label("Read about it").click();
        h.run_steps(3);
        assert_eq!(h.state().asked, ["03-maps.md"]);
        // The map opened: the step is ticked, the next is at hand, and its control is pointed at.
        h.state_mut().ws.open_map("start");
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("Click Terrain in the bar above the map").next().is_some());
        let s = h.state();
        let status = s.panel.status(&h.ctx, &s.ws);
        assert!(status.starts_with("first-map 1/5 [x . . . .] now=Paint some ground at=") && status.ends_with("(tool:Terrain)"), "{status}");
        // The map's tab out of view: the window says so and leads back to it.
        h.state_mut().map_in_view = false;
        h.run_steps(3);
        h.get_by_label("This is done in another tab.");
        assert!(h.state().panel.status(&h.ctx, &h.state().ws).ends_with("wait=map:start"));
        h.get_by_label("Show the map start").click();
        h.run_steps(3);
        assert_eq!(h.state().asked.last().map(String::as_str), Some("map:start"));
        h.state_mut().map_in_view = true;
        h.run_steps(3);
        assert!(h.query_all_by_label("This is done in another tab.").next().is_none());
        // Skipped steps are marked, the tour goes on; ended, the window is gone.
        h.get_by_label("Skip this step").click();
        h.run_steps(3);
        assert!(h.state().panel.status(&h.ctx, &h.state().ws).contains("[x - . . .] now=Put something on the map"));
        h.get_by_label("End the tour").click();
        h.run_steps(3);
        assert!(h.state().panel.run.is_none() && h.query_all_by_label("End the tour").next().is_none());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }

    struct Two {
        ws: Workspace,
        panel: TourPanel,
    }

    fn harness(ws: Workspace) -> Harness<'static, Two> {
        Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut Two| {
                if let Some(picked) = s.panel.offer(ui, &s.ws) {
                    s.panel.start(&s.ws, picked);
                }
                s.panel.show(ui.ctx(), &s.ws);
            },
            Two { ws, panel: TourPanel::default() },
        )
    }

    #[test]
    fn a_step_played_in_the_games_own_window_is_ticked_by_hand_and_tours_are_kept_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("rustpg-tourpanel-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        editor_core::files::config_dir_here(Some(dir.join("cfg")));
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let mut h = harness(ws);
        h.run();
        h.get_by_label("A character who talks").click();
        h.run_steps(3);
        // The steps before talking are skipped; the game was started in its own window.
        {
            let s = h.state_mut();
            let run = s.panel.run.as_mut().unwrap();
            run.skipped.extend(0..4);
            s.ws.seen.started_outside();
        }
        h.run_steps(3);
        let status = h.state().panel.status(&h.ctx, &h.state().ws);
        assert!(status.starts_with("talking-character 0/5 [- - - - .] now=Talk to them") && status.contains(" outside"), "{status}");
        assert!(h.query_all_by_label_contains("The game runs in its own window").next().is_some(), "the step says the editor can't see it");
        h.get_by_label("I did it").click();
        h.run_steps(3);
        let status = h.state().panel.status(&h.ctx, &h.state().ws);
        assert!(status.starts_with("talking-character 1/5 [- - - - x] now=through") && status.ends_with("finished=talking-character"), "{status}");
        h.get_by_label("That was it.");
        // Another tour begun, then the editor starts again: it goes on where it was, and the one
        // done shows as done on the Overview (started again from there).
        h.get_by_label("Next: A quest").click();
        h.run_steps(3);
        assert_eq!(h.state().panel.run.as_ref().map(|r| r.tour().id), Some("a-quest"));
        drop(h);
        let ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        let mut h = harness(ws);
        h.run_steps(3);
        assert_eq!(h.state().panel.run.as_ref().map(|r| r.tour().id), Some("a-quest"), "the tour followed is kept");
        h.get_by_label("Tour: A quest");
        h.get_by_label("Done");
        h.get_by_label("A character who talks").click();
        h.run_steps(3);
        assert!(h.state().panel.status(&h.ctx, &h.state().ws).starts_with("talking-character 0/5 [. . . . .]"), "started again");
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
