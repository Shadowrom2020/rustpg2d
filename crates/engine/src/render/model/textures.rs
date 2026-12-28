//! The models' textures: a look's colours ([`FeatureMask`]), their levels ([`Levels`]), and making them on
//! a thread ([`TextureJob`]).

use super::*;

/// How a model's texture was made ([`Loaded::recipes`]): the look it shows without its detail
/// ([`base_key`]), the top levels it leaves out, the largest it is drawn, its colours.
#[derive(Clone, Debug, Default)]
pub(super) struct Recipe {
    pub(super) base: u64,
    pub(super) skip: u32,
    pub(super) drawn: f32,
    /// The colour features recoloured (each feature's shades and its colour).
    pub(super) features: Vec<(Vec<[u8; 3]>, [u8; 3])>,
    /// The masked colour features tinted (by the mask's name).
    pub(super) tints: Vec<(String, [u8; 3])>,
    /// Made for a close view at full detail (let go of by their own rule, [`CLOSE_KEEP_FRAMES`]).
    pub(super) close: bool,
}

/// A colour feature's mask at the texture's size (a byte per texel) and the masked part's mean
/// colour (what a chosen colour is measured against).
#[derive(Clone)]
pub(super) struct FeatureMask {
    pub(super) name: String,
    /// (Shared with the texture jobs made on the loading thread: [`TextureJob`].)
    pub(super) mask: std::sync::Arc<[u8]>,
    pub(super) mean: [f32; 3],
}

/// The masks of `def`'s colour features read for texture `image`, and a line for each that
/// couldn't be used (the model check says it).
pub(super) fn feature_masks(def: &ModelDef, image: Option<&Image>, read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) -> (Vec<FeatureMask>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    let masked: Vec<_> = def.features.iter().filter(|f| !f.mask.is_empty()).collect();
    if masked.is_empty() {
        return (out, notes);
    }
    let Some(img) = image else {
        notes.push("! its colour features have masks, but it has no texture to tint".to_string());
        return (out, notes);
    };
    let (w, h) = (img.width as u32, img.height as u32);
    for f in masked {
        let m = match read(&f.mask).map_err(|e| e.to_string()).and_then(|b| crate::imageio::Rgba::decode(&b).map_err(|e| e.to_string())) {
            Ok(m) => m,
            Err(e) => {
                notes.push(format!("! colour feature {}: its mask {} can't be read ({e})", f.name, f.mask));
                continue;
            }
        };
        if (m.w as u64 * h as u64).abs_diff(m.h as u64 * w as u64) > (m.w.max(m.h) as u64) {
            notes.push(format!("! colour feature {}: its mask {} is {}x{}, the texture {w}x{h}: not the same shape, the mask won't lie on it", f.name, f.mask, m.w, m.h));
        }
        let m = if (m.w, m.h) == (w, h) { m } else { m.resized(w, h) };
        let mask: std::sync::Arc<[u8]> = (0..(w * h) as usize).map(|i| m.px[i * 4]).collect();
        let (mut sum, mut wsum) = ([0f64; 3], 0f64);
        for (i, px) in img.bytes.as_chunks::<4>().0.iter().enumerate() {
            let k = mask[i] as f64 / 255.0;
            if k > 0.5 {
                for c in 0..3 {
                    sum[c] += px[c] as f64 * k;
                }
                wsum += k;
            }
        }
        if wsum <= 0.0 {
            notes.push(format!("! colour feature {}: its mask {} covers nothing", f.name, f.mask));
            continue;
        }
        let mean = sum.map(|v| (v / wsum).max(1.0) as f32);
        out.push(FeatureMask { name: f.name.clone(), mask, mean });
    }
    (out, notes)
}

