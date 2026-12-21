//! The icons of a project packed into one texture (or a few, 2048 pixels each way at most): items',
//! spells', achievements' icons, characters' portraits, vehicles' pictures and weapons' shots, each
//! a picture file of its own ([`crate::icons`]). Made when the project's art is loaded: the files
//! are read and decoded side by side on threads ([`super::loading::run_side_by_side`]) and laid on
//! rows of a page, then the main thread makes the page's texture. An inventory full of icons is then
//! drawn from one texture. The texture detail leaves the icons whole (no levels left out).

use std::collections::HashMap;

use gfx::prelude::*;

use crate::project::Project;

/// The widest and tallest page.
pub const PAGE_SIDE: u32 = 2048;

/// Clear pixels between two icons on a page (filtered drawing never mixes in a neighbour).
const GAP: u32 = 2;

/// The name the built-in stand-in is kept under (no file is named so).
const STAND_IN: &str = "\0stand-in";

/// How many pictures the engine draws itself: the stand-in and [`crate::icons::BODY_ICON`].
const BUILT_IN: usize = 2;

/// A page: its texture and, in the editor and its Play tab, its picture in memory.
pub struct Page {
    pub texture: Texture2D,
    pub image: Option<Image>,
}

/// Where an icon is: its page and its place there (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub page: usize,
    pub src: Rect,
}

/// The packed icons (see the module's notes).
#[derive(Default)]
pub struct Icons {
    pub pages: Vec<Page>,
    spots: HashMap<String, Spot>,
    /// Icons that were read (the stand-in not counted).
    pub count: usize,
    /// What the last [`Icons::load`] took, in milliseconds.
    pub millis: f64,
}

/// The built-in stand-in for a definition without an icon (or whose file is missing): a dim square
/// with a lighter frame.
fn stand_in() -> Image {
    let n = crate::icons::NEW_SIDE as u16;
    let mut img = Image::gen_image_color(n, n, Color::new(0.0, 0.0, 0.0, 0.0));
    for y in 3..n as u32 - 3 {
        for x in 3..n as u32 - 3 {
            let edge = x < 5 || y < 5 || x >= n as u32 - 5 || y >= n as u32 - 5;
            img.set_pixel(x, y, if edge { Color::from_rgba(150, 146, 136, 230) } else { Color::from_rgba(70, 68, 64, 170) });
        }
    }
    img
}

/// A dead party member's body as an item (the engine makes the item, no file names its icon): a shrouded body lying
/// on its side, head left, two cords round the linen, its shadow under it.
fn body_picture() -> Image {
    let n = crate::icons::NEW_SIDE;
    let mut img = Image::gen_image_color(n as u16, n as u16, Color::new(0.0, 0.0, 0.0, 0.0));
    // (Distances to the head's circle and to the shroud's tapering trunk, in pixels: below 0 inside.)
    let shape = |x: f32, y: f32| {
        let head = vec2(x - 7.0, y - 15.0).length() - 4.6;
        let (a, b, ra, rb) = (vec2(14.0, 17.0), vec2(27.5, 18.5), 6.2, 3.8);
        let t = ((vec2(x, y) - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        let trunk = (vec2(x, y) - (a + (b - a) * t)).length() - (ra + (rb - ra) * t);
        (head, trunk)
    };
    for y in 0..n {
        for x in 0..n {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (head, trunk) = shape(px, py);
            let d = head.min(trunk);
            let colour = if d <= 0.0 {
                let edge = d > -1.2 || (head < 0.0 && (head - trunk).abs() < 1.0 && px > 8.0);
                let cord = [18.0, 24.0].iter().any(|c: &f32| (px - c).abs() < 0.8);
                let lit = 0.82 + 0.18 * ((18.5 - py) / 8.0).clamp(0.0, 1.0);
                if edge {
                    Color::from_rgba(58, 50, 42, 255)
                } else if cord {
                    Color::from_rgba(120, 100, 74, 255)
                } else {
                    Color::from_rgba((214.0 * lit) as u8, (203.0 * lit) as u8, (176.0 * lit) as u8, 255)
                }
            } else if ((px - 17.0) / 14.5).powi(2) + ((py - 23.5) / 3.5).powi(2) <= 1.0 {
                Color::from_rgba(0, 0, 0, 90)
            } else {
                continue;
            };
            img.set_pixel(x, y, colour);
        }
    }
    img
}

/// Where a picture went: its page and its corner there.
type Placed = (usize, u32, u32);

/// Places `sizes` (width, height) on rows of pages of [`PAGE_SIDE`]: for each its page and corner,
/// and each page's size (its width the widest row's, its height its rows'). Taller first.
fn pack(sizes: &[(u32, u32)]) -> (Vec<Placed>, Vec<(u32, u32)>) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sizes[i].1), std::cmp::Reverse(sizes[i].0)));
    let mut out = vec![(0, 0, 0); sizes.len()];
    let mut pages: Vec<(u32, u32)> = Vec::new();
    let (mut page, mut x, mut y, mut row) = (0usize, 0u32, 0u32, 0u32);
    for i in order {
        let (w, h) = (sizes[i].0.min(PAGE_SIDE), sizes[i].1.min(PAGE_SIDE));
        if x + w > PAGE_SIDE {
            (x, y, row) = (0, y + row + GAP, 0);
        }
        if y + h > PAGE_SIDE {
            (page, x, y, row) = (page + 1, 0, 0, 0);
        }
        if pages.len() <= page {
            pages.push((0, 0));
        }
        out[i] = (page, x, y);
        pages[page] = (pages[page].0.max(x + w), pages[page].1.max(y + h));
        x += w + GAP;
        row = row.max(h);
    }
    (out, pages)
}

