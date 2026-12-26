//! The pictures of buildings packed into one texture: a building's own ([`Atlas::pack`]), or a page many buildings show
//! ([`Pages`]: laid out from the definitions alone, so shapes are made before a picture is read).

use super::*;

/// The pictures a building uses, packed into one texture.
pub(super) struct Atlas {
    /// Per entry: its rectangle in the atlas (pixels) and its world size (units).
    pub(super) cells: Vec<(Rect, Vec2)>,
    /// The texture's size (pixels).
    pub(super) size: Vec2,
    /// The texture itself; None for a shared page ([`Pages`]).
    pub(super) image: Option<Image>,
}

/// The border around each picture in a building's atlas (pixels): filtered drawing, supersampled
/// and with mipmaps, reads a few pixels around the one it draws.
const PAD: i32 = 4;
/// The most picture pixels a world pixel of a building keeps in its atlas: about what the closest
/// view on a large screen draws (a figure's upright pixel at 4 screen pixels). A finer picture (the painted
/// buildings come at 8) is halved on the way in: nothing drawn shows the difference, and an atlas
/// four times the size is as much more to pack, to mipmap and to keep on the graphics card for
/// every building.
const DENSITY: f32 = 4.0;
/// The longest side of a shared page (pixels): what every graphics device takes.
const PAGE: u32 = 4096;

/// `picture` with at most [`DENSITY`] pixels a world pixel: a finer one halved until it has.
pub(super) fn at_density((mut img, size): Picture) -> Picture {
    while img.width as f32 >= size.x * DENSITY * 2.0 && img.height as f32 >= size.y * DENSITY * 2.0 && img.width >= 2 && img.height >= 2 {
        img = img.half();
    }
    (img, size)
}

/// The size [`at_density`] brings a picture of `w` x `h` pixels showing `size` world pixels to.
fn size_at_density(mut w: u32, mut h: u32, size: Vec2) -> (u32, u32) {
    while w as f32 >= size.x * DENSITY * 2.0 && h as f32 >= size.y * DENSITY * 2.0 && w >= 2 && h >= 2 {
        (w, h) = (w / 2, h / 2);
    }
    (w, h)
}

/// An entry of a building's atlas: a picture, or a plain colour where it has none (or it can't be read).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Pic {
    /// The texture, frame and size in frames ("" = none).
    pub(super) key: (String, u32, u32, u32),
    pub(super) colour: [u8; 4],
    /// Darkened (the boards along a roof without a picture of their own).
    pub(super) dark: bool,
    /// Repeated over walls and roofs: its border continues it from the other side (no seam where two copies meet); the
    /// rest (doors, windows) are stretched once and repeat their own edge.
    pub(super) tiled: bool,
}

impl Pic {
    pub(super) fn of(sp: &TextureRef, colour: [u8; 4], tiled: bool) -> Pic {
        // (A named picture is one entry wherever it is shown: the colour it has where it can't be read is no part of it.)
        let (key, colour) = if sp.is_empty() { (Default::default(), colour) } else { ((sp.texture.clone(), sp.frame, sp.w, sp.h), [140, 130, 120, 255]) };
        Pic { key, colour, dark: false, tiled }
    }

    pub(super) fn reference(&self) -> Option<TextureRef> {
        (!self.key.0.is_empty()).then(|| TextureRef { texture: self.key.0.clone(), frame: self.key.1, w: self.key.2, h: self.key.3 })
    }

    /// The picture (read through `picture`) at the atlas's density, or its colour.
    fn image(&self, picture: &dyn Fn(&TextureRef) -> Option<Picture>) -> Picture {
        let (mut img, size) = at_density(self.reference().and_then(|r| picture(&r)).unwrap_or_else(|| {
            let c = self.colour;
            (Image::gen_image_color(4, 4, Color::from_rgba(c[0], c[1], c[2], c[3])), vec2(U, U))
        }));
        if self.dark {
            for px in img.bytes.as_chunks_mut::<4>().0 {
                for c in &mut px[..3] {
                    *c = (*c as f32 * 0.62) as u8;
                }
            }
        }
        (img, size)
    }
}

/// `sizes` (pixels) placed in rows in a texture of width `width`, each with its border: where each one's border begins,
/// and the height taken.
fn rows(sizes: &[(u32, u32)], width: u32) -> (Vec<(u32, u32)>, u32) {
    let p2 = 2 * PAD as u32;
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    let mut places = vec![(0, 0); sizes.len()];
    // (The tallest first: rows of pictures alike leave little empty.)
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse((sizes[i].1, sizes[i].0)));
    for i in order {
        let (w, h) = (sizes[i].0 + p2, sizes[i].1 + p2);
        if x + w > width {
            (x, y, row) = (0, y + row, 0);
        }
        places[i] = (x, y);
        x += w;
        row = row.max(h);
    }
    (places, y + row)
}

