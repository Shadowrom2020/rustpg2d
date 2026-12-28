//! 3D character models: rigged glTF binaries (`.glb` under `models/`) as Meshy, Blender and most
//! tools write them. A [`Model`] keeps the skinned mesh (positions, normals, UVs, vertex colours, four joints and
//! weights per vertex), the node tree with the skin's joints, the animation clips (more can come
//! from other files of the same rig: [`Model::add_clips`]) and the base-colour texture, downsized
//! for the pixel look. [`Model::pose`] samples a clip into node transforms (root motion removed),
//! [`Model::skin`] deforms the mesh. Drawing is `render/model/`.

use anyhow::{anyhow, bail, Context, Result};
use gfx::math::{Mat4, Quat, Vec2, Vec3};
use gfx::texture::{Image, Wrap};

pub mod carry;

/// The model characters without one of their own are drawn as (a project may have its own).
pub const MANNEQUIN: &str = "mannequin";

/// One vertex of the skinned mesh in its bind pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinVertex {
    pub pos: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
    /// The vertex colour (`COLOR_0`), multiplied into the texture's colour when drawn: a baked
    /// shade, or a model painted by its vertices. White where the file has none.
    pub color: [u8; 4],
}

/// The colour of a vertex without one of its own: multiplying by it changes nothing.
pub const WHITE: [u8; 4] = [255; 4];

/// A node of the model's tree (bones are nodes) with its rest transform.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

/// What a track animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Translation,
    Rotation,
    Scale,
}

/// The keyframes of one node property.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub node: usize,
    pub path: Path,
    /// Hold each key until the next (else linear: lerp, slerp for rotations).
    pub step: bool,
    pub times: Vec<f32>,
    /// x, y, z(, w) per key.
    pub values: Vec<[f32; 4]>,
}

impl Track {
    /// Its value at `t` seconds, as the game plays it (held before its first key and after its last).
    pub fn at(&self, t: f32) -> [f32; 4] {
        sample(self, t)
    }
}

/// An animation clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    /// Seconds.
    pub duration: f32,
    pub tracks: Vec<Track>,
}

/// A loaded model.
#[derive(Clone, Debug)]
pub struct Model {
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u16>,
    pub nodes: Vec<Node>,
    /// Node indices, parents before children.
    order: Vec<usize>,
    /// The skin's joints (node indices) and their inverse bind matrices.
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
    pub clips: Vec<Clip>,
    /// The base-colour texture (at most [`TEXTURE_MAX`] pixels on a side), if any.
    pub texture: Option<Image>,
    /// What glows, read with the same texture coordinates as `texture` ([`Model::load`]: glTF's
    /// emissive): the 3D scene adds it after the light. None when nothing glows.
    pub emissive: Option<Image>,
    /// Ranges of `indices` drawn apart from the rest (a round room's sectors, each whole and as a
    /// kerb: [`crate::building`]); empty for most.
    pub parts: Vec<std::ops::Range<u32>>,
    /// How `texture` (and `emissive`) show past their edges, across and down: as the file's
    /// sampler of the texture says (glTF: repeated without a sampler) where the mesh's texture
    /// coordinates leave 0..1, else clamped to the edge ([`texture_wrap`]).
    pub wrap: (Wrap, Wrap),
}

/// How far texture coordinates may stray outside 0..1 and still count as inside (exporters'
/// rounding): such a mesh keeps its texture clamped.
const UV_SLACK: f32 = 0.001;

/// glTF's wrap mode as a texture's.
fn wrap_of(m: gltf::texture::WrappingMode) -> Wrap {
    match m {
        gltf::texture::WrappingMode::ClampToEdge => Wrap::Clamp,
        gltf::texture::WrappingMode::MirroredRepeat => Wrap::Mirror,
        gltf::texture::WrappingMode::Repeat => Wrap::Repeat,
    }
}

/// How a model's texture wraps (across, down): as its file's sampler says (`asked`) on an axis
/// where the texture coordinates leave 0..1 (`outside`), else clamped. Within 0..1 a repeating
/// texture shows the same picture but for its edges' pixels, which the filter blends with the
/// opposite edge: models made against clamping (the engine clamped every texture before) would
/// grow seams there.
pub fn texture_wrap(asked: (Wrap, Wrap), outside: (bool, bool)) -> (Wrap, Wrap) {
    (if outside.0 { asked.0 } else { Wrap::Clamp }, if outside.1 { asked.1 } else { Wrap::Clamp })
}

/// Textures are downsized to this (in full colour): a person is drawn up to a few hundred pixels
/// tall (the look study: 1024 for people and creatures; props need no more).
pub const TEXTURE_MAX: u16 = 1024;

impl Model {
    /// About how many bytes it holds: its mesh, nodes, clips and texture (`RUSTPG_PERF`'s
    /// memory lines; an estimate, the vectors' spare room left out).
    pub fn bytes(&self) -> usize {
        use std::mem::size_of;
        let tracks: usize = self.clips.iter().flat_map(|c| &c.tracks).map(|t| t.times.len() * size_of::<f32>() + t.values.len() * size_of::<[f32; 4]>() + size_of::<Track>()).sum();
        self.vertices.len() * size_of::<SkinVertex>()
            + self.indices.len() * size_of::<u16>()
            + self.nodes.len() * size_of::<Node>()
            + self.inverse_bind.len() * size_of::<Mat4>()
            + tracks
            + self.texture.as_ref().map_or(0, |t| t.bytes.len())
            + self.emissive.as_ref().map_or(0, |t| t.bytes.len())
    }

    /// A model that never moves (a building made by [`crate::building`]): one joint, no clips.
    pub fn still(vertices: Vec<SkinVertex>, indices: Vec<u16>, texture: Option<Image>) -> Model {
        let root = Node { name: String::new(), parent: None, t: Vec3::ZERO, r: Quat::IDENTITY, s: Vec3::ONE };
        Model { vertices, indices, nodes: vec![root], order: vec![0], joints: vec![0], inverse_bind: vec![Mat4::IDENTITY], clips: Vec::new(), texture, emissive: None, parts: Vec::new(), wrap: Default::default() }
    }

    /// Reads a `.glb` (one skinned mesh; several primitives are merged, the first textured
    /// material gives the texture). What glows is glTF's emissive ([`Model::emissive`]): the
    /// first `emissiveTexture` of a material (texture coordinates 0) times its `emissiveFactor`
    /// and `KHR_materials_emissive_strength`; a model of plain-coloured materials glows by each
    /// material's factor alone, as its colours are a palette ([`emissive_of`]).
    pub fn load(glb: &[u8]) -> Result<Model> {
        Self::load_with(glb, TEXTURE_MAX)
    }

    /// [`Model::load`] with its texture downsized to `texture_max` pixels.
    pub fn load_with(glb: &[u8], texture_max: u16) -> Result<Model> {
        let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
        let blob = g.blob.as_deref();
        let buf = |b: gltf::Buffer| match b.source() {
            gltf::buffer::Source::Bin => blob,
            gltf::buffer::Source::Uri(_) => None,
        };
        let nodes = read_nodes(&g.document);
        let order = topo_order(&nodes);
        let mesh_node = g.document.nodes().find(|n| n.mesh().is_some() && n.skin().is_some()).or_else(|| g.document.nodes().find(|n| n.mesh().is_some())).ok_or_else(|| anyhow!("the file has no mesh"))?;
        let mesh = mesh_node.mesh().unwrap();
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let mut texture = None;
        // (The first textured material's sampler, and whether its coordinates leave the picture.)
        let mut wrap = (Wrap::Clamp, Wrap::Clamp);
        let mut outside = (false, false);
        // Parts without a texture (models made of plain-coloured materials) get one texel each
        // of a palette texture with their material's colour.
        let prims: Vec<_> = mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles).collect();
        let untextured = prims.iter().all(|p| p.material().pbr_metallic_roughness().base_color_texture().is_none());
        let n_parts = prims.len().max(1);
        let mut palette = Vec::new();
        let mut glows = Vec::new();
        for (part, p) in prims.iter().enumerate() {
            let r = p.reader(buf);
            let pos: Vec<[f32; 3]> = r.read_positions().ok_or_else(|| anyhow!("a mesh part without positions"))?.collect();
            let n = pos.len();
            let normals: Vec<[f32; 3]> = r.read_normals().map(|i| i.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; n]);
            let uvs: Vec<[f32; 2]> = if untextured {
                let c = p.material().pbr_metallic_roughness().base_color_factor();
                palette.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
                glows.extend(glow_factor(&p.material()).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
                glows.push(255);
                vec![[(part as f32 + 0.5) / n_parts as f32, 0.5]; n]
            } else {
                let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|i| i.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; n]);
                if p.material().pbr_metallic_roughness().base_color_texture().is_some() {
                    let off = |v: f32| !(-UV_SLACK..=1.0 + UV_SLACK).contains(&v);
                    outside = (outside.0 || uv.iter().any(|t| off(t[0])), outside.1 || uv.iter().any(|t| off(t[1])));
                }
                uv
            };
            let joints: Vec<[u16; 4]> = r.read_joints(0).map(|i| i.into_u16().collect()).unwrap_or_else(|| vec![[0; 4]; n]);
            let weights: Vec<[f32; 4]> = r.read_weights(0).map(|i| i.into_f32().collect()).unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; n]);
            let colors: Vec<[u8; 4]> = r.read_colors(0).map(|i| i.into_rgba_u8().collect()).unwrap_or_else(|| vec![WHITE; n]);
            let base = vertices.len() as u32;
            if base as usize + n > u16::MAX as usize {
                bail!("the model has more than {} vertices: reduce it to about 5000 triangles", u16::MAX);
            }
            for k in 0..n {
                let w = weights[k];
                let sum = (w[0] + w[1] + w[2] + w[3]).max(1e-6);
                vertices.push(SkinVertex { pos: pos[k].into(), normal: normals[k].into(), uv: uvs[k].into(), joints: joints[k], weights: w.map(|x| x / sum), color: colors.get(k).copied().unwrap_or(WHITE) });
            }
            match r.read_indices() {
                Some(ix) => indices.extend(ix.into_u32().map(|i| (i + base) as u16)),
                None => indices.extend((0..n as u32).map(|i| (i + base) as u16)),
            }
            if texture.is_none() {
                if let Some(t) = p.material().pbr_metallic_roughness().base_color_texture() {
                    texture = read_image(&t.texture().source(), blob, texture_max).ok();
                    let s = t.texture().sampler();
                    wrap = (wrap_of(s.wrap_s()), wrap_of(s.wrap_t()));
                }
            }
        }
        if vertices.is_empty() {
            bail!("the mesh has no triangles");
        }
        if untextured && !palette.is_empty() {
            let mut im = Image::gen_image_color(n_parts as u16, 1, gfx::color::WHITE);
            im.bytes.copy_from_slice(&palette);
            texture = Some(im);
        }
        let emissive = if untextured {
            let mut im = Image::gen_image_color(n_parts as u16, 1, gfx::color::BLACK);
            im.bytes.copy_from_slice(&glows);
            Some(im)
        } else {
            emissive_of(&prims, blob, texture_max)
        };
        let emissive = emissive.filter(|e| e.bytes.as_chunks::<4>().0.iter().any(|p| p[0] > 0 || p[1] > 0 || p[2] > 0));
        let (joints, inverse_bind) = match mesh_node.skin() {
            Some(skin) => {
                let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
                let ib: Vec<Mat4> = match skin.reader(buf).read_inverse_bind_matrices() {
                    Some(m) => m.map(|c| Mat4::from_cols_array_2d(&c)).collect(),
                    None => vec![Mat4::IDENTITY; joints.len()],
                };
                (joints, ib)
            }
            // Unrigged: one joint, the mesh's own node (rig templates add bones later).
            None => (vec![mesh_node.index()], vec![Mat4::IDENTITY]),
        };
        let wrap = texture_wrap(wrap, outside);
        let mut m = Model { vertices, indices, nodes, order, joints, inverse_bind, clips: Vec::new(), texture, emissive, parts: Vec::new(), wrap };
        m.clips = read_clips(&g.document, blob, &|i| Some(i));
        Ok(m)
    }

    /// Adds the clips of another `.glb` of the same rig (its nodes matched by name). Returns
    /// how many were added; clips named like an existing one replace it.
    pub fn add_clips(&mut self, glb: &[u8]) -> Result<usize> {
        let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
        let names: Vec<String> = g.document.nodes().map(|n| n.name().unwrap_or("").to_string()).collect();
        let map = |i: usize| self.nodes.iter().position(|n| !n.name.is_empty() && n.name == names[i]);
        let mut clips = read_clips(&g.document, g.blob.as_deref(), &map);
        self.move_to_own_frames(&g.document, &map, &mut clips);
        let n = clips.len();
        for c in clips {
            self.clips.retain(|o| o.name != c.name);
            self.clips.push(c);
        }
        Ok(n)
    }

    /// Brings `clips` read from file `doc` of this rig into this model's own frames: a file may
    /// hold the same skeleton under a parent that rests another way (Meshy's animation files from
    /// its API v2 on stand the armature up by a quarter turn and lay the hips back by one, where
    /// the rigged model's file has neither), and its keys are written in that parent's frame.
    /// The keys of every animated node whose parent the clip leaves alone are moved from the
    /// file's parent frame into this model's, so the figure moves in the world as the file has
    /// it; where the frames agree (the usual case) nothing changes.
    fn move_to_own_frames(&self, doc: &gltf::Document, map: &dyn Fn(usize) -> Option<usize>, clips: &mut [Clip]) {
        // The file's nodes at rest in the world, and each one's parent.
        let count = doc.nodes().count();
        let mut parent: Vec<Option<usize>> = vec![None; count];
        for n in doc.nodes() {
            for c in n.children() {
                parent[c.index()] = Some(n.index());
            }
        }
        let local: Vec<Mat4> = doc.nodes().map(|n| Mat4::from_cols_array_2d(&n.transform().matrix())).collect();
        let world_there = |mut i: usize| {
            let mut m = local[i];
            while let Some(p) = parent[i] {
                m = local[p] * m;
                i = p;
            }
            m
        };
        let here = self.pose(None, 0.0);
        // Per node of this model: the turn from the file's parent frame into its own (None: the same).
        let mut fix: Vec<Option<Mat4>> = vec![None; self.nodes.len()];
        for (i, above) in parent.iter().enumerate() {
            let Some(j) = map(i) else { continue };
            let there = above.map_or(Mat4::IDENTITY, world_there);
            let own = self.nodes[j].parent.map_or(Mat4::IDENTITY, |p| here[p]);
            let d = own.inverse() * there;
            if !d.abs_diff_eq(Mat4::IDENTITY, 1e-4) && d.is_finite() {
                fix[j] = Some(d);
            }
        }
        for c in clips {
            let animated: Vec<usize> = c.tracks.iter().map(|t| t.node).collect();
            for tr in &mut c.tracks {
                let Some(d) = fix[tr.node] else { continue };
                if self.nodes[tr.node].parent.is_some_and(|p| animated.contains(&p)) {
                    continue;
                }
                let turn = Quat::from_mat4(&d).normalize();
                match tr.path {
                    Path::Rotation => {
                        for v in &mut tr.values {
                            let q = (turn * Quat::from_xyzw(v[0], v[1], v[2], v[3])).normalize();
                            *v = [q.x, q.y, q.z, q.w];
                        }
                    }
                    Path::Translation => {
                        for v in &mut tr.values {
                            let p = d.transform_point3(Vec3::new(v[0], v[1], v[2]));
                            *v = [p.x, p.y, p.z, 0.0];
                        }
                    }
                    Path::Scale => {}
                }
            }
        }
    }

    /// Adds the clips of a `.glb` rigged on another model with the same bone names, fitted to this
    /// model's bones: every rotation key becomes key · inverse(its rest there) · rest here (the
    /// clip's rest pose is this model's), translation keys take this model's bone offsets (its own
    /// proportions), and the hips move by the clip's offsets scaled to this model's hip height.
    /// Returns how many were added; clips named like one the model has are left out (its own come
    /// first).
    pub fn add_clips_retargeted(&mut self, glb: &[u8]) -> Result<usize> {
        let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
        let src: Vec<(String, Vec3, Quat)> = g
            .document
            .nodes()
            .map(|n| {
                let (t, r, _) = n.transform().decomposed();
                (n.name().unwrap_or("").to_string(), Vec3::from(t), Quat::from_array(r).normalize())
            })
            .collect();
        let map = |i: usize| self.nodes.iter().position(|n| !n.name.is_empty() && n.name == src[i].0);
        // The clip's rest per node of this model (the last source node of that name).
        let mut rest: Vec<Option<(Vec3, Quat)>> = vec![None; self.nodes.len()];
        for (i, s) in src.iter().enumerate() {
            if let Some(j) = map(i) {
                rest[j] = Some((s.1, s.2));
            }
        }
        let root = self.root_joint();
        let mut clips = read_clips(&g.document, g.blob.as_deref(), &map);
        for c in &mut clips {
            for tr in &mut c.tracks {
                let Some((st, sr)) = rest[tr.node] else { continue };
                let (dt, dr) = (self.nodes[tr.node].t, self.nodes[tr.node].r);
                match tr.path {
                    Path::Rotation => {
                        let fix = sr.inverse() * dr;
                        for v in &mut tr.values {
                            let q = (Quat::from_xyzw(v[0], v[1], v[2], v[3]) * fix).normalize();
                            *v = [q.x, q.y, q.z, q.w];
                        }
                    }
                    Path::Translation if Some(tr.node) == root => {
                        let k = if st.length() > 1e-6 { dt.length() / st.length() } else { 1.0 };
                        for v in &mut tr.values {
                            let p = dt + (Vec3::new(v[0], v[1], v[2]) - st) * k;
                            *v = [p.x, p.y, p.z, 0.0];
                        }
                    }
                    Path::Translation => tr.values.fill([dt.x, dt.y, dt.z, 0.0]),
                    Path::Scale => {}
                }
            }
        }
        clips.retain(|c| self.clip(&c.name).is_none());
        let n = clips.len();
        self.clips.extend(clips);
        Ok(n)
    }

    /// How many of the nodes clip file `glb` animates this model has (by name), of how many: a
    /// clip shared from another model needs its bones.
    pub fn bones_matched(&self, glb: &[u8]) -> Result<(usize, usize)> {
        let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
        let mut animated: Vec<String> = g.document.animations().flat_map(|a| a.channels().map(|c| c.target().node().name().unwrap_or("").to_string()).collect::<Vec<_>>()).collect();
        animated.sort();
        animated.dedup();
        let matched = animated.iter().filter(|n| !n.is_empty() && self.nodes.iter().any(|m| m.name == **n)).count();
        Ok((matched, animated.len()))
    }

    /// One more joint of the skin: `name` under node `parent` (at `parent_rest` at rest), at `at` and upright at rest.
    pub fn add_joint(&mut self, name: &str, parent: usize, parent_rest: Mat4, at: Vec3) {
        let (s, r, t) = (parent_rest.inverse() * Mat4::from_translation(at)).to_scale_rotation_translation();
        self.nodes.push(Node { name: name.to_string(), parent: Some(parent), t, r, s });
        self.order.push(self.nodes.len() - 1);
        self.joints.push(self.nodes.len() - 1);
        self.inverse_bind.push(Mat4::from_translation(-at));
    }

    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// Whether `t` is the still track [`put_clip`] gives a clip that goes on after its last key: it moves nothing.
    pub fn keeps_length(&self, t: &Track) -> bool {
        let Some(n) = self.nodes.get(t.node) else { return false };
        t.step && t.path == Path::Translation && t.times.len() == 2 && t.times[0] == 0.0 && t.values.iter().all(|v| (Vec3::new(v[0], v[1], v[2]) - n.t).abs().max_element() <= 1e-4 * n.t.abs().max_element().max(1e-3))
    }

    /// The node whose name contains `part` (case-insensitive), the shortest such name first
    /// (`"hand"` finds `RightHand` before `RightHandThumb1`).
    pub fn node(&self, part: &str) -> Option<usize> {
        let p = part.to_lowercase();
        self.nodes.iter().enumerate().filter(|(_, n)| n.name.to_lowercase().contains(&p)).min_by_key(|(_, n)| n.name.len()).map(|(i, _)| i)
    }

    /// The root bone (the hips): the skin's first joint.
    pub fn root_joint(&self) -> Option<usize> {
        self.node("hips").or_else(|| self.joints.first().copied())
    }

    /// World transforms of every node for `clip` at `t` seconds (looping; None = the rest pose).
    /// The root bone's horizontal movement is removed, so walking stays in place.
    pub fn pose(&self, clip: Option<&Clip>, t: f32) -> Vec<Mat4> {
        let mut local: Vec<(Vec3, Quat, Vec3)> = self.nodes.iter().map(|n| (n.t, n.r, n.s)).collect();
        if let Some(c) = clip {
            let t = if c.duration > 0.0 { t.rem_euclid(c.duration) } else { 0.0 };
            for tr in &c.tracks {
                let v = sample(tr, t);
                let l = &mut local[tr.node];
                match tr.path {
                    Path::Translation => l.0 = Vec3::new(v[0], v[1], v[2]),
                    Path::Rotation => l.1 = Quat::from_xyzw(v[0], v[1], v[2], v[3]).normalize(),
                    Path::Scale => l.2 = Vec3::new(v[0], v[1], v[2]),
                }
            }
        }
        let mut world = vec![Mat4::IDENTITY; self.nodes.len()];
        for &i in &self.order {
            let (t, r, s) = local[i];
            let m = Mat4::from_scale_rotation_translation(s, r, t);
            world[i] = match self.nodes[i].parent {
                Some(p) => world[p] * m,
                None => m,
            };
        }
        if let (Some(_), Some(root)) = (clip, self.root_joint()) {
            let rest = self.pose(None, 0.0)[root].w_axis.truncate();
            let now = world[root].w_axis.truncate();
            let shift = Mat4::from_translation(Vec3::new(rest.x - now.x, 0.0, rest.z - now.z));
            for w in &mut world {
                *w = shift * *w;
            }
        }
        world
    }

    /// The deformed mesh for node transforms `world` (from [`Model::pose`]): positions and
    /// normals per vertex, in the model's space.
    pub fn skin(&self, world: &[Mat4], out: &mut Vec<(Vec3, Vec3)>) {
        let mats: Vec<Mat4> = self.joints.iter().zip(&self.inverse_bind).map(|(&j, ib)| world[j] * *ib).collect();
        out.clear();
        out.extend(self.vertices.iter().map(|v| {
            let mut m = Mat4::ZERO;
            for k in 0..4 {
                if v.weights[k] > 0.0 {
                    if let Some(j) = mats.get(v.joints[k] as usize) {
                        m += *j * v.weights[k];
                    }
                }
            }
            (m.transform_point3(v.pos), skin_normal(&m, v.normal))
        }));
    }

    /// For a piece worn on `body`: each of this model's joints as the body's node of the same
    /// name (None = the body has no such bone; its vertices then stay where they were bound).
    pub fn bind_to(&self, body: &Model) -> Vec<Option<usize>> {
        self.joints.iter().map(|&j| self.nodes.get(j).filter(|n| !n.name.is_empty()).and_then(|n| body.nodes.iter().position(|b| b.name == n.name))).collect()
    }

    /// As [`Model::skin`] for a piece: deformed by `world`, the node transforms of the body it
    /// is worn on, through `bind` ([`Model::bind_to`]).
    pub fn skin_on(&self, world: &[Mat4], bind: &[Option<usize>], out: &mut Vec<(Vec3, Vec3)>) {
        let mats: Vec<Mat4> = bind.iter().zip(&self.inverse_bind).map(|(b, ib)| b.and_then(|n| world.get(n)).map_or(Mat4::IDENTITY, |w| *w * *ib)).collect();
        self.skin_mats(&mats, out);
    }

    /// The deformed mesh for one skinning matrix per joint (`mats`: a joint's world transform times
    /// its inverse bind matrix).
    pub fn skin_mats(&self, mats: &[Mat4], out: &mut Vec<(Vec3, Vec3)>) {
        out.clear();
        out.extend(self.vertices.iter().map(|v| {
            let mut m = Mat4::ZERO;
            for k in 0..4 {
                if v.weights[k] > 0.0 {
                    if let Some(j) = mats.get(v.joints[k] as usize) {
                        m += *j * v.weights[k];
                    }
                }
            }
            (m.transform_point3(v.pos), skin_normal(&m, v.normal))
        }));
    }

    /// The direction a clip's body faces on average, as a turn about the up axis (radians, 0 =
    /// facing +Z, the glTF front): square to the line through the hips and the shoulders. None
    /// without such bones. Turning by its negative makes the clip face the front.
    pub fn facing_of(&self, clip: Option<&Clip>) -> Option<f32> {
        let bones = ["leftupleg", "rightupleg", "leftarm", "rightarm"].map(|b| self.node(b));
        let [Some(lu), Some(ru), Some(la), Some(ra)] = bones else { return None };
        let n = if clip.is_some() { 16 } else { 1 };
        let mut acc = Vec3::ZERO;
        for k in 0..n {
            let t = clip.map_or(0.0, |c| c.duration * k as f32 / n as f32);
            let w = self.pose(clip, t);
            let p = |i: usize| w[i].w_axis.truncate();
            let lateral = (p(lu) - p(ru)) + (p(la) - p(ra));
            acc += lateral.cross(Vec3::Y).normalize_or_zero();
        }
        (acc.length() > 1e-4).then(|| acc.x.atan2(acc.z))
    }

    /// The skin's joints at rest: (node index, name, position, parent joint node) in model space.
    pub fn joints_at_rest(&self) -> Vec<(usize, String, Vec3, Option<usize>)> {
        let w = self.pose(None, 0.0);
        let joint_parent = |mut i: usize| loop {
            match self.nodes[i].parent {
                Some(p) if self.joints.contains(&p) => return Some(p),
                Some(p) => i = p,
                None => return None,
            }
        };
        self.joints.iter().map(|&j| (j, self.nodes[j].name.clone(), w[j].w_axis.truncate(), joint_parent(j))).collect()
    }

    /// This (unrigged) model with `template`'s skeleton and clips: the mesh is turned by `turn`
    /// degrees about the up axis, the template's joints are stretched from the template mesh's
    /// bounds over this mesh's bounds (each axis on its own), the `nudges` (joint name, offset in
    /// parts of the height) move single joints, and every vertex is bound to the four bones
    /// nearest to it. Rotations of the template's clips play as they are; their moves (the body
    /// bobbing) scale with the height.
    pub fn fit_rig(&self, template: &Model, turn: f32, nudges: &[(String, [f32; 3])]) -> Result<Model> {
        let tpl = template;
        if tpl.joints.len() < 2 {
            bail!("the rig template has no skeleton");
        }
        // The mesh at rest, turned, in model space.
        let rot = Quat::from_rotation_y(turn.to_radians());
        let mut pts = Vec::new();
        self.skin(&self.pose(None, 0.0), &mut pts);
        for (p, n) in &mut pts {
            (*p, *n) = (rot * *p, rot * *n);
        }
        let bounds = |pts: &[(Vec3, Vec3)]| pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)));
        // Standing on the ground at its middle, as rigged characters do (models made from
        // pictures have their origin at their centre: half of them would be below the ground).
        let (lo, hi) = bounds(&pts);
        let shift = Vec3::new(-(lo.x + hi.x) / 2.0, -lo.y, -(lo.z + hi.z) / 2.0);
        for (p, _) in &mut pts {
            *p += shift;
        }
        let (mlo, mhi) = bounds(&pts);
        let tw = tpl.pose(None, 0.0);
        let mut tp = Vec::new();
        tpl.skin(&tw, &mut tp);
        let (tlo, thi) = bounds(&tp);
        let scale = (mhi - mlo) / (thi - tlo).max(Vec3::splat(1e-5));
        let height = (mhi.y - mlo.y).max(1e-5);
        let target = |j: usize| -> Vec3 {
            let nudge = nudges.iter().find(|(n, _)| *n == tpl.nodes[j].name).map_or(Vec3::ZERO, |(_, o)| Vec3::from(*o) * height);
            mlo + (tw[j].w_axis.truncate() - tlo) * scale + nudge
        };
        // The template's tree with its joints moved to their targets (rotations kept, so the
        // clips' turns still mean the same).
        let mut nodes = tpl.nodes.clone();
        let mut world = vec![Mat4::IDENTITY; nodes.len()];
        for &i in &tpl.order {
            let parent = nodes[i].parent.map_or(Mat4::IDENTITY, |p| world[p]);
            if tpl.joints.contains(&i) {
                nodes[i].t = parent.inverse().transform_point3(target(i));
            }
            world[i] = parent * Mat4::from_scale_rotation_translation(nodes[i].s, nodes[i].r, nodes[i].t);
        }
        let inverse_bind: Vec<Mat4> = tpl.joints.iter().map(|&j| world[j].inverse()).collect();
        // Bones as segments from a joint to each of its child joints; a last joint (a head, a
        // tail's tip) goes on in its parent bone's direction for half that bone's length.
        let pos = |j: usize| world[j].w_axis.truncate();
        let mut bones: Vec<(usize, Vec3, Vec3)> = Vec::new();
        for (k, &j) in tpl.joints.iter().enumerate() {
            let kids: Vec<usize> = tpl.joints.iter().copied().filter(|&c| nodes[c].parent == Some(j)).collect();
            if kids.is_empty() {
                let from = nodes[j].parent.filter(|p| tpl.joints.contains(p)).map_or(pos(j), pos);
                bones.push((k, pos(j), pos(j) + (pos(j) - from) * 0.5));
            }
            bones.extend(kids.into_iter().map(|c| (k, pos(j), pos(c))));
        }
        let near = 0.02 * height;
        let vertices = self
            .vertices
            .iter()
            .zip(&pts)
            .map(|(v, (p, n))| {
                // The nearest distance to each joint's bones, then the four nearest joints.
                let mut d = vec![f32::MAX; tpl.joints.len()];
                for (k, a, b) in &bones {
                    d[*k] = d[*k].min(segment_distance(*p, *a, *b));
                }
                let mut order: Vec<usize> = (0..d.len()).collect();
                order.sort_by(|a, b| d[*a].total_cmp(&d[*b]));
                let (mut joints, mut weights) = ([0u16; 4], [0f32; 4]);
                for (s, &k) in order.iter().take(4).enumerate() {
                    joints[s] = k as u16;
                    weights[s] = 1.0 / (d[k] + near).powi(4);
                }
                let sum: f32 = weights.iter().sum();
                SkinVertex { pos: *p, normal: *n, uv: v.uv, joints, weights: weights.map(|w| w / sum), color: v.color }
            })
            .collect();
        // Clips: moves of joints are relative to the template's rest, scaled with the height.
        let k = scale.y;
        let mut clips = tpl.clips.clone();
        for c in &mut clips {
            for t in c.tracks.iter_mut().filter(|t| t.path == Path::Translation && tpl.joints.contains(&t.node)) {
                let (rest, fit) = (tpl.nodes[t.node].t, nodes[t.node].t);
                for v in &mut t.values {
                    let moved = fit + (Vec3::new(v[0], v[1], v[2]) - rest) * k;
                    v[..3].copy_from_slice(&moved.to_array());
                }
            }
        }
        Ok(Model { vertices, indices: self.indices.clone(), nodes, order: tpl.order.clone(), joints: tpl.joints.clone(), inverse_bind, clips, texture: self.texture.clone(), emissive: self.emissive.clone(), parts: self.parts.clone(), wrap: self.wrap })
    }

    /// The rest pose's height (model units) and the lowest point: for framing.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let world = self.pose(None, 0.0);
        let mut out = Vec::new();
        self.skin(&world, &mut out);
        out.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (p, _)| (lo.min(*p), hi.max(*p)))
    }
}