/// Tints the masked texels of `rgba` by each masked feature's chosen colour (`chosen`: feature
/// name -> colour): each channel scaled by the chosen colour over the masked part's mean, as much as
/// the mask says, so the painted light and shade stay.
pub(super) fn tint_masked(rgba: &mut [u8], masks: &[FeatureMask], chosen: &[(&str, [u8; 3])]) {
    for m in masks {
        let Some((_, c)) = chosen.iter().find(|(n, _)| *n == m.name) else { continue };
        let ratio = [c[0] as f32 / m.mean[0], c[1] as f32 / m.mean[1], c[2] as f32 / m.mean[2]];
        for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let k = m.mask.get(i).copied().unwrap_or(0) as f32 / 255.0;
            if k <= 0.0 {
                continue;
            }
            for ch in 0..3 {
                let v = px[ch] as f32;
                px[ch] = (v + (v * ratio[ch] - v) * k).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

impl Models {
    /// The textures the figures of `looks` (with what they wear and hold) and item models `items`
    /// would make when first drawn and haven't yet, as jobs for another thread (their CPU work: a
    /// look's colours, the picture bled, its mipmaps); [`Self::adopt_texture`] sends what a job
    /// made to the card. A map change makes those of the map ahead in its black
    /// (`runtime/arrival.rs`): a figure's first pose otherwise makes its texture in the frame that
    /// draws it (10 to 15 ms of a debug build's frame).
    pub fn texture_jobs(&self, db: &Database, looks: &[(Appearance, Gear)], items: &[String]) -> Vec<TextureJob> {
        let mut out: Vec<TextureJob> = Vec::new();
        let mut add = |job: TextureJob| {
            if !out.iter().any(|j| j.target == job.target) {
                out.push(job);
            }
        };
        for (look, gear) in looks {
            let a = self.look_of(look);
            let Some(l) = self.get(&a.model) else { continue };
            let drawn = l.drawn_most.max(a.scale());
            if let Some(job) = texture_job(l, &a, None, drawn) {
                add(job);
            }
            for id in parts_of(db, &a.model, &a, gear) {
                if let Some(job) = self.get(&id).and_then(|p| texture_job(p, &a, Some(&l.def), drawn)) {
                    add(job);
                }
            }
            for f in gear.weapon.iter().chain(&gear.offhand).chain(&gear.back).filter_map(|i| db.item(i)?.model.as_ref().map(|m| m.file.clone())) {
                if let Some(job) = self.item_texture_job(&f) {
                    add(job);
                }
            }
        }
        for f in items {
            if let Some(job) = self.item_texture_job(f) {
                add(job);
            }
        }
        out
    }

    fn item_texture_job(&self, file: &str) -> Option<TextureJob> {
        let mesh = self.item(file)?;
        if mesh.texture.borrow().is_some() {
            return None;
        }
        Some(TextureJob { target: TextureTarget::Item(file.to_string()), image: mesh.image.clone(), glow: mesh.glow.clone(), features: Vec::new(), tints: Vec::new(), skip: 0, recipe: None })
    }

    /// Sends a texture [`TextureJob::make`] made to the card, where the first drawing of its figure
    /// or item finds it (one made meanwhile stays).
    pub fn adopt_texture(&self, made: TextureMade) {
        match &made.target {
            TextureTarget::Model(id, key) => {
                let Some(l) = self.get(id) else { return };
                if l.textures.borrow().contains_key(key) {
                    return;
                }
                l.keep_texture(*key, made.upload(l.model.wrap), made.recipe.clone().unwrap_or_default());
            }
            TextureTarget::Item(file) => {
                let Some(mesh) = self.item(file) else { return };
                if mesh.texture.borrow().is_none() {
                    let t = made.upload(mesh.wrap);
                    *mesh.texture.borrow_mut() = Some(t);
                }
            }
        }
    }
}

/// Texture files decoded in this process ([`ModelDef::texture`]), by what they hold (a hash of
/// their bytes and their length): weak, so a picture no model uses any more is gone. In the game
/// as in the editor (unlike [`super::super::shared`], which goes by files' stamps: a key made of the
/// bytes needs none).
static SHARED_TEXTURES: std::sync::Mutex<Option<TexturesHeld>> = std::sync::Mutex::new(None);

type TexturesHeld = HashMap<(u64, u64), std::sync::Weak<Image>>;

/// The picture in texture file `bytes`, decoded once for every model that names a file with these
/// bytes (the kit's pieces share a few pictures between hundreds of models: each holding its own
/// copy was most of what the models held). Found by the bytes themselves, so another project's
/// file, or the same file written again, is another picture. Any thread (two that meet at a new
/// picture both decode it; the later one's is kept).
pub(super) fn shared_texture(bytes: &[u8]) -> anyhow::Result<std::sync::Arc<Image>> {
    let key = (hash(&bytes), bytes.len() as u64);
    let held = |key: &(u64, u64)| {
        let map = SHARED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        map.as_ref()?.get(key)?.upgrade()
    };
    if let Some(image) = held(&key) {
        return Ok(image);
    }
    let image = std::sync::Arc::new(crate::model::texture_file(bytes)?);
    let mut map = SHARED_TEXTURES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = map.get_or_insert_with(HashMap::new);
    // (Pictures that are gone are let go now and then.)
    if map.len() >= 64 && map.len().is_power_of_two() {
        map.retain(|_, w| w.strong_count() > 0);
    }
    map.insert(key, std::sync::Arc::downgrade(&image));
    Ok(image)
}

/// How many texels of a `w` x `h` texture a unit of `model`'s surface shows where it shows the
/// fewest, the lower tenth of its surface by area (a few stretched triangles don't decide; the
/// mean would hide the parts a texture covers thinly): per triangle the square root of its area
/// in texels over its area in model units. Triangles whose texture coordinates meet at a point
/// (a colour picked from a palette strip) show no detail and are left out; 0 when no triangle is
/// left.
pub(super) fn texel_density(model: &Model, w: f32, h: f32) -> f32 {
    let mut tris: Vec<(f32, f32)> = model
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| model.vertices.get(i as usize));
            let (a, b, c) = (a?, b?, c?);
            let area = (b.pos - a.pos).cross(c.pos - a.pos).length() * 0.5;
            let (u, v) = ((b.uv - a.uv) * vec2(w, h), (c.uv - a.uv) * vec2(w, h));
            let texels = (u.x * v.y - u.y * v.x).abs() * 0.5;
            (area > 1e-12 && texels >= 0.5).then(|| ((texels / area).sqrt(), area))
        })
        .collect();
    let total: f32 = tris.iter().map(|t| t.1).sum();
    if tris.is_empty() || total <= 0.0 {
        return 0.0;
    }
    tris.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut seen = 0.0;
    for (density, area) in &tris {
        seen += area;
        if seen >= total * 0.1 {
            return *density;
        }
    }
    tris[tris.len() - 1].0
}

