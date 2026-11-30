//! A spell's area at the top of its tab: the tiles it covers drawn on the game's isometric grid
//! with the caster and the tile aimed at, redrawn as its *Range* and *Area* change. The tiles are
//! the ones a fight hits (`SpellDef::area_tiles`, which the runtime's casting asks too); a click
//! on a tile aims there (a cone or a line turns toward it, a sphere moves onto it).

use eframe::egui;
use editor_core::Workspace;
use rustpg2d_engine::skills::{Shape, SpellDef, SpellRange};
use rustpg2d_engine::srd::combat::FEET_PER_TILE;

/// The drawing's largest tile, in points (wide; a diamond is half as high).
const MAX_TILE: f32 = 40.0;
/// How high the drawing may be, in points.
const MAX_HEIGHT: f32 = 260.0;

/// A spell's area as its tab shows it.
#[derive(Default)]
pub struct SpellStage {
    /// The tile aimed at, in tiles from the caster (`None`: straight ahead, see [`default_aim`]).
    pub aim: Option<(i32, i32)>,
}

/// Where a spell is aimed while nothing else was picked: straight ahead (east on the map), as far
/// as its range reaches but no further than just past its area, so the drawing stays small; one
/// tile ahead for a spell that starts at the caster (a cone's or a line's direction).
pub fn default_aim(d: &SpellDef) -> (i32, i32) {
    let n = d.area.map_or(1, |a| (a.feet / FEET_PER_TILE).max(1) as i32);
    match d.range {
        SpellRange::Caster => (1, 0),
        r => (r.tiles().clamp(1, n + 2), 0),
    }
}

/// How far a tile is from the caster, in tiles, as the grid counts (a diagonal step is one).
fn distance(t: (i32, i32)) -> i32 {
    t.0.abs().max(t.1.abs())
}

/// Whether the tile aimed at is further than the spell reaches (a fight refuses it).
pub fn out_of_range(d: &SpellDef, aim: (i32, i32)) -> bool {
    d.range != SpellRange::Caster && d.range != SpellRange::Sight && distance(aim) > d.range.tiles().max(1)
}

/// The tiles the spell covers cast from the caster at (0, 0) toward `aim`, as a fight has them.
pub fn tiles(d: &SpellDef, aim: (i32, i32)) -> Vec<(i32, i32)> {
    d.area_tiles((0, 0), aim)
}

fn shape_word(d: &SpellDef) -> &'static str {
    match d.area.map(|a| a.shape) {
        None => "none",
        Some(Shape::Sphere) => "sphere",
        Some(Shape::Cylinder) => "cylinder",
        Some(Shape::Cube) => "cube",
        Some(Shape::Cone) => "cone",
        Some(Shape::Line) => "line",
    }
}

fn range_word(r: SpellRange) -> String {
    match r {
        SpellRange::Caster => "self".into(),
        SpellRange::Touch => "touch".into(),
        SpellRange::Feet(f) => format!("{f}ft"),
        SpellRange::Sight => "sight".into(),
    }
}

impl SpellStage {
    /// The tile aimed at now.
    pub fn aim_of(&self, d: &SpellDef) -> (i32, i32) {
        self.aim.unwrap_or_else(|| default_aim(d))
    }

    /// One line for scripts: `ID shape= size= range= tiles=N aim=DX,DY[ out_of_range]`.
    pub fn status(&self, ws: &Workspace, id: &str) -> String {
        let Some(d) = ws.project.db.spell(id) else { return format!("{id} missing") };
        let aim = self.aim_of(d);
        let size = d.area.map_or("-".to_string(), |a| format!("{}ft", a.feet));
        let n = if d.area.is_some() { tiles(d, aim).len() } else { 0 };
        let far = if out_of_range(d, aim) { " out_of_range" } else { "" };
        format!("{id} shape={} size={size} range={} tiles={n} aim={},{}{far}", shape_word(d), range_word(d.range), aim.0, aim.1)
    }

    /// The script's words: `aim DX DY` (tiles from the caster), `aim -` (straight ahead).
    pub fn word(&mut self, _ws: &mut Workspace, _id: &str, args: &[String]) -> Result<(), String> {
        match args.first().map(String::as_str) {
            Some("aim") if args.get(1).map(String::as_str) == Some("-") => {
                self.aim = None;
                Ok(())
            }
            Some("aim") => {
                let num = |k: usize| args.get(k).and_then(|a| a.parse::<i32>().ok());
                let (Some(x), Some(y)) = (num(1), num(2)) else { return Err("aim DX DY: tiles from the caster".into()) };
                if (x, y) == (0, 0) {
                    return Err("That is the caster's own tile".into());
                }
                self.aim = Some((x, y));
                Ok(())
            }
            Some(w) => Err(format!("unknown word {w}: aim DX DY | aim -")),
            None => Ok(()),
        }
    }

