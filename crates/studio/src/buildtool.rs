//! The Build tool's choices and its panel: what it builds (walls, a room, a house, a roof, doors
//! and windows) and of which props. The building itself is `editor-core`'s (`build.rs`); the
//! map tab (`mapview.rs`) says where the pointer pressed and dragged.

use std::collections::BTreeSet;

use eframe::egui;
use editor_core::build::{self, Put};
use rustpg2d_engine::defs::{Database, PropDef, RoofKind};
use rustpg2d_engine::refactor::RefKind;

use crate::mapview::{Ask, Parts};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BuildMode {
    /// Drag along tile edges: a wall that follows the pointer.
    #[default]
    Walls,
    /// Drag a rectangle: a floor and walls around it.
    Room,
    /// Drag a rectangle: a building of that size.
    House,
    /// Drag a rectangle (or mark tiles): a roof alone, over a room of walls.
    Roof,
    /// Click a wall or a house: a door, a window or a gap.
    Doors,
}

impl BuildMode {
    pub const ALL: [BuildMode; 5] = [BuildMode::Walls, BuildMode::Room, BuildMode::House, BuildMode::Roof, BuildMode::Doors];

    pub fn label(self) -> &'static str {
        match self {
            BuildMode::Walls => "Walls",
            BuildMode::Room => "Room",
            BuildMode::House => "House",
            BuildMode::Roof => "Roof",
            BuildMode::Doors => "Doors",
        }
    }

    fn help(self) -> &'static str {
        match self {
            BuildMode::Walls => "Drag: the wall follows the pointer along the tile edges, round corners too (Shift: a straight line). Thin walls and fences stand on the edges, thick walls fill the tiles. Right-click a piece to take it away.",
            BuildMode::Room => "Drag the room's floor. Its back walls (north and west) are built, or all four with a doorway in the south wall; with a roof, it gets one over it. Round: the floor in the ellipse inside the rectangle, a ring of the wall around it with a doorway to the south (no roof).",
            BuildMode::House => "Drag the house's footprint: a new building in the chosen look, its door in the middle of the front, windows along the walls. Dragged against another house it becomes a wing of that one: an L-shaped house under one roof. Round: a tower in the ellipse inside the rectangle, under a cone or a dome.",
            BuildMode::Roof => "A roof alone over walls you built, in the look of the chosen building, as high as the walls under it. Drag a rectangle, or mark its tiles (paint them, or click inside a room of walls) and Build roof: any shape, joined into one roof. In play it fades out in front of the hero like anything else.",
            BuildMode::Doors => "Click a house's wall: a door or window there (round ones by where round the wall the click is; a round room's door is a doorway, its windows on the inside). Click a wall piece: a door in its place (it opens in play), a window on its face, or a gap. Right-click a house's door or window, a door in a wall or a window on one to take it away.",
        }
    }

    pub fn named(name: &str) -> Option<BuildMode> {
        BuildMode::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(name))
    }
}

/// How the Roof mode marks where the roof goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RoofDraw {
    /// Drag a rectangle: one roof.
    #[default]
    Rectangle,
    /// Paint the tiles (any shape), then *Build roof*.
    Paint,
    /// Click inside walls: the tiles they enclose (and the walls' own), then *Build roof*.
    Fill,
}

/// The roof kinds the words know: a box roof's four, then a round house's ([`build::ROUND_ROOFS`]).
const ROOFS: [RoofKind; 6] = [RoofKind::Gable, RoofKind::Hip, RoofKind::Shed, RoofKind::Flat, RoofKind::Cone, RoofKind::Dome];
/// The kinds the Roof mode offers: a roof alone over a rectangle has corners.
const BOX_ROOFS: [RoofKind; 4] = [RoofKind::Gable, RoofKind::Hip, RoofKind::Shed, RoofKind::Flat];

