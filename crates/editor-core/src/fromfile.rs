//! New definitions from files: a 3D model or a picture dropped into the editor becomes a prop
//! that shows it, a picture a texture, a sound file a sound. The file is copied into the
//! project (its folder for that kind of art), the definition is made around it.

use std::path::Path;

use rustpg_engine::refactor::RefKind;

use crate::Workspace;

/// What a file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// A 3D model (`.glb`).
    Model,
    /// A picture (`.png`; `.jpg`, `.jpeg` and `.webp` are taken as PNG copies).
    Picture,
    /// A sound (`.ogg`, `.wav`).
    Sound,
    /// A font (`.ttf`, `.otf`).
    Font,
}

impl FileKind {
    pub fn of(file: &Path) -> Option<FileKind> {
        match file.extension()?.to_str()?.to_lowercase().as_str() {
            "glb" => Some(FileKind::Model),
            "png" | "jpg" | "jpeg" | "webp" => Some(FileKind::Picture),
            "ogg" | "wav" => Some(FileKind::Sound),
            "ttf" | "otf" => Some(FileKind::Font),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FileKind::Model => "a 3D model",
            FileKind::Picture => "a picture",
            FileKind::Sound => "a sound",
            FileKind::Font => "a font",
        }
    }

    /// The kinds of definitions such a file can become, the likeliest first.
    pub fn makes(self) -> &'static [RefKind] {
        match self {
            FileKind::Model => &[RefKind::Prop, RefKind::Model],
            FileKind::Picture => &[RefKind::Prop, RefKind::Texture, RefKind::Material],
            FileKind::Sound => &[RefKind::Sound],
            FileKind::Font => &[RefKind::Font],
        }
    }
}

/// What a new definition of `kind` made from `file` will be, in words (None: that kind can't
/// be made from such a file).
pub fn what_it_makes(kind: RefKind, file: &Path) -> Option<&'static str> {
    match (kind, FileKind::of(file)?) {
        (RefKind::Prop, FileKind::Model) => Some("A prop that shows this 3D model, standing on the ground in the middle of its footprint, one tile wide. Its pictures for lists are drawn from the model."),
        (RefKind::Model, FileKind::Model) => Some("A 3D model for characters: a figure with its skeleton and clips, or an animal or monster that takes a rig template's. Its tab says what is missing and offers the fixes."),
        (RefKind::Prop, FileKind::Picture) => Some("A prop with this picture, standing on its lower edge, and the texture that holds the picture. A large picture is shown smaller (the texture's scale)."),
        (RefKind::Texture, FileKind::Picture) => Some("A texture of this picture as one frame: set the frame's size in its form when it holds several (a sprite sheet)."),
        (RefKind::Sound, FileKind::Sound) => Some("A sound that plays this file."),
        (RefKind::Material, FileKind::Picture) => Some("Ground to paint with, this picture repeated over it: one that joins itself at its edges (up to 1024 px wide and high). Its tab paints it and sets its edge."),
        (RefKind::Font, FileKind::Font) => Some("A font of this file for the game's texts (which texts use it: the Look & feel page). A pixel font: set the size it is drawn for in its form."),
        _ => None,
    }
}

/// The picture endings a file can have (the game reads PNG: the others are taken as PNG copies).
pub const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// A picture's file as the project keeps it: a PNG as it is (when it is in the project already, where
/// it is), a JPEG or WebP picture decoded and written as a PNG of the same name into `subdir`
/// (another name when one of that name is there and differs). The path relative to the project.
pub fn import_picture(root: &Path, file: &Path, subdir: &str) -> Result<String, String> {
    let png = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if png {
        return crate::files::import_asset(root, file, subdir).map_err(|e| format!("{e:#}"));
    }
    let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
    let picture = image::load_from_memory(&bytes).map_err(|e| format!("{}: not a picture the editor can read ({e})", file.display()))?.into_rgba8();
    let mut out = Vec::new();
    picture.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| format!("{}: {e}", file.display()))?;
    let dir = root.join(subdir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "picture".into());
    let mut name = format!("{stem}.png");
    let mut n = 2;
    while dir.join(&name).exists() && std::fs::read(dir.join(&name)).ok().as_deref() != Some(&out[..]) {
        name = format!("{stem}_{n}.png");
        n += 1;
    }
    crate::files::write_file(dir.join(&name), &out).map_err(|e| format!("writing {name}: {e}"))?;
    Ok(format!("{subdir}/{name}"))
}