/// Copies `img` into `out` with its border's corner at `at`; its border goes on from the other side when `tiled`, else it
/// repeats its edge.
fn put(out: &mut Image, at: (u32, u32), img: &Image, tiled: bool) {
    let (w, h, aw) = (img.width as i32, img.height as i32, out.width as usize);
    let from_of = |v: i32, n: i32| if tiled { v.rem_euclid(n) } else { v.clamp(0, n - 1) };
    // (The picture's rows copied whole, the border pixel by pixel.)
    let w4 = w as usize * 4;
    for yy in -PAD..h + PAD {
        let from = from_of(yy, h) as usize * w4;
        let to = ((at.1 as i32 + PAD + yy) as usize * aw + at.0 as usize) * 4;
        for xx in (-PAD..0).chain(w..w + PAD) {
            let (f, t) = (from + from_of(xx, w) as usize * 4, to + (PAD + xx) as usize * 4);
            out.bytes[t..t + 4].copy_from_slice(&img.bytes[f..f + 4]);
        }
        let t = to + PAD as usize * 4;
        out.bytes[t..t + w4].copy_from_slice(&img.bytes[from..from + w4]);
    }
}

/// Where a picture of `size` pixels lies whose border begins at `at`.
fn inside(at: (u32, u32), size: (u32, u32)) -> Rect {
    Rect::new((at.0 as i32 + PAD) as f32, (at.1 as i32 + PAD) as f32, size.0 as f32, size.1 as f32)
}

impl Atlas {
    /// Packs `pics`, read through `picture`, in rows.
    pub(super) fn pack(pics: &[Pic], picture: &dyn Fn(&TextureRef) -> Option<Picture>) -> Atlas {
        // (A picture named twice is there once.)
        let mut once: Vec<&Pic> = Vec::new();
        let which: Vec<usize> = pics
            .iter()
            .map(|p| {
                once.iter().position(|q| *q == p).unwrap_or_else(|| {
                    once.push(p);
                    once.len() - 1
                })
            })
            .collect();
        let imgs: Vec<Picture> = once.iter().map(|p| p.image(picture)).collect();
        let sizes: Vec<(u32, u32)> = imgs.iter().map(|(i, _)| (i.width as u32, i.height as u32)).collect();
        let widest = sizes.iter().map(|s| s.0 + 2 * PAD as u32).max().unwrap_or(4);
        // (Wide enough that it is no taller than a page.)
        let mut width = widest.max(256).next_power_of_two();
        while width < PAGE && rows(&sizes, width).1 > width * 2 {
            width *= 2;
        }
        let (places, tall) = rows(&sizes, width);
        // (As tall as its rows, to a step every mipmap level halves evenly: clear rows below them
        // would only be more to bleed, to mipmap and to keep.)
        let height = tall.max(4).next_multiple_of(64);
        let mut image = Image::gen_image_color(width as u16, height as u16, Color::new(0.0, 0.0, 0.0, 0.0));
        for ((img, _), (at, p)) in imgs.iter().zip(places.iter().zip(&once)) {
            put(&mut image, *at, img, p.tiled);
        }
        let cells = which.iter().map(|&k| (inside(places[k], sizes[k]), imgs[k].1 / U)).collect();
        Atlas { cells, size: vec2(width as f32, height as f32), image: Some(image) }
    }

    /// Texture coordinates of point `f` (0..1 across, 0..1 up) of cell `cell`.
    pub(super) fn uv(&self, cell: usize, f: Vec2) -> Vec2 {
        let (r, _) = self.cells[cell];
        // (The cell's own edge: its border continues it.)
        let f = f.clamp(Vec2::ZERO, Vec2::ONE);
        vec2((r.x + f.x * r.w) / self.size.x, (r.y + (1.0 - f.y) * r.h) / self.size.y)
    }
}

/// A page of pictures several buildings show: which there are and where, not the pictures themselves.
#[derive(Clone, Default)]
struct Page {
    /// The style of the buildings on it ("": those that name none): a map of one style needs no other's pictures.
    style: String,
    pics: Vec<Pic>,
    at: HashMap<Pic, usize>,
    /// Their sizes in pixels and what they show (units).
    sizes: Vec<((u32, u32), Vec2)>,
}

/// The pages the buildings of a project share, laid out from its definitions: buildings showing the same pictures (those of
/// a style) are on one page, so a street of houses is one texture.
#[derive(Clone, Default)]
pub struct Pages {
    pages: Vec<Page>,
    /// The page of each building prop.
    of: HashMap<String, usize>,
}

impl Pages {
    /// The pages of the building props of `db`.
    pub fn of(db: &Database) -> Pages {
        let mut out = Pages::default();
        for p in &db.props {
            out.add(db, p);
        }
        out
    }

