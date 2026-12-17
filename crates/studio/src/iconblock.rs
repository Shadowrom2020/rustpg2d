//! A definition's icon at the top of its tab (an item's, a spell's, an achievement's; a
//! character's portrait, a vehicle's or a prop's picture): the picture file it names, with *Draw…*
//! (the pixel editor on that file; a blank 32 x 32 one made first when there is none), *Browse…*
//! (a PNG copied to its default place, `icons/<kind>/<id>.png`), *From library…* (an asset
//! library's definition's icon copied in) and for a prop drawn as a 3D model *Render from model*
//! (`assets.render_prop`). What changes the project is `editor_core::icons`.

use std::collections::HashMap;

use eframe::egui;
use eframe::egui_wgpu::RenderState;
use editor_core::Workspace;
use rustpg_engine::refactor::RefKind;

use crate::pixeledit::PixelEdit;
use crate::thumbs::Thumbs;

/// The pixel editors of icons are kept with the sheets' (`Pages::pixels`: *Save all* saves
/// them) under a key of their own.
pub fn pixel_key(kind: RefKind, id: &str) -> String {
    format!("icon:{}:{id}", kind.name())
}

/// What the icon is called on a kind's tab.
fn title(kind: RefKind) -> &'static str {
    match kind {
        RefKind::Character => "Portrait",
        RefKind::Vehicle | RefKind::Prop => "Picture",
        _ => "Icon",
    }
}

/// Whether a definition of `kind` names an icon file (the block is shown on its tab).
pub fn has_icon(kind: RefKind) -> bool {
    rustpg_engine::icons::KINDS.contains(&kind)
}

#[derive(Default)]
pub struct IconBlock {
    /// What the last button or word said, and about whose icon (`pixel_key`): another tab's is not shown.
    said: String,
    about: String,
    /// *From library…*'s filter.
    filter: String,
}

