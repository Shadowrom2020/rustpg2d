//! The textures (sprite sheets and single pictures) on the card and the texture detail (0.42, [`super::detail`]).
//!
//! A picture drawn on the map (a prop's, a decoration's, a bed's cover, a crop's: [`sort`]) of more
//! than one texel per world pixel leaves out the finest mipmap levels the view never shows, as a
//! model's texture does ([`Follows::skip`], by [`Plan::standing`]): its texture is the picture
//! made smaller (padded to whole texels first) that says the picture's own size
//! ([`Texture2D::from_mips_as`]), so the source rectangles, sizes and texture coordinates draw code
//! counts with stay as they were. Pictures shown in windows, the skin, portraits, icons and
//! whatever else names a sheet stay whole, as everything does in the editor and its Play tab.
//!
//! The game makes no texture for a sheet only buildings name ([`sort`]'s `later`: the pictures of
//! their walls, roofs and openings, which the buildings read from their files): it is made when
//! something first draws it ([`made_now`], in that frame: a script showing the picture). (Until
//! 0.42 the pictures of props drawn as 3D models waited so too; such a prop names no picture now.)
//!
//! A changed plan ([`Assets::follow_sheet_plan`], each frame): the textures that leave out other
//! levels at it are made again beside the frame (from the picture in memory or read again from its
//! file), sent to the card a few a frame, each replacing its texture of the plan before; a finer
//! plan reaches every texture made. On a fixed clock ([`detail::fixed_clock`]) all of it in the
//! frame.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gfx::prelude::*;

use super::detail::{self, Plan};
use super::{Assets, SheetPicture};

/// How many of the sheets' textures made again for another plan go to the card in a frame.
const ADOPT_PER_FRAME: usize = 3;

/// How a sheet's texture follows the texture detail: a picture drawn on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follows {
    /// Its texels per world pixel ([`crate::defs::TextureDef::scale`]).
    pub texels: f32,
    /// The most levels it may leave out: as many as keep each of its frames on whole texels (a
    /// sheet with several frames across or down; at most [`detail::MODEL_MAX`]).
    pub most: u32,
}

impl Follows {
    /// How sheet `def`, a picture of `width` x `height` pixels at `texels` texels per world pixel,
    /// follows the texture detail.
    pub fn of(texels: f32, def: &crate::defs::TextureDef, width: u32, height: u32) -> Follows {
        let (fw, fh) = (def.frame_w.max(1), def.frame_h.max(1));
        let (across, down) = (width / fw > 1, height / fh > 1);
        let mut most = 0;
        while most < detail::MODEL_MAX && (!across || fw % (2 << most) == 0) && (!down || fh % (2 << most) == 0) && width >> (most + 1) > 0 && height >> (most + 1) > 0 {
            most += 1;
        }
        Follows { texels, most }
    }

    /// The top levels its texture leaves out at `plan` (as a model's of its texels: never fewer
    /// than one texel a screen pixel where the view shows it largest).
    pub fn skip(&self, plan: Plan) -> u32 {
        plan.standing(self.texels).min(self.most)
    }
}

/// The levels a sheet's texture has ([`super::sheet_texture`]: from a scale of 2 on).
pub const SHEET_LEVELS: u32 = 3;

/// A sheet's texture at `scale` image pixels per world pixel with its `skip` finest levels left
/// out (0: [`super::sheet_texture`], whole).
pub fn texture_at(image: &Image, scale: u32, skip: u32) -> Texture2D {
    if skip == 0 {
        return super::sheet_texture(image, scale);
    }
    let (first, rest, logical) = reduced(image, skip);
    Texture2D::from_mips_as(&first, &rest, logical)
}