/// A model's texture's mipmap levels after the first ([`model_texture`]'s CPU work, the colour's
/// and the emissive's), made on any thread: the first level is the texture itself, its colour
/// bled into its clear texels already ([`Image::bleed`]).
pub(super) struct Levels {
    /// The first level sent to the card in place of the picture itself when the texture detail
    /// leaves top levels out ([`super::super::detail`]): the colour's and the glow's.
    pub(super) first: Option<(Image, Option<Image>)>,
    pub(super) colour: Vec<Image>,
    pub(super) glow: Vec<Image>,
}

impl Levels {
    /// The levels of `image` (bled) and `glow` after their first, without the `skip` top levels
    /// (at most all but the last): the texture's first level is then the picture halved `skip`
    /// times, its levels those of the whole texture below it.
    pub(super) fn of(image: &Image, glow: Option<&Image>, skip: u32) -> Levels {
        let rest = |i: &Image| {
            let n = i.mip_chain_len(MIP_LEVELS) as usize;
            std::iter::successors(Some(i.half()), |l| Some(l.half())).take(n - 1).collect::<Vec<_>>()
        };
        let (mut colour, mut glow_levels) = (rest(image), glow.map_or_else(Vec::new, rest));
        let k = (skip as usize).min(colour.len());
        let first = (k > 0).then(|| {
            let c = colour.drain(..k).next_back().expect("k levels");
            let g = glow.map(|g| glow_levels.drain(..k.min(glow_levels.len())).next_back().unwrap_or_else(|| g.clone()));
            (c, g)
        });
        Levels { first, colour, glow: glow_levels }
    }

    /// What they hold in memory.
    pub(super) fn bytes(&self) -> usize {
        self.colour.iter().chain(&self.glow).chain(self.first.iter().flat_map(|(c, g)| std::iter::once(c).chain(g))).map(|i| i.bytes.len()).sum()
    }

