//! Still models as the scene draws them: their mesh and texture, made on any thread ([`StillJob`]), and
//! where they stand.

use super::*;

impl Models {
    /// Where still model `id` stands on the ground, turned to `facing`: world pixels from its
    /// origin (x east, y south); None for figures and models in the air (a torch on a wall).
    pub fn ground_rect(&self, id: &str, facing: Facing) -> Option<Rect> {
        let lying = self.lying.borrow();
        let l = self.get(id).or_else(|| lying.get(id))?;
        let g = l.ground?;
        let k = l.def.height / l.height.max(1e-3);
        let yaw = facing_yaw(facing);
        let (s, c) = yaw.sin_cos();
        let corners = [vec2(g.x, g.y), vec2(g.x + g.w, g.y), vec2(g.x, g.y + g.h), vec2(g.x + g.w, g.y + g.h)].map(|p| vec2(p.x * c + p.y * s, -p.x * s + p.y * c) * k);
        let (lo, hi) = corners.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
    }

    /// Whether still model `id` is in the air: its lowest point off the ground (a torch on a wall,
    /// wares on a counter's top), so it casts no ground shadow. False for figures and for models
    /// not loaded.
    pub fn in_the_air(&self, id: &str) -> bool {
        self.get(id).is_some_and(|l| l.ground.is_none() && l.model.clips.is_empty() && l.model.joints.len() <= 1)
    }

    /// How high the lowest point of still model `id` is above the ground it stands on (world
    /// pixels): a window's sill on a wall's face, wares on a counter's top. None for figures and
    /// for models not loaded.
    pub fn lowest(&self, id: &str) -> Option<f32> {
        let l = self.get(id).filter(|l| l.model.clips.is_empty() && l.model.joints.len() <= 1)?;
        Some(l.lowest * l.def.height / l.height.max(1e-3))
    }

    /// How high the lowest and the highest point of still model `id` are above the ground it
    /// stands on (world pixels): a window's sill and top. None for figures and for models not
    /// loaded.
    pub fn span(&self, id: &str) -> Option<(f32, f32)> {
        let l = self.get(id).filter(|l| l.model.clips.is_empty() && l.model.joints.len() <= 1)?;
        Some((l.lowest * l.def.height / l.height.max(1e-3), l.def.height))
    }

    /// How far still model `id` reaches to each side of its middle, how high its lowest and its highest point are (world
    /// pixels, unturned). None for figures and for models not loaded.
    pub fn extent(&self, id: &str) -> Option<(f32, f32, f32)> {
        let l = self.get(id).filter(|l| l.model.clips.is_empty() && l.model.joints.len() <= 1)?;
        let k = l.def.height / l.height.max(1e-3);
        Some((l.half * k, l.lowest * k, l.highest * k))
    }

    /// The texture of model `id`'s still mesh at the detail now when it is on the card (nothing
    /// made, nothing loaded).
    pub fn still_texture_now(&self, id: &str) -> Option<Texture2D> {
        let l = self.loaded_now(id)?;
        l.textures.borrow().get(&texture_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None, l.detail_skip(1.0))).cloned()
    }

    /// Model `id` at rest as the scene draws it live instead
    /// of its picture (its `idle` clip's first frame, as [`Assets::draw_prop`](super::super::Assets::draw_prop)
    /// poses it).
    pub fn still_mesh(&self, id: &str) -> Option<StillMesh> {
        let l = self.get(id)?;
        let g = still_geometry(l);
        Some(StillMesh { vertices: g.vertices, indices: g.indices, texture: self.still_texture(id), scale: g.scale, yaw: g.yaw, grounded: g.grounded, parts: g.parts })
    }

    /// The texture of model `id`'s still mesh ([`Models::still_mesh`]): made on the card when
    /// first asked for.
    pub fn still_texture(&self, id: &str) -> Option<Texture2D> {
        let l = self.get(id)?;
        texture_for(l, &Appearance { model: id.to_string(), ..Default::default() }, None, 1.0)
    }

    /// What makes model `id`'s still mesh on any thread ([`StillJob::make`], [`StillJob::make_all`]:
    /// with its texture's levels when the texture isn't on the card yet; the model loaded now when
    /// it hasn't arrived yet). None when it has no mesh.
    pub fn still_job(&self, id: &str) -> Option<StillJob> {
        let l = self.get(id)?;
        let look = Appearance { model: id.to_string(), ..Default::default() };
        let skip = l.detail_skip(1.0);
        let picture = (!l.textures.borrow().contains_key(&texture_key(&l.def, &look, None, skip)) && l.levels.borrow().is_none() && feature_colors(&l.def, &look, None).is_empty()).then(|| l.image()).flatten();
        Some(StillJob { core: l.core.clone(), picture, skip })
    }

    /// Model `id`'s still texture from what [`StillJob::make_all`] made on another thread (only
    /// the upload is left), else as [`Models::still_texture`] makes it.
    pub fn adopt_still_texture(&self, id: &str, made: Option<StillTexture>) -> Option<Texture2D> {
        let l = self.get(id)?;
        let skip = made.as_ref().map_or_else(|| l.detail_skip(1.0), |m| m.skip);
        let key = texture_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None, skip);
        if let Some(t) = l.textures.borrow().get(&key) {
            return Some(t.clone());
        }
        match made {
            Some(StillTexture { image, levels, .. }) => {
                let t = levels.upload(&image, l.emissive.as_ref(), l.model.wrap);
                l.keep_texture(key, t.clone(), Recipe { base: base_key(&l.def, &Appearance { model: id.to_string(), ..Default::default() }, None), skip, drawn: 1.0, ..Default::default() });
                Some(t)
            }
            None => self.still_texture(id),
        }
    }
}