/// The distance from `p` to the segment `a`-`b`.
fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-12 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

/// Snaps a direction to the nearest of the model's axes when it is within about 8 degrees of it
/// (models made upright give clean numbers), else returns it normalized.
pub fn snap_dir(v: Vec3) -> Vec3 {
    let v = v.normalize_or(Vec3::Y);
    let k = (0..3).max_by(|i, j| v[*i].abs().total_cmp(&v[*j].abs())).unwrap_or(1);
    if v[k].abs() > 0.99 {
        let mut s = Vec3::ZERO;
        s[k] = v[k].signum();
        s
    } else {
        v
    }
}

/// The spread of a set of points: their centre and covariance.
pub fn spread(points: &[Vec3]) -> (Vec3, gfx::math::Mat3) {
    use gfx::math::Mat3;
    if points.is_empty() {
        return (Vec3::ZERO, Mat3::IDENTITY);
    }
    let c = points.iter().fold(Vec3::ZERO, |s, p| s + *p) / points.len() as f32;
    let mut m = [[0.0f32; 3]; 3];
    for p in points {
        let d = *p - c;
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v += d[i] * d[j];
            }
        }
    }
    (c, Mat3::from_cols_array_2d(&m) * (1.0 / points.len() as f32))
}

/// The direction in which a covariance spreads most, square to `not` (zero: any direction).
fn widest(cov: gfx::math::Mat3, not: Vec3) -> Vec3 {
    let not = not.normalize_or_zero();
    let keep = |v: Vec3| v - not * v.dot(not);
    let mut best = Vec3::ZERO;
    // Power iteration from a few starts (one of them isn't square to the answer).
    for start in [Vec3::new(1.0, 0.7, 0.3), Vec3::new(0.2, 1.0, 0.6), Vec3::new(0.5, 0.3, 1.0)] {
        let mut v = keep(start).normalize_or_zero();
        for _ in 0..64 {
            v = keep(cov * v).normalize_or_zero();
        }
        if v.dot(cov * v) > best.dot(cov * best) + 1e-9 {
            best = v;
        }
    }
    best
}

