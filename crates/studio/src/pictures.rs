//! Pictures of the projects for the home screen: the start map where the hero starts, drawn as
//! the map view draws it, when the project is left (closed, another opened, the editor quit) and
//! when it is saved while it has none yet. Kept beside the editor's settings
//! (`<config>/pictures/<hash of the project's place>.png`), shown beside each project under
//! *Worked on lately*.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use editor_core::filestamp::FileStamp;
use editor_core::Workspace;

/// How wide a picture is kept (pixels).
const WIDTH: u32 = 320;

/// The tiles around the start a picture shows.
const TILES: (u32, u32) = (14, 9);

/// Where the picture of the project at `place` (its file, else its folder) is kept.
pub fn file_for(place: &Path) -> Option<PathBuf> {
    let place = editor_core::project_file::canonical(place);
    let hash = rustpg_engine::hash::hex(&rustpg_engine::hash::sha256(place.display().to_string().as_bytes()));
    Some(editor_core::files::pictures_dir()?.join(format!("{}.png", &hash[..16])))
}

/// Draws the open project's start map around the hero's start and keeps it as its picture.
/// Needs a graphics device (not in tests) and a start map. The map open before stays the one
/// worked on.
pub fn take(ws: &mut Workspace) -> Result<PathBuf, String> {
    if !ws.project_open {
        return Err("no project is open".into());
    }
    let file = file_for(&ws.project_location()).ok_or("the editor keeps no settings here")?;
    let start = ws.project.config.start_map.clone();
    if !ws.maps.contains(&start) {
        return Err(format!("the project has no start map ({start})"));
    }
    let before = ws.doc.as_ref().map(|d| d.map.name.clone());
    ws.open_map(&start);
    let spec = {
        let map = &ws.doc.as_ref().ok_or("the start map can't be opened")?.map;
        let spawn = ws.project.config.start_spawn.as_str();
        let (cx, cy) = map.spawn_point(spawn).or_else(|| map.zones.iter().find(|z| matches!(z.kind, rustpg_engine::map::ZoneKind::Spawn))).map_or((map.width / 2, map.height / 2), |z| (z.x + z.w / 2, z.y + z.h / 2));
        let (w, h) = (TILES.0.min(map.width), TILES.1.min(map.height));
        let x = cx.saturating_sub(w / 2).min(map.width.saturating_sub(w));
        let y = cy.saturating_sub(h / 2).min(map.height.saturating_sub(h));
        editor_core::mcp::exec::ShotSpec { rect: Some((x, y, w, h)), zoom: Some(0.6), grid: None, collision: None, zones: None, text: String::new() }
    };
    let shot = crate::mapview::MapView::shot(ws, &spec);
    if let Some(m) = before.filter(|m| *m != start) {
        ws.open_map(&m);
    }
    let img = shot?;
    let small = img.resized(WIDTH, (img.h * WIDTH / img.w.max(1)).max(1));
    let png = small.encode().map_err(|e| e.to_string())?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    editor_core::files::write_file(&file, png).map_err(|e| e.to_string())?;
    Ok(file)
}

/// The pictures shown on the home screen, read once each (again when the file changed).
#[derive(Default)]
pub struct Shown {
    pictures: HashMap<PathBuf, (FileStamp, Option<egui::TextureHandle>)>,
}

impl Shown {
    /// The picture of the project at `place`, when it has one.
    pub fn of(&mut self, ctx: &egui::Context, place: &Path) -> Option<egui::TextureHandle> {
        let file = file_for(place)?;
        if !self.pictures.get_mut(&file).is_some_and(|(stamp, _)| stamp.still_kept(&file)) {
            let stamp = FileStamp::of(&file);
            let img = std::fs::read(&file).ok().and_then(|bytes| rustpg_engine::imageio::Rgba::decode(&bytes).ok());
            let loaded = img.map(|img| {
                let color = egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.px);
                ctx.load_texture(format!("project picture {}", file.display()), color, egui::TextureOptions::LINEAR)
            });
            self.pictures.insert(file.clone(), (stamp, loaded));
        }
        self.pictures.get(&file).and_then(|(_, picture)| picture.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_project_has_a_picture_file_of_its_own_beside_the_settings() {
        let base = std::env::temp_dir().join(format!("rustpg-pictures-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        let a = file_for(Path::new("/games/a.rpgproject")).unwrap();
        let b = file_for(Path::new("/games/b.rpgproject")).unwrap();
        assert!(a != b && a.starts_with(base.join("config").join("pictures")) && a.extension().is_some_and(|e| e == "png"));
        assert_eq!(a, file_for(Path::new("/games/a.rpgproject")).unwrap());
        // Without a graphics device there is no picture, and nothing is written.
        let dir = base.join("game");
        editor_core::files::create_project(&dir).unwrap();
        let mut ws = Workspace::new(dir.clone(), editor_core::Gpu::No).unwrap();
        assert!(take(&mut ws).is_err());
        assert!(!file_for(&dir).unwrap().exists());
        editor_core::files::config_dir_here(None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_home_screen_picture_written_again_at_once_is_read_again() {
        let base = std::env::temp_dir().join(format!("rustpg-pictures-again-{}", std::process::id()));
        editor_core::files::config_dir_here(Some(base.join("config")));
        editor_core::filestamp::coarse_clock_here(true);
        let place = Path::new("/games/again.rpgproject");
        let file = file_for(place).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let (ctx, mut shown) = (egui::Context::default(), Shown::default());
        assert!(shown.of(&ctx, place).is_none(), "none yet");
        let (one, other) = crate::thumbs::tests::two_pictures();
        std::fs::write(&file, one).unwrap();
        let first = shown.of(&ctx, place).unwrap().id();
        assert_eq!(shown.of(&ctx, place).unwrap().id(), first, "read once");
        crate::thumbs::tests::rewrite_at_once(&file, &other);
        assert_ne!(shown.of(&ctx, place).unwrap().id(), first, "the new one");
        std::fs::remove_file(&file).unwrap();
        assert!(shown.of(&ctx, place).is_none(), "gone");
        let _ = std::fs::remove_dir_all(base);
    }
}