/// A still model's mesh at rest for the 3D scene ([`Models::still_mesh`]): vertices in model units
/// (x east, y up, z south from its origin), indices, texture, world pixels per model unit, the turn
/// of its clip (radians) and whether it stands on the ground (the ambient shade near it).
pub struct StillMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub texture: Option<Texture2D>,
    pub scale: f32,
    pub yaw: f32,
    pub grounded: bool,
    /// Ranges of `indices` drawn apart ([`Model::parts`]).
    pub parts: Vec<std::ops::Range<u32>>,
}

/// A still model's mesh at rest without its texture ([`StillMesh`]): what any thread can make
/// ([`Models::still_job`]).
pub struct StillGeometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub scale: f32,
    pub yaw: f32,
    pub grounded: bool,
    pub parts: Vec<std::ops::Range<u32>>,
}

/// A model to make the still geometry of on another thread ([`Models::still_job`]), and whether
/// its texture's levels are made there too.
pub struct StillJob {
    core: std::sync::Arc<Core>,
    /// Its picture when its texture is made there too.
    pub(super) picture: Option<std::sync::Arc<Image>>,
    /// The top levels its texture leaves out ([`Loaded::detail_skip`]).
    skip: u32,
}

/// A still model's texture made ready on another thread: its picture bled and its levels
/// ([`Models::adopt_still_texture`] uploads them).
pub struct StillTexture {
    image: Image,
    levels: Levels,
    /// The top levels left out ([`StillJob::skip`]).
    skip: u32,
}

impl StillJob {
    /// The still geometry.
    pub fn make(&self) -> StillGeometry {
        still_geometry(&self.core)
    }

    /// The still geometry, and its texture made ready when it isn't on the card yet (the CPU work
    /// [`Models::still_texture`] would do: the picture bled, its mipmaps).
    pub fn make_all(&self) -> (StillGeometry, Option<StillTexture>) {
        let texture = self.picture.as_deref().cloned().map(|mut image| {
            image.bleed(4);
            let levels = Levels::of(&image, self.core.emissive.as_ref(), self.skip);
            StillTexture { image, levels, skip: self.skip }
        });
        (self.make(), texture)
    }
}

/// Model `c` at rest: the first frame of its idle clip, skinned ([`Models::still_mesh`]).
fn still_geometry(c: &Core) -> StillGeometry {
    let look = Appearance { model: c.def.id.clone(), ..Default::default() };
    let gear = Gear::default();
    let req = PoseReq { look: &look, gear: &gear, anim: "idle", time: 0.0, once: false, facing: Facing::Down, turn: 0, bust: false };
    let (clip, _, time) = clip_frame(c, &req);
    let world = c.model.pose(clip.as_deref().and_then(|n| c.model.clip(n)), time);
    let mut skinned = Vec::new();
    c.model.skin(&c.skin_world(&world), &mut skinned);
    let vertices = skinned.iter().zip(&c.model.vertices).map(|((p, n), v)| Vertex { position: *p, uv: v.uv, color: v.color, normal: vec4(n.x, n.y, n.z, 0.0) }).collect();
    StillGeometry {
        vertices,
        indices: c.model.indices.iter().map(|&i| i as u32).collect(),
        scale: c.def.height.max(4.0) / c.height,
        yaw: clip.and_then(|n| c.align.get(&n).copied()).unwrap_or(0.0),
        grounded: c.lowest < c.height * 0.1,
        parts: c.model.parts.clone(),
    }
}