/// An item model's main directions, longest first: its length, its width across that, and its
/// thickness (snapped to the model's axes when close). Length and width are the sides of the
/// tightest rectangle around it in the plane it spreads in most (an axe's head doesn't tilt
/// them away from its handle; a sword lying diagonally like its icon is measured along the
/// diagonal).
pub fn main_axes(points: &[Vec3]) -> [Vec3; 3] {
    let (_, cov) = spread(points);
    let e1 = widest(cov, Vec3::ZERO).normalize_or(Vec3::Y);
    let e2 = widest(cov, e1);
    let e2 = if e2 == Vec3::ZERO { e1.any_orthonormal_vector() } else { (e2 - e1 * e2.dot(e1)).normalize_or(e1.any_orthonormal_vector()) };
    let n = e1.cross(e2);
    let range = |d: Vec3| {
        let (l, h) = points.iter().map(|p| p.dot(d)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        (h - l).max(0.0)
    };
    // Half-degree steps over half a turn.
    let mut best = (f32::MAX, e1, e2);
    for k in 0..360 {
        let th = (k as f32 * 0.5).to_radians();
        let d = e1 * th.cos() + e2 * th.sin();
        let w = n.cross(d);
        let (ld, lw) = (range(d), range(w));
        if ld * lw < best.0 - 1e-9 {
            best = if ld >= lw { (ld * lw, d, w) } else { (ld * lw, w, d) };
        }
    }
    let a = snap_dir(best.1);
    let b = snap_dir(best.2 - a * best.2.dot(a));
    let b = (b - a * b.dot(a)).normalize_or(a.any_orthonormal_vector());
    [a, b, a.cross(b)]
}

/// An item model's size along its [`main_axes`]: length, width, thickness.
pub fn extents(points: &[Vec3]) -> [f32; 3] {
    main_axes(points).map(|d| {
        let (l, h) = points.iter().map(|p| p.dot(d)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        (h - l).max(0.0)
    })
}

/// Where a held item's model is held and which way its handle runs, guessed from its shape:
/// along its length (its main direction, also when it lies diagonally like an icon), the handle
/// is a thin stretch at one end (an axe's or spear's shaft; at both ends the shorter one, a
/// sword's grip rather than its blade), held 40 % along it; it runs from there toward the far
/// end. `indices`: its triangles (widths
/// are measured over them, so long faces without inner points count). Returns (hold point,
/// direction toward the business end).
pub fn estimate_grip(points: &[Vec3], indices: &[u16]) -> ([f32; 3], [f32; 3]) {
    if points.is_empty() {
        return ([0.0; 3], [0.0, 1.0, 0.0]);
    }
    let [u, v1, v2] = main_axes(points);
    let (a, b) = points.iter().map(|p| p.dot(u)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
    let len = (b - a).max(1e-6);
    let (c, _) = spread(points);
    const BINS: usize = 40;
    let bin = |v: f32| (((v - a) / len * BINS as f32) as usize).min(BINS - 1);
    // Each slice of the length: the extent of what is in it across, both ways (min, max along
    // the width, then the thickness).
    let mut span = [[f32::MAX, f32::MIN, f32::MAX, f32::MIN]; BINS];
    let mut covered = [false; BINS];
    let mut take = |i: usize, p: Vec3| {
        let (x, y) = (p.dot(v1), p.dot(v2));
        let s = &mut span[i];
        *s = [s[0].min(x), s[1].max(x), s[2].min(y), s[3].max(y)];
        covered[i] = true;
    };
    let tris: Vec<[Vec3; 3]> = if indices.len() >= 3 {
        indices.as_chunks::<3>().0.iter().filter_map(|t| Some([*points.get(t[0] as usize)?, *points.get(t[1] as usize)?, *points.get(t[2] as usize)?])).collect()
    } else {
        points.iter().map(|p| [*p; 3]).collect()
    };
    for t in &tris {
        let s = t.map(|p| p.dot(u));
        let (b0, b1) = (bin(s.iter().copied().fold(f32::MAX, f32::min)), bin(s.iter().copied().fold(f32::MIN, f32::max)));
        for i in b0..=b1 {
            // The part of the triangle in this slice: its corners inside and where its edges
            // cross the slice's two sides (a long triangle from a sword's guard to its tip is
            // only as wide as the guard near the guard).
            let (lo, hi) = (a + i as f32 / BINS as f32 * len, a + (i + 1) as f32 / BINS as f32 * len);
            for k in 0..3 {
                let (p, q, sp, sq) = (t[k], t[(k + 1) % 3], s[k], s[(k + 1) % 3]);
                if (lo..=hi).contains(&sp) {
                    take(i, p);
                }
                for side in [lo, hi] {
                    if (sp - side) * (sq - side) < 0.0 {
                        take(i, p + (q - p) * ((side - sp) / (sq - sp)));
                    }
                }
            }
        }
    }
    let width: Vec<f32> = span.iter().map(|s| (s[1] - s[0]).max(s[3] - s[2]).max(0.0)).collect();
    // Thin slices: not much wider than most of the thin ones (a quarter of all slices are at
    // most the reference width), so a stray sliver of the mesh doesn't set the scale.
    let mut sorted: Vec<f32> = (0..BINS).filter(|i| covered[*i]).map(|i| width[i]).collect();
    sorted.sort_by(f32::total_cmp);
    let reference = sorted.get(sorted.len() / 4).copied().unwrap_or(0.0);
    let is_thin = |i: usize| covered[i] && width[i] <= reference * 1.3 + 1e-6;
    // The run of thin slices from one end (it may start a few slices in: a pommel, a cap; one
    // wider slice between thin ones doesn't end it): (start, length) in slices from that end.
    let run = |from_end: bool| -> Option<(usize, usize)> {
        let at = |k: usize| if from_end { BINS - 1 - k } else { k };
        let from = |start: usize| {
            let mut end = start;
            while end < BINS && (is_thin(at(end)) || (end + 1 < BINS && end > start && is_thin(at(end + 1)))) {
                end += 1;
            }
            (start, end - start)
        };
        // Starting within the first tenth (behind a pommel or cap): the longest such run.
        (0..BINS / 10).filter(|k| is_thin(at(*k))).map(from).max_by_key(|r| r.1)
    };
    // A handle is at least a tenth of the length (shorter thin ends are a head's corner cut off
    // by the slices, a blade's tip).
    let runs = [run(false), run(true)].map(|r| r.filter(|(_, n)| *n >= BINS / 10));
    // The handle: a thin run at one end (an axe's shaft, a torch's stick); at both ends the
    // shorter one (a sword's grip, not its blade). Held 40 % along it from the end.
    let pick = match runs {
        [Some(a), Some(b)] => Some(if a.1 <= b.1 { (false, a) } else { (true, b) }),
        [Some(a), None] => Some((false, a)),
        [None, Some(b)] => Some((true, b)),
        [None, None] => None,
    };
    let (at, from_end) = match pick {
        Some((from_end, (start, n))) => {
            let k = (start as f32 + 0.4 * n as f32 + 0.5) / BINS as f32 * len;
            (if from_end { b - k } else { a + k }, from_end)
        }
        None => {
            // No handle to see: the thinnest slice nearest an end.
            let inner: Vec<usize> = (1..BINS - 1).filter(|i| covered[*i]).collect();
            let thin = inner.iter().map(|i| width[*i]).fold(f32::MAX, f32::min);
            let near_end = |i: &usize| i.min(&(BINS - 1 - i)).to_owned();
            let g = inner.iter().copied().filter(|i| width[*i] <= thin * 1.1 + 1e-6).min_by_key(near_end).unwrap_or(BINS / 2);
            (a + (g as f32 + 0.5) / BINS as f32 * len, g >= BINS / 2)
        }
    };
    let axis = if from_end { -u } else { u };
    ((c + u * (at - c.dot(u))).to_array(), axis.to_array())
}

/// The front of an item model whose `front` isn't set: across the handle (`axis`), the way the
/// model spreads most (a blade's edge, an axe's head; a shield's top). `cov`: [`spread`] of
/// its points.
pub fn auto_front(axis: [f32; 3], cov: gfx::math::Mat3) -> [f32; 3] {
    let a = Vec3::from(axis).normalize_or(Vec3::Y);
    let f = widest(cov, a);
    let f = if f == Vec3::ZERO { a.any_orthonormal_vector() } else { f };
    snap_dir(f - a * f.dot(a)).to_array()
}

/// The rotation that puts an item model into a hand: its handle direction `axis` onto `to_axis`
/// and its `front` onto `to_front` (each front made square to its axis). A front along the
/// axis is replaced by any square direction.
pub fn hold_rotation(axis: Vec3, front: Vec3, to_axis: Vec3, to_front: Vec3) -> Quat {
    let frame = |a: Vec3, f: Vec3| -> Option<gfx::math::Mat3> {
        let a = a.try_normalize()?;
        let f = (f - a * f.dot(a)).try_normalize().unwrap_or_else(|| a.any_orthonormal_vector());
        Some(gfx::math::Mat3::from_cols(a, f, a.cross(f)))
    };
    match (frame(axis, front), frame(to_axis, to_front)) {
        (Some(from), Some(to)) => Quat::from_mat3(&(to * from.transpose())).normalize(),
        _ => Quat::IDENTITY,
    }
}

/// How an item lies on the ground ([`how_it_lies`]): along the ground, on its face or standing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lies {
    /// Along the ground on its widest side; the model's direction that is up (the thinner of its
    /// front and side).
    Long(Vec3),
    /// On its face; the model's direction that is up (its thinnest).
    Flat(Vec3),
    /// Standing, its handle up (a hanging item's down), its front to the viewer.
    Stands,
}

/// How an item lies on the ground (dropped, placed on a map), worked out from how it is held:
/// `axis` and `front` are its hold data ([`crate::defs::ItemModel`]), `points` its mesh. Measured
/// along its handle (length), its front and the side across both:
/// - **long** (the length more than twice the rest: a sword, a spear, a staff, a key): along the
///   ground on its widest side (the thinner of front and side up: a blade flat, a staff with its
///   front up);
/// - **flat** (its thinnest measure up to about half the middle one: a shield, a book, a coin, a
///   ring): on that face (a shield's face, a book's front cover up);
/// - **else it stands** (a potion, an apple, a lantern, a backpack). Items hung from the hand or
///   worn on the back always stand unless flat.
///
/// Also with the handle and front made square to it.
pub fn how_it_lies(axis: Vec3, front: Vec3, hold: crate::defs::HoldStyle, points: &[Vec3]) -> (Lies, Vec3, Vec3) {
    use crate::defs::HoldStyle;
    let a = axis.normalize_or(Vec3::Y);
    let f = (front - a * front.dot(a)).try_normalize().unwrap_or_else(|| a.any_orthonormal_vector());
    let s = a.cross(f);
    let range = |d: Vec3| {
        let (l, h) = points.iter().map(|p| p.dot(d)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        if l > h { 0.0 } else { h - l }
    };
    let (len, fr, side) = (range(a), range(f), range(s));
    let hangs = matches!(hold, HoldStyle::Hang | HoldStyle::Back);
    let mut dims = [len, fr, side];
    dims.sort_by(f32::total_cmp);
    let lies = if !hangs && len > 2.0 * fr.max(side) {
        Lies::Long(if fr <= side { f } else { s })
    } else if dims[0] < dims[1] * 0.55 {
        Lies::Flat(if len <= fr && len <= side {
            a
        } else if fr <= side {
            f
        } else {
            s
        })
    } else {
        Lies::Stands
    };
    // Held tilted (an open book tipped toward its reader): the hold's directions cut across the
    // shape and hide that it is flat. Then the model's own axes say so; the face turned to whoever
    // holds it (away from its front, which shows outward) is up: the pages.
    if lies == Lies::Stands {
        let mut own = [(range(Vec3::X), Vec3::X), (range(Vec3::Y), Vec3::Y), (range(Vec3::Z), Vec3::Z)];
        own.sort_by(|x, y| x.0.total_cmp(&y.0));
        let (thin, dir) = own[0];
        let square = |d: Vec3| d.abs().max_element() > 0.999;
        if thin < own[1].0 * 0.55 && !(square(a) && square(f)) {
            let lean = if f.dot(dir).abs() > 0.05 { -f.dot(dir) } else { a.dot(dir) };
            let up = if lean < 0.0 { -dir } else { dir };
            let along = (a - up * a.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
            return (Lies::Flat(up), along, up);
        }
    }
    (lies, a, f)
}

/// The rotation from an item model's own axes to the world's (y up) that lays it on the ground
/// as [`how_it_lies`] says: a long one along `along`, a flat one with its handle along `along`
/// (or, thin along its handle, its front toward `toward`), a standing one with its front toward
/// `toward` (a hanging item's ring up).
pub fn lying_rotation(axis: Vec3, front: Vec3, hold: crate::defs::HoldStyle, points: &[Vec3], along: Vec3, toward: Vec3) -> Quat {
    let (lies, a, f) = how_it_lies(axis, front, hold, points);
    match lies {
        Lies::Long(up) => hold_rotation(a, up, along, Vec3::Y),
        Lies::Flat(up) if up == a => hold_rotation(a, f, Vec3::Y, toward),
        Lies::Flat(up) => hold_rotation(up, a, Vec3::Y, along),
        Lies::Stands => hold_rotation(a, f, if hold == crate::defs::HoldStyle::Hang { -Vec3::Y } else { Vec3::Y }, toward),
    }
}

/// Where and how an item model is held, estimated from its shape for a hold style: the hold
/// point, the handle direction and the front (see [`crate::defs::ItemModel`]).
/// - Grip / Upright: the thinner end of its longest side is the handle ([`estimate_grip`]); the
///   front is the side its far half leans to (an axe's head), else its wider side.
/// - Hang: held at the top, the body below it (models stand +Y up), the front +Z.
/// - Strap: held at the middle of its back; the thinnest side is the face, the side its middle
///   bulges to (a boss, a dome) the front; the top +Y (else +Z).
/// - Back: standing +Y up; its thinner horizontal side is its depth, the side its middle bulges
///   to (pockets, a bedroll) the front; held at the middle of the other side (against the back).
pub fn estimate_hold(points: &[Vec3], indices: &[u16], hold: crate::defs::HoldStyle) -> ([f32; 3], [f32; 3], [f32; 3]) {
    use crate::defs::HoldStyle;
    if points.is_empty() {
        return ([0.0; 3], [0.0, 1.0, 0.0], [0.0; 3]);
    }
    let axes = main_axes(points);
    let (_, cov) = spread(points);
    // Extent and middle along a direction.
    let range = |d: Vec3| points.iter().map(|p| p.dot(d)).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
    let middle = axes.iter().fold(Vec3::ZERO, |s, d| {
        let (l, h) = range(*d);
        s + *d * ((l + h) / 2.0)
    });
    match hold {
        HoldStyle::Hang => {
            let (_, top) = range(Vec3::Y);
            ([middle.x, top, middle.z], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0])
        }
        HoldStyle::Back => {
            let (xl, xh) = range(Vec3::X);
            let (zl, zh) = range(Vec3::Z);
            let t = if zh - zl <= xh - xl { Vec3::Z } else { Vec3::X };
            let (yl, yh) = range(Vec3::Y);
            let r = (yh - yl) * 0.25;
            let (fwd, back) = points
                .iter()
                .filter(|p| ((**p - middle) - t * (**p - middle).dot(t)).length() <= r)
                .fold((0.0f32, 0.0f32), |(f, b), p| (f.max((*p - middle).dot(t)), b.max(-(*p - middle).dot(t))));
            let face = if fwd >= back { t } else { -t };
            let (tl, th) = range(t);
            (snap_v(middle - face * ((th - tl) / 2.0)), [0.0, 1.0, 0.0], face.to_array())
        }
        HoldStyle::Strap => {
            let t = axes[2];
            // Its top: the main direction nearer up.
            let up = if axes[0].y.abs() >= axes[1].y.abs() { axes[0] } else { axes[1] };
            let up = if up.y < 0.0 { -up } else { up };
            // The middle of the face (a quarter of its size around the centre): which way it
            // reaches further from the centre plane.
            let (l0, h0) = range(axes[0]);
            let r = (h0 - l0) * 0.25;
            let (fwd, back) = points
                .iter()
                .filter(|p| {
                    let d = **p - middle;
                    (d - t * d.dot(t)).length() <= r
                })
                .fold((0.0f32, 0.0f32), |(f, b), p| (f.max((*p - middle).dot(t)), b.max(-(*p - middle).dot(t))));
            let face = if fwd >= back { t } else { -t };
            let (tl, th) = range(t);
            (snap_v(middle - face * ((th - tl) / 2.0)), snap_dir(up).to_array(), snap_dir(face).to_array())
        }
        HoldStyle::Grip | HoldStyle::Upright => {
            let (grip, axis) = estimate_grip(points, indices);
            let (g, a) = (Vec3::from(grip), Vec3::from(axis));
            let (l, h) = range(a);
            let len = (h - l).max(1e-6);
            // On the handle: the middle of what is near the hold point along the length (not the
            // middle of the bounds, off to the side of an axe's handle).
            let near: Vec<&Vec3> = points.iter().filter(|p| ((**p - g).dot(a)).abs() <= len * 0.06).collect();
            let g = if near.is_empty() {
                g
            } else {
                let c = near.iter().fold(Vec3::ZERO, |s, p| s + **p) / near.len() as f32;
                c - a * (c - g).dot(a)
            };
            let far = points.iter().map(|p| (*p - g).dot(a)).fold(0.0f32, f32::max);
            // The far half's centre, off the handle's line: an axe's head, a pickaxe's point.
            let (sum, n) = points.iter().filter(|p| (**p - g).dot(a) > far * 0.5).fold((Vec3::ZERO, 0), |(s, n), p| (s + *p, n + 1));
            let off = if n > 0 { sum / n as f32 - g } else { Vec3::ZERO };
            let off = off - a * off.dot(a);
            let front = if off.length() > len * 0.04 {
                // Along whichever of its other main directions the head sticks out.
                let d = axes.iter().filter(|d| d.dot(a).abs() < 0.5).max_by(|x, y| off.dot(**x).abs().total_cmp(&off.dot(**y).abs())).copied().unwrap_or(off);
                snap_dir(d * off.dot(d).signum()).to_array()
            } else {
                auto_front(axis, cov)
            };
            (snap_v(g), axis, front)
        }
    }
}

/// A point with its tiny components (rounding noise) set to zero.
fn snap_v(v: Vec3) -> [f32; 3] {
    v.to_array().map(|c| if c.abs() < 1e-5 { 0.0 } else { c })
}

/// Every animation a model can map a clip to, in the editor's order: the four every character
/// uses, falling when defeated, furniture, then the activities.
pub const ANIMS: [&str; 14] = ["walk", "idle", "attack", "hurt", "die", "sit", "sleep", "fish", "farm", "craft", "chop", "mine", "sweep", "read"];

/// Every animation name the editor offers: [`ANIMS`], sneaking, what a figure plays for what it
/// holds out of a fight ([`HELD_ANIMS`]) and the weapon animations items name
/// ([`crate::defs::STANDARD_ANIMS`]).
pub fn all_anims() -> impl Iterator<Item = &'static str> {
    ANIMS.into_iter().chain(["sneak"]).chain(HELD_ANIMS).chain(crate::defs::STANDARD_ANIMS)
}

/// The clips a figure plays standing and walking for what it holds, when its model has them
/// (`runtime/paperdoll.rs`): carrying a prop, and a spear or polearm held upright out of a fight.
pub const HELD_ANIMS: [&str; 4] = ["carry", "walk_carry", "rest_spear", "walk_spear"];

/// Whether animation `anim` has a blow (attacks) or a guard (blocks) whose moment a hit point marks.
pub fn has_hit(anim: &str) -> bool {
    anim.starts_with("attack") || anim.starts_with("block")
}

/// Clips matched to animations by their names ("Walking_2" -> walk, "Right_Hand_Sword_Slash" ->
/// attack…): a model imported from Meshy, Mixamo or Blender plays something at once. Each
/// animation takes the first clip whose name has one of its words; the creator corrects them.
pub fn guess_clips(names: &[String]) -> Vec<crate::defs::ClipMap> {
    const WORDS: [(&str, &[&str]); 14] = [
        ("walk", &["walk"]),
        ("idle", &["idle", "stand", "breath"]),
        ("attack", &["attack", "slash", "strike", "swing", "punch", "stab", "thrust", "shoot", "spell", "cast", "axe_chop", "smash"]),
        ("hurt", &["hit", "hurt", "damage", "react"]),
        // ("die" alone as a word of the name: not the one in "soldier".)
        ("die", &["dying", "death", "dead", "|die|", "_die", "die_"]),
        ("sit", &["sit"]),
        ("sleep", &["sleep", "lying", "lie"]),
        ("fish", &["fish"]),
        ("farm", &["farm", "dig", "hoe", "plant", "bend_over", "pick_fruit"]),
        ("craft", &["hammer", "craft", "forge", "work"]),
        ("chop", &["chop", "axe", "wood"]),
        ("mine", &["mine", "mining", "pickaxe"]),
        ("sweep", &["sweep", "broom"]),
        ("read", &["read", "book"]),
    ];
    let mut out = Vec::new();
    for (anim, words) in WORDS {
        // A plain "walk" beats "walk backward"; the shortest matching name wins.
        let best = names.iter().filter(|n| {
            let l = format!("|{}|", n.to_lowercase());
            words.iter().any(|w| l.contains(w)) && !(anim == "walk" && (l.contains("back") || l.contains("run")))
        });
        if let Some(clip) = best.min_by_key(|n| n.len()) {
            out.push(crate::defs::ClipMap { anim: anim.to_string(), clip: clip.clone(), fps: if anim == "idle" { 8.0 } else { 12.0 }, hit: None, as_made: false });
        }
    }
    out
}

fn read_nodes(doc: &gltf::Document) -> Vec<Node> {
    let mut nodes: Vec<Node> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            Node { name: n.name().unwrap_or("").to_string(), parent: None, t: t.into(), r: Quat::from_array(r), s: s.into() }
        })
        .collect();
    for n in doc.nodes() {
        for c in n.children() {
            nodes[c.index()].parent = Some(n.index());
        }
    }
    nodes
}

fn topo_order(nodes: &[Node]) -> Vec<usize> {
    let mut order = Vec::with_capacity(nodes.len());
    let mut done = vec![false; nodes.len()];
    fn visit(i: usize, nodes: &[Node], done: &mut [bool], order: &mut Vec<usize>, depth: usize) {
        if done[i] || depth > nodes.len() {
            return;
        }
        if let Some(p) = nodes[i].parent {
            visit(p, nodes, done, order, depth + 1);
        }
        if !done[i] {
            done[i] = true;
            order.push(i);
        }
    }
    for i in 0..nodes.len() {
        visit(i, nodes, &mut done, &mut order, 0);
    }
    order
}