    /// The texture on the card (the main thread): `image` (bled) and `glow` with these levels,
    /// wrapping as `wrap` says ([`Model::wrap`]); their first levels in place of the pictures
    /// when top levels are left out.
    pub(super) fn upload(&self, image: &Image, glow: Option<&Image>, wrap: (Wrap, Wrap)) -> Texture2D {
        let (image, glow) = match &self.first {
            Some((c, g)) => (c, g.as_ref()),
            None => (image, glow),
        };
        let t = Texture2D::from_mips(image, &self.colour);
        t.set_wrap(wrap.0, wrap.1);
        if let Some(g) = glow {
            t.set_emissive(Texture2D::from_mips(g, &self.glow));
        }
        t
    }
}

/// How many mipmap levels a model's texture has ([`model_texture`]).
const MIP_LEVELS: u32 = 6;

/// What a [`TextureJob`] makes the texture of.
#[derive(Clone, PartialEq)]
pub(super) enum TextureTarget {
    /// A model in a look's colours: its id and the key in [`Loaded::textures`].
    Model(String, u64),
    /// An item model by file.
    Item(String),
}

/// A texture to make ready on another thread ([`Models::texture_jobs`]).
pub struct TextureJob {
    pub(super) target: TextureTarget,
    pub(super) image: Option<Image>,
    pub(super) glow: Option<Image>,
    /// The colour features to recolour (each feature's shades and its colour).
    pub(super) features: Vec<(Vec<[u8; 3]>, [u8; 3])>,
    /// The masked colour features to tint, with their masks ([`tint_masked`]).
    pub(super) tints: Vec<(FeatureMask, [u8; 3])>,
    /// The top levels left out ([`Loaded::detail_skip`], asked where the job is made).
    pub(super) skip: u32,
    /// How a model's texture is made ([`Loaded::recipes`]; None: an item's).
    pub(super) recipe: Option<Recipe>,
}

/// A texture made ready ([`TextureJob::make`]) for [`Models::adopt_texture`].
pub struct TextureMade {
    pub(super) target: TextureTarget,
    pub(super) image: Option<Image>,
    pub(super) levels: Option<Levels>,
    glow: Option<Image>,
    pub(super) recipe: Option<Recipe>,
}

impl TextureJob {
    /// The CPU work of [`texture_for`] (and of an item's first texture): the colours, the picture
    /// bled, its mipmaps.
    pub fn make(self) -> TextureMade {
        let TextureJob { target, image, glow, features, tints, skip, recipe } = self;
        let image = image.map(|mut img| {
            if !features.is_empty() {
                let f: Vec<(&[[u8; 3]], [u8; 3])> = features.iter().map(|(s, c)| (s.as_slice(), *c)).collect();
                super::super::recolor::recolor(&mut img.bytes, &f);
            }
            if !tints.is_empty() {
                let masks: Vec<FeatureMask> = tints.iter().map(|(m, _)| m.clone()).collect();
                let chosen: Vec<(&str, [u8; 3])> = tints.iter().map(|(m, c)| (m.name.as_str(), *c)).collect();
                tint_masked(&mut img.bytes, &masks, &chosen);
            }
            img.bleed(4);
            img
        });
        let levels = image.as_ref().map(|img| Levels::of(img, glow.as_ref(), skip));
        TextureMade { target, image, levels, glow, recipe }
    }
}

impl TextureMade {
    pub(super) fn upload(&self, wrap: (Wrap, Wrap)) -> Texture2D {
        match (&self.image, &self.levels) {
            (Some(img), Some(levels)) => levels.upload(img, self.glow.as_ref(), wrap),
            _ => model_texture(None, self.glow.as_ref(), wrap, 0),
        }
    }
}