pub struct BuildTool {
    pub mode: BuildMode,
    /// The wall prop (Walls, Room; Roof: as high as it; Doors: what comes back for a door).
    pub wall: String,
    /// The floor's material (Room; "" = the ground stays).
    pub floor: String,
    /// Room: walls on all four sides (with a doorway in the south wall) instead of the back two.
    pub all_sides: bool,
    /// Room: a roof over it too.
    pub room_roof: bool,
    /// Room, House: round (the ellipse inside the dragged rectangle).
    pub round: bool,
    /// House, round: its roof (a cone, a dome or flat).
    pub round_roof: RoofKind,
    /// House, Roof: the building prop whose look a new one takes.
    pub style: String,
    /// House: storeys (1-3).
    pub storeys: u8,
    pub roof: RoofKind,
    pub roof_draw: RoofDraw,
    /// Roof, painted or filled: the tiles marked for the roof so far.
    pub cells: BTreeSet<(i32, i32)>,
    /// Doors: what a click puts in, and the door prop / window wall prop for wall pieces.
    pub put: Put,
    pub door: String,
    pub window: String,
    /// *Build roof* was pressed: the map tab builds the marked tiles' roof.
    pub make: bool,
    /// House: the house of the map saved as a structure ("" = the one built last), its name,
    /// whether its ground comes along; `save`: the script's `mapbuild save NAME` waiting for the panel.
    pub house: String,
    pub house_name: String,
    pub house_ground: bool,
    pub save: bool,
}

impl Default for BuildTool {
    fn default() -> BuildTool {
        BuildTool { mode: BuildMode::Walls, wall: String::new(), floor: String::new(), all_sides: false, room_roof: false, round: false, round_roof: RoofKind::Cone, style: String::new(), storeys: 1, roof: RoofKind::Gable, roof_draw: RoofDraw::Rectangle, cells: BTreeSet::new(), put: Put::Door, door: String::new(), window: String::new(), make: false, house: String::new(), house_name: String::new(), house_ground: true, save: false }
    }
}

/// Wall props as the lists offer them (the pieces a wall set turns for its sides aren't picked
/// by hand).
fn offered_wall(p: &PropDef) -> bool {
    build::is_wall(p) && !p.id.ends_with("_side")
}

/// Windows to put on wall pieces: those that hang on a wall's face first, then wall pieces with
/// a window in them (they take the piece's place).
fn offered_window(p: &PropDef) -> bool {
    build::hangs_on_wall(p) || (build::is_window(p) && !p.id.ends_with("_side"))
}

/// Buildings to build like (those built here are copies of them).
fn offered_look(p: &PropDef) -> bool {
    build::is_house(p) && !p.id.contains("_built_")
}