/// `image` with its `skip` finest levels left out, padded first to whole texels of the smallest
/// level kept with clear pixels of the colour at its edge (the filter blends nothing dark in): the
/// first level, the further ones (the whole texture's from there on: [`SHEET_LEVELS`] less `skip`,
/// at least one) and the size the texture stands for.
fn reduced(image: &Image, skip: u32) -> (Image, Vec<Image>, (u32, u32)) {
    let unit = 1u32 << skip;
    let (w, h) = (image.width as u32, image.height as u32);
    let (pw, ph) = (w.div_ceil(unit) * unit, h.div_ceil(unit) * unit);
    let padded = ((pw, ph) != (w, h)).then(|| padded(image, pw, ph));
    let mut small = padded.as_ref().unwrap_or(image).half();
    for _ in 1..skip {
        small = small.half();
    }
    // (The levels the whole texture has from the first kept on, no further: a coarser one would
    // be drawn where the whole texture's coarsest is, and an alpha test there, the shadow's,
    // would close the gaps between the leaves.)
    let rest = small.mips(SHEET_LEVELS.saturating_sub(skip).max(1));
    (small, rest, (pw, ph))
}

/// `image` on a `pw` x `ph` picture (at least its size), the new pixels clear in the colour of the
/// pixel at the edge beside them.
fn padded(image: &Image, pw: u32, ph: u32) -> Image {
    let (w, h) = (image.width as usize, image.height as usize);
    let (pw, ph) = (pw as usize, ph as usize);
    let mut bytes = vec![0u8; pw * ph * 4];
    for y in 0..ph {
        let from = y.min(h.max(1) - 1);
        let row = &image.bytes[from * w * 4..(from + 1) * w * 4];
        let out = &mut bytes[y * pw * 4..(y + 1) * pw * 4];
        out[..w * 4].copy_from_slice(row);
        for x in w..pw {
            out[x * 4..x * 4 + 3].copy_from_slice(&row[(w - 1) * 4..(w - 1) * 4 + 3]);
        }
        if y >= h {
            for px in out.as_chunks_mut::<4>().0 {
                px[3] = 0;
            }
        }
    }
    Image { bytes, width: pw as u16, height: ph as u16 }
}

/// The texture of sheet picture `p` made now, at the texture detail now (a sheet the game makes
/// when first drawn, [`sort`]): from its picture in memory, else read again from its file (a
/// stand-in when it can't be). `RUSTPG_PERF`: `map step=sheet_on_the_spot`.
pub(super) fn made_now(p: &SheetPicture) -> Texture2D {
    let _t = crate::perf::span("sheet_on_the_spot");
    let watch = crate::perf::Watch::start();
    let skip = p.follows.map_or(0, |f| f.skip(detail::plan()));
    let t = match &p.image {
        Some(image) => texture_at(image, p.scale, skip),
        None => match super::decode_file(&p.path).map_err(|e| crate::say!(Assets, "{e}")) {
            Ok(image) if (image.width, image.height) == (p.width, p.height) => texture_at(&image, p.scale, skip),
            _ => super::texture(&super::placeholder(p.width.max(1), p.height.max(1))),
        },
    };
    crate::perf::step("map", "sheet_on_the_spot", watch.total(), &format!("file={}", p.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned())));
    t
}