impl Icons {
    /// Reads every icon file the project names ([`crate::icons::files`]) on up to `threads` threads
    /// and packs them; `keep`: the pages' pictures stay in memory (the editor). What didn't load is
    /// said in `errors` (the stand-in is drawn for it).
    pub fn load(project: &Project, threads: usize, keep: bool, errors: &mut Vec<String>) -> Icons {
        // (No drawing on this thread, e.g. an editor's test without a window: no textures to make.
        // The editor's own pictures of icons read the files.)
        if !gfx::ready() {
            return Icons::default();
        }
        let started = crate::sys::now_secs();
        let mut files = crate::icons::files(&project.db, &project.config);
        // (A placed character's own portrait is named in its map, which isn't read yet: every
        // picture in `icons/portraits/` comes too.)
        let portraits = format!("{}/{}", crate::icons::DIR, crate::icons::folder(crate::refactor::RefKind::Character).unwrap_or("portraits"));
        if let Ok(list) = crate::sys::files_in(&project.root.join(&portraits)) {
            let mut more: Vec<String> = list.iter().filter_map(|p| p.file_name()?.to_str().filter(|n| n.to_ascii_lowercase().ends_with(".png")).map(|n| format!("{portraits}/{n}"))).filter(|f| !files.contains(f)).collect();
            more.sort();
            files.extend(more);
        }
        let decoded = super::loading::run_side_by_side(&files, threads, &|rel| {
            crate::sys::read(&project.path(rel)).map_err(|e| e.to_string()).and_then(|b| Image::from_file_with_format(&b, None).map_err(|e| e.to_string())).map_err(|e| format!("{}: {e}", project.path(rel).display()))
        });
        let mut pictures: Vec<(String, Image)> = vec![(STAND_IN.to_string(), stand_in()), (crate::icons::BODY_ICON.to_string(), body_picture())];
        for (rel, d) in files.into_iter().zip(decoded) {
            match d {
                Ok(img) if img.width as u32 <= PAGE_SIDE && img.height as u32 <= PAGE_SIDE && img.width > 0 => pictures.push((rel, img)),
                Ok(img) => errors.push(format!("{}: the icon is {} x {} pixels (at most {} x {})", project.path(&rel).display(), img.width, img.height, crate::icons::MAX_SIDE, crate::icons::MAX_SIDE)),
                Err(e) => errors.push(e),
            }
        }
        let mut icons = Icons::packed(pictures, keep);
        icons.millis = (crate::sys::now_secs() - started) * 1000.0;
        icons
    }