    /// Puts building prop `p` on a page: on the one it has when that holds all it shows, else on the first with room. A
    /// page `made` already (a texture made of it) takes nothing new.
    fn put_on(&mut self, db: &Database, p: &crate::defs::PropDef, made: usize) {
        let Some(shape) = &p.building else {
            self.of.remove(&p.id);
            return;
        };
        let pics = look::every_picture(shape, look::style_of(db, shape));
        if self.of.get(&p.id).is_some_and(|&k| pics.iter().all(|q| self.pages[k].at.contains_key(q))) {
            return;
        }
        for k in 0..=self.pages.len() {
            if k == self.pages.len() {
                self.pages.push(Page { style: shape.style.clone(), ..Page::default() });
            }
            if self.pages[k].style != shape.style {
                continue;
            }
            let new: Vec<&Pic> = pics.iter().filter(|q| !self.pages[k].at.contains_key(q)).collect();
            if k < made && !new.is_empty() {
                continue;
            }
            let sizes: Vec<((u32, u32), Vec2)> = new.iter().map(|q| size_of(db, q)).collect();
            let all: Vec<(u32, u32)> = self.pages[k].sizes.iter().chain(&sizes).map(|s| s.0).collect();
            if !self.pages[k].pics.is_empty() && rows(&all, PAGE).1 > PAGE {
                continue;
            }
            for (q, s) in new.into_iter().zip(sizes) {
                let page = &mut self.pages[k];
                page.at.insert(q.clone(), page.pics.len());
                page.pics.push(q.clone());
                page.sizes.push(s);
            }
            self.of.insert(p.id.clone(), k);
            return;
        }
    }

    fn add(&mut self, db: &Database, p: &crate::defs::PropDef) {
        self.put_on(db, p, 0);
    }

    /// Building props `changed` as `db` has them now (edited): what they show newly is on a page of its own, the others stay
    /// as they are.
    pub fn follow(&mut self, db: &Database, changed: &[crate::defs::PropDef]) {
        let made = self.pages.len();
        for p in changed {
            self.put_on(db, p, made);
        }
    }

    /// The page building prop `id` is on.
    pub fn page_of(&self, id: &str) -> Option<usize> {
        self.of.get(id).copied()
    }

    /// The entries `pics` where page `k` has them (one it lacks: its first).
    pub(super) fn atlas(&self, k: usize, pics: &[Pic]) -> Atlas {
        let page = &self.pages[k];
        let sizes: Vec<(u32, u32)> = page.sizes.iter().map(|s| s.0).collect();
        let (places, tall) = rows(&sizes, PAGE);
        let cells = pics.iter().map(|p| page.at.get(p).copied().unwrap_or(0)).map(|i| (inside(places[i], sizes[i]), page.sizes[i].1 / U)).collect();
        Atlas { cells, size: vec2(PAGE as f32, tall.max(4).next_multiple_of(64) as f32), image: None }
    }

    /// Page `k`'s texture, its pictures read through `picture`, `threads` side by side.
    pub fn image(&self, k: usize, threads: usize, picture: &(dyn Fn(&TextureRef) -> Option<Picture> + Sync)) -> Image {
        let page = &self.pages[k];
        let sizes: Vec<(u32, u32)> = page.sizes.iter().map(|s| s.0).collect();
        let (places, tall) = rows(&sizes, PAGE);
        let mut out = Image { bytes: vec![0; PAGE as usize * tall.max(4).next_multiple_of(64) as usize * 4], width: PAGE as u16, height: tall.max(4).next_multiple_of(64) as u16 };
        let imgs = crate::threads::run_side_by_side(&page.pics, threads, &|p: &Pic| p.image(&|r| picture(r)).0);
        for ((img, p), (at, size)) in imgs.into_iter().zip(&page.pics).zip(places.into_iter().zip(&sizes)) {
            // (Not the size its definition says, or it couldn't be read: its colour.)
            let img = if (img.width as u32, img.height as u32) == *size { img } else { Image::gen_image_color(size.0 as u16, size.1 as u16, Color::from_rgba(p.colour[0], p.colour[1], p.colour[2], p.colour[3])) };
            put(&mut out, at, &img, p.tiled);
        }
        out
    }

    /// Whether page `k` has every one of `pics`.
    #[cfg(test)]
    pub(super) fn has_all(&self, k: usize, pics: &[Pic]) -> bool {
        pics.iter().all(|p| self.pages[k].at.contains_key(p))
    }
}

/// The size entry `p` takes in an atlas (pixels) and the world pixels it shows, from its texture's definition.
fn size_of(db: &Database, p: &Pic) -> ((u32, u32), Vec2) {
    let (id, _, w, h) = &p.key;
    match db.textures.iter().find(|t| &t.id == id) {
        Some(t) if !id.is_empty() => {
            let (w, h) = ((*w).max(1) * t.frame_w.max(1), (*h).max(1) * t.frame_h.max(1));
            let size = vec2(w as f32, h as f32) / t.scale.max(1) as f32;
            // (Never wider than a page.)
            let (w, h) = size_at_density(w, h, size);
            ((w.min(PAGE - 2 * PAD as u32), h.min(PAGE - 2 * PAD as u32)), size)
        }
        _ => ((4, 4), vec2(U, U)),
    }
}