/// A picture's pixels, whatever of [`PICTURES`] it is.
fn read_picture(file: &Path) -> Result<rustpg_engine::imageio::Rgba, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
    if let Ok(p) = rustpg_engine::imageio::Rgba::decode(&bytes) {
        return Ok(p);
    }
    let p = image::load_from_memory(&bytes).map_err(|e| format!("{}: not a picture the editor can read ({e})", file.display()))?.into_rgba8();
    Ok(rustpg_engine::imageio::Rgba { w: p.width(), h: p.height(), px: p.into_raw() })
}

/// "old_oak-tree 2.png" -> "Old oak tree 2": a file's name as a name to start with.
pub fn name_from_file(file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut name: String = stem.chars().map(|c| if c == '_' || c == '-' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(f) = name.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    name
}

/// How many image pixels a world pixel of a picture this wide gets: pixel art (up to three
/// tiles wide) is shown as it is, larger pictures at most about three tiles wide.
fn scale_for(width: u32) -> u32 {
    width.div_ceil(96).clamp(1, 16)
}

/// How wide a picture stands on the ground, in its pixels: the span of what is painted in its
/// lowest part (a tree's trunk, not its crown; a crate's whole width). The picture's width
/// when nothing is painted.
fn foot_width(p: &rustpg_engine::imageio::Rgba) -> u32 {
    let painted = |x: u32, y: u32| p.get(x as i32, y as i32)[3] > 40;
    let rows: Vec<u32> = (0..p.h).filter(|&y| (0..p.w).any(|x| painted(x, y))).collect();
    let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else { return p.w };
    // (The lowest eighth of what is painted, a few rows at least.)
    let from = bottom.saturating_sub(((bottom - top) / 8).max(2)).max(top);
    let xs: Vec<u32> = (0..p.w).filter(|&x| (from..=bottom).any(|y| painted(x, y))).collect();
    match (xs.first(), xs.last()) {
        (Some(a), Some(b)) => b - a + 1,
        _ => p.w,
    }
}

impl Workspace {
    /// A new definition of `kind` called `name` from `file` (copied into the project). One
    /// step of the history, saved when the project is (only the files are in its folder at
    /// once).
    /// Returns its id.
    pub fn make_from_file(&mut self, kind: RefKind, file: &Path, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("it needs a name".into());
        }
        let what = FileKind::of(file).ok_or_else(|| format!("{} is no 3D model (.glb), picture (.png, .jpg, .webp), sound (.ogg, .wav) or font (.ttf, .otf)", file.display()))?;
        if what_it_makes(kind, file).is_none() {
            return Err(format!("{} can't become a {}: it can become {}", what.label(), kind.label().to_lowercase(), what.makes().iter().map(|k| format!("a {}", k.label().to_lowercase())).collect::<Vec<_>>().join(" or ")));
        }
        if !file.is_file() {
            return Err(format!("there is no file {}", file.display()));
        }
        let root = self.project.root.clone();
        let label = format!("New {} from {}: {name}", kind.label().to_lowercase(), file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default());
        let set = |ws: &mut Workspace, kind: RefKind, id: &str, change: &dyn Fn(&mut serde_json::Value)| -> Result<(), String> {
            let mut value = ws.def_value(kind, id).ok_or_else(|| format!("{id} could not be made"))?;
            change(&mut value);
            ws.set_def_value(kind, id, value)
        };
        let id = match (kind, what) {
            (RefKind::Sound, _) => {
                let rel = crate::files::import_asset(&root, file, "sounds").map_err(|e| format!("{e:#}"))?;
                let id = self.make_def(kind, name, None)?;
                set(self, kind, &id, &|v| v["file"] = rel.clone().into())?;
                id
            }
            (RefKind::Font, _) => {
                let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
                rustpg_engine::fonts::Coverage::of(&bytes).ok_or_else(|| format!("{} is no font the game can read (TTF or OTF)", file.display()))?;
                let rel = crate::files::import_asset(&root, file, "fonts").map_err(|e| format!("{e:#}"))?;
                let id = self.make_def(kind, name, None)?;
                set(self, kind, &id, &|v| v["file"] = rel.clone().into())?;
                id
            }
            (RefKind::Material, _) => {
                let picture = read_picture(file)?;
                if picture.w > 1024 || picture.h > 1024 {
                    return Err(format!("the picture is {} x {} px: ground takes up to 1024 x 1024", picture.w, picture.h));
                }
                let rel = import_picture(&root, file, "materials")?;
                let id = self.make_def(kind, name, None)?;
                set(self, kind, &id, &|v| v["texture"] = rel.clone().into())?;
                id
            }
            (_, FileKind::Picture) => {
                let picture = read_picture(file)?;
                let rel = import_picture(&root, file, "textures")?;
                let scale = scale_for(picture.w);
                // The sheet: the whole picture as one frame. (Made with its picture at once: a
                // new sheet's placeholder picture would be looked for when the art is read.)
                let base = if kind == RefKind::Texture { crate::defs::id_from_name(name) } else { format!("{}_picture", crate::defs::id_from_name(name)) };
                let sheet = rustpg_engine::refactor::unique_id(&base, |c| self.project.db.has(RefKind::Texture, c));
                let def = rustpg_engine::defs::TextureDef { scale, ..rustpg_engine::defs::TextureDef::new(&sheet, &rel, picture.w, picture.h) };
                self.set_def_value(RefKind::Texture, &sheet, serde_json::to_value(&def).map_err(|e| e.to_string())?)?;
                if kind == RefKind::Texture {
                    sheet
                } else {
                    // The prop: as wide on the ground as the foot of its picture, half as deep
                    // (the creator drags the corners in the workshop to what really stands there).
                    let id = self.make_def(RefKind::Prop, name, None)?;
                    let wide = ((foot_width(&picture) as f32 / scale as f32 / 4.0).round() * 4.0).clamp(8.0, 256.0);
                    let deep = ((wide / 2.0 / 4.0).round() * 4.0).max(8.0);
                    set(self, RefKind::Prop, &id, &|v| {
                        v["texture"]["texture"] = sheet.clone().into();
                        v["texture"]["frame"] = 0.into();
                        v["hitbox"] = serde_json::json!([wide, deep]);
                    })?;
                    id
                }
            }
            (RefKind::Model, FileKind::Model) => {
                let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
                rustpg_engine::model::Model::load(&bytes).map_err(|e| format!("{}: {e:#}", file.display()))?;
                let id = self.make_def(RefKind::Model, name, None)?;
                std::fs::create_dir_all(root.join("models")).map_err(|e| e.to_string())?;
                let mut rel = format!("models/{id}.glb");
                let mut n = 2;
                while root.join(&rel).exists() {
                    rel = format!("models/{id}_{n}.glb");
                    n += 1;
                }
                crate::files::write_file(root.join(&rel), &bytes).map_err(|e| format!("writing {rel}: {e}"))?;
                rustpg_engine::render::shared::forget(&root.join(&rel));
                // (Smaller where it can be: its texture as the game uses it.)
                let bytes = self.compact_file(&rel, true).map_err(|e| format!("{e:#}"))?;
                // Its animations take the clips whose names say what they are for.
                let clips = rustpg_engine::model::guess_clips(&rustpg_engine::model::clip_names(&bytes).unwrap_or_default());
                let clips = serde_json::to_value(&clips).map_err(|e| e.to_string())?;
                set(self, RefKind::Model, &id, &|v| {
                    v["file"] = rel.clone().into();
                    v["clips"] = clips.clone();
                })?;
                id
            }
            (_, FileKind::Model) => {
                let bytes = std::fs::read(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
                let (glb, size) = rustpg_engine::model::stand_on_ground(&bytes).map_err(|e| format!("{}: {e:#}", file.display()))?;
                let id = self.make_def(RefKind::Prop, name, None)?;
                std::fs::create_dir_all(root.join("models")).map_err(|e| e.to_string())?;
                let mut rel = format!("models/{id}_3d.glb");
                let mut n = 2;
                while root.join(&rel).exists() {
                    rel = format!("models/{id}_3d_{n}.glb");
                    n += 1;
                }
                crate::files::write_file(root.join(&rel), glb).map_err(|e| format!("writing {rel}: {e}"))?;
                rustpg_engine::render::shared::forget(&root.join(&rel));
                // One tile wide, as deep as the model is (`show_prop_model` sees to the depth).
                set(self, RefKind::Prop, &id, &|v| v["hitbox"] = serde_json::json!([32.0, 16.0]))?;
                self.show_prop_model(&id, &rel, size).map_err(|e| format!("{e:#}"))?;
                id
            }
            (_, FileKind::Sound) => return Err("a sound file becomes a sound".into()),
            (_, FileKind::Font) => return Err("a font file becomes a font".into()),
        };
        self.begin(&label);
        if what != FileKind::Model || kind == RefKind::Model {
            // (`show_prop_model` loaded the art again already.)
            self.reload_assets();
        }
        self.refresh_refs();
        self.stale = true;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                if e.file_name() != "saves" {
                    copy(&src, &dst);
                }
            } else {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
    }

    #[test]
    fn files_are_told_apart_and_named() {
        assert_eq!(FileKind::of(Path::new("/x/Old_Oak-tree 2.PNG")), Some(FileKind::Picture));
        assert_eq!(FileKind::of(Path::new("barrel.glb")), Some(FileKind::Model));
        assert_eq!(FileKind::of(Path::new("door.ogg")), Some(FileKind::Sound));
        assert_eq!(FileKind::of(Path::new("notes.txt")), None);
        assert_eq!(FileKind::of(Path::new("Old London.TTF")), Some(FileKind::Font));
        assert!(what_it_makes(RefKind::Font, Path::new("a.otf")).is_some() && what_it_makes(RefKind::Material, Path::new("a.png")).is_some());
        assert!(what_it_makes(RefKind::Font, Path::new("a.png")).is_none() && FileKind::Picture.makes().contains(&RefKind::Material));
        assert_eq!(name_from_file(Path::new("/x/old_oak-tree 2.png")), "Old oak tree 2");
        assert!(what_it_makes(RefKind::Prop, Path::new("a.glb")).is_some() && what_it_makes(RefKind::Texture, Path::new("a.glb")).is_none());
        assert!(what_it_makes(RefKind::Sound, Path::new("a.png")).is_none());
        assert_eq!((scale_for(32), scale_for(96), scale_for(97), scale_for(512)), (1, 1, 2, 6));
    }

    #[test]
    fn a_font_file_becomes_a_font_and_a_picture_ground() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-fromfile-font-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("game");
        std::fs::create_dir_all(&project).unwrap();
        crate::files::create_project(&project).unwrap();
        let mut ws = Workspace::new(project.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        // A font from outside the project: copied into fonts/, the definition names it.
        let font = dir.join("Old Hand.ttf");
        std::fs::copy(root.join("assets/starter_library/fonts/monogram.ttf"), &font).unwrap();
        let id = ws.make_from_file(RefKind::Font, &font, &name_from_file(&font)).unwrap();
        ws.history_frame(None);
        let def = ws.project.db.font(&id).unwrap().clone();
        assert_eq!((id.as_str(), def.name.as_str(), def.file.as_str()), ("old_hand", "Old Hand", "fonts/Old Hand.ttf"));
        assert!(project.join("fonts/Old Hand.ttf").is_file());
        // What is no font is refused, and nothing is made of it.
        let fake = dir.join("fake.ttf");
        std::fs::write(&fake, b"not a font").unwrap();
        assert!(ws.make_from_file(RefKind::Font, &fake, "Fake").unwrap_err().contains("no font"));
        assert!(ws.project.db.fonts.len() == 1 && !project.join("fonts/fake.ttf").exists());
        // A picture as ground: copied into materials/; one too large for ground is refused.
        let grass = dir.join("moss.png");
        std::fs::write(&grass, rustpg_engine::imageio::Rgba::new(64, 64).encode().unwrap()).unwrap();
        let id = ws.make_from_file(RefKind::Material, &grass, "Moss").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.project.db.material(&id).map(|m| m.texture.as_str()), Some("materials/moss.png"));
        let big = dir.join("big.png");
        std::fs::write(&big, rustpg_engine::imageio::Rgba::new(2048, 64).encode().unwrap()).unwrap();
        assert!(ws.make_from_file(RefKind::Material, &big, "Big").unwrap_err().contains("1024"));
        // Each was a step: undone, the moss is gone (its file stays, as files do).
        ws.undo().unwrap();
        assert!(ws.project.db.material("moss").is_none() && ws.project.db.font("old_hand").is_some());
        // A JPEG and a WebP picture: taken as PNG copies of the same pixels (a JPEG's roughly).
        let mut img = image::RgbaImage::new(48, 40);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = if x < 24 { image::Rgba([200, 40, 40, 255]) } else { image::Rgba([40, 40, 200, 255]) };
        }
        let jpeg = dir.join("Red door.jpg");
        image::DynamicImage::ImageRgba8(img.clone()).into_rgb8().save_with_format(&jpeg, image::ImageFormat::Jpeg).unwrap();
        assert_eq!(FileKind::of(&jpeg), Some(FileKind::Picture));
        let id = ws.make_from_file(RefKind::Prop, &jpeg, &name_from_file(&jpeg)).unwrap();
        ws.history_frame(None);
        let sheet = ws.project.db.prop(&id).unwrap().texture.texture.clone();
        let sheet = ws.project.db.textures.iter().find(|s| s.id == sheet).unwrap();
        assert_eq!((sheet.image.as_str(), sheet.frame_w, sheet.frame_h), ("textures/Red door.png", 48, 40));
        let png = rustpg_engine::imageio::Rgba::decode(&std::fs::read(project.join("textures/Red door.png")).unwrap()).expect("a PNG");
        let [r, _, b, a] = png.get(4, 4);
        assert!(r > 150 && b < 90 && a == 255, "{:?}", png.get(4, 4));
        assert!(!project.join("textures/Red door.jpg").exists());
        let webp = dir.join("tiles.webp");
        img.save_with_format(&webp, image::ImageFormat::WebP).unwrap();
        let id = ws.make_from_file(RefKind::Material, &webp, "Tiles").unwrap();
        assert_eq!(ws.project.db.material(&id).map(|m| m.texture.as_str()), Some("materials/tiles.png"));
        let png = rustpg_engine::imageio::Rgba::decode(&std::fs::read(project.join("materials/tiles.png")).unwrap()).unwrap();
        assert_eq!((png.w, png.h, png.get(30, 3)), (48, 40, [40, 40, 200, 255]), "lossless WebP: the same pixels");
        // What only says it is a picture is refused in words.
        let fake = dir.join("fake.jpg");
        std::fs::write(&fake, b"no picture").unwrap();
        assert!(ws.make_from_file(RefKind::Texture, &fake, "Fake").unwrap_err().contains("not a picture"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_picture_a_model_and_a_sound_become_definitions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join(format!("rustpg-fromfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("game");
        copy(&root.join("example_project"), &project);
        let mut ws = Workspace::new(project.clone(), crate::Gpu::No).unwrap();
        ws.history_frame(None);
        let before = ws.project.db.clone();
        // A picture from outside the project, four tiles wide: a prop standing on it and its sheet.
        let outside = dir.join("Stone_arch.png");
        let mut img = rustpg_engine::imageio::Rgba::new(128, 96);
        for y in 0..96 {
            for x in 0..128 {
                // (An arch: a beam on two legs that stand at its ends.)
                if y < 24 || !(16..112).contains(&x) {
                    img.set(x, y, [200, 190, 180, 255]);
                }
            }
        }
        std::fs::write(&outside, img.encode().unwrap()).unwrap();
        let id = ws.make_from_file(RefKind::Prop, &outside, &name_from_file(&outside)).unwrap();
        ws.history_frame(None);
        assert_eq!(id, "stone_arch");
        let prop = ws.project.db.prop(&id).unwrap().clone();
        assert_eq!((prop.name.as_str(), prop.texture.texture.as_str(), prop.hitbox), ("Stone arch", "stone_arch_picture", [64.0, 32.0]));
        let sheet = ws.project.db.textures.iter().find(|s| s.id == "stone_arch_picture").unwrap();
        assert_eq!((sheet.image.as_str(), sheet.frame_w, sheet.frame_h, sheet.scale), ("textures/Stone_arch.png", 128, 96, 2));
        assert!(project.join("textures/Stone_arch.png").is_file());
        assert_eq!(ws.timeline.done.len(), 1, "{:?}", ws.timeline.done.iter().map(|c| &c.label).collect::<Vec<_>>());
        assert_eq!(ws.timeline.done[0].label, "New prop from Stone_arch.png: Stone arch");
        // Undone, the definitions are as they were (the copied file stays: unused files are cleaned up elsewhere).
        ws.undo().unwrap();
        assert!(ws.project.db == before);
        // A tree stands on its trunk, not on the width of its crown.
        let mut tree = rustpg_engine::imageio::Rgba::new(64, 80);
        for y in 0..80 {
            for x in 0..64 {
                if y < 50 || (26..38).contains(&x) {
                    tree.set(x, y, [60, 130, 60, 255]);
                }
            }
        }
        assert_eq!(foot_width(&tree), 12);
        assert_eq!(foot_width(&rustpg_engine::imageio::Rgba::new(40, 40)), 40, "nothing painted: its width");
        let oak = dir.join("oak.png");
        std::fs::write(&oak, tree.encode().unwrap()).unwrap();
        let id = ws.make_from_file(RefKind::Prop, &oak, "Young oak").unwrap();
        ws.history_frame(None);
        assert_eq!(ws.project.db.prop(&id).unwrap().hitbox, [12.0, 8.0]);
        // The same picture as a sheet of its own.
        let sheet = ws.make_from_file(RefKind::Texture, &outside, "Arch tiles").unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.textures.iter().any(|s| s.id == sheet && s.frame_w == 128) && ws.project.db.prop("arch_tiles").is_none());
        // A 3D model of the project: a prop showing it, as deep as the model is.
        // (One file by name: whichever the folder lists first may be a rug, flat on the ground.)
        let glb = project.join("models/anvil_3d.glb");
        assert!(glb.is_file(), "the example has the anvil's model");
        let model = dir.join("crate.glb");
        std::fs::copy(&glb, &model).unwrap();
        let id = ws.make_from_file(RefKind::Prop, &model, "Old crate").unwrap();
        ws.history_frame(None);
        let prop = ws.project.db.prop(&id).unwrap();
        assert_eq!(id, "old_crate");
        assert!(!prop.model.is_empty() && ws.project.db.model(&prop.model).is_some_and(|m| m.file == "models/old_crate_3d.glb" && m.height > 4.0));
        assert!(project.join("models/old_crate_3d.glb").is_file() && prop.hitbox[0] == 32.0 && prop.hitbox[1] >= 16.0);
        // It is a change like the others: nothing was saved for it, and undone it is gone.
        assert!(ws.is_dirty() && rustpg_engine::project::Project::load(&project).unwrap().db.prop("old_crate").is_none());
        ws.undo().unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.prop("old_crate").is_none() && !ws.project.db.models.iter().any(|m| m.file == "models/old_crate_3d.glb"));
        ws.redo().unwrap();
        ws.history_frame(None);
        assert!(ws.project.db.prop("old_crate").is_some_and(|p| !p.model.is_empty()));
        // A figure's file as a 3D model for characters: its animations take the clips named for them.
        let figure = dir.join("scratch-figure.glb");
        // (The four-legged rig template's file holds its clips: Walk, Idle, Attack, Hurt.)
        std::fs::copy(project.join(&ws.project.db.model("rig_quadruped").unwrap().file), &figure).unwrap();
        let id = ws.make_from_file(RefKind::Model, &figure, "Scratch figure").unwrap();
        ws.history_frame(None);
        let m = ws.project.db.model(&id).unwrap();
        assert_eq!((id.as_str(), m.name.as_str(), m.file.as_str()), ("scratch_figure", "Scratch figure", "models/scratch_figure.glb"));
        assert!(project.join("models/scratch_figure.glb").is_file() && ws.project.db.prop("scratch_figure").is_none());
        assert!(["walk", "idle", "attack", "hurt"].iter().all(|a| m.clip_of(a).is_some()), "{:?}", m.clips);
        assert!(ws.make_from_file(RefKind::Model, &outside, "X").is_err(), "a picture is no 3D model");
        // A sound; and what can't be.
        let ogg = std::fs::read_dir(project.join("sounds")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "ogg")).expect("the example has sounds");
        let sound = dir.join("creak.ogg");
        std::fs::copy(&ogg, &sound).unwrap();
        let id = ws.make_from_file(RefKind::Sound, &sound, "Door creak").unwrap();
        assert!(ws.project.db.sounds.iter().any(|s| s.id == id && s.file == "sounds/creak.ogg"));
        assert!(ws.make_from_file(RefKind::Sound, &outside, "X").is_err());
        assert!(ws.make_from_file(RefKind::Prop, &dir.join("missing.png"), "X").is_err());
        assert!(ws.make_from_file(RefKind::Prop, &outside, " ").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