    /// The pictures laid on pages, their textures made.
    fn packed(pictures: Vec<(String, Image)>, keep: bool) -> Icons {
        let sizes: Vec<(u32, u32)> = pictures.iter().map(|(_, i)| (i.width as u32, i.height as u32)).collect();
        let (places, sizes_of_pages) = pack(&sizes);
        let mut images: Vec<Image> = sizes_of_pages.iter().map(|&(w, h)| Image::gen_image_color(w as u16, h as u16, Color::new(0.0, 0.0, 0.0, 0.0))).collect();
        let mut spots = HashMap::new();
        // (The built-in pictures not counted.)
        let count = pictures.len().saturating_sub(BUILT_IN);
        for ((rel, img), (page, x, y)) in pictures.into_iter().zip(places) {
            let to = &mut images[page];
            let (w, h) = ((img.width as u32).min(PAGE_SIDE), (img.height as u32).min(PAGE_SIDE));
            for row in 0..h {
                let from = (row * img.width as u32 * 4) as usize;
                let at = (((y + row) * to.width as u32 + x) * 4) as usize;
                to.bytes[at..at + w as usize * 4].copy_from_slice(&img.bytes[from..from + w as usize * 4]);
            }
            spots.insert(rel, Spot { page, src: Rect::new(x as f32, y as f32, w as f32, h as f32) });
        }
        let pages = images
            .into_iter()
            .map(|mut image| {
                // (Drawn filtered: clear pixels take the colour beside them, as a sheet's do.)
                image.bleed(2);
                let texture = Texture2D::from_image(&image);
                texture.set_filter(FilterMode::Linear);
                Page { texture, image: keep.then_some(image) }
            })
            .collect();
        Icons { pages, spots, count, millis: 0.0 }
    }

    /// The icon `file` (project-relative): its page's texture and its place there. None when no
    /// definition names it or it didn't load.
    pub fn get(&self, file: &str) -> Option<(&Texture2D, Rect)> {
        let s = self.spots.get(file).filter(|_| !file.is_empty())?;
        Some((&self.pages.get(s.page)?.texture, s.src))
    }

    /// [`Icons::get`], or the built-in stand-in.
    pub fn get_or_stand_in(&self, file: &str) -> Option<(&Texture2D, Rect)> {
        self.get(file).or_else(|| self.get(STAND_IN))
    }

    /// Where icon `file` is (its page and place), for pictures of it made from the page's image.
    pub fn spot(&self, file: &str) -> Option<Spot> {
        self.spots.get(file).copied()
    }

    /// Its size in pixels (= world pixels where it is drawn in the world: an item lying on the
    /// ground, a shot in flight).
    pub fn size(&self, file: &str) -> Option<Vec2> {
        self.spots.get(file).filter(|_| !file.is_empty()).map(|s| s.src.size())
    }

    /// `icons=N icon_pages=P icon_atlas=WxH[,WxH] icons_ms=MS` for `RUSTPG_PERF`.
    pub fn said(&self) -> String {
        let sizes: Vec<String> = self.pages.iter().map(|p| format!("{}x{}", p.texture.width(), p.texture.height())).collect();
        format!("icons={} icon_pages={} icon_atlas={} icons_ms={:.1}", self.count, self.pages.len(), sizes.join(","), self.millis)
    }

    /// The bytes its pages hold on the card and in memory.
    pub fn bytes(&self) -> (usize, usize) {
        (self.pages.iter().map(|p| p.texture.bytes()).sum(), self.pages.iter().filter_map(|p| p.image.as_ref()).map(|i| i.bytes.len()).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_packed_in_rows_onto_pages() {
        let (at, pages) = pack(&[(32, 32), (64, 64), (32, 32)]);
        assert_eq!(at, [(0, 66, 0), (0, 0, 0), (0, 100, 0)]);
        assert_eq!(pages, [(132, 64)]);
        // (A row full: the next row; a page full: the next page.)
        let many = vec![(32, 32); 64 * 60 + 1];
        let (at, pages) = pack(&many);
        assert_eq!(at[60], (0, 0, 34));
        assert_eq!(pages.len(), 2);
        assert!(pages.iter().all(|&(w, h)| w <= PAGE_SIDE && h <= PAGE_SIDE));
        assert_eq!(at.last().map(|a| a.0), Some(1));
    }
}
