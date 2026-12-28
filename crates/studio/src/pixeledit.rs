//! The pixel editor, in a texture's tab: the frame picked above painted pixel by pixel
//! (pencil, eraser, fill, line, rectangle, colour picker; two colours on the two buttons), the
//! frame or a rectangle selected in it copied, cut, pasted, mirrored and moved, with its own
//! undo and *Save picture*.
//!
//! What painting does is `editor_core::pixels`; here are the canvas and its buttons.

use eframe::egui::{self, pos2, vec2, Color32, Sense, Stroke};
use editor_core::pixels::{line_points, rect_points, PixelDoc, PxTool};
use editor_core::Workspace;

/// Colours to start from when the picture has none yet.
const PALETTE: [u32; 16] = [0x000000, 0x3a3a48, 0x8f8f9a, 0xffffff, 0x6b4423, 0xb07e4a, 0xf2c49b, 0xb71c1c, 0xe53935, 0xe8c05a, 0x2e7d32, 0x7cc56f, 0x1f7a63, 0x3a72c8, 0x8ec9ef, 0x7b4fa0];

fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn hex(c: [u8; 4]) -> String {
    if c[3] == 255 {
        format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    } else {
        format!("{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
    }
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let s = s.trim_start_matches('#');
    let byte = |k: usize| u8::from_str_radix(s.get(k * 2..k * 2 + 2)?, 16).ok();
    match s.len() {
        6 => Some([byte(0)?, byte(1)?, byte(2)?, 255]),
        8 => Some([byte(0)?, byte(1)?, byte(2)?, byte(3)?]),
        _ => None,
    }
}

/// A stroke under way: the button (0 the first colour, 1 the second), where it began and
/// where the pointer was last.
type Stroke3 = (usize, (i32, i32), (i32, i32));

pub struct PixelEdit {
    /// The picture is a ground material's texture (else a texture's): painted across
    /// its edges, shown with copies of itself around it.
    pub material: bool,
    /// The picture is this file of the project, whole (a definition's icon: [`PixelEdit::of_file`]),
    /// not a sheet's or a material's.
    pub file: Option<String>,
    /// The canvas is shown.
    pub open: bool,
    pub doc: Option<PixelDoc>,
    error: Option<String>,
    pub tool: PxTool,
    /// The first colour (left button) and the second (right button).
    pub colors: [[u8; 4]; 2],
    stroke: Option<Stroke3>,
    /// The select tool's drag moves the selection's pixels (it began inside the selection),
    /// else it marks a new rectangle.
    moving: bool,
    /// The frame as egui shows it: for which version of the picture and which frame.
    tex: Option<(egui::TextureHandle, u64, u32)>,
    /// The picture's colours, for which version.
    used: Option<(u64, Vec<[u8; 4]>)>,
    /// Where the canvas is in the window, and how many points a pixel is (for scripts).
    place: Option<(egui::Rect, f32)>,
    /// How many points a pixel is shown as; `None`: as many as fit.
    pub zoom: Option<f32>,
    /// The frame the sheet's picker had last: the editor follows it when it changes (a frame
    /// added here is painted in while the picker doesn't know it yet).
    followed: Option<u32>,
    /// What adding a frame said last.
    said: String,
    /// The wheel zoomed at the pointer: where the canvas scrolls to in the next frame, so the
    /// pixel under the pointer stays there.
    scroll_to: Option<egui::Vec2>,
    /// A material's texture is also shown on a patch of ground, repeated as the ground repeats
    /// it; its texture (repeating), for which version and frame.
    pub ground: bool,
    ground_tex: Option<(egui::TextureHandle, u64, u32)>,
}

impl Default for PixelEdit {
    fn default() -> PixelEdit {
        PixelEdit { material: false, file: None, open: false, doc: None, error: None, tool: PxTool::Pencil, colors: [[0, 0, 0, 255], [255, 255, 255, 255]], stroke: None, moving: false, tex: None, used: None, place: None, zoom: None, followed: None, said: String::new(), scroll_to: None, ground: true, ground_tex: None }
    }
}

fn hovered_id() -> egui::Id {
    egui::Id::unique("pixel canvas under the pointer")
}

/// Another tool than the select tool sets down the pixels floating on the frame.
fn pick_tool(tool: &mut PxTool, doc: Option<&mut PixelDoc>, t: PxTool) {
    if t != PxTool::Select {
        if let Some(d) = doc {
            d.set_down();
        }
    }
    *tool = t;
}

/// The pointer is over something with an undo of its own (a pixel canvas, the clip edited in the 3D view).
pub fn take_undo(ctx: &egui::Context) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(hovered_id(), now));
}

/// Whether Undo (Some(false)) or Redo (Some(true)) was pressed: Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z.
pub fn undo_keys(ui: &egui::Ui) -> Option<bool> {
    ui.input(|i| {
        let (z, y, shift) = (i.key_pressed(egui::Key::Z), i.key_pressed(egui::Key::Y), i.modifiers.shift);
        (i.modifiers.command && (z || y)).then_some(y || shift)
    })
}

/// Whether the pointer was over a pixel canvas (or another place of [`take_undo`]) in the last frame: Ctrl+Z and
/// Ctrl+Y are the picture's then, not the project's.
pub fn has_pointer(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(hovered_id())).is_some_and(|f| now.saturating_sub(f) <= 1)
}

impl PixelEdit {
    /// The pixel editor of a ground material's texture.
    pub fn of_material() -> PixelEdit {
        PixelEdit { material: true, ..Default::default() }
    }

    /// The pixel editor of picture `rel` of the project, whole (a definition's icon; the file is
    /// there: a missing one is made first, blank, `Workspace::icon_to_draw`). Open at once.
    pub fn of_file(rel: &str) -> PixelEdit {
        PixelEdit { file: Some(rel.to_string()), open: true, ..Default::default() }
    }