impl IconBlock {
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, pics: Option<(&mut Thumbs, &RenderState)>, pixels: &mut HashMap<String, PixelEdit>, kind: RefKind, id: &str) {
        let Some(file) = ws.icon_of(kind, id) else { return };
        let key = pixel_key(kind, id);
        ui.horizontal(|ui| {
            if let Some((thumbs, rs)) = pics {
                let side = 48.0;
                // (A prop without a picture of its own: what the editor shows of it, its model.)
                let r = crate::thumbs::boxed(ui, side, || if file.is_empty() && kind == RefKind::Prop { thumbs.of(ws, rs, kind, id) } else { thumbs.picture(ws, rs, &file) });
                ui.painter().rect_stroke(r.rect, 2.0, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(title(kind));
                    if file.is_empty() {
                        ui.weak(match kind {
                            RefKind::Item | RefKind::Spell | RefKind::Achievement | RefKind::Feat | RefKind::God => "none: a plain square stands in for it",
                            RefKind::Prop if ws.project.db.prop(id).is_some_and(|p| !p.model_at(0).is_empty()) => "none: the editor shows its 3D model",
                            _ => "none",
                        });
                    } else if ws.icon_there(kind, id) {
                        ui.monospace(&file);
                    } else {
                        ui.monospace(&file);
                        ui.colored_label(ui.visuals().error_fg_color, "isn't there");
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Draw…").on_hover_text("Paint it pixel by pixel (without one, a blank picture of 32 x 32 is made at its usual place)").clicked() {
                        self.draw(ws, pixels, kind, id);
                    }
                    let start = Some(ws.project.root.clone());
                    let most = rustpg_engine::icons::max_side(kind);
                    if let Some(path) = crate::pick::browse(ui, crate::pick::Key::Icon, "Browse…", &format!("A PNG picture of at most {most} x {most} pixels, copied into the project"), || crate::pick::Want::File("PNG picture", &["png"]), start) {
                        let said = ws.icon_from_file(kind, id, &path);
                        self.done(ws, pixels, &key, said);
                    }
                    let mut picked = None;
                    ui.menu_button("From library…", |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("filter").desired_width(160.0));
                        let filter = self.filter.to_lowercase();
                        let list = ws.library_icons(kind);
                        if list.is_empty() {
                            ui.weak("The asset library has none.");
                        }
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for (lib_id, name) in list.iter().filter(|(i, n)| filter.is_empty() || i.contains(&filter) || n.to_lowercase().contains(&filter)).take(300) {
                                if ui.button(format!("{name} ({lib_id})")).clicked() {
                                    picked = Some(lib_id.clone());
                                    ui.close();
                                }
                            }
                        });
                    });
                    if let Some(lib_id) = picked {
                        let said = ws.icon_from_library(kind, id, &lib_id);
                        self.done(ws, pixels, &key, said);
                    }
                    if kind == RefKind::Prop && ws.project.db.prop(id).is_some_and(|p| !p.model_at(0).is_empty()) && ui.button("Render from model").on_hover_text("Draws its picture from its 3D model as the game shows it facing south (its first state), into its picture file: what the cards, pickers and the library show").clicked() {
                        let said = ws.render_prop_pictures(Some(id));
                        self.done(ws, pixels, &key, said);
                    }
                });
                if !self.said_for(&key).is_empty() {
                    ui.weak(self.said_for(&key));
                }
            });
        });
        if let Some(edit) = pixels.get_mut(&key).filter(|e| e.open || e.dirty()) {
            edit.show(ui, ws, id, None);
        }
    }

    /// What was said about the icon of `key`.
    fn said_for(&self, key: &str) -> &str {
        if self.about == key { &self.said } else { "" }
    }

    /// *Draw…*: the pixel editor on the icon's file (a blank one made first when it has none).
    fn draw(&mut self, ws: &mut Workspace, pixels: &mut HashMap<String, PixelEdit>, kind: RefKind, id: &str) {
        let key = pixel_key(kind, id);
        self.about = key.clone();
        match ws.icon_to_draw(kind, id) {
            Ok(rel) => {
                match pixels.get_mut(&key) {
                    Some(edit) if edit.file.as_deref() == Some(rel.as_str()) => edit.open = true,
                    _ => {
                        pixels.insert(key.clone(), PixelEdit::of_file(&rel));
                    }
                }
                self.said = format!("Drawing {rel}");
            }
            Err(e) => self.said = e,
        }
    }

    /// A picture was copied in: what was said, and a pixel editor without changes reads it anew.
    fn done(&mut self, ws: &mut Workspace, pixels: &mut HashMap<String, PixelEdit>, key: &str, said: Result<String, String>) {
        self.about = key.to_string();
        match said {
            Ok(s) => {
                if pixels.get(key).is_some_and(|e| !e.dirty()) {
                    pixels.remove(key);
                }
                ws.set_status(s.clone());
                self.said = s;
            }
            Err(e) => self.said = e,
        }
    }

    /// The script's line: `KIND ID icon=FILE|- there|missing|none said=TEXT|-`, then the pixel
    /// editor's line when it is open (`; pixels: …`, `PixelEdit::status`).
    pub fn status(&self, ws: &Workspace, pixels: &HashMap<String, PixelEdit>, kind: RefKind, id: &str) -> String {
        let Some(file) = ws.icon_of(kind, id) else { return format!("{} {id}: no icon", kind.name()) };
        let state = if file.is_empty() { "none" } else if ws.icon_there(kind, id) { "there" } else { "missing" };
        let mut line = format!("{} {id} icon={} {state} said={}", kind.name(), if file.is_empty() { "-" } else { &file }, match self.said_for(&pixel_key(kind, id)) { "" => "-", s => s });
        if let Some(edit) = pixels.get(&pixel_key(kind, id)).filter(|e| e.open) {
            line.push_str(&format!("; pixels: {}", edit.status(id)));
        }
        line
    }

    /// The script's words: `draw`, `file PATH` (as *Browse…*), `library ID` (as *From library…*),
    /// `render` (a prop's *Render from model*), `pixels WORDS…` (the icon's pixel editor:
    /// `PixelEdit::word`, e.g. `pixels dot 3 4`, `pixels save`).
    pub fn word(&mut self, ws: &mut Workspace, pixels: &mut HashMap<String, PixelEdit>, kind: RefKind, id: &str, args: &[String]) -> Result<(), String> {
        let key = pixel_key(kind, id);
        match args.first().map(String::as_str).unwrap_or("") {
            "" => Ok(()),
            "draw" => {
                self.draw(ws, pixels, kind, id);
                if pixels.contains_key(&key) { Ok(()) } else { Err(self.said.clone()) }
            }
            "file" => {
                let path = args.get(1..).map(|a| a.join(" ")).filter(|p| !p.is_empty()).ok_or("icon file PATH")?;
                let said = ws.icon_from_file(kind, id, std::path::Path::new(&path));
                let failed = said.as_ref().err().cloned();
                self.done(ws, pixels, &key, said);
                failed.map_or(Ok(()), Err)
            }
            "library" => {
                let lib_id = args.get(1).ok_or("icon library ID")?;
                let said = ws.icon_from_library(kind, id, lib_id);
                let failed = said.as_ref().err().cloned();
                self.done(ws, pixels, &key, said);
                failed.map_or(Ok(()), Err)
            }
            "render" if kind == RefKind::Prop => {
                let said = ws.render_prop_pictures(Some(id));
                let failed = said.as_ref().err().cloned();
                self.done(ws, pixels, &key, said);
                failed.map_or(Ok(()), Err)
            }
            "pixels" => {
                let edit = pixels.get_mut(&key).ok_or("no pixel editor: icon draw first")?;
                edit.word(ws, id, &args[1..])
            }
            w => Err(format!("icon: no word {w} (draw, file PATH, library ID, render (a prop), pixels …)")),
        }
    }
}