/// The job of `l`'s texture in the colours of `look` (on `body`, a piece), as [`texture_for`] would
/// make it; None when it is on the card already or only its upload is left (made where the model
/// was: [`Loaded::levels`]).
/// `drawn`: the largest the figure is drawn ([`Loaded::detail_skip`]).
pub(super) fn texture_job(l: &Loaded, look: &Appearance, body: Option<&ModelDef>, drawn: f32) -> Option<TextureJob> {
    let skip = l.detail_skip(drawn);
    let key = texture_key(&l.def, look, body, skip);
    // (A picture let go of: its texture stays as it was made.)
    if l.textures.borrow().contains_key(&key) || l.image().is_none() {
        return None;
    }
    let features: Vec<(Vec<[u8; 3]>, [u8; 3])> = feature_colors(&l.def, look, body).into_iter().map(|(s, c)| (s.to_vec(), c)).collect();
    // (The masked features too, as `texture_for` tints them: a job without them made a figure's
    // texture in the art's own colours, which the first one drawn later then kept, so the same
    // look showed two ways: a visitor built after the map's jobs wore its body's colours.)
    let tints: Vec<(FeatureMask, [u8; 3])> = if l.masks.is_empty() { Vec::new() } else { masked_colors(&l.def, look, body).into_iter().filter_map(|(n, c)| l.masks.iter().find(|m| m.name == n).map(|m| (m.clone(), c))).collect() };
    if features.is_empty() && tints.is_empty() && l.levels.borrow().is_some() {
        return None;
    }
    let recipe = Recipe { base: base_key(&l.def, look, body), skip, drawn, features: features.clone(), tints: tints.iter().map(|(m, c)| (m.name.clone(), *c)).collect(), close: false };
    Some(TextureJob { target: TextureTarget::Model(l.def.id.clone(), key), image: l.image().as_deref().cloned(), glow: l.emissive.clone(), features, tints, skip, recipe: Some(recipe) })
}

/// The key of the texture of a model of `def` in `look` (on `body`, a piece) in [`Loaded::textures`]:
/// one for every look of a model without colour features, which they all draw unchanged (one
/// texture on the card, not one per look and body; and its picture can go once that one is made,
/// [`Loaded::lets_go`]).
/// `skip`: the top levels its texture leaves out ([`Loaded::detail_skip`]): another texture.
pub(super) fn texture_key(def: &ModelDef, look: &Appearance, body: Option<&ModelDef>, skip: u32) -> u64 {
    keyed(base_key(def, look, body), skip)
}

/// [`texture_key`] without the detail: the same for a look's textures of every detail.
pub(super) fn base_key(def: &ModelDef, look: &Appearance, body: Option<&ModelDef>) -> u64 {
    if def.features.is_empty() {
        return hash(&(&Appearance::default().colors, None::<&String>));
    }
    hash(&(&look.colors, body.map(|b| &b.id)))
}

/// The key of the texture of [`base_key`] `base` with `skip` top levels left out.
pub(super) fn keyed(base: u64, skip: u32) -> u64 {
    hash(&(base, skip))
}

/// The colour features of `def` that `look` recolours, with their colours: the look's own
/// colour, else the feature's default.
/// A piece worn on `body` takes the body's default for a feature of the same name before its
/// own (an orc's green skin on the hands of its clothes).
pub(super) fn feature_colors<'a>(def: &'a ModelDef, look: &Appearance, body: Option<&ModelDef>) -> Vec<(&'a [[u8; 3]], [u8; 3])> {
    let of_body = |name: &str| body.and_then(|b| b.features.iter().find(|f| f.name == name)).and_then(|f| f.default);
    def.features.iter().filter(|f| f.mask.is_empty()).filter_map(|f| look.colors.get(&f.name).copied().or_else(|| of_body(&f.name)).or(f.default).map(|c| (f.shades.as_slice(), c))).collect()
}

/// The colours of `def`'s masked colour features ([`crate::defs::ColorFeature::mask`]) the look
/// gives them, as [`feature_colors`] finds them: (feature, colour).
pub(super) fn masked_colors<'a>(def: &'a ModelDef, look: &Appearance, body: Option<&ModelDef>) -> Vec<(&'a str, [u8; 3])> {
    let of_body = |name: &str| body.and_then(|b| b.features.iter().find(|f| f.name == name)).and_then(|f| f.default);
    def.features.iter().filter(|f| !f.mask.is_empty()).filter_map(|f| look.colors.get(&f.name).copied().or_else(|| of_body(&f.name)).or(f.default).map(|c| (f.name.as_str(), c))).collect()
}