/// Which sheets' textures follow the texture detail (by id, with their texels per world pixel) and
/// which the game makes only when first drawn (`later`), from what names them: a sheet follows when
/// only props' pictures, beds' covers and crops name it and it has more than one texel per world
/// pixel; it waits when only buildings' and their styles' pictures name it (the buildings read
/// them from their files). Anything else naming a sheet (a window, the skin, a portrait, an icon,
/// the title) keeps it whole and made at once; maps and scripts are not looked at (what they draw of
/// a waiting sheet is made when drawn).
pub fn sort(db: &crate::defs::Database, config: &crate::project::ProjectConfig) -> (HashMap<String, f32>, HashSet<String>) {
    // Drawn on the map (props' pictures: a prop drawn as a 3D model names none; beds' covers,
    // crops), and the buildings' pictures, which nothing draws as textures.
    let (mut drawn, mut unseen) = (HashSet::new(), HashSet::new());
    for p in &db.props {
        drawn.extend((0..=p.states.len()).map(|k| p.state_look(k).0.texture.clone()).filter(|s| !s.is_empty()));
        drawn.extend(p.use_spot.iter().map(|u| u.cover.texture.clone()));
        unseen.extend(p.building.iter().flat_map(|b| b.pictures()).map(|s| s.texture.clone()));
    }
    unseen.extend(db.building_styles.iter().flat_map(|b| b.pictures()).map(|s| s.texture.clone()));
    for d in &db.items {
        drawn.extend(d.crop.iter().flat_map(|c| &c.stages).map(|s| s.texture.texture.clone()));
    }
    // What else names a sheet: everything but those.
    let (mut rest, mut config) = (db.clone(), config.clone());
    for p in &mut rest.props {
        p.texture.texture.clear();
        p.states.iter_mut().for_each(|s| s.texture.texture.clear());
        p.use_spot.iter_mut().for_each(|u| u.cover.texture.clear());
        p.building.iter_mut().flat_map(|b| b.pictures_mut()).for_each(|s| s.texture.clear());
    }
    rest.building_styles.iter_mut().flat_map(|b| b.pictures_mut()).for_each(|s| s.texture.clear());
    for d in &mut rest.items {
        d.crop.iter_mut().flat_map(|c| &mut c.stages).for_each(|s| s.texture.texture.clear());
    }
    let elsewhere = crate::refactor::textures_named(&mut rest, &mut config);
    let follows = db.textures.iter().filter(|s| s.scale >= 2 && drawn.contains(&s.id) && !elsewhere.contains(&s.id)).map(|s| (s.id.clone(), s.scale as f32)).collect();
    let later = db.textures.iter().filter(|s| unseen.contains(&s.id) && !drawn.contains(&s.id) && !elsewhere.contains(&s.id)).map(|s| s.id.clone()).collect();
    (follows, later)
}

/// The sheets' textures made again for another texture detail ([`Assets::follow_sheet_plan`]).
#[derive(Default)]
pub struct SheetDetail {
    /// The plan the sheets' textures were last all made with.
    applied: Plan,
    /// Being made beside the frame, for a plan.
    remake: Option<(Plan, std::thread::JoinHandle<Vec<Remade>>, Arc<AtomicBool>)>,
    /// Made, sent to the card a few a frame ([`ADOPT_PER_FRAME`]).
    adopting: Option<(Plan, Vec<Remade>)>,
}

impl SheetDetail {
    /// The sheets' textures were made with `plan` (when they were loaded).
    pub fn made_with(plan: Plan) -> SheetDetail {
        SheetDetail { applied: plan, ..Default::default() }
    }
}

/// A sheet's texture to make again: its picture (in memory or its file) and the levels to leave out.
struct Job {
    id: String,
    path: std::path::PathBuf,
    image: Option<Image>,
    size: (u16, u16),
    scale: u32,
    skip: u32,
}

/// A sheet's texture made again, to send to the card: its levels and the size it stands for.
struct Remade {
    id: String,
    first: Image,
    rest: Vec<Image>,
    logical: (u32, u32),
}

/// The levels a sheet's texture leaves out (from the size it stands for).
fn skip_of(t: &Texture2D) -> u32 {
    t.reduction().max(1.0).log2().round() as u32
}