    pub fn dirty(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| d.is_dirty())
    }

    /// Reads the sheet's picture or the material's texture (again when it names another).
    fn load(&mut self, ws: &Workspace, id: &str) {
        // The file, and how it is cut: a sheet by its frame's size, a material's texture into
        // its animation's frames side by side.
        let (rel, frame, frames) = if let Some(rel) = &self.file {
            (rel.clone(), (u32::MAX, u32::MAX), 0)
        } else if self.material {
            let Some(def) = ws.project.db.material(id) else { return };
            if def.texture.is_empty() {
                (self.doc, self.error) = (None, Some("This material has no texture yet: name one under Texture below.".into()));
                return;
            }
            (def.texture.clone(), (u32::MAX, u32::MAX), def.frames.max(1) as u32)
        } else {
            let Some(def) = ws.project.db.textures.iter().find(|s| s.id == id) else { return };
            (def.image.clone(), (def.frame_w, def.frame_h), 0)
        };
        if !self.doc.as_ref().is_some_and(|d| d.rel == rel) {
            match PixelDoc::open(&ws.project.root, &rel, frame) {
                Ok(d) => (self.doc, self.error, self.tex, self.used) = (Some(d), None, None, None),
                Err(e) => (self.doc, self.error) = (None, Some(e)),
            }
        }
        if let Some(d) = &mut self.doc {
            d.seamless = self.material;
            d.set_frame(if self.material { (d.img.w / frames, d.img.h) } else { frame });
        }
    }

    /// Writes the picture and shows it everywhere at once.
    pub fn save(&mut self, ws: &mut Workspace, id: &str) -> Result<(), String> {
        let Some(doc) = &mut self.doc else { return Ok(()) };
        if !doc.is_dirty() {
            return Ok(());
        }
        doc.save(&ws.project.root)?;
        if self.file.is_some() {
            ws.icons_written();
        } else if ws.gpu != editor_core::Gpu::No {
            if self.material {
                if let Some(def) = ws.project.db.material(id).cloned() {
                    ws.assets.load_material(&ws.project, &def);
                }
            } else if let Some(def) = ws.project.db.textures.iter().find(|s| s.id == id).cloned() {
                ws.assets.load_sheet(&ws.project, &def);
            }
        }
        ws.stale = true;
        ws.set_status(format!("Saved {}", doc.rel));
        Ok(())
    }

    /// The script's line: `ID closed` or `ID frame=K WxH tool= colors=a/b saved|changed used=N [sel=X,Y+WxH [floating]] [canvas@X,Y zoom=Z]`.
    pub fn status(&self, id: &str) -> String {
        let Some(d) = self.doc.as_ref().filter(|_| self.open) else { return format!("{id} closed{}", self.error.as_ref().map(|e| format!(": {e}")).unwrap_or_default()) };
        let place = self.place.map(|(r, k)| format!(" canvas@{:.0},{:.0} zoom={k}", r.min.x, r.min.y)).unwrap_or_default();
        let sel = d.selection().map(|(x, y, w, h)| format!(" sel={x},{y}+{w}x{h}{}", if d.floating() { " floating" } else { "" })).unwrap_or_default();
        let ground = if self.material { format!(" ground={}", if self.ground { "on" } else { "off" }) } else { String::new() };
        format!("{id} frame={} {}x{} tool={} colors={}/{} {} used={}{sel}{place}{ground}", d.cur, d.frame.0, d.frame.1, self.tool.label().to_lowercase().replace(' ', "_"), hex(self.colors[0]), hex(self.colors[1]), if d.is_dirty() { "changed" } else { "saved" }, d.colors(64).len())
    }

    /// The script's words: `open`, `close`, `frame K`, `tool NAME`, `color RRGGBB[AA] [2]`, `zoom N|fit`,
    /// `dot X Y [2]`, `line|rect X1 Y1 X2 Y2 [2]`, `fill X Y [2]`, `select X1 Y1 X2 Y2|-`, `undo`,
    /// `redo`, `copy`, `cut`, `paste`, `flip`, `clear`, `nudge DX DY`, `replace FROM TO [all]`, `save`.
    pub fn word(&mut self, ws: &mut Workspace, id: &str, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let num = |i: usize| arg(i).parse::<i32>().map_err(|_| format!("pixels {}: a whole number is missing", arg(0)));
        match arg(0) {
            "" => return Ok(()),
            "open" => {
                self.open = true;
                self.load(ws, id);
                return self.error.clone().map_or(Ok(()), Err);
            }
            "close" => {
                self.open = false;
                return Ok(());
            }
            "save" => return self.save(ws, id),
            "tool" => {
                let t = PxTool::named(arg(1)).ok_or("tool pencil|eraser|fill|line|rectangle|pick|select")?;
                pick_tool(&mut self.tool, self.doc.as_mut(), t);
                return Ok(());
            }
            "color" => {
                self.colors[(arg(2) == "2") as usize] = parse_hex(arg(1)).ok_or("color RRGGBB[AA] [2]")?;
                return Ok(());
            }
"ground" => self.ground = arg(1) != "off",
            "zoom" => {
                self.zoom = arg(1).parse::<f32>().ok().map(|k| k.clamp(1.0, 32.0));
                return Ok(());
            }
            _ => {}
        }
        let colors = self.colors;
        let Some(d) = self.doc.as_mut().filter(|_| self.open) else { return Err("the pixel editor isn't open: pixels open".into()) };
        match arg(0) {
            "frame" => {
                d.cur = (num(1)?.max(0) as u32).min(d.count() - 1);
                d.settle();
            }
            "addframe" | "dupframe" => println!("[pixels] {}", d.add_frame(arg(0) == "dupframe")?),
            "dot" => d.dot(self.tool, (num(1)?, num(2)?), colors[(arg(3) == "2") as usize]),
            "line" | "rect" => d.shape(if arg(0) == "line" { PxTool::Line } else { PxTool::Rect }, (num(1)?, num(2)?), (num(3)?, num(4)?), colors[(arg(5) == "2") as usize]),
            "fill" => d.shape(PxTool::Fill, (num(1)?, num(2)?), (0, 0), colors[(arg(3) == "2") as usize]),
            "undo" => {
                d.undo();
            }
            "redo" => {
                d.redo();
            }
            "select" if arg(1) == "-" => d.deselect(),
            "select" => {
                if !d.select((num(1)?, num(2)?), (num(3)?, num(4)?)) {
                    return Err("pixels select: that rectangle is outside the frame".into());
                }
            }
            "copy" => d.copy(),
            "cut" => d.cut(),
            "paste" => {
                if !d.paste() {
                    return Err("nothing was copied".into());
                }
                // (What floats is moved with the select tool; another tool would set it down.)
                if d.floating() {
                    self.tool = PxTool::Select;
                }
            }
            "flip" => d.flip(),
            "clear" => d.clear(),
            "nudge" => d.nudge((num(1)?, num(2)?)),
            "replace" => {
                let (from, to) = (parse_hex(arg(1)).ok_or("replace FROM TO [all]")?, parse_hex(arg(2)).ok_or("replace FROM TO [all]")?);
                println!("[pixels] {} pixels", d.replace(from, to, arg(3) == "all"));
            }
            other => return Err(format!("pixels {other}: open, close, frame, addframe, dupframe, tool, color, dot, line, rect, fill, select, undo, redo, copy, cut, paste, flip, clear, nudge, replace, save")),
        }
        Ok(())
    }

    /// The section under a sheet's picture (`frame`: the frame picked above), or at the top
    /// of a ground material's tab.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str, frame: Option<u32>) {
        ui.horizontal(|ui| {
            let about = if self.file.is_some() { "Paint the picture pixel by pixel" } else if self.material { "Paint the texture pixel by pixel, across its edges: what leaves on one side comes in on the other" } else { "Paint the frame picked above, pixel by pixel" };
            if ui.toggle_value(&mut self.open, "Paint").on_hover_text(about).clicked() && self.open {
                self.load(ws, id);
            }
            if !self.open {
                if self.dirty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "the picture has changes that aren't saved");
                } else {
                    ui.weak(if self.file.is_some() {
                        "The picture, pixel by pixel."
                    } else if self.material {
                        "The texture, pixel by pixel, with its neighbours around it: seams are painted away."
                    } else {
                        "The frame picked above, pixel by pixel."
                    });
                }
            }
            // A material's animation: which of its frames is painted.
            if let Some(doc) = self.doc.as_mut().filter(|d| self.open && self.material && d.count() > 1) {
                ui.separator();
                ui.label("Frame");
                for f in 0..doc.count() {
                    if ui.selectable_label(doc.cur == f, (f + 1).to_string()).on_hover_text("This frame of its animation").clicked() {
                        doc.cur = f;
                    }
                }
            }
        });
        if !self.open {
            return;
        }
        self.load(ws, id);
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
            return;
        }
        let mut save = false;
        {
            let Some(doc) = self.doc.as_mut() else { return };
            if let Some(f) = frame.filter(|f| self.followed != Some(*f)) {
                doc.cur = f.min(doc.count() - 1);
                self.followed = Some(f);
            }
            // (Pixels floating on another frame than the one painted in now are set down there.)
            doc.settle();
            // The tools and the two colours.
            ui.horizontal_wrapped(|ui| {
                for (tool, name, key, help) in PxTool::ALL {
                    if ui.selectable_label(self.tool == tool, name).on_hover_text(format!("{help} ({key})")).clicked() {
                        pick_tool(&mut self.tool, Some(&mut *doc), tool);
                    }
                }
                ui.separator();
                for (k, name) in ["First colour (left button)", "Second colour (right button)"].into_iter().enumerate() {
                    let mut c = self.colors[k];
                    let r = ui.color_edit_button_srgba_unmultiplied(&mut c).on_hover_text(name);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColorWell, true, name));
                    self.colors[k] = c;
                }
                if ui.small_button("Swap").on_hover_text("The two colours change places (X)").clicked() {
                    self.colors.swap(0, 1);
                }
            });
            // The picture's own colours, then a few to start from: left click the first, right the second.
            if !self.used.as_ref().is_some_and(|(v, _)| *v == doc.version) {
                self.used = Some((doc.version, doc.colors(24)));
            }
            let used = self.used.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                let start: Vec<[u8; 4]> = PALETTE.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).filter(|c| !used.contains(c)).collect();
                for (k, c) in used.iter().chain(start.iter()).enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Colour #{}", hex(*c))));
                    ui.painter().rect_filled(r, 2.0, c32(*c));
                    // (An edge in the theme's colour: a white swatch on the light theme's panel
                    // showed nothing; the chosen one in the text's colour, light or dark.)
                    if self.colors[0] == *c {
                        ui.painter().rect_stroke(r, 2.0, Stroke::new(2.0_f32, ui.visuals().strong_text_color()), egui::StrokeKind::Inside);
                    } else {
                        ui.painter().rect_stroke(r, 2.0, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
                    }
                    if resp.clicked() {
                        self.colors[0] = *c;
                    }
                    if resp.secondary_clicked() {
                        self.colors[1] = *c;
                    }
                    resp.on_hover_text(format!("#{}{}", hex(*c), if k < used.len() { " (a colour of the picture)" } else { "" }));
                }
            });
            // The frame as a whole (or the selection), undo, save.
            let what = if doc.selection().is_some() { "the selection" } else { "the frame" };
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy").on_hover_text(format!("Copies {what} (Ctrl+C over the picture)")).clicked() {
                    doc.copy();
                }
                if ui.button("Cut").on_hover_text(format!("Copies {what} and empties it (Ctrl+X over the picture)")).clicked() {
                    doc.cut();
                }
                let paste = "A whole frame copied replaces this one; anything else is put down at the selection's top left corner (the frame's without one), to be dragged where it goes with the select tool (Ctrl+V over the picture)";
                if ui.add_enabled(doc.clip.is_some(), egui::Button::new("Paste")).on_hover_text(paste).clicked() && doc.paste() && doc.floating() {
                    self.tool = PxTool::Select;
                }
                if ui.button("Mirror").on_hover_text(format!("Mirrors {what} left to right: a figure facing the other way")).clicked() {
                    doc.flip();
                }
                if ui.button("Clear").on_hover_text(format!("Empties {what} (Delete over the picture, with a selection)")).clicked() {
                    doc.clear();
                }
                // (A ground's texture has the frames its material says.)
                if !self.material && self.file.is_none() {
                    ui.separator();
                    for (label, copy, tip) in [("+ Frame", false, "An empty frame after the last (a sheet of several rows gets a row more), painted in next"), ("Duplicate", true, "A copy of this frame after the last, painted in next: the next step of an animation")] {
                        if ui.button(label).on_hover_text(tip).clicked() {
                            self.said = doc.add_frame(copy).unwrap_or_else(|e| format!("No frame added: {e}"));
                        }
                    }
                }
                for (label, d, tip) in [("Left", (-1, 0), "left"), ("Up", (0, -1), "up"), ("Down", (0, 1), "down"), ("Right", (1, 0), "right")] {
                    if ui.small_button(label).on_hover_text(format!("Moves what is painted in {what} a pixel {tip} (Shift and an arrow key over the picture)")).clicked() {
                        doc.nudge(d);
                    }
                }
                ui.separator();
                if ui.add_enabled(doc.can_undo(), egui::Button::new("Undo")).on_hover_text("The picture's last change (Ctrl+Z over the picture)").clicked() {
                    doc.undo();
                }
                if ui.add_enabled(doc.can_redo(), egui::Button::new("Redo")).clicked() {
                    doc.redo();
                }
                if ui.add_enabled(doc.is_dirty(), egui::Button::new("Save picture")).on_hover_text(format!("Writes {} (Save all does too)", doc.rel)).clicked() {
                    save = true;
                }
                if doc.is_dirty() {
                    ui.colored_label(ui.visuals().warn_fg_color, "changed");
                }
            });
            if !self.said.is_empty() {
                ui.weak(format!("{} (the sheet above shows it once the picture is saved)", self.said));
            }
        }
        // How large it is shown: as fits, or closer (the picture scrolls then).
        ui.horizontal(|ui| {
            let k = self.place.map_or(1.0, |p| p.1);
            if ui.small_button("-").on_hover_text("Further away").clicked() {
                self.zoom = Some((k - 1.0).max(1.0));
            }
            ui.label(format!("{:.0}00 %", k));
            if ui.small_button("+").on_hover_text("Closer").clicked() {
                self.zoom = Some((k + 1.0).min(32.0));
            }
            if ui.add_enabled(self.zoom.is_some(), egui::Button::new("Fit").small()).on_hover_text("As large as fits").clicked() {
                self.zoom = None;
            }
        });
        let zoom = self.zoom;
        // (A ground's texture has its patch of ground beside it.)
        let beside = if self.material && self.ground { 340.0 } else { 0.0 };
        let room = vec2((ui.available_width() - beside).clamp(200.0, 900.0), 560.0);
        let mut area = egui::ScrollArea::both().id_salt(("pixel canvas", id)).max_height(room.y + 16.0).max_width(room.x).auto_shrink([true, true]);
        if let Some(to) = self.scroll_to.take() {
            area = area.scroll_offset(to);
        }
        ui.horizontal_top(|ui| {
            area.show(ui, |ui| self.canvas(ui, room, zoom));
            if self.material {
                ui.vertical(|ui| self.ground_patch(ui));
            }
        });
        if save {
            if let Err(e) = self.save(ws, id) {
                ws.set_status(e);
            }
        }
    }

    /// A material's texture on a patch of ground, seen as the game's view sees ground (a
    /// diamond of four tiles a side), repeated as the ground repeats it: one pixel of the
    /// texture to a pixel of the world. It follows each stroke.
    fn ground_patch(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_ref().filter(|_| self.open) else { return };
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.ground, "On the ground").on_hover_text("The texture on a patch of ground, as the game's view shows ground: four tiles a side, repeated as the ground repeats it");
        });
        if !self.ground {
            return;
        }
        if !self.ground_tex.as_ref().is_some_and(|(_, v, f)| (*v, *f) == (doc.version, doc.cur)) {
            let px = doc.view();
            let image = egui::ColorImage::from_rgba_unmultiplied([px.w as usize, px.h as usize], &px.px);
            match &mut self.ground_tex {
                Some((t, v, f)) => {
                    t.set(image, egui::TextureOptions::NEAREST_REPEAT);
                    (*v, *f) = (doc.version, doc.cur);
                }
                None => self.ground_tex = Some((ui.ctx().load_texture(format!("pixels-ground:{}", doc.rel), image, egui::TextureOptions::NEAREST_REPEAT), doc.version, doc.cur)),
            }
        }
        let Some((t, ..)) = &self.ground_tex else { return };
        // Four tiles a side, the game's diamond (x - y, (x + y) / 2), as large as fits.
        let side = 4.0 * rustpg_engine::project::TILE_SIZE as f32;
        let (rect, resp) = ui.allocate_exact_size(vec2(320.0, 170.0), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The texture on the ground"));
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(32, 34, 40));
        let k = ((rect.width() - 16.0) / (2.0 * side)).min((rect.height() - 16.0) / side);
        let at = |x: f32, y: f32| rect.center() + vec2((x - y) - 0.0, (x + y) / 2.0 - side / 2.0) * k;
        let (fw, fh) = (doc.frame.0.max(1) as f32, doc.frame.1.max(1) as f32);
        let mut mesh = egui::Mesh::with_texture(t.id());
        for (x, y) in [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)] {
            mesh.vertices.push(egui::epaint::Vertex { pos: at(x, y), uv: pos2(x / fw, y / fh), color: Color32::WHITE });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(egui::Shape::mesh(mesh));
        painter.text(rect.left_bottom() + vec2(6.0, -4.0), egui::Align2::LEFT_BOTTOM, "On the ground", egui::FontId::proportional(11.0), Color32::from_gray(160));
    }

    fn canvas(&mut self, ui: &mut egui::Ui, room: egui::Vec2, zoom: Option<f32>) {
        let Some(doc) = self.doc.as_mut() else { return };
        let (fw, fh) = (doc.frame.0 as f32, doc.frame.1 as f32);
        // A whole number of points a pixel, as large as fits.
        // (A seamless texture is shown with part of itself again on every side: half of a small
        // one, a quarter of a large one, which needs the room for itself.)
        let around = match (doc.seamless, fw.max(fh) > 64.0) {
            (false, _) => 0.0,
            (true, false) => 0.5,
            (true, true) => 0.25,
        };
        let fit = (room.x / (fw * (1.0 + 2.0 * around))).min(room.y / (fh * (1.0 + 2.0 * around))).floor().clamp(1.0, 32.0);
        let k = zoom.unwrap_or(fit).clamp(1.0, 32.0);
        let (outer, resp) = ui.allocate_exact_size(vec2(fw, fh) * k * (1.0 + 2.0 * around), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "The frame to paint"));
        // The wheel over the picture zooms, keeping the pixel under the pointer where it is
        // (Shift and the wheel: the picture scrolls).
        if resp.hovered() && !ui.input(|i| i.modifiers.shift) {
            let wheel: f32 = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::MouseWheel { delta, .. } = e { Some(delta.y) } else { None }).sum());
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            let to = (k + wheel.signum()).clamp(1.0, 32.0);
            if wheel != 0.0 && to != k {
                if let Some(p) = resp.hover_pos() {
                    let (inside, seen) = (p - outer.min, p - ui.clip_rect().min);
                    self.scroll_to = Some((inside * (to / k) - seen).max(egui::Vec2::ZERO));
                }
                self.zoom = Some(to);
            }
        }
        // The frame itself, in the middle of what is shown.
        let rect = egui::Rect::from_min_size(outer.min + vec2((fw * around).floor(), (fh * around).floor()) * k, vec2(fw, fh) * k);
        self.place = Some((rect, k));
        let painter = ui.painter_at(outer);
        // See-through shows as a chequered ground.
        painter.rect_filled(outer, 0.0, Color32::from_rgb(70, 72, 80));
        let step = (k * 4.0).max(8.0);
        let (nx, ny) = ((outer.width() / step).ceil() as i32, (outer.height() / step).ceil() as i32);
        for y in 0..ny {
            for x in (y % 2..nx).step_by(2) {
                painter.rect_filled(egui::Rect::from_min_size(outer.min + vec2(x as f32 * step, y as f32 * step), vec2(step, step)).intersect(outer), 0.0, Color32::from_rgb(92, 94, 104));
            }
        }
        // The frame's picture.
        if !self.tex.as_ref().is_some_and(|(_, v, f)| (*v, *f) == (doc.version, doc.cur)) {
            let px = doc.view();
            let image = egui::ColorImage::from_rgba_unmultiplied([px.w as usize, px.h as usize], &px.px);
            match &mut self.tex {
                Some((t, v, f)) => {
                    t.set(image, egui::TextureOptions::NEAREST);
                    (*v, *f) = (doc.version, doc.cur);
                }
                None => self.tex = Some((ui.ctx().load_texture(format!("pixels:{}", doc.rel), image, egui::TextureOptions::NEAREST), doc.version, doc.cur)),
            }
        }
        if let Some((t, ..)) = &self.tex {
            let whole = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if doc.seamless {
                // Its copies around it, a little darker: where they meet it are its seams.
                for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|d| *d != (0, 0)) {
                    painter.image(t.id(), rect.translate(vec2(dx as f32 * rect.width(), dy as f32 * rect.height())), whole, Color32::from_gray(150));
                }
            }
            painter.image(t.id(), rect, whole, Color32::WHITE);
        }
        if doc.seamless {
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)), egui::StrokeKind::Outside);
        }
        if k >= 8.0 {
            let line = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 40));
            for x in 1..doc.frame.0 {
                painter.line_segment([rect.min + vec2(x as f32 * k, 0.0), rect.min + vec2(x as f32 * k, rect.height())], line);
            }
            for y in 1..doc.frame.1 {
                painter.line_segment([rect.min + vec2(0.0, y as f32 * k), rect.min + vec2(rect.width(), y as f32 * k)], line);
            }
        }
        let cell = |p: (i32, i32)| egui::Rect::from_min_size(rect.min + vec2(p.0 as f32 * k, p.1 as f32 * k), vec2(k, k));
        // The pointer: which pixel, which buttons.
        let (pos, down, pressed) = ui.input(|i| (i.pointer.latest_pos(), [i.pointer.primary_down(), i.pointer.secondary_down()], [i.pointer.primary_pressed(), i.pointer.secondary_pressed()]));
        let at = pos.map(|p| (((p.x - rect.min.x) / k).floor() as i32, ((p.y - rect.min.y) / k).floor() as i32));
        let over = resp.hovered() || resp.is_pointer_button_down_on();
        if over {
            take_undo(ui.ctx());
            // Keys while the pointer is over the picture: the tools, the colours swapped, undo.
            if !ui.ctx().text_edit_focused() {
                let keys = undo_keys(ui);
                let (swap, tool) = ui.input(|i| {
                    let c = i.modifiers.command;
                    let tool = PxTool::ALL.iter().find(|t| !c && egui::Key::from_name(t.2).is_some_and(|key| i.key_pressed(key))).map(|t| t.0);
                    (!c && i.key_pressed(egui::Key::X), tool)
                });
                match keys {
                    Some(false) => _ = doc.undo(),
                    Some(true) => _ = doc.redo(),
                    None => {}
                }
                if swap {
                    self.colors.swap(0, 1);
                }
                if let Some(t) = tool {
                    pick_tool(&mut self.tool, Some(&mut *doc), t);
                }
                // Ctrl+C, X and V (the window turns them into events of their own; a test's keys
                // stay keys), Delete and Escape for the selection, Shift and an arrow key moves.
                let (clip, delete, escape, arrow) = ui.input(|i| {
                    let c = i.modifiers.command;
                    let clip = i.events.iter().find_map(|e| match e {
                        egui::Event::Copy => Some("copy"),
                        egui::Event::Cut => Some("cut"),
                        egui::Event::Paste(_) => Some("paste"),
                        _ => None,
                    });
                    let clip = clip.or_else(|| [(egui::Key::C, "copy"), (egui::Key::X, "cut"), (egui::Key::V, "paste")].into_iter().find(|(k, _)| c && i.key_pressed(*k)).map(|(_, w)| w));
                    let arrow = [(egui::Key::ArrowLeft, (-1, 0)), (egui::Key::ArrowRight, (1, 0)), (egui::Key::ArrowUp, (0, -1)), (egui::Key::ArrowDown, (0, 1))].into_iter().find(|(k, _)| i.modifiers.shift && !c && i.key_pressed(*k)).map(|(_, d)| d);
                    (clip, !c && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)), i.key_pressed(egui::Key::Escape), arrow)
                });
                match clip {
                    Some("copy" | "cut") => {
                        if clip == Some("cut") {
                            doc.cut();
                        } else {
                            doc.copy();
                        }
                        // (Something on the system's clipboard, so that Ctrl+V arrives here afterwards.)
                        ui.ctx().copy_text(format!("pixels of {}", doc.rel));
                    }
                    Some(_) if doc.paste() && doc.floating() => self.tool = PxTool::Select,
                    _ => {}
                }
                if doc.selection().is_some() {
                    if delete {
                        doc.clear();
                    }
                    if escape {
                        doc.deselect();
                    }
                }
                if let Some(d) = arrow {
                    doc.nudge(d);
                }
            }
        }
        // A stroke begins on the picture, goes on wherever the pointer is, ends when the button is let go.
        if self.stroke.is_none() && resp.hovered() {
            if let (Some(p), Some(button)) = (at, (0..2).find(|b| pressed[*b])) {
                match self.tool {
                    PxTool::Picker => self.colors[button] = doc.get(p),
                    PxTool::Fill => doc.shape(PxTool::Fill, p, p, self.colors[button]),
                    PxTool::Pencil | PxTool::Eraser => {
                        doc.snapshot();
                        doc.drag(self.tool, p, p, self.colors[button]);
                        doc.version += 1;
                        self.stroke = Some((button, p, p));
                    }
                    PxTool::Line | PxTool::Rect => self.stroke = Some((button, p, p)),
                    // Pressed inside the selection, the drag moves its pixels; elsewhere it marks a new one.
                    PxTool::Select => {
                        self.moving = doc.selection().is_some() && doc.inside(p) && doc.in_selection(p);
                        if !self.moving {
                            doc.select(p, p);
                        }
                        self.stroke = Some((button, p, p));
                    }
                }
            }
        } else if let Some((button, from, last)) = self.stroke {
            let now = at.unwrap_or(last);
            if down[button] {
                if matches!(self.tool, PxTool::Pencil | PxTool::Eraser) && now != last {
                    doc.drag(self.tool, last, now, self.colors[button]);
                    doc.version += 1;
                }
                if self.tool == PxTool::Select && now != last {
                    if self.moving {
                        doc.nudge((now.0 - last.0, now.1 - last.1));
                    } else {
                        doc.select(from, now);
                    }
                }
                self.stroke = Some((button, from, now));
            } else {
                match self.tool {
                    PxTool::Line | PxTool::Rect => doc.shape(self.tool, from, now, self.colors[button]),
                    // A click without a drag drops the selection (what floats is set down).
                    PxTool::Select => {
                        if from == now {
                            doc.deselect();
                        }
                    }
                    _ => doc.changed(),
                }
                self.stroke = None;
            }
        }
        // A line or rectangle being dragged, shown before it is drawn.
        if let Some((button, from, now)) = self.stroke.filter(|_| matches!(self.tool, PxTool::Line | PxTool::Rect)) {
            let points = if self.tool == PxTool::Line { line_points(from, now) } else { rect_points(from, now) };
            for p in points.into_iter().filter_map(|p| doc.wrapped(p)) {
                painter.rect_filled(cell(p), 0.0, c32(self.colors[button]));
            }
        }
        // The selection: a dashed frame, in the warning colour while its pixels float.
        if let Some((x, y, w, h)) = doc.selection() {
            let r = egui::Rect::from_min_size(rect.min + vec2(x as f32 * k, y as f32 * k), vec2(w as f32 * k, h as f32 * k));
            let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Middle);
            let ink = if doc.floating() { ui.visuals().warn_fg_color } else { Color32::WHITE };
            painter.extend(egui::Shape::dashed_line(&ring, Stroke::new(1.0_f32, ink), 4.0, 3.0));
        }
        // (Over a copy beside a seamless texture: the pixel it stands for, marked where the pointer is.)
        if let Some((shown, p)) = at.filter(|_| over).and_then(|shown| doc.wrapped(shown).map(|p| (shown, p))) {
            painter.rect_stroke(cell(shown), 0.0, Stroke::new(1.0_f32, Color32::WHITE), egui::StrokeKind::Outside);
            let c = doc.get(p);
            ui.weak(format!("Frame {} · pixel {}, {} · {}", doc.cur, p.0, p.1, if c[3] == 0 { "see-through".to_string() } else { format!("#{}", hex(c)) }));
        } else if let Some((x, y, w, h)) = doc.selection() {
            let how = if doc.floating() { "drag it where it goes; a click, Escape or another tool puts it down" } else { "drag inside it to move its pixels; a click or Escape drops it" };
            ui.weak(format!("Frame {} · selected {w} x {h} pixels at {x}, {y}: {how}", doc.cur));
        } else {
            ui.weak(format!("Frame {} · {} x {} pixels", doc.cur, doc.frame.0, doc.frame.1));
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use rustpg_engine::imageio::Rgba;

    struct State {
        ws: Workspace,
        edit: PixelEdit,
        frame: Option<u32>,
    }

    /// A new project with a sheet of 2 x 1 frames of 16 x 16 pixels, empty.
    fn harness(tag: &str) -> (Harness<'static, State>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-pixeledit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        std::fs::create_dir_all(dir.join("textures")).unwrap();
        std::fs::write(dir.join("textures/icons.png"), Rgba::new(32, 16).encode().unwrap()).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.project.db.textures.push(rustpg_engine::defs::TextureDef { image: "textures/icons.png".into(), frame_w: 16, frame_h: 16, ..rustpg_engine::defs::TextureDef::fresh("icons") });
        ws.project.db.reindex();
        ws.history_frame(None);
        let h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(|ui, s: &mut State| s.edit.show(ui, &mut s.ws, "icons", s.frame), State { ws, edit: PixelEdit::default(), frame: None });
        (h, dir)
    }

    /// The middle of pixel `p` on the canvas.
    fn at(h: &Harness<'static, State>, p: (i32, i32)) -> egui::Pos2 {
        let (rect, k) = h.state().edit.place.expect("the canvas is shown");
        rect.min + vec2((p.0 as f32 + 0.5) * k, (p.1 as f32 + 0.5) * k)
    }

    #[test]
    fn a_frame_is_painted_with_the_pointer_and_saved() {
        let (mut h, dir) = harness("paint");
        h.run();
        h.get_by_label("Paint").click();
        h.run();
        h.run();
        assert_eq!(h.state().edit.status("icons").split(" canvas@").next(), Some("icons frame=0 16x16 tool=pencil colors=000000/ffffff saved used=0"));
        // A colour of the palette, then a stroke of the pencil along a row: one step.
        h.get_by_label("Colour #b71c1c").click();
        h.run();
        let (a, b) = (at(&h, (2, 5)), at(&h, (9, 5)));
        h.drag_at(a);
        h.run();
        h.hover_at(b);
        h.run();
        h.drop_at(b);
        h.run();
        h.run();
        let red = [0xb7, 0x1c, 0x1c, 255];
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!((2..=9).all(|x| d.get((x, 5)) == red) && d.get((1, 5)) == [0; 4] && d.get((10, 5)) == [0; 4], "the row is drawn from 2 to 9");
        assert!(d.is_dirty() && d.can_undo());
        h.get_by_label("changed");
        // The second frame is picked above: the same strokes land there, the first keeps its own.
        h.state_mut().frame = Some(1);
        h.run();
        h.get_by_label("Fill").click();
        h.run();
        let p = at(&h, (0, 0));
        h.hover_at(p);
        h.run();
        h.drag_at(p);
        h.run();
        h.drop_at(p);
        h.run();
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert_eq!((d.cur, d.get((7, 7)), d.img.get(16 + 7, 7), d.img.get(7, 7)), (1, red, red, [0; 4]));
        // Undo takes the fill back, and the stroke after it; redo brings the stroke again.
        h.get_by_label("Undo").click();
        h.run();
        assert_eq!(h.state().edit.doc.as_ref().unwrap().img.get(16 + 7, 7), [0; 4]);
        h.get_by_label("Undo").click();
        h.run();
        assert!(!h.state().edit.dirty());
        h.get_by_label("Redo").click();
        h.run();
        // Saved: the file holds it.
        h.get_by_label("Save picture").click();
        h.run();
        assert!(!h.state().edit.dirty());
        let file = Rgba::decode(&std::fs::read(dir.join("textures/icons.png")).unwrap()).unwrap();
        assert!(file.get(2, 5) == red && file.get(9, 5) == red && file.get(16 + 7, 7) == [0; 4]);
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn the_wheel_zooms_at_the_pointer_and_a_ground_texture_shows_on_ground() {
        let dir = std::env::temp_dir().join(format!("rustpg-pixeledit-wheel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        std::fs::create_dir_all(dir.join("materials")).unwrap();
        std::fs::write(dir.join("materials/moss.png"), Rgba::new(32, 32).encode().unwrap()).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.project.db.materials.push(rustpg_engine::ground::MaterialDef { id: "moss".into(), name: "Moss".into(), texture: "materials/moss.png".into(), frames: 1, ..Default::default() });
        ws.project.db.reindex();
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 1000.0)).build_ui_state(|ui, s: &mut State| s.edit.show(ui, &mut s.ws, "moss", None), State { ws, edit: PixelEdit::of_material(), frame: None });
        h.run();
        h.get_by_label("Paint").click();
        h.run();
        h.run();
        // The texture is on a patch of ground below, and its toggle says so.
        h.get_by_label("The texture on the ground");
        assert!(h.state().edit.status("moss").ends_with(" ground=on"));
        // The wheel over the picture: a step closer, the pointer's pixel held under it.
        let k = h.state().edit.place.unwrap().1;
        let p = at(&h, (5, 5));
        h.hover_at(p);
        h.run();
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 40.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        assert_eq!(h.state().edit.zoom, Some(k + 1.0));
        assert_eq!(h.state().edit.place.unwrap().1, k + 1.0);
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -40.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        h.run();
        h.run();
        assert_eq!(h.state().edit.zoom, Some(k));
        // Switched off, the patch goes.
        h.get_by_label("On the ground").click();
        h.run();
        assert!(h.query_all_by_label("The texture on the ground").next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_materials_texture_is_painted_across_its_seam() {
        // A ground material whose texture is two frames of 16 x 16 side by side.
        let dir = std::env::temp_dir().join(format!("rustpg-pixeledit-seam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        std::fs::create_dir_all(dir.join("materials")).unwrap();
        std::fs::write(dir.join("materials/moss.png"), Rgba::new(32, 16).encode().unwrap()).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.project.db.materials.push(rustpg_engine::ground::MaterialDef { id: "moss".into(), name: "Moss".into(), texture: "materials/moss.png".into(), frames: 2, ..Default::default() });
        ws.project.db.reindex();
        ws.history_frame(None);
        let mut h = Harness::builder().with_size(egui::vec2(900.0, 800.0)).build_ui_state(|ui, s: &mut State| s.edit.show(ui, &mut s.ws, "moss", None), State { ws, edit: PixelEdit::of_material(), frame: None });
        h.run();
        h.get_by_label("Paint").click();
        h.run();
        h.run();
        // Its animation's frames are picked here; the second is painted.
        h.get_by_label("2").click();
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert_eq!((d.seamless, d.frame, d.count(), d.cur), (true, (16, 16), 2, 1));
        // A stroke from inside the frame out over its right edge, onto the copy shown beside
        // it: it comes back in on the left of the same frame.
        let (a, b) = (at(&h, (13, 4)), at(&h, (18, 4)));
        h.drag_at(a);
        h.run();
        h.hover_at(b);
        h.run();
        h.drop_at(b);
        h.run();
        h.run();
        let ink = [0, 0, 0, 255];
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!((13..16).all(|x| d.get((x, 4)) == ink) && (0..3).all(|x| d.get((x, 4)) == ink) && d.get((3, 4)) == [0; 4] && d.get((12, 4)) == [0; 4]);
        assert!((0..16).all(|x| d.img.get(x, 4) == [0; 4]), "the first frame of the animation is untouched");
        // Saved with its button: the file holds it.
        h.get_by_label("Save picture").click();
        h.run();
        let file = Rgba::decode(&std::fs::read(dir.join("materials/moss.png")).unwrap()).unwrap();
        assert!(file.get(16, 4) == ink && file.get(31, 4) == ink && file.get(15, 4) == [0; 4]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A drag of the pointer from pixel `a` to pixel `b` of the canvas.
    fn drag(h: &mut Harness<'static, State>, a: (i32, i32), b: (i32, i32)) {
        let (a, b) = (at(h, a), at(h, b));
        h.hover_at(a);
        h.run();
        h.drag_at(a);
        h.run();
        h.hover_at(b);
        h.run();
        h.drop_at(b);
        h.run();
        // (The pointer stays over the picture: its keys are the picture's.)
        h.hover_at(b);
        h.run();
    }

    #[test]
    fn a_rectangle_is_selected_cut_pasted_and_dragged_with_the_pointer() {
        let (mut h, dir) = harness("select");
        h.run();
        h.get_by_label("Paint").click();
        h.run();
        h.run();
        // A red block of 3 x 3 pixels at 2, 2 to start from, and a blue pixel apart.
        let (red, blue) = ([0xb7, 0x1c, 0x1c, 255], [0x3a, 0x72, 0xc8, 255]);
        {
            let d = h.state_mut().edit.doc.as_mut().unwrap();
            d.shape(PxTool::Rect, (2, 2), (4, 4), red);
            d.dot(PxTool::Pencil, (3, 3), red);
            d.dot(PxTool::Pencil, (12, 12), blue);
        }
        // The select tool, and a rectangle dragged around the block.
        h.get_by_label("Select").click();
        h.run();
        drag(&mut h, (2, 2), (4, 4));
        assert!(h.state().edit.status("icons").contains(" tool=select ") && h.state().edit.status("icons").contains(" sel=2,2+3x3 canvas@"), "{}", h.state().edit.status("icons"));
        // Ctrl+X over the picture: the block is gone, the blue pixel stays.
        h.hover_at(at(&h, (3, 3)));
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::X);
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!(d.get((3, 3)) == [0; 4] && d.get((2, 2)) == [0; 4] && d.get((12, 12)) == blue);
        // Pasted, it floats where it was; dragged from inside it, it goes 7 right and 5 down.
        h.get_by_label("Paste").click();
        h.run();
        assert!(h.state().edit.status("icons").contains(" sel=2,2+3x3 floating"));
        drag(&mut h, (3, 3), (10, 8));
        assert!(h.state().edit.status("icons").contains(" sel=9,7+3x3 floating"), "{}", h.state().edit.status("icons"));
        assert_eq!(h.state().edit.doc.as_ref().unwrap().get((10, 8)), [0; 4], "not set down yet");
        // Escape over the picture sets it down and drops the selection.
        h.key_press(egui::Key::Escape);
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!(!h.state().edit.status("icons").contains("sel="));
        assert!((9..12).all(|x| (7..10).all(|y| d.get((x, y)) == red)) && d.get((3, 3)) == [0; 4] && d.get((12, 12)) == blue);
        // Undo twice: the paste with its move, then the cut.
        h.get_by_label("Undo").click();
        h.run();
        h.get_by_label("Undo").click();
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!(d.get((3, 3)) == red && d.get((10, 8)) == [0; 4]);
        // Selected again, Delete empties only the selection; a click without a drag drops it.
        drag(&mut h, (3, 3), (4, 4));
        h.key_press(egui::Key::Delete);
        h.run();
        let d = h.state().edit.doc.as_ref().unwrap();
        assert!(d.get((3, 3)) == [0; 4] && d.get((2, 2)) == red);
        drag(&mut h, (8, 8), (8, 8));
        assert!(!h.state().edit.status("icons").contains("sel="));
        let _ = std::fs::remove_dir_all(dir);
    }
}