/// The clips of a document; `map` turns its node indices into the model's (None: skipped).
fn read_clips(doc: &gltf::Document, blob: Option<&[u8]>, map: &dyn Fn(usize) -> Option<usize>) -> Vec<Clip> {
    let buf = |b: gltf::Buffer| match b.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    };
    let mut clips = Vec::new();
    for (k, a) in doc.animations().enumerate() {
        let mut tracks = Vec::new();
        let mut duration: f32 = 0.0;
        for ch in a.channels() {
            let Some(node) = map(ch.target().node().index()) else { continue };
            let r = ch.reader(buf);
            let Some(times) = r.read_inputs().map(|i| i.collect::<Vec<f32>>()) else { continue };
            use gltf::animation::util::ReadOutputs;
            let (path, mut values): (Path, Vec<[f32; 4]>) = match r.read_outputs() {
                Some(ReadOutputs::Translations(v)) => (Path::Translation, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                // (Rotations stored as integers come back a little off unit length: made unit again.)
                Some(ReadOutputs::Rotations(gltf::animation::util::Rotations::F32(v))) => (Path::Rotation, v.collect()),
                Some(ReadOutputs::Rotations(v)) => (Path::Rotation, v.into_f32().map(unit_quat).collect()),
                Some(ReadOutputs::Scales(v)) => (Path::Scale, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                _ => continue,
            };
            let interp = ch.sampler().interpolation();
            if interp == gltf::animation::Interpolation::CubicSpline {
                // In-tangent, value, out-tangent per key: keep the values.
                values = values.chunks(3).filter_map(|c| c.get(1).copied()).collect();
            }
            if times.is_empty() || values.len() < times.len() {
                continue;
            }
            duration = duration.max(*times.last().unwrap());
            tracks.push(Track { node, path, step: interp == gltf::animation::Interpolation::Step, times, values });
        }
        if !tracks.is_empty() {
            clips.push(Clip { name: a.name().map_or_else(|| format!("clip{k}"), str::to_string), duration, tracks });
        }
    }
    clips
}

/// A track's value at `t`.
fn sample(tr: &Track, t: f32) -> [f32; 4] {
    let n = tr.times.len();
    let i = tr.times.partition_point(|&x| x <= t);
    if i == 0 {
        return tr.values[0];
    }
    if i >= n || tr.step {
        return tr.values[(i - 1).min(n - 1)];
    }
    let (t0, t1) = (tr.times[i - 1], tr.times[i]);
    let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
    let (a, b) = (tr.values[i - 1], tr.values[i]);
    match tr.path {
        Path::Rotation => {
            let q = Quat::from_array(a).slerp(Quat::from_array(b), f);
            q.to_array()
        }
        _ => [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * f),
    }
}

/// A material's emissive colour: its `emissiveFactor` times its `KHR_materials_emissive_strength`
/// (pictures are no brighter than white: what is over 1 is cut there).
fn glow_factor(m: &gltf::Material) -> [f32; 3] {
    let k = m.emissive_strength().unwrap_or(1.0);
    m.emissive_factor().map(|v| v * k)
}

/// A textured model's emissive texture: the first material of its primitives with an
/// `emissiveTexture`, times that material's [`glow_factor`] (opaque: glTF ignores its alpha); a
/// model whose primitives all share one material with an emissive factor but no texture glows
/// all over in that colour. None when nothing glows.
fn emissive_of(prims: &[gltf::Primitive], blob: Option<&[u8]>, max: u16) -> Option<Image> {
    if let Some(m) = prims.iter().map(|p| p.material()).find(|m| m.emissive_texture().is_some()) {
        let f = glow_factor(&m);
        let mut im = read_image(&m.emissive_texture()?.texture().source(), blob, max).ok()?;
        for p in im.bytes.as_chunks_mut::<4>().0 {
            for k in 0..3 {
                p[k] = (p[k] as f32 * f[k].clamp(0.0, 1.0)).round() as u8;
            }
            p[3] = 255;
        }
        return Some(im);
    }
    let first = prims.first()?.material();
    if prims.iter().any(|p| p.material().index() != first.index()) {
        return None;
    }
    let f = glow_factor(&first).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut im = Image::gen_image_color(1, 1, gfx::color::BLACK);
    im.bytes.copy_from_slice(&[f[0], f[1], f[2], 255]);
    Some(im)
}

/// A texture image of the file (PNG or JPEG), downsized to `max` pixels, in full colour.
fn read_image(img: &gltf::Image, blob: Option<&[u8]>, max: u16) -> Result<Image> {
    let gltf::image::Source::View { view, mime_type } = img.source() else { bail!("textures in separate files aren't supported") };
    let data = blob.ok_or_else(|| anyhow!("no binary chunk"))?;
    let bytes = data.get(view.offset()..view.offset() + view.length()).ok_or_else(|| anyhow!("texture outside the file"))?;
    decode_texture(bytes, mime_type.contains("jpeg") || mime_type.contains("jpg"), max)
}

fn decode_texture(bytes: &[u8], jpeg: bool, max: u16) -> Result<Image> {
    let format = if jpeg { gfx::prelude::ImageFormat::Jpeg } else { gfx::prelude::ImageFormat::Png };
    let im = Image::from_file_with_format(bytes, Some(format)).map_err(|e| anyhow!("texture: {e}"))?;
    Ok(downsize(&im, max))
}

/// A picture file (PNG or JPEG, told by its first bytes) as a model's texture, read as a texture
/// inside a model file is: in full colour, downsized to [`TEXTURE_MAX`] ([`crate::defs::ModelDef::texture`]).
pub fn texture_file(bytes: &[u8]) -> Result<Image> {
    decode_texture(bytes, bytes.starts_with(&[0xFF, 0xD8, 0xFF]), TEXTURE_MAX)
}

/// The names of a `.glb`'s animation clips (also of a file with clips only).
pub fn clip_names(glb: &[u8]) -> Result<Vec<String>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    Ok(g.document.animations().enumerate().map(|(k, a)| a.name().map_or_else(|| format!("clip{k}"), str::to_string)).collect())
}

/// The names of the clips in the model file at `path`, as [`clip_names`] reads them, from its
/// JSON part alone: its meshes and pictures aren't read (the editor's check of the models it
/// hasn't loaded). A clip whose tracks move none of a model's bones is named here though the
/// loaded model leaves it out.
pub fn clip_names_in_file(path: &std::path::Path) -> Result<Vec<String>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 20];
    if f.read_exact(&mut head).is_err() || &head[0..4] != b"glTF" || &head[16..20] != b"JSON" {
        return clip_names(&std::fs::read(path)?);
    }
    let mut json = vec![0; u32::from_le_bytes([head[12], head[13], head[14], head[15]]) as usize];
    f.read_exact(&mut json)?;
    let root = gltf::json::Root::from_slice(&json).context("not a glTF binary")?;
    Ok(root.animations.iter().enumerate().map(|(k, a)| a.name.clone().unwrap_or_else(|| format!("clip{k}"))).collect())
}

/// A smaller copy of a model file: textures downsized to [`TEXTURE_MAX`] (as they are when
/// loaded, in full colour), stored as PNG; without `keep_mesh` (a
/// file used only for its clips) also without meshes, skins and materials. Data nothing uses any
/// more leaves the binary chunk. Meshy writes 2048-pixel textures and repeats the mesh in every
/// animation file: a figure's two files shrink from about 7 MB to well under 1 MB.
/// Clips are tightened as by [`tighten`]; a texture already small enough keeps its bytes.
pub fn compact(glb: &[u8], keep_mesh: bool) -> Result<Vec<u8>> {
    rewrite(glb, keep_mesh, true)
}

/// A model file stored more tightly without changing what it shows: the keys of its clips that
/// the keys round them give again within [`KEY_TURN`] / [`KEY_MOVE`] (as the engine interpolates
/// them) are left out, rotations are kept as 16-bit numbers (glTF's normalized shorts), and data
/// nothing reads leaves the file. Meshes, skins, textures and weights stay byte for byte as they
/// were. A file with no clip to tighten (none, or all tightened before) comes back byte for byte.
pub fn tighten(glb: &[u8]) -> Result<Vec<u8>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    if tight_samplers(&g.document, g.blob.as_deref()).is_empty() {
        return Ok(glb.to_vec());
    }
    rewrite(glb, true, false)
}

/// How far (radians) a rotation [`tighten`] stores may be from the clip's own at any of its keys:
/// five hundred-thousandths, a thousandth of an image pixel at the end of a drawn figure's limb.
pub const KEY_TURN: f64 = 5e-5;
/// How far a translation or scale [`tighten`] stores may be from the clip's own, in parts of the
/// largest translation or scale in the file (the rig's size).
pub const KEY_MOVE: f64 = 1e-5;
/// Rotations are stored as glTF's normalized shorts (else as floats): together with the
/// tolerances a joint of the starter's figures moves by at most 1.4e-4 of the figure's height
/// (test `tightened_clips_pose_the_same`), and the clip files take 0.44 of their bytes.
const SHORT_TURNS: bool = true;

/// A sampler of the file tightened: (animation, sampler, times, values (x, y, z(, w)), rotation).
type TightSampler = (usize, usize, Vec<f32>, Vec<[f32; 4]>, bool);

/// The samplers of `doc` whose keys [`tighten`] stores anew: linear and step tracks of
/// translation, rotation and scale (cubic splines and morph weights stay as they are), with only
/// the keys they need; rotations quantized as they will be stored.
fn tight_samplers(doc: &gltf::Document, blob: Option<&[u8]>) -> Vec<TightSampler> {
    use gltf::animation::util::{ReadOutputs, Rotations};
    use gltf::animation::Interpolation;
    let buf = |b: gltf::Buffer| match b.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    };
    // (The rig's size: the largest translation and scale, at rest or keyed.)
    let mut size = doc.nodes().map(|n| {
        let (t, _, s) = n.transform().decomposed();
        t.iter().chain(s.iter()).fold(0f32, |m, v| m.max(v.abs()))
    }).fold(0f32, f32::max);
    let mut found = Vec::new();
    for a in doc.animations() {
        for (k, smp) in a.samplers().enumerate() {
            let Some(ch) = a.channels().find(|c| c.sampler().index() == k) else { continue };
            if smp.interpolation() == Interpolation::CubicSpline || smp.input().sparse().is_some() || smp.output().sparse().is_some() {
                continue;
            }
            let r = ch.reader(buf);
            let Some(times) = r.read_inputs().map(|i| i.collect::<Vec<f32>>()) else { continue };
            let (rot, f32s, values): (bool, bool, Vec<[f32; 4]>) = match r.read_outputs() {
                Some(ReadOutputs::Translations(v)) => (false, true, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                Some(ReadOutputs::Scales(v)) => (false, true, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                Some(ReadOutputs::Rotations(v)) => (true, matches!(v, Rotations::F32(_)), v.into_f32().collect()),
                _ => continue,
            };
            if times.is_empty() || values.len() != times.len() {
                continue;
            }
            if !rot {
                size = size.max(values.iter().flat_map(|v| v[..3].iter()).fold(0f32, |m, x| m.max(x.abs())));
            }
            found.push((a.index(), k, times, values, rot, f32s, smp.interpolation() == Interpolation::Step));
        }
    }
    let tol_move = KEY_MOVE * size.max(1e-6) as f64;
    // A clip is tightened once: when one of its rotations is still stored as floats (afterwards
    // they are shorts, so tightening a file again leaves it as it is instead of dropping keys
    // against keys already dropped). All its tracks are written anew, in the new view.
    let fresh: std::collections::HashSet<usize> = found.iter().filter(|f| f.4 && f.5).map(|f| f.0).collect();
    let mut out = Vec::new();
    for (anim, k, times, values, rot, _, step) in found {
        if !fresh.contains(&anim) {
            continue;
        }
        let stored: Vec<[f32; 4]> = if rot && SHORT_TURNS { values.iter().map(|q| unquantize(quantize(*q))).collect() } else { values.clone() };
        let keep = needed_keys(&times, &values, &stored, rot, step, if rot { KEY_TURN } else { tol_move });
        out.push((anim, k, keep.iter().map(|&i| times[i]).collect(), keep.iter().map(|&i| stored[i]).collect(), rot));
    }
    out
}

/// A unit quaternion as glTF's normalized shorts.
fn quantize(q: [f32; 4]) -> [i16; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
    q.map(|c| ((c / len).clamp(-1.0, 1.0) * 32767.0).round() as i16)
}

/// Normalized shorts read back as the reader does (`c / 32767`), made a unit quaternion again
/// (as [`read_clips`] does with every rotation not stored as floats).
fn unquantize(q: [i16; 4]) -> [f32; 4] {
    unit_quat(q.map(|c| (c as f32 / 32767.0).max(-1.0)))
}

fn unit_quat(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-12 { q.map(|c| c / len) } else { [0.0, 0.0, 0.0, 1.0] }
}

/// The keys of a track to keep (first and last always): each one dropped is given again by the
/// kept keys round it, sampled as [`sample`] does, within `tol` of the track's own value
/// (`values`) at that key; `stored` are the values as they will be stored.
fn needed_keys(times: &[f32], values: &[[f32; 4]], stored: &[[f32; 4]], rot: bool, step: bool, tol: f64) -> Vec<usize> {
    let n = times.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let off = |got: [f32; 4], want: [f32; 4]| -> f64 {
        if rot {
            // (In doubles and from both sides: acos near 1 can't tell a ten-thousandth of a radian in floats.)
            let unit = |q: [f32; 4]| {
                let v = q.map(|c| c as f64);
                let l = v.iter().map(|c| c * c).sum::<f64>().sqrt().max(1e-12);
                v.map(|c| c / l)
            };
            let (p, q) = (unit(got), unit(want));
            let s = if (0..4).map(|c| p[c] * q[c]).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
            let len = |f: &dyn Fn(usize) -> f64| (0..4).map(|c| f(c) * f(c)).sum::<f64>().sqrt();
            2.0 * len(&|c| p[c] - s * q[c]).atan2(len(&|c| p[c] + s * q[c]))
        } else {
            (0..3).map(|c| (got[c] as f64 - want[c] as f64).abs()).fold(0.0, f64::max)
        }
    };
    let mut keep = vec![0];
    let mut i = 0;
    while i < n - 1 {
        // The farthest key j whose segment from i gives every key between within tolerance.
        let mut j = i + 1;
        while j + 1 < n {
            let cand = j + 1;
            let tr = Track { node: 0, path: if rot { Path::Rotation } else { Path::Translation }, step, times: vec![times[i], times[cand]], values: vec![stored[i], stored[cand]] };
            let fits = (i + 1..cand).all(|m| off(sample(&tr, times[m]), values[m]) <= tol);
            if !fits {
                break;
            }
            j = cand;
        }
        keep.push(j);
        i = j;
    }
    keep
}

fn rewrite(glb: &[u8], keep_mesh: bool, shrink: bool) -> Result<Vec<u8>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let mut blob: Vec<u8> = g.blob.clone().unwrap_or_default();
    let tight = tight_samplers(&g.document, g.blob.as_deref());
    let mut root = g.document.into_json();
    if !tight.is_empty() {
        put_samplers(&mut root, &mut blob, &tight, SHORT_TURNS);
    }
    finish(root, blob, keep_mesh, shrink)
}

/// The base-colour picture a model file carries inside, when [`texture_outside`] can take it out:
/// the file's only picture, used by one texture, no material glowing with it. (bytes, JPEG).
pub fn inner_texture(glb: &[u8]) -> Result<Option<(Vec<u8>, bool)>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let doc = &g.document;
    if doc.images().len() != 1 || doc.textures().len() != 1 || doc.materials().any(|m| m.emissive_texture().is_some()) {
        return Ok(None);
    }
    let img = doc.images().next().unwrap();
    let gltf::image::Source::View { view, mime_type } = img.source() else { return Ok(None) };
    let data = g.blob.as_deref().ok_or_else(|| anyhow!("no binary chunk"))?;
    let bytes = data.get(view.offset()..view.offset() + view.length()).ok_or_else(|| anyhow!("texture outside the file"))?;
    Ok(Some((bytes.to_vec(), mime_type.contains("jpeg") || mime_type.contains("jpg"))))
}

/// The picture a model file names beside it instead of carrying it ([`texture_outside`]): its only
/// image's `uri`, relative to the file's folder. None when it carries its picture or has none.
pub fn outer_texture(glb: &[u8]) -> Result<Option<String>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let mut images = g.document.images();
    match (images.next().map(|i| i.source()), images.next()) {
        (Some(gltf::image::Source::Uri { uri, .. }), None) => Ok(Some(uri.to_string())),
        _ => Ok(None),
    }
}

/// Model file `glb` without the picture inside it ([`inner_texture`]): the image names `uri`
/// instead, a picture beside it which the model's [`crate::defs::ModelDef::texture`] names (the
/// engine reads that, not the uri). Everything else stays as it was.
pub fn texture_outside(glb: &[u8], uri: &str) -> Result<Vec<u8>> {
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let blob: Vec<u8> = g.blob.clone().unwrap_or_default();
    let mut root = g.document.into_json();
    for im in &mut root.images {
        im.buffer_view = None;
        im.mime_type = None;
        im.uri = Some(uri.to_string());
    }
    finish(root, blob, true, false)
}