/// The textures of `jobs` made (any thread); none once `stop` is set. `RUSTPG_PERF`: `detail
/// step=sheets`.
fn remade(jobs: Vec<Job>, stop: &AtomicBool) -> Vec<Remade> {
    let watch = crate::perf::Watch::start();
    let read_again = jobs.iter().filter(|j| j.image.is_none()).count();
    let jobs: Vec<std::sync::Mutex<Option<Job>>> = jobs.into_iter().map(|j| std::sync::Mutex::new(Some(j))).collect();
    let made: Vec<Remade> = crate::threads::run_side_by_side(&jobs, crate::threads::THREADS_BESIDE, &|j| {
        let j = j.lock().ok()?.take().filter(|_| !stop.load(Ordering::Relaxed))?;
        let read;
        let image = match &j.image {
            Some(i) => i,
            None => {
                read = super::decode_file(&j.path).map_err(|e| crate::say!(Assets, "{e}")).ok().filter(|i| (i.width, i.height) == j.size)?;
                &read
            }
        };
        let (first, rest, logical) = match j.skip {
            0 => (image.clone(), image.mips(if j.scale >= 2 { SHEET_LEVELS } else { 1 }), (image.width as u32, image.height as u32)),
            k => reduced(image, k),
        };
        Some(Remade { id: j.id, first, rest, logical })
    })
    .into_iter()
    .flatten()
    .collect();
    if stop.load(Ordering::Relaxed) {
        return Vec::new();
    }
    crate::perf::step("detail", "sheets", watch.total(), &format!("made={} read_again={read_again}", made.len()));
    made
}

impl Assets {
    /// Follows texture detail `target` ([`detail::plan`], each frame): when it changed, the sheets'
    /// textures that leave out other levels at it are made again beside the frame, the ones before
    /// drawn meanwhile, then sent to the card a few a frame, each replacing its texture of the plan
    /// before. On a fixed clock ([`detail::fixed_clock`]) all of it in this frame.
    pub fn follow_sheet_plan(&mut self, target: Plan) {
        let d = &mut self.sheet_detail;
        if let Some((plan, mut made)) = d.adopting.take() {
            if plan == target {
                let _t = crate::perf::span("detail_sheets");
                let rest = made.split_off(made.len().min(ADOPT_PER_FRAME));
                if rest.is_empty() {
                    d.applied = target;
                } else {
                    d.adopting = Some((plan, rest));
                }
                self.adopt(made);
                return;
            }
        }
        if let Some((plan, handle, stop)) = d.remake.take() {
            if plan == target {
                if handle.is_finished() {
                    d.adopting = Some((target, handle.join().unwrap_or_default()));
                } else {
                    d.remake = Some((plan, handle, stop));
                }
                return;
            }
            // (Made for a detail no longer wanted: told to stop, and dropped.)
            stop.store(true, Ordering::Relaxed);
        }
        if d.applied == target {
            return;
        }
        let jobs = self.sheet_jobs(target);
        if jobs.is_empty() {
            self.sheet_detail.applied = target;
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        if detail::fixed_clock() {
            let made = remade(jobs, &stop);
            self.adopt(made);
            self.sheet_detail.applied = target;
            return;
        }
        let told = stop.clone();
        match std::thread::Builder::new().name("rustpg-sheets".into()).spawn(crate::say::carried(move || remade(jobs, &told))) {
            Ok(h) => self.sheet_detail.remake = Some((target, h, stop)),
            Err(_) => self.sheet_detail.applied = target,
        }
    }

    /// The sheets' textures on the card that `target` wants with other levels left out, as jobs.
    fn sheet_jobs(&self, target: Plan) -> Vec<Job> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (id, s) in &self.sheets {
            let (Some(f), Some(t)) = (s.follows, s.texture_made()) else { continue };
            let skip = f.skip(target);
            if skip == skip_of(t) || !seen.insert(Arc::as_ptr(&s.picture)) {
                continue;
            }
            out.push(Job { id: id.clone(), path: s.path.clone(), image: s.image.clone(), size: (s.width, s.height), scale: s.picture.scale, skip });
        }
        out
    }

    /// Sends sheets' textures made again to the card, each in place of its texture before.
    fn adopt(&mut self, made: Vec<Remade>) {
        for r in made {
            let Some(p) = self.sheets.get_mut(&r.id).and_then(|s| Arc::get_mut(&mut s.picture)) else { continue };
            p.texture = std::sync::OnceLock::from(Texture2D::from_mips_as(&r.first, &r.rest, r.logical));
        }
    }