/// The script's `icon …` on the tab in front (an item's, a spell's, an achievement's, a
/// character's, a vehicle's, a prop's): [`IconBlock::word`], then its `status` (`[icon] …`).
pub fn script_word(shell: &mut crate::shell::Shell, args: &[String]) -> String {
    let Some(crate::shell::Tab::Def(kind, id)) = shell.in_front().filter(|t| matches!(t, crate::shell::Tab::Def(k, _) if has_icon(*k))) else {
        return "failed: no tab of a definition with an icon is in front (tab def:item:ID)".to_string();
    };
    let pages = &mut shell.pages;
    match pages.icons.word(&mut shell.ws, &mut pages.pixels, kind, &id, args) {
        Ok(()) => pages.icons.status(&shell.ws, &pages.pixels, kind, &id),
        Err(e) => format!("failed: {e}"),
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        block: IconBlock,
        pixels: HashMap<String, PixelEdit>,
    }

    fn harness(tag: &str) -> (Harness<'static, State>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("rustpg-iconblock-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.project.db.items.push(rustpg_engine::defs::ItemDef::fresh("lantern"));
        ws.history_frame(None);
        let state = State { ws, block: IconBlock::default(), pixels: HashMap::new() };
        let h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
            |ui, s: &mut State| {
                s.block.show(ui, &mut s.ws, None, &mut s.pixels, RefKind::Item, "lantern");
            },
            state,
        );
        (h, dir)
    }

    #[test]
    fn draw_makes_a_blank_icon_and_paints_it() {
        let (mut h, dir) = harness("draw");
        h.run();
        assert!(h.state().block.status(&h.state().ws, &h.state().pixels, RefKind::Item, "lantern").starts_with("item lantern icon=- none"));
        h.get_by_label("Draw…").click();
        h.run_steps(3);
        assert_eq!(h.state().ws.project.db.item("lantern").unwrap().icon, "icons/items/lantern.png");
        assert!(dir.join("icons/items/lantern.png").is_file());
        // The pixel editor is open on the file: a dot painted and saved.
        {
            let s = h.state_mut();
            s.block.word(&mut s.ws, &mut s.pixels, RefKind::Item, "lantern", &["pixels".into(), "dot".into(), "3".into(), "4".into()]).unwrap();
            s.block.word(&mut s.ws, &mut s.pixels, RefKind::Item, "lantern", &["pixels".into(), "save".into()]).unwrap();
        }
        h.run_steps(2);
        let img = rustpg_engine::imageio::Rgba::decode(&std::fs::read(dir.join("icons/items/lantern.png")).unwrap()).unwrap();
        assert_eq!((img.w, img.h, img.get(3, 4)), (32, 32, [0, 0, 0, 255]));
        let line = h.state().block.status(&h.state().ws, &h.state().pixels, RefKind::Item, "lantern");
        assert!(line.starts_with("item lantern icon=icons/items/lantern.png there"), "{line}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn browse_copies_a_picture_to_its_place() {
        let (mut h, dir) = harness("browse");
        let mut img = rustpg_engine::imageio::Rgba::new(16, 16);
        img.set(1, 1, [10, 200, 10, 255]);
        let src = dir.join("leaf.png");
        std::fs::write(&src, img.encode().unwrap()).unwrap();
        h.run();
        crate::pick::answer_next(&src);
        h.query_all_by_label("Browse…").next().unwrap().click();
        h.run_steps(3);
        assert_eq!(h.state().ws.project.db.item("lantern").unwrap().icon, "icons/items/lantern.png");
        assert_eq!(std::fs::read(dir.join("icons/items/lantern.png")).unwrap(), std::fs::read(&src).unwrap());
        assert!(h.state().block.said.contains("(16 x 16)"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