/// The rest of [`rewrite`]: what nothing reads leaves the binary chunk (without `keep_mesh` the
/// meshes too); with `shrink` large textures are downsized and float weights become bytes.
fn finish(mut root: gltf::json::Root, blob: Vec<u8>, keep_mesh: bool, shrink: bool) -> Result<Vec<u8>> {
    use gltf::json::validation::USize64;
    use gltf::json::Index;
    if !keep_mesh {
        root.meshes.clear();
        root.skins.clear();
        root.materials.clear();
        root.textures.clear();
        root.images.clear();
        root.samplers.clear();
        for n in &mut root.nodes {
            n.mesh = None;
            n.skin = None;
        }
    }
    // Tangents aren't drawn (cel shading has no normal maps).
    use gltf::json::validation::Checked;
    for m in &mut root.meshes {
        for p in &mut m.primitives {
            p.attributes.retain(|k, _| !matches!(k, Checked::Valid(gltf::json::mesh::Semantic::Tangents)));
        }
    }
    // The accessors something still reads.
    let mut used = vec![false; root.accessors.len()];
    let mut mark = |i: Index<gltf::json::Accessor>| {
        if let Some(u) = used.get_mut(i.value()) {
            *u = true;
        }
    };
    for m in &root.meshes {
        for p in &m.primitives {
            p.attributes.values().for_each(|a| mark(*a));
            if let Some(i) = p.indices {
                mark(i);
            }
            for t in p.targets.iter().flatten() {
                [t.positions, t.normals, t.tangents].into_iter().flatten().for_each(&mut mark);
            }
        }
    }
    for sk in &root.skins {
        if let Some(i) = sk.inverse_bind_matrices {
            mark(i);
        }
    }
    for a in &root.animations {
        for s in &a.samplers {
            mark(s.input);
            mark(s.output);
        }
    }
    // Accessors nothing reads go, and the references to the others are renumbered.
    let mut acc_map = vec![u32::MAX; used.len()];
    let mut n = 0u32;
    for (k, u) in used.iter().enumerate() {
        if *u {
            acc_map[k] = n;
            n += 1;
        }
    }
    let re = |i: &mut Index<gltf::json::Accessor>| *i = Index::new(acc_map[i.value()]);
    let mut k = 0;
    root.accessors.retain(|_| {
        k += 1;
        used[k - 1]
    });
    for m in &mut root.meshes {
        for p in &mut m.primitives {
            p.attributes.values_mut().for_each(re);
            if let Some(i) = &mut p.indices {
                re(i);
            }
            for t in p.targets.iter_mut().flatten() {
                [&mut t.positions, &mut t.normals, &mut t.tangents].into_iter().flatten().for_each(re);
            }
        }
    }
    for sk in &mut root.skins {
        if let Some(i) = &mut sk.inverse_bind_matrices {
            re(i);
        }
    }
    for a in &mut root.animations {
        for s in &mut a.samplers {
            re(&mut s.input);
            re(&mut s.output);
        }
    }
    // Textures, downsized.
    let view_bytes = |v: &gltf::json::buffer::View| -> Result<Vec<u8>> {
        let off = v.byte_offset.map_or(0, |o| o.0 as usize);
        blob.get(off..off + v.byte_length.0 as usize).map(<[u8]>::to_vec).ok_or_else(|| anyhow!("data outside the file"))
    };
    let mut new_views: Vec<(Option<usize>, Vec<u8>)> = Vec::new(); // (old view, bytes)
    let mut image_view = Vec::new();
    for im in &root.images {
        let Some(v) = im.buffer_view else {
            image_view.push(None);
            continue;
        };
        let bytes = view_bytes(&root.buffer_views[v.value()])?;
        let small = Image::from_file_with_format(&bytes, None).map_err(|e| anyhow!("texture: {e}")).map(|i| {
            if !shrink || i.width.max(i.height) <= TEXTURE_MAX {
                return Ok(None);
            }
            let i = downsize(&i, TEXTURE_MAX);
            crate::imageio::Rgba { w: i.width as u32, h: i.height as u32, px: i.bytes }.encode().map(Some)
        });
        let png = small.and_then(|r| r).ok().flatten();
        image_view.push(Some((new_views.len(), png.is_some())));
        new_views.push((None, png.unwrap_or(bytes)));
    }
    // Float skin weights become normalized bytes (the loader sums them to one again).
    let mut weight_views: Vec<(usize, usize)> = Vec::new(); // (accessor, new view)
    let weights: Vec<usize> = if !shrink { Vec::new() } else { root.meshes.iter().flat_map(|m| m.primitives.iter()).filter_map(|p| p.attributes.get(&Checked::Valid(gltf::json::mesh::Semantic::Weights(0))).map(|a| a.value())).collect() };
    for a in weights {
        let acc = &root.accessors[a];
        let (Some(v), Checked::Valid(gltf::json::accessor::GenericComponentType(gltf::json::accessor::ComponentType::F32))) = (acc.buffer_view, &acc.component_type) else { continue };
        if acc.sparse.is_some() || weight_views.iter().any(|w| w.0 == a) {
            continue;
        }
        let view = &root.buffer_views[v.value()];
        let data = view_bytes(view)?;
        let (stride, start, count) = (view.byte_stride.map_or(16, |s| s.0), acc.byte_offset.map_or(0, |o| o.0 as usize), acc.count.0 as usize);
        let mut out = Vec::with_capacity(count * 4);
        for k in 0..count {
            let at = start + k * stride;
            let w: Vec<f32> = (0..4).map(|c| data.get(at + c * 4..at + c * 4 + 4).map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))).collect();
            out.extend(w.iter().map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
        weight_views.push((a, new_views.len()));
        new_views.push((None, out));
    }
    // The views still read, each once, in their old order.
    let mut keep = vec![false; root.buffer_views.len()];
    for (k, a) in root.accessors.iter().enumerate() {
        if weight_views.iter().any(|w| w.0 == k) {
            continue;
        }
        if let Some(v) = a.buffer_view {
            keep[v.value()] = true;
        }
        if let Some(sp) = &a.sparse {
            keep[sp.indices.buffer_view.value()] = true;
            keep[sp.values.buffer_view.value()] = true;
        }
    }
    let mut remap = vec![usize::MAX; root.buffer_views.len()];
    for (k, _) in keep.iter().enumerate().filter(|(_, k)| **k) {
        remap[k] = new_views.len();
        new_views.push((Some(k), view_bytes(&root.buffer_views[k])?));
    }
    let mut bin = Vec::new();
    let mut views = Vec::new();
    for (old, bytes) in &new_views {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut v = match old {
            Some(k) => root.buffer_views[*k].clone(),
            None => gltf::json::buffer::View { buffer: Index::new(0), byte_length: USize64(0), byte_offset: None, byte_stride: None, target: None, extensions: None, extras: Default::default(), name: None },
        };
        v.buffer = Index::new(0);
        v.byte_offset = Some(USize64(bin.len() as u64));
        v.byte_length = USize64(bytes.len() as u64);
        bin.extend_from_slice(bytes);
        views.push(v);
    }
    for (k, a) in root.accessors.iter_mut().enumerate() {
        if let Some(&(_, nv)) = weight_views.iter().find(|w| w.0 == k) {
            a.buffer_view = Some(Index::new(nv as u32));
            a.byte_offset = None;
            a.component_type = Checked::Valid(gltf::json::accessor::GenericComponentType(gltf::json::accessor::ComponentType::U8));
            a.normalized = true;
            (a.min, a.max) = (None, None);
            continue;
        }
        if let Some(v) = a.buffer_view {
            a.buffer_view = Some(Index::new(remap[v.value()] as u32));
        }
        if let Some(sp) = &mut a.sparse {
            sp.indices.buffer_view = Index::new(remap[sp.indices.buffer_view.value()] as u32);
            sp.values.buffer_view = Index::new(remap[sp.values.buffer_view.value()] as u32);
        }
    }
    for (im, v) in root.images.iter_mut().zip(&image_view) {
        if let Some((v, png)) = v {
            im.buffer_view = Some(Index::new(*v as u32));
            if *png {
                im.mime_type = Some(gltf::json::image::MimeType("image/png".into()));
            }
            im.uri = None;
        }
    }
    root.buffer_views = views;
    root.buffers.truncate(1);
    if let Some(b) = root.buffers.first_mut() {
        b.byte_length = USize64(bin.len() as u64);
        b.uri = None;
    }
    write_glb(&root, bin)
}

/// A texture's triangles in UV space, and whether something forbids filling its padding ([`mend`]).
type Island = (Vec<[[f32; 2]; 3]>, bool);

/// A model file mended where that is safe, and what was found: vertices whose normal has no length
/// (the card lights them as nothing: black or blue specks) take the normal of the faces round them;
/// a base-colour texture whose space between its UV islands is transparent or a colour far from the
/// islands' (black: the mipmaps bleed it into the islands' edges as dark seams) has that space filled
/// with the islands' own colours (dilated; the islands themselves unchanged; only textures of opaque
/// materials whose UVs stay inside the picture, without `KHR_texture_transform`). The lines say what
/// was found (none: nothing to mend, the bytes are the file's own).
pub fn mend(glb: &[u8]) -> Result<(Vec<u8>, Vec<String>)> {
    use gltf::json::validation::USize64;
    use gltf::json::Index;
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let Some(mut bin) = g.blob.clone() else { return Ok((glb.to_vec(), Vec::new())) };
    let blob = bin.clone();
    let buf = |b: gltf::Buffer| (b.index() == 0 && matches!(b.source(), gltf::buffer::Source::Bin)).then_some(blob.as_slice());
    let mut said = Vec::new();
    // Normals without a length, by the faces round them (written over in place: same size).
    let mut mended_normals = 0usize;
    let mut done: Vec<usize> = Vec::new();
    // (Per image: its triangles' UVs, and whether something forbids filling it.)
    let mut islands: std::collections::HashMap<usize, Island> = std::collections::HashMap::new();
    let transformed = g.document.extensions_used().any(|e| e == "KHR_texture_transform");
    for mesh in g.document.meshes() {
        for p in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
            let r = p.reader(buf);
            let Some(pos) = r.read_positions().map(|i| i.collect::<Vec<[f32; 3]>>()) else { continue };
            let tris: Vec<[usize; 3]> = match r.read_indices() {
                Some(ix) => ix.into_u32().map(|i| i as usize).collect::<Vec<_>>().as_chunks::<3>().0.to_vec(),
                None => (0..pos.len() / 3).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect(),
            };
            let tris: Vec<[usize; 3]> = tris.into_iter().filter(|t| t.iter().all(|&i| i < pos.len())).collect();
            // The base colour's UVs.
            let pbr = p.material().pbr_metallic_roughness();
            if let Some(info) = pbr.base_color_texture() {
                let image = info.texture().source().index();
                let opaque = p.material().alpha_mode() == gltf::material::AlphaMode::Opaque;
                let uvs: Option<Vec<[f32; 2]>> = r.read_tex_coords(info.tex_coord()).map(|t| t.into_f32().collect());
                let e = islands.entry(image).or_insert_with(|| (Vec::new(), false));
                match uvs {
                    Some(uv) if opaque && !transformed && uv.len() == pos.len() => {
                        if uv.iter().any(|t| !(-0.001..=1.001).contains(&t[0]) || !(-0.001..=1.001).contains(&t[1])) {
                            e.1 = true;
                        }
                        e.0.extend(tris.iter().map(|t| [uv[t[0]], uv[t[1]], uv[t[2]]]));
                    }
                    _ => e.1 = true,
                }
            }
            let Some(acc) = p.get(&gltf::Semantic::Normals) else { continue };
            if done.contains(&acc.index()) || acc.sparse().is_some() || acc.data_type() != gltf::accessor::DataType::F32 || acc.dimensions() != gltf::accessor::Dimensions::Vec3 {
                continue;
            }
            let Some(view) = acc.view().filter(|v| buf(v.buffer()).is_some()) else { continue };
            done.push(acc.index());
            let Some(normals) = r.read_normals().map(|i| i.collect::<Vec<[f32; 3]>>()) else { continue };
            let bad: Vec<usize> = normals.iter().enumerate().filter(|(_, n)| Vec3::from(**n).length().is_nan() || Vec3::from(**n).length() <= 1e-6).map(|(k, _)| k).collect();
            if bad.is_empty() {
                continue;
            }
            let mut sum = vec![Vec3::ZERO; pos.len()];
            for t in &tris {
                let [a, b, c] = t.map(|i| Vec3::from(pos[i]));
                let n = (b - a).cross(c - a);
                for &i in t {
                    sum[i] += n;
                }
            }
            let stride = view.stride().unwrap_or(12);
            let start = view.offset() + acc.offset();
            for k in bad {
                let n = sum[k].normalize_or_zero();
                if n == Vec3::ZERO {
                    continue;
                }
                let at = start + k * stride;
                for (c, v) in n.to_array().into_iter().enumerate() {
                    if let Some(dst) = bin.get_mut(at + c * 4..at + c * 4 + 4) {
                        dst.copy_from_slice(&v.to_le_bytes());
                    }
                }
                mended_normals += 1;
            }
        }
    }
    if mended_normals > 0 {
        said.push(format!("{mended_normals} vertices had a normal of no length (lit as nothing: dark or blue specks); they take the normal of the faces round them"));
    }
    // Textures: the space between the islands.
    let mut filled: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut keys: Vec<usize> = islands.keys().copied().collect();
    keys.sort();
    for k in keys {
        let (tris, forbidden) = &islands[&k];
        if *forbidden || tris.is_empty() {
            continue;
        }
        let Some(img) = g.document.images().nth(k) else { continue };
        let gltf::image::Source::View { view, .. } = img.source() else { continue };
        let Some(bytes) = buf(view.buffer()).and_then(|b| b.get(view.offset()..view.offset() + view.length())) else { continue };
        let Ok(im) = Image::from_file_with_format(bytes, None) else { continue };
        if let Some((px, n)) = fill_padding(&im, tris) {
            said.push(format!("texture {k}: {n} pixels between its UV islands were transparent or far from the islands' colours (seams at a distance); that space holds the islands' own colours"));
            if let Ok(png) = (crate::imageio::Rgba { w: im.width as u32, h: im.height as u32, px }).encode() {
                filled.push((k, png));
            }
        }
    }
    if said.is_empty() {
        return Ok((glb.to_vec(), said));
    }
    let mut root = g.document.into_json();
    for (k, png) in filled {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let v = gltf::json::buffer::View { buffer: Index::new(0), byte_length: USize64(png.len() as u64), byte_offset: Some(USize64(bin.len() as u64)), byte_stride: None, target: None, extensions: None, extras: Default::default(), name: None };
        bin.extend_from_slice(&png);
        root.buffer_views.push(v);
        if let Some(im) = root.images.get_mut(k) {
            im.buffer_view = Some(Index::new(root.buffer_views.len() as u32 - 1));
            im.mime_type = Some(gltf::json::image::MimeType("image/png".into()));
        }
    }
    if let Some(b) = root.buffers.first_mut() {
        b.byte_length = USize64(bin.len() as u64);
    }
    Ok((write_glb(&root, bin)?, said))
}

/// Texture `im`'s pixels with the space outside the islands `tris` (UV triangles) filled with the
/// islands' colours (each pixel the colour of the nearest island pixel), when that space needs it:
/// the pixels just outside the islands are transparent or far from the colour inside. None: it is
/// filled already (or nothing is inside). With the number of pixels found wrong.
fn fill_padding(im: &Image, tris: &[[[f32; 2]; 3]]) -> Option<(Vec<u8>, usize)> {
    let (w, h) = (im.width as usize, im.height as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let mut inside = vec![false; w * h];
    for t in tris {
        let p = t.map(|uv| Vec2::new(uv[0] * w as f32, uv[1] * h as f32));
        let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
        if area.abs() < 1e-9 {
            // (A sliver: its corners.)
            for q in p {
                inside[(q.y.floor().clamp(0.0, h as f32 - 1.0) as usize) * w + q.x.floor().clamp(0.0, w as f32 - 1.0) as usize] = true;
            }
            continue;
        }
        let lo = p[0].min(p[1]).min(p[2]).floor().max(Vec2::ZERO);
        let hi = p[0].max(p[1]).max(p[2]).ceil().min(Vec2::new(w as f32, h as f32));
        for y in lo.y as usize..hi.y as usize {
            for x in lo.x as usize..hi.x as usize {
                // (A pixel whose square the triangle touches: its middle within half a pixel's diagonal of each edge.)
                let c = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let ok = (0..3).all(|e| {
                    let (a, b) = (p[e], p[(e + 1) % 3]);
                    let d = (b - a).perp_dot(c - a) * area.signum() / (b - a).length().max(1e-6);
                    d >= -0.71
                });
                if ok {
                    inside[y * w + x] = true;
                }
            }
        }
    }
    let px = &im.bytes;
    let n_in = inside.iter().filter(|i| **i).count();
    if n_in == 0 || n_in == w * h {
        return None;
    }
    // Each outside pixel the colour of the nearest island pixel (a breadth-first fill), opaque.
    let mut out = px.clone();
    let mut seen = inside.clone();
    let mut queue: std::collections::VecDeque<usize> = (0..w * h).filter(|&i| inside[i]).collect();
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let next = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for j in next.into_iter().flatten() {
            if !seen[j] {
                seen[j] = true;
                out.copy_within(i * 4..i * 4 + 3, j * 4);
                out[j * 4 + 3] = 255;
                queue.push_back(j);
            }
        }
    }
    // What needs it: outside pixels transparent or far from that colour (black between the
    // islands), a tenth of the outside at least (a texture filled by hand, with a mask of its own,
    // differs in places: the example's cow by a twentieth).
    let outside = w * h - n_in;
    let wrong = (0..w * h).filter(|&i| !inside[i] && (px[i * 4 + 3] < 200 || (0..3).any(|c| (px[i * 4 + c] as i32 - out[i * 4 + c] as i32).abs() > 64))).count();
    if wrong == 0 || wrong * 10 < outside {
        return None;
    }
    Some((out, wrong))
}

/// A glTF binary of `root` and its binary chunk `bin`: header, JSON chunk (padded with spaces),
/// BIN chunk (padded with zeros).
/// Stores the samplers [`tight_samplers`] made in one new buffer view at the end of `blob`: times
/// as floats (tracks with the same times share them), translations and scales as floats,
/// rotations as normalized shorts. The samplers' old accessors are left for the sweep of unused
/// data.
fn put_samplers(root: &mut gltf::json::Root, blob: &mut Vec<u8>, tight: &[TightSampler], short: bool) {
    use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
    use gltf::json::validation::{Checked, USize64};
    use gltf::json::Index;
    while !blob.len().is_multiple_of(4) {
        blob.push(0);
    }
    let start = blob.len();
    let view = Index::new(root.buffer_views.len() as u32);
    let mut data: Vec<u8> = Vec::new();
    let mut times_at: std::collections::HashMap<Vec<u32>, u32> = std::collections::HashMap::new();
    let accessor = |offset: usize, count: usize, ct: ComponentType, ty: Type, normalized: bool, min_max: Option<(f32, f32)>| gltf::json::Accessor {
        buffer_view: Some(view),
        byte_offset: Some(USize64(offset as u64)),
        count: USize64(count as u64),
        component_type: Checked::Valid(GenericComponentType(ct)),
        extensions: None,
        extras: Default::default(),
        type_: Checked::Valid(ty),
        min: min_max.map(|m| gltf::json::Value::Array(vec![gltf::json::Value::from(m.0)])),
        max: min_max.map(|m| gltf::json::Value::Array(vec![gltf::json::Value::from(m.1)])),
        name: None,
        normalized,
        sparse: None,
    };
    for (anim, k, times, values, rot) in tight {
        let bits: Vec<u32> = times.iter().map(|t| t.to_bits()).collect();
        let input = match times_at.get(&bits) {
            Some(&a) => a,
            None => {
                let at = data.len();
                times.iter().for_each(|t| data.extend_from_slice(&t.to_le_bytes()));
                let lo = times.iter().copied().fold(f32::MAX, f32::min);
                let hi = times.iter().copied().fold(f32::MIN, f32::max);
                root.accessors.push(accessor(at, times.len(), ComponentType::F32, Type::Scalar, false, Some((lo, hi))));
                let a = root.accessors.len() as u32 - 1;
                times_at.insert(bits, a);
                a
            }
        };
        let at = data.len();
        if *rot && !short {
            for q in values {
                q.iter().for_each(|c| data.extend_from_slice(&c.to_le_bytes()));
            }
            root.accessors.push(accessor(at, values.len(), ComponentType::F32, Type::Vec4, false, None));
        } else if *rot {
            for q in values {
                quantize(*q).iter().for_each(|c| data.extend_from_slice(&c.to_le_bytes()));
            }
            root.accessors.push(accessor(at, values.len(), ComponentType::I16, Type::Vec4, true, None));
        } else {
            for v in values {
                v[..3].iter().for_each(|c| data.extend_from_slice(&c.to_le_bytes()));
            }
            root.accessors.push(accessor(at, values.len(), ComponentType::F32, Type::Vec3, false, None));
        }
        let output = root.accessors.len() as u32 - 1;
        let s = &mut root.animations[*anim].samplers[*k];
        s.input = Index::new(input);
        s.output = Index::new(output);
        while !data.len().is_multiple_of(4) {
            data.push(0);
        }
    }
    blob.extend_from_slice(&data);
    if root.buffers.is_empty() {
        root.buffers.push(gltf::json::Buffer { byte_length: USize64(0), name: None, uri: None, extensions: None, extras: Default::default() });
    }
    root.buffer_views.push(gltf::json::buffer::View { buffer: Index::new(0), byte_length: USize64(data.len() as u64), byte_offset: Some(USize64(start as u64)), byte_stride: None, target: None, extensions: None, extras: Default::default(), name: None });
}

fn write_glb(root: &gltf::json::Root, mut bin: Vec<u8>) -> Result<Vec<u8>> {
    let mut json = root.to_vec().map_err(|e| anyhow!("writing the model: {e}"))?;
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    Ok(out)
}