    /// Whether sheets' textures are being made again for another texture detail (`status`).
    pub fn sheets_remaking(&self) -> bool {
        self.sheet_detail.remake.is_some() || self.sheet_detail.adopting.is_some()
    }

    /// The sheets that follow the texture detail by the levels their textures leave out now
    /// (none / one / two / three), and how many sheets' textures wait to be made when first drawn:
    /// `40/22/0/0:later=120`.
    pub fn sheets_detail_said(&self) -> String {
        let mut seen = HashSet::new();
        let (mut by, mut later) = ([0usize; 4], 0usize);
        for s in self.sheets.values().filter(|s| seen.insert(Arc::as_ptr(&s.picture))) {
            match (s.texture_made(), s.follows) {
                (None, _) => later += 1,
                (Some(t), Some(_)) => by[(skip_of(t) as usize).min(3)] += 1,
                (Some(_), None) => {}
            }
        }
        format!("{}/{}/{}/{}:later={later}", by[0], by[1], by[2], by[3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::TextureDetail;

    fn def(fw: u32, fh: u32) -> crate::defs::TextureDef {
        crate::defs::TextureDef { id: "s".into(), image: "s.png".into(), frame_w: fw, frame_h: fh, scale: 8, ..Default::default() }
    }

    /// Frames side by side stay on whole texels: a sheet leaves out only as many levels as its
    /// frames' sizes allow; one frame across (or down) allows any.
    #[test]
    fn frames_stay_on_whole_texels() {
        assert_eq!(Follows::of(8.0, &def(886, 1175), 1772, 1175).most, 1, "two frames 886 wide, one down");
        assert_eq!(Follows::of(8.0, &def(1024, 1024), 1024, 1024).most, 3);
        assert_eq!(Follows::of(8.0, &def(256, 368), 512, 368).most, 3);
        assert_eq!(Follows::of(8.0, &def(1, 1), 1, 1).most, 0, "a pixel");
        let f = Follows::of(8.0, &def(886, 1175), 1772, 1175);
        assert_eq!(f.skip(Plan::FULL), 0);
        assert_eq!(f.skip(Plan::of(TextureDetail::Quarter, 1.5)), 1, "held to its frames");
        assert_eq!(f.skip(Plan::of(TextureDetail::Automatic, 1.5)), 1);
    }

    /// A picture made smaller is padded to whole texels: the texture stands for the padded size,
    /// its pixels where the picture's were, the padding clear in the edge's colour.
    #[test]
    fn a_reduced_picture_keeps_its_pixels_where_they_were() {
        let mut image = Image::gen_image_color(6, 3, Color::from_rgba(200, 100, 50, 255));
        image.set_pixel(0, 0, Color::from_rgba(0, 0, 0, 0));
        let (first, rest, logical) = reduced(&image, 2);
        assert_eq!(logical, (8, 4));
        assert_eq!((first.width, first.height), (2, 1));
        assert!(rest.is_empty(), "the whole texture's levels from the third on: none");
        assert_eq!(reduced(&Image::gen_image_color(64, 64, WHITE), 1).1.len(), 1);
        let p = padded(&image, 8, 4);
        let at = |x: usize, y: usize| p.get_image_data()[y * 8 + x];
        assert_eq!((at(5, 1), at(7, 1), at(7, 3), at(2, 3)), ([200, 100, 50, 255], [200, 100, 50, 0], [200, 100, 50, 0], [200, 100, 50, 0]));
        assert_eq!(at(0, 0), [0, 0, 0, 0]);
    }

    /// A changed plan makes a sheet's texture again beside the frame from its file (the picture
    /// let go of): coarser, the picture made smaller standing for its own size; finer again, the
    /// whole picture. Skipped without a graphics adapter, unless `RUSTPG_GPU_TESTS=1`.
    #[test]
    fn a_sheet_follows_the_plan_both_ways() {
        let done = std::thread::spawn(|| {
            if let Err(e) = gfx::init_headless(64, 64) {
                assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
                eprintln!("skipped (no graphics adapter): {e}");
                return;
            }
            let dir = std::env::temp_dir().join(format!("rustpg-texturedetail-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("tree.png");
            let (w, h) = (64u32, 48u32);
            let px: Vec<u8> = (0..w * h).flat_map(|k| { let v = k.wrapping_mul(2654435761); [(v >> 24) as u8, (v >> 16) as u8, 90, 255] }).collect();
            let mut png = Vec::new();
            {
                let mut e = png::Encoder::new(&mut png, w, h);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
            std::fs::write(&path, png).unwrap();
            let whole = super::super::decode_file(&path).unwrap();
            let rule = Follows { texels: 8.0, most: detail::MODEL_MAX };
            let follows = Some(rule);
            let picture = SheetPicture { texture: std::sync::OnceLock::from(texture_at(&whole, 8, 0)), image: None, width: w as u16, height: h as u16, cover: None, path, scale: 8, follows };
            let mut assets = Assets::empty(32.0);
            assets.sheets.insert("tree".into(), super::super::SheetTex { picture: Arc::new(picture), frame_w: w as f32, frame_h: h as f32, columns: 1, count: 1, scale: 8.0 });
            let settle = |a: &mut Assets, plan: Plan| {
                for _ in 0..2000 {
                    a.follow_sheet_plan(plan);
                    if a.sheet_detail.applied == plan && !a.sheets_remaking() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                panic!("never took {plan:?}");
            };
            let coarse = Plan::of(crate::settings::TextureDetail::Quarter, 1.0);
            settle(&mut assets, coarse);
            let t = assets.sheets["tree"].texture_made().unwrap().clone();
            let skip = rule.skip(coarse);
            assert!(skip >= 2, "the fixture leaves out two levels: {skip}");
            assert_eq!((t.width(), t.height(), t.texels()), (w as f32, h as f32, (w >> skip, h >> skip)));
            assert!(t.get_texture_data().bytes == reduced(&whole, skip).0.bytes, "the picture made smaller");
            assert_eq!(assets.sheets_detail_said(), format!("0/0/{}/0:later=0", 1));
            settle(&mut assets, Plan::FULL);
            let fine = assets.sheets["tree"].texture_made().unwrap();
            assert_eq!((fine.texels(), fine.levels()), ((w, h), SHEET_LEVELS));
            assert!(fine.get_texture_data().bytes == whole.bytes, "the whole picture again");
            let _ = std::fs::remove_dir_all(&dir);
        });
        done.join().unwrap();
    }

    /// Which sheets follow the detail and which wait to be drawn, in the example: the painted
    /// trees drawn as pictures follow, the buildings' walls, roofs and openings wait (nothing else
    /// does: a prop drawn as a model names no picture), the skin and the portraits neither.
    #[test]
    fn the_example_sorts_its_sheets() {
        let project = crate::project::Project::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../example_project")).expect("the example loads");
        let (follows, later) = sort(&project.db, &project.config);
        assert_eq!(follows.get("willow_painted"), Some(&8.0));
        for id in ["roof_thatch", "wall_daub", "window_leaded"] {
            assert!(later.contains(id) && !follows.contains_key(id), "{id}");
        }
        let buildings: HashSet<String> = project.db.props.iter().filter_map(|p| p.building.as_ref()).flat_map(|b| b.pictures()).chain(project.db.building_styles.iter().flat_map(|b| b.pictures())).map(|s| s.texture.clone()).collect();
        assert!(later.iter().all(|id| buildings.contains(id)), "only buildings' pictures wait: {later:?}");
        for id in ["ui_leather", "items", "portraits", "map_paper"] {
            assert!(!later.contains(id) && !follows.contains_key(id), "{id}");
        }
        assert!(follows.keys().all(|id| !later.contains(id)));
    }
}