    /// The area drawn on the grid, with a line saying what it is.
    pub fn show(&mut self, ui: &mut egui::Ui, ws: &mut Workspace, id: &str) {
        let Some(d) = ws.project.db.spell(id).cloned() else { return };
        let Some(area) = d.area else {
            ui.weak("No area: the spell acts on its targets alone. Give it an Area (below, under Casting) to see the tiles it covers.");
            return;
        };
        let aim = self.aim_of(&d);
        let hit = tiles(&d, aim);
        let far = out_of_range(&d, aim);
        ui.horizontal_wrapped(|ui| {
            let what = format!("{}: {} {} covered", area.label(), hit.len(), if hit.len() == 1 { "tile" } else { "tiles" });
            ui.strong(what);
            let range = match d.range {
                SpellRange::Caster => "from the caster".to_string(),
                SpellRange::Touch => "at a touch".to_string(),
                SpellRange::Sight => "anywhere in sight".to_string(),
                SpellRange::Feet(f) => format!("up to {f} ft away"),
            };
            ui.weak(range);
            if far {
                ui.colored_label(ui.visuals().error_fg_color, "aimed out of range");
            }
            let r = ui.small_button("Straight ahead").on_hover_text("Aim it straight ahead again");
            crate::form::name(&r, "Aim straight ahead");
            if r.clicked() {
                self.aim = None;
            }
        });
        ui.weak("A click on a tile aims the spell there.");
        // The tiles to draw: the area, the caster and the aim, a tile of room around them.
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
        for t in hit.iter().chain([&(0, 0), &aim]) {
            (x0, y0, x1, y1) = (x0.min(t.0), y0.min(t.1), x1.max(t.0), y1.max(t.1));
        }
        let (x0, y0, x1, y1) = (x0 - 1, y0 - 1, x1 + 1, y1 + 1);
        // The isometric view's diamonds: tile (x, y) at ((x - y) * w / 2, (x + y) * w / 4), w its width.
        let across = ((x1 - y0) - (x0 - y1) + 2) as f32 / 2.0;
        let down = ((x1 + y1) - (x0 + y0) + 2) as f32 / 4.0;
        let w = (ui.available_width().min(640.0) / across).min(MAX_HEIGHT / down).clamp(6.0, MAX_TILE);
        let (resp, painter) = ui.allocate_painter(egui::vec2(across * w, down * w), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Area of the spell"));
        let corner = resp.rect.min;
        let middle = |t: (i32, i32)| egui::pos2(corner.x + w / 2.0 + ((t.0 - t.1) - (x0 - y1)) as f32 * w / 2.0, corner.y + w / 4.0 + ((t.0 + t.1) - (x0 + y0)) as f32 * w / 4.0);
        let diamond = |t: (i32, i32)| {
            let m = middle(t);
            vec![egui::pos2(m.x, m.y - w / 4.0), egui::pos2(m.x + w / 2.0, m.y), egui::pos2(m.x, m.y + w / 4.0), egui::pos2(m.x - w / 2.0, m.y)]
        };
        let dark = crate::prefs::dark();
        let line = egui::Stroke::new(1.0, if dark { egui::Color32::from_gray(80) } else { egui::Color32::from_gray(190) });
        let fill = if dark { egui::Color32::from_rgba_unmultiplied(235, 120, 40, 150) } else { egui::Color32::from_rgba_unmultiplied(235, 110, 30, 140) };
        let ground = if dark { egui::Color32::from_gray(38) } else { egui::Color32::from_gray(236) };
        for y in y0..=y1 {
            for x in x0..=x1 {
                let t = (x, y);
                let colour = if hit.contains(&t) { fill } else { ground };
                painter.add(egui::Shape::convex_polygon(diamond(t), colour, line));
            }
        }
        // The aimed tile's outline, the caster as a figure's foot ring.
        let aim_colour = if far { ui.visuals().error_fg_color } else { ui.visuals().strong_text_color() };
        painter.add(egui::Shape::closed_line(diamond(aim), egui::Stroke::new(2.0, aim_colour)));
        let me = middle((0, 0));
        painter.circle(me, w / 5.0, egui::Color32::from_rgb(70, 130, 220), egui::Stroke::new(1.5, egui::Color32::WHITE));
        painter.line_segment([me, middle(aim)], egui::Stroke::new(1.0, aim_colour.gamma_multiply(0.6)));
        let tip = |text: &str, at: egui::Pos2| {
            painter.text(at, egui::Align2::CENTER_BOTTOM, text, egui::FontId::proportional(11.0), ui.visuals().text_color());
        };
        tip("caster", egui::pos2(me.x, me.y - w / 4.0 - 1.0));
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            // (Back from the diamonds: u along x - y, v along x + y.)
            let u = (p.x - middle((0, 0)).x) / (w / 2.0);
            let v = (p.y - middle((0, 0)).y) / (w / 4.0);
            let t = (((u + v) / 2.0).round() as i32, ((v - u) / 2.0).round() as i32);
            if t != (0, 0) {
                self.aim = Some(t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustpg2d_engine::skills::Area;

    fn spell(range: SpellRange, shape: Shape, feet: u32) -> SpellDef {
        let mut d = SpellDef::new("s", "S", "", Default::default());
        d.range = range;
        d.area = Some(Area { shape, feet });
        d
    }

    #[test]
    fn the_tiles_drawn_are_the_ones_a_fight_hits() {
        // Burning Hands: a 15 ft cone from the caster, straight ahead: 3 tiles long, widening.
        let cone = spell(SpellRange::Caster, Shape::Cone, 15);
        let aim = default_aim(&cone);
        assert_eq!(aim, (1, 0));
        let hit = tiles(&cone, aim);
        assert!(hit.iter().all(|t| t.0 > 0), "nothing behind the caster: {hit:?}");
        assert!(hit.contains(&(1, 0)) && hit.contains(&(3, 0)) && hit.contains(&(3, 1)) && !hit.contains(&(4, 0)), "{hit:?}");
        assert_eq!(hit, cone.area_tiles((0, 0), (1, 0)));
        // Turned toward a diagonal tile: as many tiles (two more where tiles tie), a solid wedge
        // the same on both sides of the aim, and still what a fight hits.
        let diagonal = tiles(&cone, (1, 1));
        assert_eq!(diagonal, cone.area_tiles((0, 0), (1, 1)));
        assert!((11..=13).contains(&diagonal.len()), "{diagonal:?}");
        assert!(diagonal.iter().all(|&(x, y)| diagonal.contains(&(y, x)) && x + y > 0), "{diagonal:?}");
        for t in [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2), (3, 1), (1, 3)] {
            assert!(diagonal.contains(&t), "{t:?} in {diagonal:?}");
        }
        // Fireball: a 20 ft sphere 150 ft away is drawn just past its area, around the aimed tile.
        let ball = spell(SpellRange::Feet(150), Shape::Sphere, 20);
        let aim = default_aim(&ball);
        assert_eq!(aim, (6, 0));
        let hit = tiles(&ball, aim);
        assert!(hit.contains(&(6, 0)) && hit.contains(&(10, 0)) && hit.contains(&(2, 0)) && !hit.contains(&(0, 0)), "{hit:?}");
        assert!(!out_of_range(&ball, aim) && out_of_range(&ball, (31, 0)));
        // Thunderwave: a 15 ft cube from the caster stands in front of it, not around it.
        let cube = spell(SpellRange::Caster, Shape::Cube, 15);
        let hit = tiles(&cube, (0, 1));
        assert_eq!(hit.len(), 9);
        assert!(!hit.contains(&(0, 0)) && hit.contains(&(0, 1)) && hit.contains(&(0, 3)), "{hit:?}");
        // A line turned toward a diagonal tile.
        let bolt = spell(SpellRange::Caster, Shape::Line, 100);
        let hit = tiles(&bolt, (1, 1));
        assert!(hit.contains(&(5, 5)) && hit.contains(&(14, 14)) && !hit.contains(&(5, 0)), "{hit:?}");
        // (One tile wide and as many tiles as straight ahead: the diagonal's own tiles.)
        assert!(!hit.contains(&(5, 4)) && !hit.contains(&(4, 5)) && hit.contains(&(20, 20)) && hit.len() == 20, "{hit:?}");
    }

    #[test]
    fn the_script_aims_and_says_what_is_covered() {
        let dir = std::env::temp_dir().join(format!("rustpg2d-spellshop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        ws.new_def(rustpg2d_engine::refactor::RefKind::Spell, "cone").unwrap();
        let mut v = ws.def_value(rustpg2d_engine::refactor::RefKind::Spell, "cone").unwrap();
        v["range"] = serde_json::json!("Caster");
        v["area"] = serde_json::json!({"shape": "Cone", "feet": 15});
        ws.set_def_value(rustpg2d_engine::refactor::RefKind::Spell, "cone", v).unwrap();
        let mut stage = SpellStage::default();
        assert_eq!(stage.status(&ws, "cone"), "cone shape=cone size=15ft range=self tiles=11 aim=1,0");
        stage.word(&mut ws, "cone", &["aim".into(), "0".into(), "-1".into()]).unwrap();
        assert!(stage.status(&ws, "cone").ends_with("aim=0,-1"));
        assert!(tiles(ws.project.db.spell("cone").unwrap(), (0, -1)).iter().all(|t| t.1 < 0));
        assert!(stage.word(&mut ws, "cone", &["aim".into(), "0".into(), "0".into()]).is_err());
        stage.word(&mut ws, "cone", &["aim".into(), "-".into()]).unwrap();
        assert!(stage.status(&ws, "cone").ends_with("aim=1,0"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