/// While the project has no building to build or roof like (a new game): the asset library's
/// houses, a click taking one into the project (with what it needs, one step) as the look.
fn library_looks(ui: &mut egui::Ui, p: &mut Parts, chosen: &mut String) {
    let offered = p.ws.library_house_looks();
    if offered.is_empty() {
        ui.weak("Nor has the asset library: a prop's tab makes one (Measurements…, a building).");
        return;
    }
    ui.weak("The asset library has these: a click takes one into the project as the look.");
    egui::ScrollArea::vertical().id_salt("library looks").auto_shrink([false, true]).max_height(240.0).show(ui, |ui| {
        for (id, name) in offered {
            let r = ui.add(egui::Button::new(name.as_str()).truncate()).on_hover_text(format!("{id}, from the asset library with what it needs: one step to undo"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Take {name} from the asset library")));
            if r.clicked() {
                match p.ws.bring_from_library(RefKind::Prop, &id, &format!("Took {name} from the asset library")) {
                    Ok(_) => {
                        *chosen = id.clone();
                        p.ws.set_status(format!("{name} is in the project now: drag on the map to build like it"));
                    }
                    Err(e) => p.ws.set_status(e),
                }
            }
        }
    });
}

impl BuildTool {
    /// What isn't picked yet (or is gone) becomes the first there is, so the tool builds at once.
    pub fn defaults(&mut self, db: &Database) {
        let first = |chosen: &mut String, keep: &dyn Fn(&PropDef) -> bool| {
            if !db.prop(chosen).is_some_and(keep) {
                *chosen = db.props.iter().find(|p| keep(p)).map(|p| p.id.clone()).unwrap_or_default();
            }
        };
        first(&mut self.wall, &build::is_wall);
        first(&mut self.style, &build::is_house);
        first(&mut self.door, &|p| p.door);
        if !db.prop(&self.window).is_some_and(offered_window) {
            // (A window that hangs on walls first.)
            self.window = db.props.iter().find(|p| build::hangs_on_wall(p)).or_else(|| db.props.iter().find(|p| offered_window(p))).map(|p| p.id.clone()).unwrap_or_default();
        }
    }

    /// `mode:wall:…` for the script's `status`.
    pub fn status(&self) -> String {
        let mut s = format!("{}:{}", self.mode.label(), self.wall).to_lowercase();
        match self.mode {
            BuildMode::Walls => {}
            BuildMode::Room if self.round => s += &format!(":{}:round", if self.floor.is_empty() { "-" } else { &self.floor }),
            BuildMode::Room => s += &format!(":{}:{}{}", if self.floor.is_empty() { "-" } else { &self.floor }, if self.all_sides { "all" } else { "back" }, if self.room_roof { ":roof" } else { "" }),
            BuildMode::House => s += &format!(":{}:storeys{}{}:house={}", self.style, self.storeys, if self.round { format!(":round:{:?}", self.round_roof).to_lowercase() } else { String::new() }, if self.house.is_empty() { "-" } else { &self.house }),
            BuildMode::Roof => s += &format!(":{}:{:?}:{:?}:{}", self.style, self.roof, self.roof_draw, self.cells.len()).to_lowercase(),
            BuildMode::Doors => s += &format!(":{:?}:{}:{}", self.put, self.door, self.window).to_lowercase(),
        }
        s
    }

    /// The script's `mapbuild MODE …`: `walls [WALL]`, `room [WALL|-] [FLOOR|-] [all|back] [roof] [round]`,
    /// `house [LOOK|-] [STOREYS] [round] [cone|dome|flat]`, `roof [LOOK|-] [gable|hip|shed|flat] [rectangle|paint|fill]`,
    /// `doors door|window|gap [PROP]`, `make` (the marked tiles' roof), `clear`, `save NAME…`
    /// (the house built last saved as a structure; `save house=PROP NAME…` another one of the map).
    pub fn script(&mut self, args: &[String]) -> Result<(), String> {
        let arg = |i: usize| args.get(i).map(String::as_str).filter(|a| *a != "-").unwrap_or("");
        let has = |w: &str| args.iter().any(|a| a.eq_ignore_ascii_case(w));
        match arg(0) {
            "make" => self.make = true,
            "save" => {
                self.mode = BuildMode::House;
                let mut words = &args[1..];
                if let Some(h) = words.first().and_then(|w| w.strip_prefix("house=")) {
                    self.house = h.to_string();
                    words = &words[1..];
                }
                self.house_name = words.join(" ");
                if self.house_name.trim().is_empty() {
                    return Err("save NAME: the structure's name".into());
                }
                self.save = true;
            }
            "clear" => self.cells.clear(),
            mode => {
                self.mode = BuildMode::named(mode).ok_or_else(|| format!("'{mode}' is no way to build: walls, room, house, roof, doors, make, clear"))?;
                match self.mode {
                    BuildMode::Walls => {
                        if !arg(1).is_empty() {
                            self.wall = arg(1).to_string();
                        }
                    }
                    BuildMode::Room => {
                        if !arg(1).is_empty() {
                            self.wall = arg(1).to_string();
                        }
                        self.floor = arg(2).to_string();
                        self.all_sides = has("all");
                        self.room_roof = has("roof");
                        self.round = has("round");
                    }
                    BuildMode::House => {
                        if !arg(1).is_empty() {
                            self.style = arg(1).to_string();
                        }
                        self.storeys = arg(2).parse().unwrap_or(1).clamp(1, 3);
                        self.round = has("round");
                        if let Some(k) = build::ROUND_ROOFS.into_iter().find(|k| has(&format!("{k:?}"))) {
                            self.round_roof = k;
                        }
                    }
                    BuildMode::Roof => {
                        if !arg(1).is_empty() {
                            self.style = arg(1).to_string();
                        }
                        if let Some(k) = BOX_ROOFS.into_iter().find(|k| has(&format!("{k:?}"))) {
                            self.roof = k;
                        } else if let Some(k) = ROOFS.into_iter().find(|k| has(&format!("{k:?}"))) {
                            return Err(format!("a roof alone is {}: a {k:?} roof is a round house's (house LOOK round {k:?})", BOX_ROOFS.map(|k| format!("{k:?}")).join(", ")).to_lowercase());
                        }
                        self.roof_draw = if has("paint") {
                            RoofDraw::Paint
                        } else if has("fill") {
                            RoofDraw::Fill
                        } else {
                            RoofDraw::Rectangle
                        };
                    }
                    BuildMode::Doors => {
                        self.put = match arg(1) {
                            "window" => Put::Window,
                            "gap" => Put::Gap,
                            _ => Put::Door,
                        };
                        if !arg(2).is_empty() {
                            match self.put {
                                Put::Window => self.window = arg(2).to_string(),
                                _ => self.door = arg(2).to_string(),
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// *Save as structure* for a house of the map (the one built last at first): walls, roof,
    /// doors and windows with what stands on its tiles, placed again as one piece.
    fn save_house(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        let houses = p.ws.houses_here();
        if !houses.iter().any(|(id, _)| *id == self.house) {
            self.house = houses.first().map(|(id, _)| id.clone()).unwrap_or_default();
        }
        ui.label(egui::RichText::new("Save a house as a structure").strong());
        if houses.is_empty() {
            ui.weak("Build a house on this map first: it can then be saved as a structure and placed on other maps.");
            self.save = false;
            return;
        }
        let shown = houses.iter().find(|(id, _)| *id == self.house).map(|(_, n)| n.clone()).unwrap_or_default();
        egui::ComboBox::from_label("House").selected_text(shown).show_ui(ui, |ui| {
            for (id, name) in &houses {
                ui.selectable_value(&mut self.house, id.clone(), name.as_str()).on_hover_text(id.as_str());
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.house_name).hint_text("its name").desired_width(150.0)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The house's structure name"));
            ui.checkbox(&mut self.house_ground, "With the ground").on_hover_text("The ground painted under it comes along (a floor, a yard)");
        });
        let ready = !self.house_name.trim().is_empty();
        let clicked = ui.add_enabled(ready, egui::Button::new("Save the house as a structure")).on_hover_text("The tiles under the house (and the wings joined to it) with its walls, roof, doors and windows and what stands on them: placed again as one piece (Place, Structures)").clicked();
        if (clicked || std::mem::take(&mut self.save)) && ready {
            match p.ws.save_house_as_structure(&self.house, &self.house_name, self.house_ground) {
                Ok(id) => {
                    p.ws.set_status(format!("Saved as the structure {id}"));
                    self.house_name.clear();
                    p.asks.push(Ask::OpenDef(RefKind::Structure, id));
                }
                Err(e) => p.ws.set_status(e),
            }
        }
    }

    /// The tool's panel beside the map.
    pub fn panel(&mut self, ui: &mut egui::Ui, p: &mut Parts) {
        self.defaults(&p.ws.project.db);
        ui.horizontal_wrapped(|ui| {
            for m in BuildMode::ALL {
                if ui.selectable_label(self.mode == m, m.label()).on_hover_text(m.help()).clicked() {
                    self.mode = m;
                }
            }
        });
        ui.weak(self.mode.help());
        ui.separator();
        let rows = |p: &Parts, keep: &dyn Fn(&PropDef) -> bool| -> Vec<(String, String)> { p.ws.project.db.props.iter().filter(|d| keep(d)).map(|d| (d.id.clone(), d.name.clone())).collect() };
        // (Each list as high as what is under it leaves room for.)
        let list = |ui: &mut egui::Ui, p: &mut Parts, title: &str, rows: &[(String, String)], chosen: &mut String, last: bool| {
            ui.label(title);
            if rows.is_empty() {
                ui.weak("This project has none yet.");
                return;
            }
            let area = egui::ScrollArea::vertical().id_salt(title).auto_shrink([false, !last]);
            let area = if last { area } else { area.max_height(190.0) };
            area.show(ui, |ui| {
                for (id, label) in rows {
                    let r = ui
                        .horizontal(|ui| {
                            if let Some(rs) = p.rs {
                                crate::thumbs::boxed(ui, 30.0, || p.thumbs.of(p.ws, rs, RefKind::Prop, id));
                            }
                            ui.add(egui::Button::selectable(chosen == id, if label.is_empty() { id.as_str() } else { label.as_str() }).truncate()).on_hover_text(id)
                        })
                        .inner;
                    if r.clicked() {
                        *chosen = id.clone();
                    }
                    if r.double_clicked() {
                        p.asks.push(Ask::OpenDef(RefKind::Prop, id.clone()));
                    }
                }
            });
        };
        match self.mode {
            BuildMode::Walls => {
                let walls = rows(p, &offered_wall);
                list(ui, p, "Wall", &walls, &mut self.wall, true);
            }
            BuildMode::Room => {
                ui.checkbox(&mut self.round, "Round").on_hover_text("The floor painted in the ellipse inside the dragged rectangle, and with a wall a round room standing on it: a ring of the wall's look, as high as its block, with a doorway to the south (a round room has no roof)");
                if !self.round {
                    ui.checkbox(&mut self.all_sides, "Walls on all four sides").on_hover_text("Off: only the back walls (north and west), open to the viewer");
                    ui.checkbox(&mut self.room_roof, "With a roof").on_hover_text("A roof over the room, in the look and of the kind chosen in the Roof mode");
                }
                let materials = p.lists.iter().find(|(k, _)| *k == RefKind::Material).map(|(_, l)| l.as_slice()).unwrap_or(&[]);
                let shown = match materials.iter().find(|(id, _)| *id == self.floor) {
                    Some((id, label)) => if label.is_empty() { id.clone() } else { label.clone() },
                    None => "The ground stays".to_string(),
                };
                egui::ComboBox::from_label("Floor").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.floor, String::new(), "The ground stays");
                    for (id, label) in materials {
                        ui.selectable_value(&mut self.floor, id.clone(), if label.is_empty() { id } else { label });
                    }
                });
                let walls = rows(p, &offered_wall);
                list(ui, p, "Wall", &walls, &mut self.wall, true);
            }
            BuildMode::House => {
                ui.horizontal(|ui| {
                    ui.label("Storeys");
                    for n in 1..=3u8 {
                        ui.selectable_value(&mut self.storeys, n, n.to_string());
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.round, "Round").on_hover_text("A round house, a tower: its walls on the ellipse inside the dragged rectangle, its door to the south, windows round it; never joined to another house");
                    if self.round {
                        ui.label("Roof");
                        for k in build::ROUND_ROOFS {
                            ui.selectable_value(&mut self.round_roof, k, format!("{k:?}"));
                        }
                    }
                });
                let looks = rows(p, &offered_look);
                if looks.is_empty() {
                    // (Nothing to build like yet: what to take comes first, saving a house later.)
                    list(ui, p, "Built like", &looks, &mut self.style, false);
                    library_looks(ui, p, &mut self.style);
                    return;
                }
                self.save_house(ui, p);
                ui.separator();
                list(ui, p, "Built like", &looks, &mut self.style, true);
            }
            BuildMode::Roof => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Mark");
                    ui.selectable_value(&mut self.roof_draw, RoofDraw::Rectangle, "Rectangle").on_hover_text("Drag a rectangle: a roof over it at once");
                    ui.selectable_value(&mut self.roof_draw, RoofDraw::Paint, "Paint tiles").on_hover_text("Paint the roof's tiles by hand (any shape: an L, a T, a cross), then Build roof. A drag that starts on a marked tile clears instead; right-click clears one");
                    ui.selectable_value(&mut self.roof_draw, RoofDraw::Fill, "Inside walls").on_hover_text("Click inside a room you built of walls: its tiles and those of its walls are marked; then Build roof");
                });
                if self.roof_draw != RoofDraw::Rectangle {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} marked", editor_core::words::count_of(self.cells.len(), "tile")));
                        if ui.add_enabled(!self.cells.is_empty(), egui::Button::new("Build roof")).on_hover_text("The marked tiles get a roof: cut into rectangles, joined where they meet so their roofs run into each other (Enter)").clicked() {
                            self.make = true;
                        }
                        if ui.add_enabled(!self.cells.is_empty(), egui::Button::new("Clear")).clicked() {
                            self.cells.clear();
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Kind");
                    for k in BOX_ROOFS {
                        ui.selectable_value(&mut self.roof, k, format!("{k:?}"));
                    }
                });
                let looks = rows(p, &offered_look);
                list(ui, p, "Roofed like", &looks, &mut self.style, false);
                if looks.is_empty() {
                    library_looks(ui, p, &mut self.style);
                }
                let walls = rows(p, &|d| offered_wall(d) && d.block > 0.0);
                list(ui, p, "As high as (where no wall stands under it)", &walls, &mut self.wall, true);
            }
            BuildMode::Doors => {
                // (Named apart from the props in the lists below: a door prop is called "Door".)
                ui.horizontal_wrapped(|ui| {
                    ui.label("Put in");
                    ui.selectable_value(&mut self.put, Put::Door, "A door");
                    ui.selectable_value(&mut self.put, Put::Window, "A window");
                    ui.selectable_value(&mut self.put, Put::Gap, "A gap");
                });
                match self.put {
                    Put::Door => {
                        let doors = rows(p, &|d| d.door);
                        list(ui, p, "Door for wall pieces (houses take their own)", &doors, &mut self.door, false);
                    }
                    Put::Window => {
                        let mut windows = rows(p, &build::hangs_on_wall);
                        windows.extend(rows(p, &|d| offered_window(d) && !build::hangs_on_wall(d)));
                        list(ui, p, "Window for wall pieces (houses take their own)", &windows, &mut self.window, false);
                        ui.weak("A window is put on the face of the wall piece clicked (a west wall's: turned to face east); a wall piece with a window in it takes the piece's place. Right-click a window to take it off.");
                    }
                    Put::Gap => {
                        ui.weak("A click takes the wall piece away: a doorway.");
                    }
                }
                let walls = rows(p, &offered_wall);
                list(ui, p, "Wall that comes back when a door is taken away", &walls, &mut self.wall, true);
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::thumbs::Thumbs;
    use editor_core::Workspace;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    struct State {
        ws: Workspace,
        tool: BuildTool,
        thumbs: Thumbs,
        link: Option<(String, String)>,
    }

    /// A new game has no building to build like: the House panel offers the asset library's,
    /// and a click takes one into the project as the look (one step), so the drag builds at once.
    #[test]
    fn a_new_game_takes_a_house_look_from_the_library_in_the_panel() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg2d-build-looks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.lib.lib = Some(rustpg2d_engine::project::Project::load(&root.join("assets/starter_library")).unwrap());
        assert!(!ws.project.db.props.iter().any(build::is_house));
        ws.open_map("start");
        assert!(ws.build_house(gfx::prelude::Rect::new(64.0, 64.0, 96.0, 96.0), "", 1).unwrap_err().contains("Built like"), "the refusal says where to pick one");
        let tool = BuildTool { mode: BuildMode::House, ..Default::default() };
        let mut h = Harness::builder().with_size(egui::vec2(320.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &[], thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, asks: Vec::new() };
                s.tool.panel(ui, &mut parts);
                s.ws.history_frame(None);
            },
            State { ws, tool, thumbs: Thumbs::default(), link: None },
        );
        h.run();
        h.get_by_label("This project has none yet.");
        // The list scrolls: the house may be below what it shows.
        h.get_by_label("Take Small stone house from the asset library").scroll_to_me();
        h.run();
        h.get_by_label("Take Small stone house from the asset library").click();
        h.run();
        let s = h.state();
        assert_eq!(s.tool.style, "house_stone_small");
        assert!(s.ws.project.db.prop("house_stone_small").is_some_and(build::is_house));
        assert_eq!(s.ws.timeline.done.last().unwrap().label, "Took Small stone house from the asset library");
        // The project has a look now: the panel lists it as its own, the library's offer is gone.
        h.run();
        assert!(h.query_all_by_label("This project has none yet.").next().is_none());
        assert!(h.query_all_by_label("Take Stone house from the asset library").next().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The Room and House modes' *Round* switch: a round room leaves out the square room's
    /// choices (all four walls, a roof); a round house offers its roofs (a cone at first, a dome,
    /// flat). The script's words set the same, and the status line says it.
    #[test]
    fn the_round_switch_makes_rooms_and_houses_round() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-build-round-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.history_frame(None);
        ws.open_map("start");
        let tool = BuildTool { mode: BuildMode::Room, ..Default::default() };
        let mut h = Harness::builder().with_size(egui::vec2(320.0, 900.0)).build_ui_state(
            |ui, s: &mut State| {
                let mut parts = Parts { ws: &mut s.ws, rs: None, lists: &[], thumbs: &mut s.thumbs, show_all: false, link: &mut s.link, scrub: None, library: None, asks: Vec::new() };
                s.tool.panel(ui, &mut parts);
            },
            State { ws, tool, thumbs: Thumbs::default(), link: None },
        );
        h.run();
        h.get_by_label("Walls on all four sides");
        h.get_by_label("Round").click();
        h.run();
        assert!(h.state().tool.round);
        assert!(h.query_all_by_label("Walls on all four sides").next().is_none() && h.query_all_by_label("With a roof").next().is_none());
        assert!(h.state().tool.status().ends_with(":-:round"), "{}", h.state().tool.status());
        // The House mode keeps the switch; round, its roofs are offered.
        h.state_mut().tool.round = false;
        h.state_mut().tool.mode = BuildMode::House;
        h.run();
        assert!(h.query_all_by_label("Dome").next().is_none());
        h.get_by_label("Round").click();
        h.run();
        assert_eq!(h.state().tool.round_roof, RoofKind::Cone);
        h.get_by_label("Dome").click();
        h.run();
        let s = h.state().tool.status();
        assert!(h.state().tool.round && h.state().tool.round_roof == RoofKind::Dome && s.contains(":storeys1:round:dome:"), "{s}");
        // The Roof mode offers only the box roofs.
        h.state_mut().tool.mode = BuildMode::Roof;
        h.run();
        assert!(h.query_all_by_label("Gable").next().is_some() && h.query_all_by_label("Cone").next().is_none());
        // The script's words.
        let mut t = BuildTool::default();
        t.script(&["house".into(), "-".into(), "2".into(), "round".into(), "flat".into()]).unwrap();
        assert!(t.round && t.round_roof == RoofKind::Flat && t.storeys == 2);
        t.script(&["room".into(), "-".into(), "-".into(), "round".into()]).unwrap();
        assert!(t.round && t.mode == BuildMode::Room);
        t.script(&["house".into()]).unwrap();
        assert!(!t.round);
        assert!(t.script(&["roof".into(), "-".into(), "cone".into()]).unwrap_err().contains("round house"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