/// The clips-only file `file` (none yet: a new one with `model`'s nodes and no mesh) with `clip` in it: as a new
/// animation, or in the place of the one of that name; its other animations stay as they are. `clip`'s tracks name
/// `model`'s nodes, which the file names (as [`Model::add_clips`] finds them again). Rotations are stored as
/// [`tighten`] stores them, which therefore leaves the file as it is, every key kept. A glTF animation ends with its
/// last key: a clip that goes on after it gets a still track that keeps its length ([`Model::keeps_length`]).
pub fn put_clip(file: Option<&[u8]>, model: &Model, clip: &Clip) -> Result<Vec<u8>> {
    use gltf::json::animation::{Animation, Channel, Interpolation, Property, Sampler, Target};
    use gltf::json::validation::Checked;
    use gltf::json::Index;
    if clip.name.trim().is_empty() {
        bail!("a clip needs a name");
    }
    if !clip.duration.is_finite() || clip.duration <= 0.0 {
        bail!("the clip {} has no length", clip.name);
    }
    let (mut root, mut blob) = match file {
        Some(b) => {
            let g = gltf::Gltf::from_slice(b).context("not a glTF binary")?;
            (g.document.into_json(), g.blob.unwrap_or_default())
        }
        None => (skeleton_of(model), Vec::new()),
    };
    let named = |n: usize| model.nodes.get(n).map(|m| m.name.as_str()).filter(|name| !name.is_empty() && model.nodes.iter().position(|m| m.name == **name) == Some(n));
    let mut tracks: Vec<Track> = clip.tracks.iter().filter(|t| !t.times.is_empty()).cloned().collect();
    for t in &tracks {
        if t.values.len() != t.times.len() || t.times.windows(2).any(|w| w[0] >= w[1]) || t.times[0] < 0.0 {
            bail!("the keys of the clip {} are out of order", clip.name);
        }
    }
    let end = tracks.iter().map(|t| t.times[t.times.len() - 1]).fold(0.0, f32::max);
    if end > clip.duration {
        bail!("the clip {} has a key at {end} s, after its end", clip.name);
    }
    if end < clip.duration {
        let moved = |n: usize| tracks.iter().any(|t| t.node == n && t.path == Path::Translation);
        let still = model.joints_at_rest().into_iter().filter(|j| j.3.is_some() && Some(j.0) != model.root_joint()).map(|j| j.0).find(|&n| named(n).is_some() && !moved(n));
        match (still, tracks.first_mut()) {
            (Some(node), _) => {
                let t = model.nodes[node].t;
                tracks.push(Track { node, path: Path::Translation, step: true, times: vec![0.0, clip.duration], values: vec![[t.x, t.y, t.z, 0.0]; 2] });
            }
            // (Every joint is moved by the clip: one of its tracks holds its last key to the end.)
            (None, Some(t)) => {
                t.times.push(clip.duration);
                t.values.push(t.values[t.values.len() - 1]);
            }
            (None, None) => bail!("the model has no bones to animate"),
        }
    }
    let (mut channels, mut samplers) = (Vec::new(), Vec::new());
    for t in &tracks {
        let name = named(t.node).ok_or_else(|| anyhow!("the clip {} turns a bone without a name of its own", clip.name))?;
        let node = root.nodes.iter().position(|n| n.name.as_deref() == Some(name)).ok_or_else(|| anyhow!("the clip file has no bone {name}: it was made for another skeleton"))?;
        let path = match t.path {
            Path::Translation => Property::Translation,
            Path::Rotation => Property::Rotation,
            Path::Scale => Property::Scale,
        };
        channels.push(Channel { sampler: Index::new(samplers.len() as u32), target: Target { extensions: None, extras: Default::default(), node: Index::new(node as u32), path: Checked::Valid(path) }, extensions: None, extras: Default::default() });
        // (Its keys are given below.)
        samplers.push(Sampler { extensions: None, extras: Default::default(), input: Index::new(0), interpolation: Checked::Valid(if t.step { Interpolation::Step } else { Interpolation::Linear }), output: Index::new(0) });
    }
    let made = Animation { extensions: None, extras: Default::default(), channels, name: Some(clip.name.clone()), samplers };
    let at = match root.animations.iter().position(|a| a.name.as_deref() == Some(clip.name.as_str())) {
        Some(k) => {
            root.animations[k] = made;
            k
        }
        None => {
            root.animations.push(made);
            root.animations.len() - 1
        }
    };
    let keys: Vec<TightSampler> = tracks.into_iter().enumerate().map(|(k, t)| (at, k, t.times, t.values, t.path == Path::Rotation)).collect();
    put_samplers(&mut root, &mut blob, &keys, SHORT_TURNS);
    finish(root, blob, true, false)
}

/// The clips-only file `file` without its animation `name`; its others stay as they are.
pub fn remove_clip(file: &[u8], name: &str) -> Result<Vec<u8>> {
    let g = gltf::Gltf::from_slice(file).context("not a glTF binary")?;
    let blob = g.blob.unwrap_or_default();
    let mut root = g.document.into_json();
    let before = root.animations.len();
    root.animations.retain(|a| a.name.as_deref() != Some(name));
    if root.animations.len() == before {
        bail!("the file has no clip {name}");
    }
    finish(root, blob, true, false)
}

/// `model`'s nodes as a glTF document, no mesh: what a file of clips for it needs.
fn skeleton_of(model: &Model) -> gltf::json::Root {
    use gltf::json::Index;
    let under = |p: Option<usize>| -> Vec<Index<gltf::json::Node>> { model.nodes.iter().enumerate().filter(|(_, n)| n.parent == p).map(|(k, _)| Index::new(k as u32)).collect() };
    let nodes = model
        .nodes
        .iter()
        .enumerate()
        .map(|(k, n)| gltf::json::Node {
            name: Some(n.name.clone()).filter(|s| !s.is_empty()),
            children: Some(under(Some(k))).filter(|c| !c.is_empty()),
            translation: Some(n.t.to_array()).filter(|t| *t != [0.0; 3]),
            rotation: Some(n.r.to_array()).filter(|r| *r != [0.0, 0.0, 0.0, 1.0]).map(gltf::json::scene::UnitQuaternion),
            scale: Some(n.s.to_array()).filter(|s| *s != [1.0; 3]),
            ..Default::default()
        })
        .collect();
    let scene = gltf::json::Scene { nodes: under(None), name: None, extensions: Default::default(), extras: Default::default() };
    gltf::json::Root { nodes, scenes: vec![scene], scene: Some(Index::new(0)), ..Default::default() }
}

/// A still model (a prop) made to stand where props stand: its lowest point on the ground and
/// the middle of its footprint at the origin (a new root node moves the scene; nothing else
/// changes). Returns the file and the model's size (width, height, depth, in its units).
pub fn stand_on_ground(glb: &[u8]) -> Result<(Vec<u8>, Vec3)> {
    let model = Model::load(glb)?;
    let (lo, hi) = model.bounds();
    let shift = Vec3::new(-(lo.x + hi.x) / 2.0, -lo.y, -(lo.z + hi.z) / 2.0);
    let g = gltf::Gltf::from_slice(glb).context("not a glTF binary")?;
    let blob: Vec<u8> = g.blob.clone().unwrap_or_default();
    let mut root = g.document.into_json();
    let scene = root.scene.map_or(0, |s| s.value());
    let tops: Vec<gltf::json::Index<gltf::json::Node>> = match root.scenes.get(scene) {
        Some(s) => s.nodes.clone(),
        None => (0..root.nodes.len() as u32).map(gltf::json::Index::new).collect(),
    };
    let node = gltf::json::Node { children: Some(tops), translation: Some([shift.x, shift.y, shift.z]), name: Some("stand".into()), ..Default::default() };
    root.nodes.push(node);
    let top = gltf::json::Index::new(root.nodes.len() as u32 - 1);
    match root.scenes.get_mut(scene) {
        Some(s) => s.nodes = vec![top],
        None => root.scenes.push(gltf::json::Scene { nodes: vec![top], name: None, extensions: Default::default(), extras: Default::default() }),
    }
    Ok((write_glb(&root, blob)?, hi - lo))
}

/// Box-filters an image down so its longer side is at most `max`.
pub fn downsize(im: &Image, max: u16) -> Image {
    let (w, h) = (im.width, im.height);
    let k = (w.max(h) as f32 / max as f32).ceil().max(1.0) as u16;
    if k <= 1 {
        return im.clone();
    }
    let (nw, nh) = (w / k, h / k);
    let mut out = Image::gen_image_color(nw, nh, gfx::color::BLANK);
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    let i = (((y * k + dy) as usize) * w as usize + (x * k + dx) as usize) * 4;
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += im.bytes[i + c] as u32;
                    }
                }
            }
            let o = ((y as usize) * nw as usize + x as usize) * 4;
            let n = (k as u32) * (k as u32);
            for (c, a) in acc.iter().enumerate() {
                out.bytes[o + c] = (a / n) as u8;
            }
        }
    }
    out
}