/// The texture of `l` in the colours of `look` (its colour features recoloured).
/// `body`: the model a piece is worn on.
/// `skip`: the top levels it leaves out ([`Loaded::detail_skip`]); a model whose picture was let go
/// of keeps the texture it has.
pub(super) fn texture_for(l: &Loaded, look: &Appearance, body: Option<&ModelDef>, drawn: f32) -> Option<Texture2D> {
    let skip = l.detail_skip(drawn);
    let base = base_key(&l.def, look, body);
    let key = keyed(base, skip);
    if let Some(t) = l.textures.borrow().get(&key) {
        return Some(t.clone());
    }
    if let Some(page) = &l.page {
        let t = page.texture()?;
        l.keep_texture(key, t.clone(), Recipe { base, skip, drawn, ..Default::default() });
        return Some(t);
    }
    // (A picture let go of: the texture it has, until one for this detail arrives, read again
    // beside the frame: [`Models::follow_plan`].)
    if l.image().is_none() && l.levels.borrow().is_none() {
        let textures = l.textures.borrow();
        let recipes = l.recipes.borrow();
        let same_look = textures.iter().filter(|(k, _)| recipes.get(*k).is_some_and(|r| r.base == base)).min_by_key(|(k, _)| recipes.get(*k).map_or(u32::MAX, |r| r.skip));
        if let Some((_, t)) = same_look.or_else(|| textures.iter().next()) {
            // (A close view wants it whole: asked for beside the frame, [`Models::close_textures`].)
            if close_now() && skip == 0 && l.lets_go && same_look.is_some_and(|(k, _)| recipes.get(k).is_some_and(|r| r.skip > 0)) {
                let recipe = Recipe { base, skip: 0, drawn, close: true, ..Default::default() };
                CLOSE_WANTED.with(|w| w.borrow_mut().push((l.def.id.clone(), key, recipe)));
            }
            return Some(t.clone());
        }
    }
    let close = close_now() && skip == 0 && !l.lets_go;
    if close {
        CLOSE_MADE.with(|m| m.borrow_mut().push((l.def.id.clone(), key)));
    }
    let features = feature_colors(&l.def, look, body);
    let tints = if l.masks.is_empty() { Vec::new() } else { masked_colors(&l.def, look, body) };
    let recipe = |skip: u32| Recipe { base, skip, drawn, features: features.iter().map(|(s, c)| (s.to_vec(), *c)).collect(), tints: tints.iter().map(|(n, c)| (n.to_string(), *c)).collect(), close };
    // (Made ready where the model was: only the upload is left; whole, a building's.)
    if let Some((levels, image)) = (features.is_empty() && tints.is_empty()).then(|| l.levels.borrow_mut().take()).flatten().zip(l.image()) {
        let t = levels.upload(&image, l.emissive.as_ref(), l.model.wrap);
        l.keep_texture(key, t.clone(), recipe(0));
        return Some(t);
    }
    let mut img = l.image().as_deref().cloned()?;
    if !features.is_empty() {
        super::super::recolor::recolor(&mut img.bytes, &features);
    }
    if !tints.is_empty() {
        tint_masked(&mut img.bytes, &l.masks, &tints);
    }
    let t = model_texture(Some(&img), l.emissive.as_ref(), l.model.wrap, skip);
    l.keep_texture(key, t.clone(), recipe(skip));
    Some(t)
}

/// A model's texture on the graphics card: filtered linearly, with mipmaps (a big texture on a
/// small pose doesn't shimmer), clear texels given the colour beside them (no dark seams where
/// the filter reaches past a part's edge); a plain grey without a picture. `glow`: what of it
/// glows ([`Model::emissive`]), given to it as its emissive texture (filtered the same way);
/// `wrap`: how it shows past its edges ([`Model::wrap`]).
/// `skip`: the top levels left out ([`Levels::of`]).
pub(super) fn model_texture(image: Option<&Image>, glow: Option<&Image>, wrap: (Wrap, Wrap), skip: u32) -> Texture2D {
    match image {
        Some(img) => {
            let mut img = img.clone();
            img.bleed(4);
            Levels::of(&img, glow, skip).upload(&img, glow, wrap)
        }
        None => {
            let t = Texture2D::from_rgba8(1, 1, &[200, 200, 200, 255]);
            if let Some(g) = glow {
                t.set_emissive(Texture2D::from_image_mipmapped(g, MIP_LEVELS));
            }
            t
        }
    }
}