/// Normal `n` turned by skin matrix `m` (its bones blended), unit length: by the inverse transpose
/// of its 3 x 3 part, as the cofactors (the determinant's sign kept, the length dropped), so a bone
/// scaled unevenly (a squashed ooze) tilts its normals the right way instead of toward the flat
/// axis. Zero when `m` flattens it to nothing.
pub fn skin_normal(m: &Mat4, n: Vec3) -> Vec3 {
    let (c0, c1, c2) = (m.x_axis.truncate(), m.y_axis.truncate(), m.z_axis.truncate());
    let cof = c1.cross(c2) * n.x + c2.cross(c0) * n.y + c0.cross(c1) * n.z;
    let flip = if c0.dot(c1.cross(c2)) < 0.0 { -1.0 } else { 1.0 };
    (cof * flip).normalize_or_zero()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/model_two_bones.glb")).unwrap()
    }

    /// The corners of a box from `lo` to `hi`.
    fn cuboid(lo: Vec3, hi: Vec3) -> Vec<Vec3> {
        (0..8).map(|k| Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z })).collect()
    }

    #[test]
    fn a_texture_repeats_where_its_file_asks_and_its_coordinates_leave_the_picture() {
        let asked = (Wrap::Repeat, Wrap::Mirror);
        assert_eq!(texture_wrap(asked, (true, true)), (Wrap::Repeat, Wrap::Mirror));
        assert_eq!(texture_wrap(asked, (true, false)), (Wrap::Repeat, Wrap::Clamp));
        assert_eq!(texture_wrap(asked, (false, false)), (Wrap::Clamp, Wrap::Clamp));
        assert_eq!(texture_wrap((Wrap::Clamp, Wrap::Clamp), (true, true)), (Wrap::Clamp, Wrap::Clamp));
        // The example's models: those whose coordinates stay in the picture keep clamping (their
        // look unchanged); the others are listed (`--nocapture`).
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example_project/models");
        let mut repeating = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "glb") {
                let Ok(m) = Model::load(&std::fs::read(&p).unwrap()) else { continue }; // clips alone have no mesh
                if m.wrap != (Wrap::Clamp, Wrap::Clamp) {
                    repeating.push(format!("{} {:?}", p.file_name().unwrap().to_string_lossy(), m.wrap));
                }
            }
        }
        eprintln!("[wrap] {} of the example's models wrap: {repeating:?}", repeating.len());
    }

    #[test]
    fn items_lie_flat_long_or_standing_by_their_shape() {
        use crate::defs::HoldStyle;
        let (along, toward) = (Vec3::X, Vec3::Z);
        let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-4;
        // A sword (along +Y, its edge +X, one voxel thin along Z): along the ground, its blade flat.
        let sword = cuboid(Vec3::new(-4.0, 0.0, -0.5), Vec3::new(4.0, 48.0, 0.5));
        let q = lying_rotation(Vec3::Y, Vec3::X, HoldStyle::Grip, &sword, along, toward);
        assert!(near(q * Vec3::Y, along) && near((q * Vec3::Z).abs(), Vec3::Y), "{q:?}");
        // A shield (its face +Z): flat on the ground, face up.
        let shield = cuboid(Vec3::new(-18.0, -18.0, 0.0), Vec3::new(18.0, 18.0, 4.0));
        let q = lying_rotation(Vec3::Y, Vec3::Z, HoldStyle::Strap, &shield, along, toward);
        assert!(near(q * Vec3::Z, Vec3::Y), "{q:?}");
        // A book hanging from the hand by its top edge, its cover +Z (an emblem on it): on its
        // back, cover up.
        let book = cuboid(Vec3::new(0.0, 0.0, -2.0), Vec3::new(10.0, 16.0, 3.0));
        let q = lying_rotation(-Vec3::Y, Vec3::Z, HoldStyle::Hang, &book, along, toward);
        assert!(near(q * Vec3::Z, Vec3::Y), "{q:?}");
        // A potion stands: its neck up, its front toward the viewer.
        let potion = cuboid(Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 12.0, 4.0));
        let q = lying_rotation(Vec3::Y, Vec3::Z, HoldStyle::Grip, &potion, along, toward);
        assert!(near(q * Vec3::Y, Vec3::Y) && near(q * Vec3::Z, toward), "{q:?}");
        // A lantern is long but hangs: it stands, its ring (the hold point's side) up.
        let lantern = cuboid(Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 24.0, 4.0));
        let q = lying_rotation(-Vec3::Y, Vec3::Z, HoldStyle::Hang, &lantern, along, toward);
        assert!(near(q * -Vec3::Y, -Vec3::Y), "{q:?}");
        // An open book held tipped 25 degrees toward its reader (its pages +Y, its covers, the front
        // others see, -Y; spread along X): the hold's directions cut across it, yet it lies on its
        // covers, pages up.
        let open = cuboid(Vec3::new(-10.0, 0.0, -7.0), Vec3::new(10.0, 3.0, 7.0));
        let tip = Quat::from_rotation_x(25f32.to_radians());
        let q = lying_rotation(tip * -Vec3::Z, tip * -Vec3::Y, HoldStyle::Hang, &open, along, toward);
        assert!(near(q * Vec3::Y, Vec3::Y), "{q:?}");
        assert_eq!(how_it_lies(tip * -Vec3::Z, tip * -Vec3::Y, HoldStyle::Hang, &open).0, Lies::Flat(Vec3::Y));
        // A coin made upright (thin along its handle) lies on its face.
        let coin = cuboid(Vec3::new(-3.0, 0.0, -3.0), Vec3::new(3.0, 1.0, 3.0));
        let q = lying_rotation(Vec3::Y, Vec3::Z, HoldStyle::Grip, &coin, along, toward);
        assert!(near(q * Vec3::Y, Vec3::Y), "{q:?}");
    }

    #[test]
    fn a_two_bone_model_loads_poses_and_skins() {
        let m = Model::load(&fixture()).unwrap();
        assert_eq!((m.vertices.len(), m.indices.len(), m.joints.len()), (3, 3, 2));
        assert_eq!(m.clips.len(), 1);
        let c = m.clip("bend").unwrap();
        assert!((c.duration - 1.0).abs() < 1e-6);
        // Rest pose: the tip vertex (bound to the upper bone) stays at (0, 2, 0).
        let mut out = Vec::new();
        m.skin(&m.pose(None, 0.0), &mut out);
        assert!((out[2].0 - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-4, "{:?}", out[2]);
        // Halfway the upper bone has turned 45 degrees about Z (linear keys 0 -> 90 degrees);
        // the root moved 1 along X, which is removed (walking stays in place).
        m.skin(&m.pose(Some(c), 0.5), &mut out);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        assert!((out[2].0 - Vec3::new(-s, 1.0 + s, 0.0)).length() < 1e-3, "{:?}", out[2]);
        // The lower vertices follow the root bone only.
        assert!((out[0].0 - Vec3::new(-0.5, 0.0, 0.0)).length() < 1e-4, "{:?}", out[0]);
        // Looping.
        m.skin(&m.pose(Some(c), 1.5), &mut out);
        assert!((out[2].0 - Vec3::new(-s, 1.0 + s, 0.0)).length() < 1e-3);
        assert_eq!(m.node("upper"), Some(2));
        // No texture: a palette of its material colours (one part, the default white).
        assert_eq!(m.texture.as_ref().map(|t| (t.width, t.height, t.bytes.clone())), Some((1, 1, vec![255, 255, 255, 255])));
    }

    /// An unrigged column of points from y = 0 to 4 (one joint: its own node).
    fn column() -> Model {
        let vertices: Vec<SkinVertex> = (0..=8).map(|i| SkinVertex { pos: Vec3::new(if i % 2 == 0 { 0.5 } else { -0.5 }, i as f32 * 0.5, 0.0), normal: Vec3::Z, uv: Vec2::ZERO, joints: [0; 4], weights: [1.0, 0.0, 0.0, 0.0], color: WHITE }).collect();
        let nodes = vec![Node { name: "Column".into(), parent: None, t: Vec3::ZERO, r: Quat::IDENTITY, s: Vec3::ONE }];
        Model { vertices, indices: vec![0, 1, 2], nodes, order: vec![0], joints: vec![0], inverse_bind: vec![Mat4::IDENTITY], clips: Vec::new(), texture: None, emissive: None, parts: Vec::new(), wrap: Default::default() }
    }

    #[test]
    fn rig_templates_fit_unrigged_models() {
        let tpl = Model::load(&fixture()).unwrap();
        let m = column();
        let fit = m.fit_rig(&tpl, 0.0, &[]).unwrap();
        assert_eq!(fit.joints, tpl.joints);
        assert_eq!(fit.clips.len(), 1);
        // At rest the mesh stays where it was.
        let mut out = Vec::new();
        fit.skin(&fit.pose(None, 0.0), &mut out);
        for (v, (p, _)) in m.vertices.iter().zip(&out) {
            assert!((v.pos - *p).length() < 1e-3, "{:?} -> {p:?}", v.pos);
        }
        // The template is 2 tall with its upper joint at 1: stretched over 4, the joint is at 2.
        let upper = fit.joints_at_rest().into_iter().find(|j| j.1 == "Upper").unwrap();
        assert!((upper.2.y - 2.0).abs() < 1e-3, "{upper:?}");
        // The top follows the upper bone, the bottom the root.
        let top = fit.vertices.last().unwrap();
        assert_eq!(top.joints[0] as usize, fit.joints.iter().position(|&j| j == upper.0).unwrap());
        assert!(top.weights[0] > 0.9, "{top:?}");
        // Bent by the clip, the top moves; the bottom doesn't.
        fit.skin(&fit.pose(fit.clips.first(), 0.5), &mut out);
        assert!((out[8].0 - Vec3::new(0.5, 4.0, 0.0)).length() > 0.5, "{:?}", out[8]);
        assert!((out[0].0.y).abs() < 0.05, "{:?}", out[0]);
        // A nudge moves the joint (parts of the height), a turn the mesh.
        let nudged = m.fit_rig(&tpl, 0.0, &[("Upper".into(), [0.0, 0.25, 0.0])]).unwrap();
        let upper = nudged.joints_at_rest().into_iter().find(|j| j.1 == "Upper").unwrap();
        assert!((upper.2.y - 3.0).abs() < 1e-3, "{upper:?}");
        let turned = m.fit_rig(&tpl, 90.0, &[]).unwrap();
        assert!(turned.vertices[0].pos.x.abs() < 1e-4 && (turned.vertices[0].pos.z + 0.5).abs() < 1e-4, "{:?}", turned.vertices[0].pos);
        assert!(m.fit_rig(&column(), 0.0, &[]).is_err(), "a template needs a skeleton");
        // A model centred on its middle (as from pictures) stands on the ground once fitted.
        let mut floating = column();
        for v in &mut floating.vertices {
            v.pos += Vec3::new(3.0, -2.0, 1.0);
        }
        let fit = floating.fit_rig(&tpl, 0.0, &[]).unwrap();
        fit.skin(&fit.pose(None, 0.0), &mut out);
        let lo = out.iter().fold(Vec3::splat(f32::MAX), |lo, (p, _)| lo.min(*p));
        let hi = out.iter().fold(Vec3::splat(f32::MIN), |hi, (p, _)| hi.max(*p));
        assert!(lo.y.abs() < 1e-4 && (lo.x + hi.x).abs() < 1e-4 && (lo.z + hi.z).abs() < 1e-4, "{lo:?} .. {hi:?}");
    }

    #[test]
    fn a_files_clips_are_named_from_its_json_alone() {
        let glb = fixture();
        let dir = std::env::temp_dir().join(format!("rustpg-clip-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, clips) = (dir.join("m.glb"), dir.join("clips.glb"));
        std::fs::write(&file, &glb).unwrap();
        std::fs::write(&clips, compact(&glb, false).unwrap()).unwrap();
        for f in [&file, &clips] {
            assert_eq!(clip_names_in_file(f).unwrap(), clip_names(&std::fs::read(f).unwrap()).unwrap());
        }
        assert_eq!(clip_names_in_file(&file).unwrap(), Model::load(&glb).unwrap().clips.iter().map(|c| c.name.clone()).collect::<Vec<_>>());
        std::fs::write(&file, b"not a model").unwrap();
        assert!(clip_names_in_file(&file).is_err() && clip_names_in_file(&dir.join("gone.glb")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compacted_models_load_the_same() {
        let glb = fixture();
        let small = compact(&glb, true).unwrap();
        let (a, b) = (Model::load(&glb).unwrap(), Model::load(&small).unwrap());
        assert_eq!((a.vertices.len(), a.indices.clone(), a.joints.clone(), a.clips.len()), (b.vertices.len(), b.indices.clone(), b.joints.clone(), b.clips.len()));
        assert_eq!(a.vertices, b.vertices);
        // Clips only: the animation still plays on the full model.
        let clips = compact(&glb, false).unwrap();
        assert!(clips.len() < glb.len(), "{} < {}", clips.len(), glb.len());
        assert_eq!(clip_names(&clips).unwrap(), vec!["bend".to_string()]);
        assert!(Model::load(&clips).is_err(), "a clips-only file is no model");
        let mut c = Model::load(&glb).unwrap();
        c.clips.clear();
        assert_eq!(c.add_clips(&clips).unwrap(), 1);
        let mut out = Vec::new();
        c.skin(&c.pose(c.clip("bend"), 0.5), &mut out);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        assert!((out[2].0 - Vec3::new(-s, 1.0 + s, 0.0)).length() < 1e-3, "{:?}", out[2]);
    }

    /// A clip file with every track sampled anew at 30 keys a second, rotations as floats: what the
    /// figure kit writes before `compact_models` (the starter's own files are tightened already).
    fn densified(glb: &[u8]) -> Vec<u8> {
        use gltf::animation::util::ReadOutputs;
        let g = gltf::Gltf::from_slice(glb).unwrap();
        let blob_in = g.blob.clone();
        let mut dense: Vec<TightSampler> = Vec::new();
        for a in g.document.animations() {
            let mut end: f32 = 0.0;
            let mut tracks = Vec::new();
            for (k, smp) in a.samplers().enumerate() {
                let ch = a.channels().find(|c| c.sampler().index() == k).unwrap();
                let r = ch.reader(|b| match b.source() {
                    gltf::buffer::Source::Bin => blob_in.as_deref(),
                    _ => None,
                });
                let times: Vec<f32> = r.read_inputs().unwrap().collect();
                let (path, values): (Path, Vec<[f32; 4]>) = match r.read_outputs().unwrap() {
                    ReadOutputs::Translations(v) => (Path::Translation, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                    ReadOutputs::Scales(v) => (Path::Scale, v.map(|p| [p[0], p[1], p[2], 0.0]).collect()),
                    ReadOutputs::Rotations(v) => (Path::Rotation, v.into_f32().map(unit_quat).collect()),
                    _ => continue,
                };
                end = end.max(*times.last().unwrap());
                tracks.push((k, Track { node: 0, path, step: smp.interpolation() == gltf::animation::Interpolation::Step, times, values }));
            }
            let n = (end * 30.0).round() as usize + 1;
            for (k, tr) in tracks {
                let times: Vec<f32> = (0..n).map(|i| (i as f32 / 30.0).min(end)).collect();
                let values = times.iter().map(|t| sample(&tr, *t)).collect();
                dense.push((a.index(), k, times, values, tr.path == Path::Rotation));
            }
        }
        let mut blob = g.blob.clone().unwrap_or_default();
        let mut root = g.document.into_json();
        put_samplers(&mut root, &mut blob, &dense, false);
        finish(root, blob, true, false).unwrap()
    }

    #[test]
    fn tightened_clips_pose_the_same() {
        // A body of the starter library and its clips: every pose of every clip, sampled at 30
        // frames a second, within a few hundred-thousandths of the figure's height of the file's own.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/starter_library/models/");
        let body = std::fs::read(format!("{dir}human_m.glb")).unwrap();
        let clips = densified(&std::fs::read(format!("{dir}human_m_clips.glb")).unwrap());
        let tight = tighten(&clips).unwrap();
        assert!(tight.len() * 2 < clips.len(), "{} * 2 < {}", tight.len(), clips.len());
        assert_eq!(clip_names(&tight).unwrap(), clip_names(&clips).unwrap());
        let (mut a, mut b) = (Model::load(&body).unwrap(), Model::load(&body).unwrap());
        a.add_clips(&clips).unwrap();
        b.add_clips(&tight).unwrap();
        let (lo, hi) = a.bounds();
        let height = (hi - lo).max_element();
        let mut worst: f32 = 0.0;
        for ca in &a.clips {
            let cb = b.clip(&ca.name).unwrap();
            assert!((ca.duration - cb.duration).abs() < 1e-6, "{}: the clip's length stays", ca.name);
            let mut t = 0.0;
            while t <= ca.duration {
                for (ma, mb) in a.pose(Some(ca), t).iter().zip(b.pose(Some(cb), t).iter()) {
                    worst = worst.max((ma.w_axis - mb.w_axis).truncate().length() / height);
                }
                t += 1.0 / 30.0;
            }
        }
        eprintln!("[tighten] {} -> {} bytes, worst joint {worst} of the height", clips.len(), tight.len());
        assert!(worst < 2e-4, "a joint moved by {worst} of the height");
        // A file without clips, and one tightened before, stay byte for byte.
        assert!(tighten(&body).unwrap() == body);
        assert!(tighten(&tight).unwrap() == tight);
    }

    #[test]
    fn extras_survive_rewriting() {
        // (The figure kit keeps a piece's definition in its file's `asset.extras`.)
        let g = gltf::Gltf::from_slice(&fixture()).unwrap();
        let blob = g.blob.clone().unwrap_or_default();
        let mut root = g.document.into_json();
        root.asset.extras = Some(gltf::json::extras::RawValue::from_string(r#"{"rustpg_definition":{"id":"x"}}"#.into()).unwrap());
        let glb = write_glb(&root, blob).unwrap();
        for out in [compact(&glb, true).unwrap(), finish(gltf::Gltf::from_slice(&glb).unwrap().document.into_json(), gltf::Gltf::from_slice(&glb).unwrap().blob.unwrap(), true, false).unwrap()] {
            let back = gltf::Gltf::from_slice(&out).unwrap().document.into_json();
            assert_eq!(back.asset.extras.map(|e| e.get().to_string()).as_deref(), Some(r#"{"rustpg_definition":{"id":"x"}}"#));
        }
    }

    #[test]
    fn keys_the_others_give_again_are_left_out() {
        let times: Vec<f32> = (0..50).map(|k| k as f32 / 10.0).collect();
        // A straight move: its ends are enough.
        let line: Vec<[f32; 4]> = times.iter().map(|t| [*t, 2.0 * t, 0.0, 0.0]).collect();
        assert_eq!(needed_keys(&times, &line, &line, false, false, 1e-5), vec![0, 49]);
        // A turn at an even pace about one axis: slerp gives it again.
        let turn: Vec<[f32; 4]> = times.iter().map(|t| Quat::from_rotation_y(t * 0.5).to_array()).collect();
        assert_eq!(needed_keys(&times, &turn, &turn, true, false, KEY_TURN), vec![0, 49]);
        // A bend in the middle stays, held keys keep where they change.
        let bend: Vec<[f32; 4]> = times.iter().map(|t| [t.min(2.5), 0.0, 0.0, 0.0]).collect();
        assert_eq!(needed_keys(&times, &bend, &bend, false, false, 1e-5), vec![0, 25, 49]);
        let held: Vec<[f32; 4]> = times.iter().map(|t| [if *t < 1.0 { 0.0 } else { 1.0 }, 0.0, 0.0, 0.0]).collect();
        let kept = needed_keys(&times, &held, &held, false, true, 1e-5);
        assert_eq!(kept, vec![0, 10, 49]);
        // Quantized rotations read back as unit quaternions within a ten-thousandth of a radian.
        for q in &turn {
            let back = Quat::from_array(unquantize(quantize(*q)));
            let off = (0..4).map(|c| (back.to_array()[c] - q[c]).abs()).fold(0.0, f32::max);
            assert!(off < 1e-4, "{off}");
            assert!((back.length() - 1.0).abs() < 1e-6);
        }
    }

    /// A `.glb` of two plain-coloured triangles: the first with vertex colours (`COLOR_0`, bytes:
    /// grey, dark, white), the second without.
    fn painted_triangles() -> Vec<u8> {
        painted_triangles_with("")
    }

    /// [`painted_triangles`] with `second` (JSON members) in the second part's material.
    fn painted_triangles_with(second: &str) -> Vec<u8> {
        let mut bin = Vec::new();
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, 1.0, 0.0]] {
            p.iter().for_each(|v| bin.extend_from_slice(&v.to_le_bytes()));
        }
        bin.extend_from_slice(&[128, 128, 128, 255, 40, 50, 60, 255, 255, 255, 255, 255]);
        let json = r##"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"COLOR_0":2},"material":0},{"attributes":{"POSITION":1},"material":1}]}],
            "materials":[{"name":"#c08040","pbrMetallicRoughness":{"baseColorFactor":[0.75,0.5,0.25,1]}},{"name":"#4080c0",SECOND"pbrMetallicRoughness":{"baseColorFactor":[0.25,0.5,0.75,1]}}],
            "buffers":[{"byteLength":84}],
            "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":36},{"buffer":0,"byteOffset":72,"byteLength":12}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                {"bufferView":1,"componentType":5126,"count":3,"type":"VEC3","min":[2,0,0],"max":[3,1,0]},
                {"bufferView":2,"componentType":5121,"normalized":true,"count":3,"type":"VEC4"}]}"##;
        let root: gltf::json::Root = gltf::json::deserialize::from_str(&json.replace("SECOND", second)).unwrap();
        write_glb(&root, bin).unwrap()
    }

    #[test]
    fn vertex_colours_are_read_and_kept() {
        let glb = painted_triangles();
        let m = Model::load(&glb).unwrap();
        let colors: Vec<[u8; 4]> = m.vertices.iter().map(|v| v.color).collect();
        // The first part's own colours; the second, which has none, white (drawn as before).
        assert_eq!(colors, vec![[128, 128, 128, 255], [40, 50, 60, 255], [255, 255, 255, 255], WHITE, WHITE, WHITE]);
        // The palette texture still has each part's material colour (colour features match it).
        assert_eq!(m.texture.as_ref().map(|t| t.bytes.clone()), Some(vec![191, 128, 64, 255, 64, 128, 191, 255]));
        // Compacting keeps them, and so does a still model made of the vertices.
        let small = Model::load(&compact(&glb, true).unwrap()).unwrap();
        assert_eq!(small.vertices, m.vertices);
        let still = Model::still(m.vertices.clone(), m.indices.clone(), m.texture.clone());
        assert_eq!(still.vertices.iter().map(|v| v.color).collect::<Vec<_>>(), colors);
        // A rig template fitted to it carries them to the fitted model's vertices.
        let fitted = m.fit_rig(&Model::load(&fixture()).unwrap(), 0.0, &[]).unwrap();
        assert_eq!(fitted.vertices.iter().map(|v| v.color).collect::<Vec<_>>(), colors);
        // A model without any: every vertex white.
        assert!(Model::load(&fixture()).unwrap().vertices.iter().all(|v| v.color == WHITE));
    }

    #[test]
    fn grips_are_estimated_at_the_thinnest_part() {
        // A "sword" along +Y made of flat boxes (corners only): a pommel at 0, a thin grip to
        // 0.2, a wide guard, a blade to 1.
        let quad = |y0: f32, y1: f32, w: f32| [Vec3::new(-w, y0, 0.0), Vec3::new(w, y0, 0.0), Vec3::new(w, y1, 0.0), Vec3::new(-w, y1, 0.0)];
        let parts = [quad(0.0, 0.03, 0.04), quad(0.03, 0.19, 0.015), quad(0.19, 0.23, 0.11), quad(0.23, 1.0, 0.035)];
        let points: Vec<Vec3> = parts.iter().flatten().copied().collect();
        let indices: Vec<u16> = (0..4u16).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i)).collect();
        let (grip, axis) = estimate_grip(&points, &indices);
        assert_eq!(axis, [0.0, 1.0, 0.0]);
        assert!((0.03..0.19).contains(&grip[1]), "{grip:?}");
        // Upside down: the hold point and direction follow.
        let flipped: Vec<Vec3> = points.iter().map(|p| Vec3::new(p.x, 1.0 - p.y, p.z)).collect();
        let (grip, axis) = estimate_grip(&flipped, &indices);
        assert_eq!(axis, [0.0, -1.0, 0.0]);
        assert!((0.81..0.97).contains(&grip[1]), "{grip:?}");
    }

    #[test]
    fn backpacks_are_held_at_the_flat_side() {
        use crate::defs::HoldStyle;
        // A pack 0.3 wide, 0.4 high, 0.15 deep (z -0.075..0.075) with a pocket on its +Z side.
        let mut points = Vec::new();
        for x in [-0.15, 0.15] {
            for y in [0.0, 0.4] {
                for z in [-0.075, 0.075] {
                    points.push(Vec3::new(x, y, z));
                }
            }
        }
        for x in [-0.08, 0.08] {
            for y in [0.08, 0.24] {
                points.push(Vec3::new(x, y, 0.13));
            }
        }
        let (grip, axis, front) = estimate_hold(&points, &[], HoldStyle::Back);
        assert_eq!((axis, front), ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
        assert!((grip[2] + 0.075).abs() < 1e-4 && (grip[1] - 0.2).abs() < 1e-4, "{grip:?}");
    }

    #[test]
    fn items_are_turned_by_handle_and_front() {
        use crate::defs::HoldStyle;
        // An "axe" along +Y: a thin handle to 0.7, a head sticking out to +X at the top.
        let quad = |x0: f32, x1: f32, y0: f32, y1: f32| [Vec3::new(x0, y0, -0.02), Vec3::new(x1, y0, -0.02), Vec3::new(x1, y1, 0.02), Vec3::new(x0, y1, 0.02)];
        let parts = [quad(-0.02, 0.02, 0.0, 0.7), quad(-0.02, 0.35, 0.7, 1.0)];
        let points: Vec<Vec3> = parts.iter().flatten().copied().collect();
        let indices: Vec<u16> = (0..2u16).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i)).collect();
        let (grip, axis, front) = estimate_hold(&points, &indices, HoldStyle::Grip);
        assert_eq!((axis, front), ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), "{grip:?}");
        assert!(grip[1] < 0.7);
        // Into a hand whose grip axis is +Z and knuckles point -X: the head goes there too.
        let r = hold_rotation(Vec3::from(axis), Vec3::from(front), Vec3::Z, -Vec3::X);
        assert!((r * Vec3::Y - Vec3::Z).length() < 1e-4 && (r * Vec3::X + Vec3::X).length() < 1e-4);
        // A front along the handle still gives a rotation.
        let r = hold_rotation(Vec3::Y, Vec3::Y, Vec3::X, Vec3::Z);
        assert!((r * Vec3::Y - Vec3::X).length() < 1e-4);
        // Without a front: the wider side across the handle.
        let slab = [Vec3::new(-0.1, 0.0, -0.4), Vec3::new(0.1, 1.0, 0.4), Vec3::new(-0.1, 1.0, 0.4), Vec3::new(0.1, 0.0, -0.4), Vec3::new(0.1, 0.0, 0.4), Vec3::new(-0.1, 1.0, -0.4)];
        assert_eq!(auto_front([0.0, -1.0, 0.0], spread(&slab).1), [0.0, 0.0, 1.0]);
        // A "sword" lying diagonally (like its icon) is held along the diagonal.
        let d = Vec3::new(1.0, 1.0, 0.0).normalize();
        let w = Vec3::new(-1.0, 1.0, 0.0).normalize();
        let diag: Vec<Vec3> = points.iter().map(|p| d * p.y + w * p.x + Vec3::Z * p.z).collect();
        let (_, a) = estimate_grip(&diag, &indices);
        assert!((Vec3::from(a) - d).length() < 0.05, "{a:?}");
        // A lantern hangs from its top; a shield (thin along Z, a boss to -Z) is held at its back.
        let (g, a, _) = estimate_hold(&points, &indices, HoldStyle::Hang);
        assert_eq!((g[1], a), (1.0, [0.0, -1.0, 0.0]));
        let mut shield: Vec<Vec3> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].iter().map(|(x, y)| Vec3::new(*x, *y, 0.0)).collect();
        shield.push(Vec3::new(0.0, 0.0, -0.1));
        let (g, a, f) = estimate_hold(&shield, &[], HoldStyle::Strap);
        assert_eq!((a, f), ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]));
        assert!(g[2].abs() < 1e-6, "the back, away from the boss: {g:?}");
    }

    #[test]
    fn a_piece_moves_with_the_bodys_bones_of_the_same_names() {
        // The same two-bone model stands in for the body and for the piece.
        let body = Model::load(&fixture()).unwrap();
        let mut piece = Model::load(&fixture()).unwrap();
        let bind = piece.bind_to(&body);
        assert_eq!(bind, piece.joints.iter().map(|j| Some(*j)).collect::<Vec<_>>());
        // Skinned through the body's pose it lands where the body's own mesh does.
        let world = body.pose(body.clips.first(), 0.3);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        body.skin(&world, &mut a);
        piece.skin_on(&world, &bind, &mut b);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| (x.0 - y.0).length() < 1e-5));
        // A bone the body lacks leaves its vertices where they were bound.
        let j = piece.joints[1];
        piece.nodes[j].name = "tail".into();
        let bind = piece.bind_to(&body);
        assert_eq!(bind[1], None);
        piece.skin_on(&world, &bind, &mut b);
        assert!(b.iter().all(|(p, _)| p.is_finite()));
    }

    #[test]
    fn clips_are_guessed_from_their_names() {
        let names: Vec<String> = ["Armature|clip0|baselayer", "Walk_Backward", "walking_2", "Casual_Walk", "Idle_02", "Right_Hand_Sword_Slash", "Hit_Reaction", "Chair_Sit_Idle_Male"].map(String::from).to_vec();
        let g = guess_clips(&names);
        let of = |a: &str| g.iter().find(|c| c.anim == a).map(|c| c.clip.as_str());
        assert_eq!((of("walk"), of("idle"), of("attack"), of("hurt"), of("sit")), (Some("walking_2"), Some("Idle_02"), Some("Right_Hand_Sword_Slash"), Some("Hit_Reaction"), Some("Chair_Sit_Idle_Male")));
        assert_eq!(of("fish"), None);
        // Bows, spells and axes attack too (an axe chop is also the chopping activity).
        let g = guess_clips(&["Walking_2", "Draw_and_Shoot_from_Back"].map(String::from));
        assert_eq!(g.iter().find(|c| c.anim == "attack").map(|c| c.clip.as_str()), Some("Draw_and_Shoot_from_Back"));
        let g = guess_clips(&["Charged_Axe_Chop".to_string()]);
        assert_eq!(g.iter().filter(|c| c.clip == "Charged_Axe_Chop").map(|c| c.anim.as_str()).collect::<Vec<_>>(), vec!["attack", "chop"]);
        // Falling when defeated: Meshy's names, a plain "Die"; not a soldier's walk.
        for (clip, die) in [("Armature|dying_backwards|baselayer", true), ("Armature|Dead|baselayer", true), ("Die", true), ("Death_01", true), ("Soldier_Walk", false), ("Idle_02", false)] {
            assert_eq!(guess_clips(&[clip.to_string()]).iter().any(|c| c.anim == "die"), die, "{clip}");
        }
    }

    #[test]
    fn clips_of_another_rig_are_fitted_to_this_ones_bones() {
        let glb = fixture();
        let src = Model::load(&glb).unwrap();
        let upper = src.node("upper").unwrap();
        // The same bones resting another way, and longer: the clip's rest becomes this rest.
        let mut m = Model::load(&glb).unwrap();
        m.clips.clear();
        let twist = Quat::from_rotation_y(0.6);
        m.nodes[upper].r = src.nodes[upper].r * twist;
        m.nodes[upper].t = src.nodes[upper].t * 1.5;
        assert_eq!(m.bones_matched(&glb).unwrap().0, m.bones_matched(&glb).unwrap().1);
        assert_eq!(m.add_clips_retargeted(&glb).unwrap(), 1);
        let c = m.clip("bend").unwrap();
        let (rest, start, half) = (m.pose(None, 0.0), m.pose(Some(c), 0.0), m.pose(Some(c), 0.5));
        let rot = |w: &[Mat4]| Quat::from_mat4(&w[upper]).normalize();
        let pos = |w: &[Mat4]| w[upper].w_axis.truncate();
        // At the clip's start (its rest pose) the bone rests as this model's does, where this model has it.
        assert!(rot(&start).angle_between(rot(&rest)) < 1e-3);
        assert!((pos(&start) - pos(&rest)).length() < 1e-3);
        // Halfway it has turned 45 degrees about Z on top of this model's own rest.
        let src_half = src.pose(src.clip("bend"), 0.5);
        let turned = (rot(&src_half) * Quat::from_mat4(&src.pose(None, 0.0)[upper]).normalize().inverse()).normalize();
        assert!((rot(&half)).angle_between((turned * rot(&rest)).normalize()) < 1e-3);
        // A clip named like one the model has is left out: its own come first.
        let mut own = Model::load(&glb).unwrap();
        assert_eq!(own.add_clips_retargeted(&glb).unwrap(), 0);
        assert_eq!(own.clips.len(), 1);
        // Bones it lacks don't count.
        own.nodes[upper].name = "arm".into();
        let (hit, of) = own.bones_matched(&glb).unwrap();
        assert!(hit < of, "{hit} of {of}");
    }

    /// A clip of the two-bone model: the upper bone turned to and fro, the root moved; `duration` seconds.
    fn nod(m: &Model, name: &str, duration: f32) -> Clip {
        let turn = |deg: f32| Quat::from_rotation_x(deg.to_radians()).to_array();
        let (root, upper) = (m.node("root").unwrap(), m.node("upper").unwrap());
        Clip {
            name: name.into(),
            duration,
            tracks: vec![
                // (The middle key is on the way between the others: what `tighten` would leave out.)
                Track { node: upper, path: Path::Rotation, step: false, times: vec![0.0, 0.25, 0.5], values: vec![turn(0.0), turn(20.0), turn(40.0)] },
                Track { node: root, path: Path::Translation, step: false, times: vec![0.0, 0.5], values: vec![[0.0, 0.0, 0.0, 0.0], [0.0, 0.3, 0.0, 0.0]] },
            ],
        }
    }

    /// `a` is `b` within what is stored: the same bones, keys and times, rotations within a ten-thousandth.
    fn same_clip(a: &Clip, b: &Clip) {
        assert_eq!((a.name.as_str(), a.duration, a.tracks.len()), (b.name.as_str(), b.duration, b.tracks.len()));
        for (s, t) in a.tracks.iter().zip(&b.tracks) {
            assert_eq!((s.node, s.path, s.step, &s.times, s.values.len()), (t.node, t.path, t.step, &t.times, t.values.len()));
            for (x, y) in s.values.iter().zip(&t.values) {
                assert!(x.iter().zip(y).all(|(p, q)| (p - q).abs() < 1e-4), "{x:?} is not {y:?}");
            }
        }
    }

    /// Clips written into a file of their own beside a model: read back as they were, one put in another's place, one
    /// taken away, the others untouched; tightening and compacting keep every key.
    #[test]
    fn clips_are_written_replaced_and_removed() {
        let mut m = Model::load(&fixture()).unwrap();
        let nodding = nod(&m, "nod", 0.5);
        let file = put_clip(None, &m, &nodding).unwrap();
        assert!(Model::load(&file).is_err(), "clips only: no mesh");
        assert_eq!(clip_names(&file).unwrap(), ["nod"]);
        assert_eq!(m.add_clips(&file).unwrap(), 1);
        same_clip(m.clip("nod").unwrap(), &nodding);
        assert!(m.clip("bend").is_some(), "the model's own clips stay");
        // Through a file on disk, as the game reads it.
        let dir = std::env::temp_dir().join(format!("rustpg-put-clip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m_made.glb"), &file).unwrap();
        assert_eq!(clip_names_in_file(&dir.join("m_made.glb")).unwrap(), ["nod"]);
        let _ = std::fs::remove_dir_all(&dir);
        // A second one that goes on after its last key: a still track keeps its length.
        let long = nod(&m, "wait and nod", 1.5);
        let two = put_clip(Some(&file), &m, &long).unwrap();
        assert_eq!(clip_names(&two).unwrap(), ["nod", "wait and nod"]);
        let mut both = Model::load(&fixture()).unwrap();
        both.add_clips(&two).unwrap();
        same_clip(both.clip("nod").unwrap(), &nodding);
        let mut back = both.clip("wait and nod").unwrap().clone();
        assert_eq!((back.duration, back.tracks.len()), (1.5, 3));
        assert!(long.tracks.iter().all(|t| !both.keeps_length(t)) && back.tracks.iter().filter(|t| both.keeps_length(t)).count() == 1);
        for t in [0.0, 0.3, 0.5, 1.2] {
            for (a, b) in both.pose(Some(&back), t).iter().zip(both.pose(Some(&long), t)) {
                assert!(a.abs_diff_eq(b, 1e-3), "at {t}");
            }
        }
        back.tracks.retain(|t| !both.keeps_length(t));
        same_clip(&back, &long);
        // One in the place of the other of its name; nothing of the old one's data stays.
        let other = Clip { duration: 0.25, tracks: vec![Track { node: 2, path: Path::Rotation, step: true, times: vec![0.25], values: vec![Quat::from_rotation_z(1.0).to_array()] }], ..nodding.clone() };
        let replaced = put_clip(Some(&two), &m, &other).unwrap();
        assert_eq!(clip_names(&replaced).unwrap(), ["nod", "wait and nod"]);
        assert!(replaced.len() < two.len());
        both.add_clips(&replaced).unwrap();
        same_clip(both.clip("nod").unwrap(), &other);
        // Tightened (what the editor does to a project's files) it stays as it is; compacted every key is there.
        assert!(tighten(&two).unwrap() == two);
        let mut small = Model::load(&fixture()).unwrap();
        small.add_clips(&compact(&two, false).unwrap()).unwrap();
        same_clip(small.clip("nod").unwrap(), &nodding);
        // Taken away: the file of the one left is the file it alone would have made, then one without clips.
        let one = remove_clip(&two, "wait and nod").unwrap();
        assert!(one == file);
        assert!(remove_clip(&one, "wait and nod").is_err());
        let none = remove_clip(&one, "nod").unwrap();
        assert!(clip_names(&none).unwrap().is_empty());
        assert_eq!(small.add_clips(&none).unwrap(), 0);
        assert_eq!(clip_names(&put_clip(Some(&none), &m, &nodding).unwrap()).unwrap(), ["nod"]);
    }

    /// What can't be written is said: no name, no length, a key after the end, a bone the file lacks.
    #[test]
    fn a_clip_that_cannot_be_written_is_refused() {
        let m = Model::load(&fixture()).unwrap();
        let ok = nod(&m, "nod", 0.5);
        let said = |c: Clip, file: Option<&[u8]>, m: &Model| put_clip(file, m, &c).unwrap_err().to_string();
        assert!(said(Clip { name: " ".into(), ..ok.clone() }, None, &m).contains("needs a name"));
        assert!(said(Clip { duration: 0.0, ..ok.clone() }, None, &m).contains("no length"));
        assert!(said(Clip { duration: 0.3, ..ok.clone() }, None, &m).contains("after its end"));
        let mut other = m.clone();
        other.nodes[2].name = "wing".into();
        let file = put_clip(None, &m, &ok).unwrap();
        assert!(said(ok.clone(), Some(&file), &other).contains("no bone wing"));
        other.nodes[2].name = String::new();
        assert!(said(ok, None, &other).contains("without a name"));
    }

    /// A clip file whose skeleton hangs under a parent resting another way than this model's
    /// (Meshy's API v2: the animation files' armature is turned, the rigged model's is not) moves
    /// the figure in the world as the file has it.
    #[test]
    fn clips_of_a_file_with_another_parent_frame_keep_their_world_pose() {
        let glb = fixture();
        let src = Model::load(&glb).unwrap();
        let (root, upper) = (src.node("root").unwrap(), src.node("upper").unwrap());
        let above = src.nodes[root].parent.expect("the root bone hangs under the armature");
        let clip = src.clip("bend").unwrap();
        assert!(clip.tracks.iter().any(|t| t.node == root) && clip.tracks.iter().all(|t| t.node != above), "the test needs an animated bone under a parent the clip leaves alone");
        // This model: the armature turned a quarter and moved, the root bone turned back under it,
        // so at rest everything is where the file has it.
        let mut m = Model::load(&glb).unwrap();
        m.clips.clear();
        let trs = |n: &Node| Mat4::from_scale_rotation_translation(n.s, n.r, n.t);
        m.nodes[above].r = src.nodes[above].r * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        m.nodes[above].t = src.nodes[above].t + Vec3::new(0.3, 0.0, 0.1);
        let (_, r, t) = (trs(&m.nodes[above]).inverse() * trs(&src.nodes[above]) * trs(&src.nodes[root])).to_scale_rotation_translation();
        (m.nodes[root].r, m.nodes[root].t) = (r, t);
        assert!(m.pose(None, 0.0)[upper].abs_diff_eq(src.pose(None, 0.0)[upper], 1e-4));
        assert_eq!(m.add_clips(&glb).unwrap(), 1);
        for at in [0.0, 0.25, 0.5, 0.8] {
            for bone in [root, upper] {
                let (mine, theirs) = (m.pose(m.clip("bend"), at)[bone], src.pose(src.clip("bend"), at)[bone]);
                assert!(mine.abs_diff_eq(theirs, 1e-3), "at {at}: {mine:?} is not {theirs:?}");
            }
        }
        // The same frames: the keys are the file's own.
        let mut same = Model::load(&glb).unwrap();
        same.clips.clear();
        same.add_clips(&glb).unwrap();
        assert_eq!(same.clip("bend"), src.clip("bend"));
    }

    /// A `.glb` of one textured triangle: a 2 x 2 base-colour texture and, with `glow`, a 2 x 2
    /// emissive texture (a clear texel among them) at a factor of 0.5 made 1 by
    /// `KHR_materials_emissive_strength` 2.
    fn glowing_triangle(glow: bool) -> Vec<u8> {
        let png = |px: [[u8; 4]; 4]| crate::imageio::Rgba { w: 2, h: 2, px: px.concat() }.encode().unwrap();
        let base = png([[90, 90, 90, 255]; 4]);
        let lit = png([[200, 100, 50, 255], [0, 0, 0, 255], [10, 20, 30, 0], [0, 0, 0, 255]]);
        let mut bin = Vec::new();
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            p.iter().for_each(|v| bin.extend_from_slice(&v.to_le_bytes()));
        }
        for t in [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]] {
            t.iter().for_each(|v| bin.extend_from_slice(&v.to_le_bytes()));
        }
        let (b0, b1) = (bin.len(), bin.len() + base.len());
        bin.extend_from_slice(&base);
        bin.extend_from_slice(&lit);
        let (material, used) = if glow {
            (r#""emissiveTexture":{"index":1},"emissiveFactor":[0.5,0.5,0.5],"extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":2.0}}"#, r#""extensionsUsed":["KHR_materials_emissive_strength"],"#)
        } else {
            ("\"emissiveFactor\":[0,0,0]", "")
        };
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},{used}"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}},"material":0}}]}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}},{material}}}],
            "textures":[{{"source":0}},{{"source":1}}],
            "images":[{{"bufferView":2,"mimeType":"image/png"}},{{"bufferView":3,"mimeType":"image/png"}}],
            "buffers":[{{"byteLength":{n}}}],
            "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":24}},{{"buffer":0,"byteOffset":{b0},"byteLength":{l0}}},{{"buffer":0,"byteOffset":{b1},"byteLength":{l1}}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},
                {{"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}}]}}"#,
            n = bin.len(),
            l0 = base.len(),
            l1 = lit.len()
        );
        let root: gltf::json::Root = gltf::json::deserialize::from_str(&json).unwrap();
        write_glb(&root, bin).unwrap()
    }

    /// What glows is glTF's emissive: the emissive texture times its factor and strength
    /// (opaque), in the texture's coordinates; kept by compacting; a plain-coloured model glows by
    /// its materials' factors, one texel a part as its palette; a model without any has none.
    #[test]
    fn emissive_parts_are_read_and_kept() {
        let glb = glowing_triangle(true);
        let m = Model::load(&glb).unwrap();
        let want = vec![200, 100, 50, 255, 0, 0, 0, 255, 10, 20, 30, 255, 0, 0, 0, 255];
        assert_eq!(m.emissive.as_ref().map(|e| (e.width, e.height, e.bytes.clone())), Some((2, 2, want.clone())));
        assert_eq!(m.texture.as_ref().map(|t| (t.width, t.height)), Some((2, 2)));
        let small = compact(&glb, true).unwrap();
        assert_eq!(Model::load(&small).unwrap().emissive.map(|e| e.bytes), Some(want), "compacting drops the emissive texture or its strength");
        assert!(Model::load(&glowing_triangle(false)).unwrap().emissive.is_none());
        assert!(Model::load(&fixture()).unwrap().emissive.is_none());
        // Plain colours: the second part glows in its factor, the first not at all.
        let m = Model::load(&painted_triangles_with(r#""emissiveFactor":[1.0,0.5,0.0],"#)).unwrap();
        assert_eq!(m.emissive.map(|e| e.bytes), Some(vec![0, 0, 0, 255, 255, 128, 0, 255]));
    }

    #[test]
    fn clips_come_from_other_files_and_textures_downsize() {
        let mut m = Model::load(&fixture()).unwrap();
        // The same file again: its clip replaces the one of the same name.
        assert_eq!(m.add_clips(&fixture()).unwrap(), 1);
        assert_eq!(m.clips.len(), 1);
        let im = Image::gen_image_color(512, 300, gfx::color::Color::from_rgba(255, 0, 0, 255));
        let d = downsize(&im, 256);
        assert_eq!((d.width, d.height), (256, 150));
        assert_eq!(&d.bytes[..4], &[255, 0, 0, 255]);
        assert!(Model::load(b"not a model").is_err());
    }
}

#[cfg(test)]
mod stand_tests {
    use super::*;

    #[test]
    fn a_prop_model_is_stood_on_the_ground_in_its_middle() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example_project/models/well_3d.glb");
        let glb = std::fs::read(path).unwrap();
        // Moved off first, as a model from elsewhere comes.
        let (lo0, hi0) = Model::load(&glb).unwrap().bounds();
        let (fixed, size) = stand_on_ground(&glb).unwrap();
        let (lo, hi) = Model::load(&fixed).unwrap().bounds();
        assert!(lo.y.abs() < 1e-4, "{lo}");
        assert!((lo.x + hi.x).abs() < 1e-3 && (lo.z + hi.z).abs() < 1e-3, "{lo} {hi}");
        assert!(((hi - lo) - (hi0 - lo0)).length() < 1e-3 && (size - (hi0 - lo0)).length() < 1e-3);
        // Again: nothing moves.
        let (twice, _) = stand_on_ground(&fixed).unwrap();
        let (lo2, _) = Model::load(&twice).unwrap().bounds();
        assert!((lo2 - lo).length() < 1e-4);
    }
}

#[cfg(test)]
mod mend_tests {
    use super::*;

    #[test]
    fn the_space_between_uv_islands_is_filled_with_their_colours() {
        // An 8 x 8 texture: a red island in the top left half, black around it.
        let mut im = Image::gen_image_color(8, 8, gfx::color::BLACK);
        let island = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5]];
        for y in 0..8 {
            for x in 0..8 {
                if x + y <= 5 {
                    im.bytes[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4].copy_from_slice(&[200, 30, 30, 255]);
                }
            }
        }
        let (px, wrong) = fill_padding(&im, &[island]).expect("the black around the island is found");
        assert!(wrong > 0);
        // The island stays; the rest takes its red, opaque.
        assert_eq!(&px[0..4], &[200, 30, 30, 255]);
        assert_eq!(&px[(7 * 8 + 7) * 4..(7 * 8 + 7) * 4 + 4], &[200, 30, 30, 255]);
        // Filled already: nothing to do.
        assert!(fill_padding(&Image { bytes: px, width: 8, height: 8 }, &[island]).is_none());
    }

    #[test]
    fn normals_without_a_length_take_the_faces_normal() {
        // The example's cow (mended once by hand): nothing to mend.
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../example_project/models/cow.glb");
        let glb = std::fs::read(path).unwrap();
        let (same, said) = mend(&glb).unwrap();
        assert!(said.is_empty(), "{said:?}");
        assert_eq!(same, glb);
        // Five of its normals zeroed: mended, and nothing else said.
        let g = gltf::Gltf::from_slice(&glb).unwrap();
        let acc = g.document.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()).find_map(|p| p.get(&gltf::Semantic::Normals)).unwrap();
        let view = acc.view().unwrap();
        let (start, stride) = (view.offset() + acc.offset(), view.stride().unwrap_or(12));
        let mut bin = g.blob.clone().unwrap();
        for k in 0..5 {
            bin[start + k * stride..start + k * stride + 12].fill(0);
        }
        let broken = write_glb(&g.document.clone().into_json(), bin).unwrap();
        let (mended, said) = mend(&broken).unwrap();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("5 vertices"), "{said:?}");
        let g = gltf::Gltf::from_slice(&mended).unwrap();
        let blob = g.blob.clone().unwrap();
        let p = g.document.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()).find(|p| p.get(&gltf::Semantic::Normals).is_some()).unwrap();
        let normals: Vec<[f32; 3]> = p.reader(|_| Some(blob.as_slice())).read_normals().unwrap().take(5).collect();
        assert!(normals.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 1e-3), "{normals:?}");
        assert!(mend(&mended).unwrap().1.is_empty(), "mended once is enough");
    }

    /// The cow and the ogre before their mending by hand (`RUSTPG_MEND_DIR` holds `oldcow.glb`,
    /// `oldogre.glb`): what the import finds and mends now.
    #[test]
    #[ignore]
    fn the_old_cow_and_ogre() {
        let Ok(dir) = std::env::var("RUSTPG_MEND_DIR") else { return };
        for f in ["oldcow.glb", "oldogre.glb"] {
            let glb = std::fs::read(format!("{dir}/{f}")).unwrap();
            let (out, said) = mend(&glb).unwrap();
            println!("{f}: {said:?}");
            std::fs::write(format!("{dir}/mended_{f}"), &out).unwrap();
            assert!(mend(&out).unwrap().1.is_empty());
        }
    }
}
