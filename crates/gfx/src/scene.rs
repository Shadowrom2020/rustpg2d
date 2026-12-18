//! The 3D scene's pass (the engine's `render/scene3d.rs`): meshes kept on the card
//! ([`SceneMesh`]), each drawn many times in one call ([`Instance`]), into a picture of its own with
//! a depth buffer, after a depth-only pass from the sun into a shadow map that the picture's
//! shaders read through a comparison sampler. Edges are smoothed by 4x MSAA or by drawing at twice
//! the size each way ([`Smoothing`]). What is drawn flat while the scene is collected (effects,
//! arrows, a figure lying in a bed) can be kept instead of drawn ([`begin_capture`]) and drawn in
//! the scene. Lit windows' panes are drawn after the scene into a picture of marks of their own
//! ([`Kind::Pane`]), tested against the scene's depth. Skinned meshes ([`SceneMesh::new_skinned`],
//! figures) are deformed in the vertex shader by bones the frame gives ([`SceneFrame::bones`]):
//! a storage buffer, three `vec4`s (a 3 x 4 matrix's rows) a bone (one buffer holds every figure's
//! bones in one binding, so figures of one model are still drawn as instances). A pass
//! keeps pictures of a few sizes ([`Scene::draw`]): figures drawn into the interface have theirs.
//! A draw's texture brings its emissive texture along ([`Texture2D::set_emissive`]): the main
//! pass binds both (group 1), black for a texture without one, so the shader adds nothing there.
//! What glows on the ground (the lamps' streaks on water, [`Kind::Glow`]) is drawn after the scene
//! into a picture of its own ([`ScenePictures::glow`]), which the caller adds after its light map.
//! What the pointer marks is drawn again after the scene as a silhouette into a mask
//! ([`Kind::Outline`], [`ScenePictures::outline`]), round which the caller draws its outline.
//!
//! The shader is the caller's (WGSL), one module with these entry points and bindings:
//!
//! ```wgsl
//! @group(0) @binding(0) var<uniform> g: Globals;          // the caller's struct, at most 2048 bytes
//! @group(0) @binding(1) var<storage, read> Bones: array<vec4<f32>>;  // the frame's bones, three a bone
//! @group(1) @binding(0) var Texture: texture_2d<f32>;     // the draw's texture (white without one)
//! @group(1) @binding(1) var TextureSampler: sampler;
//! @group(1) @binding(2) var Emissive: texture_2d<f32>;    // the main pass only: what of it glows
//! @group(1) @binding(3) var EmissiveSampler: sampler;      // (`Texture2D::set_emissive`; black without)
//! @group(2) @binding(0) var ShadowMap: texture_depth_2d;  // the main pass only
//! @group(2) @binding(1) var ShadowSampler: sampler_comparison;  // less-or-equal: 1 = lit
//! @group(3) @binding(2k) var ExtraK: texture_2d<f32>;      // the main pass and the side pictures
//! @group(3) @binding(2k + 1) var ExtraKSampler: sampler;   // (k = 0..EXTRAS): the frame's `extras`
//! // vertex: @location(0) position, (1) uv, (2) colour, (3) normal (the batch's `Vertex`);
//! // instance: @location(4..=7) the matrix's columns, (8) tint, (9) extra, (10) skin (`Instance`)
//! // a skinned mesh's vertex also: @location(11) joints (vec4<u32>), (12) weights
//! // the main pass: vs_main + fs_solid / fs_ground / fs_terrain / fs_cut / fs_faded, vs_card +
//! // fs_card, vs_loose + fs_loose, skinned meshes vs_skin with the solid kinds' fragments; the
//! // marks: vs_pane + fs_pane; the glow: vs_main + fs_glow; the outline's mask: vs_main / vs_skin +
//! // fs_outline, vs_card + fs_outline_card; the shadow pass: vs_shadow / vs_shadow_card /
//! // vs_shadow_skin + fs_shadow
//! ```

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::batch::Vertex;
use crate::gpu::{Gpu, COLOR_FORMAT, DEPTH_FORMAT};
use crate::material::Material;
use crate::texture::{FilterMode, RenderTarget, Texture2D};
use crate::{get_context, Error};

/// A mesh on the graphics card: its vertices and 32-bit indices.
pub struct SceneMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    /// Its vertices are [`SkinnedVertex`]es (drawn through `vs_skin`).
    skinned: bool,
}

/// A vertex of a skinned mesh: the batch's [`Vertex`] and the four bones that move it with their
/// weights (bones counted from the instance's first, [`Instance::skin`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkinnedVertex {
    pub position: glam::Vec3,
    pub uv: glam::Vec2,
    pub color: [u8; 4],
    pub normal: glam::Vec4,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

impl SceneMesh {
    fn upload(label: &str, vertices: &[u8], indices: &[u32], skinned: bool) -> SceneMesh {
        let gpu = &get_context().gpu;
        let buffer = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let b = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (bytes.len() as u64).max(4).next_multiple_of(4), usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            gpu.queue.write_buffer(&b, 0, bytes);
            b
        };
        SceneMesh { vertices: buffer(label, vertices, wgpu::BufferUsages::VERTEX), indices: buffer("scene indices", bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX), count: indices.len() as u32, skinned }
    }

    /// Uploaded once.
    pub fn new(vertices: &[Vertex], indices: &[u32]) -> SceneMesh {
        Self::upload("scene vertices", bytemuck::cast_slice(vertices), indices, false)
    }

    /// A skinned mesh, uploaded once.
    pub fn new_skinned(vertices: &[SkinnedVertex], indices: &[u32]) -> SceneMesh {
        Self::upload("scene skinned vertices", bytemuck::cast_slice(vertices), indices, true)
    }

    /// Made again each frame (what was captured flat): the buffers are kept while they are big
    /// enough, grown to the next power of two when not.
    pub fn set(&mut self, vertices: &[Vertex], indices: &[u32]) {
        let gpu = &get_context().gpu;
        let (vb, ib): (&[u8], &[u8]) = (bytemuck::cast_slice(vertices), bytemuck::cast_slice(indices));
        let grow = |b: &mut wgpu::Buffer, bytes: &[u8], label, usage: wgpu::BufferUsages| {
            if b.size() < bytes.len() as u64 {
                let size = (bytes.len() as u64).next_power_of_two().max(4096);
                *b = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            }
            if !bytes.is_empty() {
                gpu.queue.write_buffer(b, 0, &bytes[..bytes.len() / 4 * 4]);
            }
        };
        grow(&mut self.vertices, vb, "scene loose vertices", wgpu::BufferUsages::VERTEX);
        grow(&mut self.indices, ib, "scene loose indices", wgpu::BufferUsages::INDEX);
        self.count = indices.len() as u32;
    }

    /// Bytes it takes on the card.
    pub fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }
}

/// How geometry kept by [`begin_capture`] was meant to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Plain drawing: the texture's colours times the vertex colour, alpha not premultiplied.
    Straight,
    /// Texture and vertex colour premultiplied by their alpha (the pose pages).
    Premultiplied,
    /// The vertex colour where the texture isn't clear (the hit flash's silhouette).
    Silhouette,
}

/// Triangles kept while a scene collected them: their corners in the screen's pixels (z 0),
/// their texture, how they were meant to be drawn and the tag set when they came
/// ([`capture_tag`]: what they belong to).
pub struct Captured {
    pub texture: Option<Texture2D>,
    pub look: Look,
    pub tag: u32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// A capture going on (the batch keeps it).
pub(crate) struct Capture {
    pub target: Option<RenderTarget>,
    pub tag: u32,
    pub materials: Vec<(u64, Look)>,
    pub out: Vec<Captured>,
}

/// From now on, triangles drawn into the picture drawn into now are kept instead of drawn
/// ([`end_capture`] gives them): those drawn plainly (no depth test), and those drawn with one
/// of `materials` (how each was meant to look). Anything else is drawn as always.
pub fn begin_capture(materials: &[(&Material, Look)]) {
    let gl = &mut get_context().gl;
    let target = gl.get_active_target();
    gl.capture = Some(Capture { target, tag: 0, materials: materials.iter().map(|(m, l)| (m.id(), *l)).collect(), out: Vec::new() });
}

/// What is drawn from now on belongs to `tag`.
pub fn capture_tag(tag: u32) {
    if let Some(c) = get_context().gl.capture.as_mut() {
        c.tag = tag;
    }
}

/// Is drawing being kept ([`begin_capture`])?
pub fn capturing() -> bool {
    crate::ready() && get_context().gl.capture.is_some()
}

/// Ends a capture: what was kept, in the order it was drawn.
pub fn end_capture() -> Vec<Captured> {
    get_context().gl.capture.take().map(|c| c.out).unwrap_or_default()
}

/// Is the device a software renderer (llvmpipe, lavapipe, SwiftShader; "Microsoft Basic Render" is
/// Windows' own, which a Vulkan layer over Direct3D may still name)?
pub fn software_adapter() -> bool {
    let info = get_context().gpu.device.adapter_info();
    let name = info.name.to_lowercase();
    info.device_type == wgpu::DeviceType::Cpu || ["llvmpipe", "lavapipe", "swiftshader", "software", "microsoft basic render"].iter().any(|s| name.contains(s))
}

/// One copy of a mesh: its matrix (columns), a tint, four numbers of the shader's own and four
/// more for a skinned mesh (`skin.x`: its first bone in the frame's bones).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
    pub extra: [f32; 4],
    pub skin: [f32; 4],
}

/// How a draw reaches the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Opaque (`fs_solid`): no blending, depth written.
    Solid,
    /// A shade over what is drawn (`fs_ground`, premultiplied): depth tested, not written.
    Ground,
    /// An upright picture (`fs_card`, premultiplied): depth tested (less or equal: of two at
    /// the same depth the later wins) and written.
    Card,
    /// Triangles captured flat (`vs_loose` + `fs_loose`, premultiplied), as a card.
    Loose,
    /// The depth of something see-through (`fs_cut`): no colour, depth written. Drawn before its
    /// [`Kind::Faded`] draw, so that only its nearest surface is blended once; it may cast a
    /// shadow (`vs_shadow`).
    FadedDepth,
    /// Something see-through (`fs_faded`, premultiplied) over what is drawn: depth tested
    /// against its own [`Kind::FadedDepth`], not written.
    Faded,
    /// A lit window's pane (`vs_pane` + `fs_pane`), drawn after the scene into the marks: where
    /// nothing stands in front of it, its strength in the alpha.
    Pane,
    /// The ground (`fs_terrain`, premultiplied): not blended (what it gives is the picture
    /// there), depth written.
    Terrain,
    /// What glows on the ground (`vs_main` + `fs_glow`), drawn after the scene into the glow
    /// picture ([`ScenePictures::glow`]), added up: where nothing stands in front of it.
    Glow,
    /// A mesh's silhouette into the outline's mask (`vs_main` / `vs_skin` + `fs_outline`), drawn
    /// after the scene ([`ScenePictures::outline`]): whole, whatever stands in front of it (not
    /// depth tested), each channel kept at its largest (the instance's tint says which channels it
    /// marks). The caller draws the line round the mask's shapes.
    Outline,
    /// An upright picture's opaque shape into the outline's mask (`vs_card` + `fs_outline_card`),
    /// as [`Kind::Outline`].
    OutlineCard,
}

impl Kind {
    /// Drawn into the outline's mask ([`Kind::Outline`], [`Kind::OutlineCard`]).
    pub fn outlines(self) -> bool {
        matches!(self, Kind::Outline | Kind::OutlineCard)
    }
}

/// How many textures a frame binds for its draws ([`SceneFrame::extras`], group 3): the ground's
/// (its materials' atlas and table, the noise, what lies on it) and the water's (its field, the
/// mirrored picture, the ripples, the foam): all eight are used, by every map alike (no map has more
/// to bind). The device samples 16 textures in a fragment shader: the draw's texture and its emissive
/// one, the shadow map and these; raising it is a matter of a new texture to bind, not of a map.
pub const EXTRAS: usize = 8;

/// How edges are smoothed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Smoothing {
    None,
    /// Four samples a pixel, resolved.
    Msaa4,
    /// Drawn at twice the width and height: the picture is shown at half its size, filtered.
    Super2,
}

impl Smoothing {
    /// Samples a pixel of the picture drawn into.
    pub fn samples(self) -> u32 {
        if self == Smoothing::Msaa4 { 4 } else { 1 }
    }

    /// How many times larger than the screen the picture is drawn each way.
    pub fn factor(self) -> u32 {
        if self == Smoothing::Super2 { 2 } else { 1 }
    }
}

/// One draw: `instances` of the frame's list with `mesh` and `texture` (`part`: only those of
/// its indices; all without).
pub struct SceneDraw<'a> {
    pub mesh: &'a SceneMesh,
    pub texture: Option<&'a Texture2D>,
    pub instances: Range<u32>,
    pub kind: Kind,
    /// Drawn into the shadow map too.
    pub casts: bool,
    pub part: Option<Range<u32>>,
}

/// What a frame draws: a picture of `width` x `height` screen pixels (times the smoothing's
/// factor), the shadow map's side (0: none) and whether it is drawn again (`shadow_redraw`: else
/// the last frame's map is used, when there is one of that size), the shader's globals, every instance, the bones of
/// its skinned meshes (three rows a bone: a 3 x 4 matrix), the draws in order (solids
/// first, the ground, the cards and what was captured from back to front, then what is
/// see-through; the panes go to the marks, in their order).
pub struct SceneFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub smoothing: Smoothing,
    pub shadow_size: u32,
    /// The shadow map is drawn again (false: nothing that casts, nor the sun, changed since the
    /// last frame that drew it; a map made new is drawn all the same).
    pub shadow_redraw: bool,
    /// The views the shadow map is drawn in: each a part of it with globals of its own (a light's
    /// camera as theirs); none: the whole map with [`SceneFrame::globals`] (the sun's).
    pub shadow_views: &'a [ShadowView<'a>],
    pub globals: &'a [u8],
    pub instances: &'a [Instance],
    pub bones: &'a [[f32; 4]],
    pub draws: &'a [SceneDraw<'a>],
    /// Up to [`EXTRAS`] textures the draws read (group 3; white for those left out).
    pub extras: &'a [&'a Texture2D],
}

/// A part of the shadow map drawn from a light of its own ([`SceneFrame::shadow_views`]): the
/// globals the shadow pass reads there (the frame's, with that light's camera) and where in the map
/// it lies (texels: x, y, width, height).
pub struct ShadowView<'a> {
    pub globals: &'a [u8],
    pub viewport: [f32; 4],
}

/// What a frame gives: its picture (premultiplied, clear where nothing was drawn) and, when it
/// drew panes, their marks (the screen's size times the smoothing's factor too; a pane's
/// strength in the alpha where it shows).
pub struct ScenePictures {
    pub picture: Texture2D,
    pub marks: Option<Texture2D>,
    /// When it drew something that glows ([`Kind::Glow`]): its picture (the screen's size times the
    /// smoothing's factor; colours to add, premultiplied).
    pub glow: Option<Texture2D>,
    /// When it drew outlined things ([`Kind::Outline`]): their mask (the screen's size times the
    /// smoothing's factor; in each channel where something marked in it is).
    pub outline: Option<Texture2D>,
    /// The shadow map was drawn this frame (not the last one's kept).
    pub shadow_drawn: bool,
}

struct Targets {
    key: (u32, u32, Smoothing),
    /// What is shown: the resolved or supersampled picture.
    picture: Texture2D,
    /// The multisampled colour (MSAA only).
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// The panes' marks, made when a frame first draws one (and its multisampled colour).
    marks: Option<(Texture2D, Option<wgpu::TextureView>)>,
    /// What glows, made when a frame first draws it (and its multisampled colour).
    glow: Option<(Texture2D, Option<wgpu::TextureView>)>,
    /// The outline's mask, made when a frame first draws one (and its multisampled colour).
    outline: Option<(Texture2D, Option<wgpu::TextureView>)>,
}

struct Shadow {
    size: u32,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    /// Something was drawn into it (a map made new holds nothing yet).
    drawn: bool,
}

/// How many pictures of other sizes a pass keeps beside the one it drew last (figures drawn into
/// the interface each have a size of their own).
const KEEP_TARGETS: usize = 6;

/// The pass with its targets and buffers (kept between frames); its shader and pipelines are
/// shared by every pass made from the same shader ([`Shader`]).
pub struct Scene {
    shader: Arc<Shader>,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    /// The bones' storage buffer (grown to the next power of two of bytes when a frame's don't fit).
    bones: wgpu::Buffer,
    instances: Option<wgpu::Buffer>,
    targets: Option<Targets>,
    /// Pictures of other sizes drawn before (the oldest first).
    kept: Vec<Targets>,
    shadow: Option<Shadow>,
    /// A 1 x 1 shadow map that says "lit", bound when there is none.
    no_shadow: Shadow,
    /// The globals of the shadow map's views ([`ShadowView`]), each with its bind group (made
    /// again when the bones' buffer is).
    views: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    comparison: wgpu::Sampler,
    /// One black texel: the emissive texture of a texture without one (adds nothing).
    no_glow: Texture2D,
}

const GLOBALS: u64 = 2048;

impl Scene {
    pub fn new(wgsl: &str) -> Result<Scene, Error> {
        let shader = shader(wgsl)?;
        let gpu = &get_context().gpu;
        let globals = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("scene globals"), size: GLOBALS, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bones = Self::bones_buffer(gpu, 4096);
        let globals_bind = Self::globals_bind(gpu, &shader.globals_layout, &globals, &bones);
        // (Bilinear: four depth comparisons blended, a soft edge a texel wide.)
        let comparison = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene shadow"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let no_shadow = Self::shadow_map(gpu, &shader.shadow_layout, &comparison, 1);
        // (Cleared to the far end once: everything is lit.)
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene no shadow") });
        drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene no shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &no_shadow.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
            ..Default::default()
        }));
        gpu.queue.submit([enc.finish()]);
        let no_glow = Texture2D::create(gpu, 1, 1, false, FilterMode::Nearest);
        no_glow.write(gpu, 0, 0, 1, 1, &[0, 0, 0, 255]);
        Ok(Scene { shader, globals, globals_bind, bones, instances: None, targets: None, kept: Vec::new(), shadow: None, no_shadow, views: Vec::new(), comparison, no_glow })
    }

    /// A bones' storage buffer of `size` bytes.
    fn bones_buffer(gpu: &Gpu, size: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("scene bones"), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    fn globals_bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, globals: &wgpu::Buffer, bones: &wgpu::Buffer) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene globals"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() }],
        })
    }

    /// Sends a frame's bones (the buffer grown to the next power of two of bytes when they don't fit).
    fn send_bones(&mut self, gpu: &Gpu, rows: &[[f32; 4]]) {
        let bytes: &[u8] = bytemuck::cast_slice(rows);
        if bytes.is_empty() {
            return;
        }
        if bytes.len() as u64 > self.bones.size() {
            self.bones = Self::bones_buffer(gpu, (bytes.len() as u64).next_power_of_two());
            self.globals_bind = Self::globals_bind(gpu, &self.shader.globals_layout, &self.globals, &self.bones);
            // (The views' bind groups hold the old buffer.)
            self.views.clear();
        }
        gpu.queue.write_buffer(&self.bones, 0, bytes);
    }

    fn shadow_map(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, size: u32) -> Shadow {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene shadow map"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene shadow map"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }],
        });
        Shadow { size, view, bind, drawn: false }
    }

    fn targets(&mut self, gpu: &Gpu, w: u32, h: u32, smoothing: Smoothing) {
        let key = (w, h, smoothing);
        if self.targets.as_ref().is_some_and(|t| t.key == key) {
            return;
        }
        // (The pictures of the size drawn before are kept; those of this size come back.)
        if let Some(old) = self.targets.take() {
            self.kept.push(old);
            if self.kept.len() > KEEP_TARGETS {
                self.kept.remove(0);
            }
        }
        if let Some(i) = self.kept.iter().position(|t| t.key == key) {
            self.targets = Some(self.kept.remove(i));
            return;
        }
        let k = smoothing.factor();
        let (tw, th) = (w * k, h * k);
        let samples = smoothing.samples();
        let picture = Texture2D::create(gpu, tw, th, true, FilterMode::Linear);
        let texture = |label, format, samples| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let msaa = (samples > 1).then(|| texture("scene msaa", COLOR_FORMAT, samples));
        let depth = texture("scene depth", DEPTH_FORMAT, samples);
        self.targets = Some(Targets { key, picture, msaa, depth, marks: None, glow: None, outline: None });
    }

    /// A picture of the size of the targets made last, and its multisampled colour when they are.
    fn side_picture(gpu: &Gpu, key: (u32, u32, Smoothing)) -> (Texture2D, Option<wgpu::TextureView>) {
        let (w, h, s) = key;
        let (tw, th) = (w * s.factor(), h * s.factor());
        let picture = Texture2D::create(gpu, tw, th, true, FilterMode::Linear);
        let msaa = (s.samples() > 1).then(|| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor { label: Some("scene side msaa"), size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: s.samples(), dimension: wgpu::TextureDimension::D2, format: COLOR_FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] })
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        (picture, msaa)
    }

    /// The panes' marks, the glow and the outline's mask of the targets made last (those asked for).
    fn side_pictures(&mut self, gpu: &Gpu, marks: bool, glow: bool, outline: bool) {
        let Some(t) = self.targets.as_mut() else { return };
        if marks && t.marks.is_none() {
            t.marks = Some(Self::side_picture(gpu, t.key));
        }
        if glow && t.glow.is_none() {
            t.glow = Some(Self::side_picture(gpu, t.key));
        }
        if outline && t.outline.is_none() {
            t.outline = Some(Self::side_picture(gpu, t.key));
        }
    }

    /// The bind group of a frame's extras (white for those left out).
    fn extras(&self, gpu: &Gpu, extras: &[&Texture2D], white: &Texture2D) -> wgpu::BindGroup {
        let pick = |k: usize| extras.get(k).copied().unwrap_or(white);
        let samplers: Vec<&wgpu::Sampler> = (0..EXTRAS).map(|k| if pick(k).filter() == FilterMode::Nearest { &gpu.nearest } else { &gpu.linear }).collect();
        let entries: Vec<wgpu::BindGroupEntry> = (0..EXTRAS)
            .flat_map(|k| [wgpu::BindGroupEntry { binding: 2 * k as u32, resource: wgpu::BindingResource::TextureView(pick(k).view()) }, wgpu::BindGroupEntry { binding: 2 * k as u32 + 1, resource: wgpu::BindingResource::Sampler(samplers[k]) }])
            .collect();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene extras"), layout: &self.shader.extras_layout, entries: &entries })
    }

    /// Bytes the pass's own pictures take on the card (colour, depth, marks of every size kept,
    /// the shadow map, the bones).
    pub fn bytes(&self) -> u64 {
        let t: u64 = self
            .targets
            .iter()
            .chain(&self.kept)
            .map(|t| {
                let (w, h, s) = t.key;
                let px = (w * s.factor()) as u64 * (h * s.factor()) as u64;
                let side = px * 4 + if s.samples() > 1 { px * 4 * s.samples() as u64 } else { 0 };
                let marks = if t.marks.is_some() { side } else { 0 } + if t.glow.is_some() { side } else { 0 } + if t.outline.is_some() { side } else { 0 };
                px * 4 + if s.samples() > 1 { px * 4 * s.samples() as u64 } else { 0 } + px * 4 * s.samples() as u64 + marks
            })
            .sum();
        t + self.shadow.as_ref().map_or(0, |s| s.size as u64 * s.size as u64 * 4) + self.bones.size()
    }

    /// Draws `frame` and gives its pictures (and whether the shadow map was drawn). Everything drawn
    /// before through the draw list is sent to the card first.
    pub fn draw(&mut self, frame: &SceneFrame) -> ScenePictures {
        crate::flush();
        let ctx = get_context();
        let gpu = &ctx.gpu;
        self.targets(gpu, frame.width.max(1), frame.height.max(1), frame.smoothing);
        if frame.shadow_size > 0 && self.shadow.as_ref().is_none_or(|s| s.size != frame.shadow_size) {
            self.shadow = Some(Self::shadow_map(gpu, &self.shader.shadow_layout, &self.comparison, frame.shadow_size));
        }
        let mut block = [0u8; GLOBALS as usize];
        let n = frame.globals.len().min(GLOBALS as usize);
        block[..n].copy_from_slice(&frame.globals[..n]);
        gpu.queue.write_buffer(&self.globals, 0, &block);
        let bytes: &[u8] = bytemuck::cast_slice(frame.instances);
        if !bytes.is_empty() {
            if self.instances.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) {
                self.instances = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("scene instances"), size: (bytes.len() as u64).next_power_of_two().max(4096), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
            }
            gpu.queue.write_buffer(self.instances.as_ref().unwrap(), 0, bytes);
        }
        self.send_bones(gpu, frame.bones);
        let samples = frame.smoothing.samples();
        let panes = frame.draws.iter().any(|d| d.kind == Kind::Pane);
        let glows = frame.draws.iter().any(|d| d.kind == Kind::Glow);
        let outlines = frame.draws.iter().any(|d| d.kind.outlines());
        self.side_pictures(gpu, panes, glows, outlines);
        let shadow_pipes: Vec<Option<wgpu::RenderPipeline>> = frame.draws.iter().map(|d| (d.casts && frame.shadow_size > 0 && matches!(d.kind, Kind::Solid | Kind::Card | Kind::FadedDepth)).then(|| self.shader.pipeline(Key { kind: d.kind, shadow: true, samples: 1, skinned: d.mesh.skinned }))).collect();
        let pipes: Vec<wgpu::RenderPipeline> = frame.draws.iter().map(|d| self.shader.pipeline(Key { kind: d.kind, shadow: false, samples, skinned: d.mesh.skinned })).collect();
        let white = ctx.gl.white_texture.clone();
        let extras = self.extras(gpu, frame.extras, &white);
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene") });
        let Some(instances) = self.instances.as_ref().filter(|_| !bytes.is_empty()) else {
            // Nothing to draw: the picture cleared.
            let t = self.targets.as_ref().unwrap();
            drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: t.picture.view(), depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            }));
            gpu.queue.submit([enc.finish()]);
            return ScenePictures { picture: t.picture.clone(), marks: None, glow: None, outline: None, shadow_drawn: false };
        };
        // (The shadow pass binds the texture alone, the main pass and the marks with its emissive one.)
        let no_glow = &self.no_glow;
        let draw_all = |pass: &mut wgpu::RenderPass, shadow: bool, pick: &dyn Fn(usize) -> Option<wgpu::RenderPipeline>| {
            pass.set_vertex_buffer(1, instances.slice(..));
            for (k, d) in frame.draws.iter().enumerate() {
                let Some(p) = pick(k) else { continue };
                if d.instances.is_empty() || d.mesh.count == 0 {
                    continue;
                }
                let part = d.part.clone().unwrap_or(0..d.mesh.count);
                if part.is_empty() {
                    continue;
                }
                pass.set_pipeline(&p);
                if !shadow {
                    pass.set_bind_group(3, &extras, &[]);
                }
                let texture = d.texture.unwrap_or(&white);
                pass.set_bind_group(1, if shadow { texture.bind_group(gpu) } else { texture.scene_bind_group(gpu, no_glow) }, &[]);
                pass.set_vertex_buffer(0, d.mesh.vertices.slice(..));
                pass.set_index_buffer(d.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(part, 0, d.instances.clone());
            }
        };
        let shadow_drawn = frame.shadow_size > 0 && self.shadow.as_ref().is_some_and(|s| frame.shadow_redraw || !s.drawn);
        // The views' globals, each in a buffer of its own.
        if shadow_drawn {
            for (k, view) in frame.shadow_views.iter().enumerate() {
                if self.views.len() <= k {
                    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("scene shadow view"), size: GLOBALS, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                    let bind = Self::globals_bind(gpu, &self.shader.globals_layout, &buffer, &self.bones);
                    self.views.push((buffer, bind));
                }
                let mut block = [0u8; GLOBALS as usize];
                let n = view.globals.len().min(GLOBALS as usize);
                block[..n].copy_from_slice(&view.globals[..n]);
                gpu.queue.write_buffer(&self.views[k].0, 0, &block);
            }
        }
        if let (Some(shadow), true) = (&mut self.shadow, shadow_drawn) {
            shadow.drawn = true;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &shadow.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            if frame.shadow_views.is_empty() {
                pass.set_bind_group(0, &self.globals_bind, &[]);
                draw_all(&mut pass, true, &|k| shadow_pipes[k].clone());
            } else {
                let size = shadow.size as f32;
                for (view, (_, bind)) in frame.shadow_views.iter().zip(&self.views) {
                    let [x, y, w, h] = view.viewport;
                    let (x, y) = (x.clamp(0.0, size - 1.0), y.clamp(0.0, size - 1.0));
                    pass.set_viewport(x, y, w.clamp(1.0, size - x), h.clamp(1.0, size - y), 0.0, 1.0);
                    pass.set_bind_group(0, bind, &[]);
                    draw_all(&mut pass, true, &|k| shadow_pipes[k].clone());
                }
            }
        }
        {
            let t = self.targets.as_ref().unwrap();
            let (view, resolve) = match &t.msaa {
                Some(m) => (m, Some(t.picture.view())),
                None => (t.picture.view(), None),
            };
            // (The depth is kept for the side pictures when there are any.)
            let keep = if panes || glows || outlines { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: resolve, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: keep }), stencil_ops: None }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            let shadow = self.shadow.as_ref().filter(|_| frame.shadow_size > 0).unwrap_or(&self.no_shadow);
            pass.set_bind_group(2, &shadow.bind, &[]);
            draw_all(&mut pass, false, &|k| (!matches!(frame.draws[k].kind, Kind::Pane | Kind::Glow) && !frame.draws[k].kind.outlines()).then(|| pipes[k].clone()));
        }
        let t = self.targets.as_ref().unwrap();
        // The side pictures after the scene, tested against its depth: the panes' marks, the glow
        // (the outline's mask isn't: its pipelines pass every depth).
        let mut side = |what: &dyn Fn(Kind) -> bool, picture: &Option<(Texture2D, Option<wgpu::TextureView>)>, label: &str| -> Option<Texture2D> {
            let (picture, msaa) = picture.as_ref()?;
            let (view, resolve) = match msaa {
                Some(m) => (m, Some(picture.view())),
                None => (picture.view(), None),
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: resolve, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(2, &self.no_shadow.bind, &[]);
            draw_all(&mut pass, false, &|k| what(frame.draws[k].kind).then(|| pipes[k].clone()));
            Some(picture.clone())
        };
        let marks = if panes { side(&|k| k == Kind::Pane, &t.marks, "scene marks") } else { None };
        let glow = if glows { side(&|k| k == Kind::Glow, &t.glow, "scene glow") } else { None };
        let outline = if outlines { side(&Kind::outlines, &t.outline, "scene outline") } else { None };
        gpu.queue.submit([enc.finish()]);
        ScenePictures { picture: t.picture.clone(), marks, glow, outline, shadow_drawn }
    }
}

/// A pipeline of the pass: its kind in the main pass with `samples`, or in the shadow pass;
/// `skinned`: for a skinned mesh (only the solid kinds: [`Kind::Solid`], [`Kind::FadedDepth`],
/// [`Kind::Faded`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub kind: Kind,
    pub shadow: bool,
    pub samples: u32,
    pub skinned: bool,
}

impl Key {
    /// Every pipeline a frame of the pass may ask for with `samples` (the smoothing's), those of
    /// a frame's usual draws first: what [`prepare`] makes. (The shadow pass and the figures'
    /// pictures draw with one sample.)
    pub fn all(samples: u32) -> Vec<Key> {
        let main = |kind, skinned| Key { kind, shadow: false, samples, skinned };
        let shadow = |kind, skinned| Key { kind, shadow: true, samples: 1, skinned };
        vec![
            main(Kind::Terrain, false),
            main(Kind::Solid, false),
            main(Kind::Solid, true),
            main(Kind::Card, false),
            main(Kind::FadedDepth, false),
            main(Kind::Faded, false),
            main(Kind::Ground, false),
            main(Kind::Loose, false),
            shadow(Kind::Solid, false),
            shadow(Kind::Solid, true),
            shadow(Kind::Card, false),
            shadow(Kind::FadedDepth, false),
            shadow(Kind::FadedDepth, true),
            main(Kind::FadedDepth, true),
            main(Kind::Faded, true),
            main(Kind::Pane, false),
            main(Kind::Glow, false),
            main(Kind::Outline, false),
            main(Kind::Outline, true),
            main(Kind::OutlineCard, false),
        ]
    }
}


/// What every pass made from one shader on one device shares: the module, its layouts and its
/// pipelines. A pipeline is made when a frame first asks for it, or before ([`prepare`]): on
/// threads beside the loading (a wgpu device may be used from any thread; the driver compiles the
/// pipeline there, which with a cold shader cache took a third of a second for the ground's).
/// A pipeline asked for while a thread makes it is waited for, not made twice.
pub(crate) struct Shader {
    device: Arc<wgpu::Device>,
    module: wgpu::ShaderModule,
    shadow_layout: wgpu::BindGroupLayout,
    globals_layout: wgpu::BindGroupLayout,
    extras_layout: wgpu::BindGroupLayout,
    /// The main pass's layout (with the extras: group 3).
    main_layout: wgpu::PipelineLayout,
    shadow_pipeline_layout: wgpu::PipelineLayout,
    made: Mutex<Made>,
    changed: Condvar,
}

/// The pipelines of a [`Shader`]: made, being made, waiting to be made ahead.
#[derive(Default)]
struct Made {
    done: HashMap<Key, wgpu::RenderPipeline>,
    busy: HashSet<Key>,
    todo: VecDeque<Key>,
    /// Its context is gone: the threads stop after the pipeline they make.
    stop: bool,
}

impl Shader {
    fn new(gpu: &Gpu, wgsl: &str) -> Result<Shader, Error> {
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(Error::Shader(e.to_string()));
        }
        let globals_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let shadow_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene shadow map"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let extras_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene extras"),
            entries: &(0..EXTRAS as u32)
                .flat_map(|k| {
                    [
                        wgpu::BindGroupLayoutEntry { binding: 2 * k, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                        wgpu::BindGroupLayoutEntry { binding: 2 * k + 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                    ]
                })
                .collect::<Vec<_>>(),
        });
        let main_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("scene main"), bind_group_layouts: &[Some(&globals_layout), Some(&gpu.scene_layout), Some(&shadow_layout), Some(&extras_layout)], ..Default::default() });
        let shadow_pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("scene shadow"), bind_group_layouts: &[Some(&globals_layout), Some(&gpu.texture_layout)], ..Default::default() });
        Ok(Shader { device: gpu.device.clone(), module, shadow_layout, globals_layout, extras_layout, main_layout, shadow_pipeline_layout, made: Mutex::new(Made::default()), changed: Condvar::new() })
    }

    fn lock(&self) -> MutexGuard<'_, Made> {
        self.made.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The pipeline of `key`: made before, waited for while a thread makes it, else made now.
    fn pipeline(&self, key: Key) -> wgpu::RenderPipeline {
        let mut m = self.lock();
        if !m.done.contains_key(&key) {
            ON_THE_SPOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        loop {
            if let Some(p) = m.done.get(&key) {
                return p.clone();
            }
            if !m.busy.contains(&key) {
                break;
            }
            m = self.changed.wait(m).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        m.todo.retain(|k| *k != key);
        m.busy.insert(key);
        drop(m);
        self.make_and_keep(key)
    }

    /// Makes the next pipeline waiting to be made ahead; false when none waits (or its context is
    /// gone).
    fn make_next(&self) -> bool {
        let mut m = self.lock();
        if m.stop {
            return false;
        }
        let Some(key) = m.todo.pop_front() else { return false };
        m.busy.insert(key);
        drop(m);
        self.make_and_keep(key);
        true
    }

    fn make_and_keep(&self, key: Key) -> wgpu::RenderPipeline {
        let p = self.make(key);
        let mut m = self.lock();
        m.busy.remove(&key);
        m.done.insert(key, p.clone());
        drop(m);
        self.changed.notify_all();
        p
    }

    fn make(&self, key: Key) -> wgpu::RenderPipeline {
        let Key { kind, shadow, samples, skinned } = key;
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32x4];
        let skinned_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32x4, 11 => Uint16x4, 12 => Float32x4];
        let instance_attrs = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4];
        let vertices = if skinned {
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<SkinnedVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &skinned_attrs }
        } else {
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vertex_attrs }
        };
        let buffers = [Some(vertices), Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &instance_attrs })];
        let premultiplied = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add } };
        let added = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add } };
        // (The outline's mask: each channel at its largest, so that two marked things overlapping keep both.)
        let largest = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max } };
        use wgpu::CompareFunction::{Always, Less, LessEqual};
        let (vs, fs, blend, write, compare) = match (kind, shadow) {
            (_, true) if skinned => ("vs_shadow_skin", "fs_shadow", None, true, Less),
            (Kind::Card, true) => ("vs_shadow_card", "fs_shadow", None, true, Less),
            (_, true) => ("vs_shadow", "fs_shadow", None, true, Less),
            (Kind::Solid, false) => ("vs_main", "fs_solid", None, true, Less),
            (Kind::Ground, false) => ("vs_main", "fs_ground", Some(premultiplied), false, Less),
            (Kind::Card, false) => ("vs_card", "fs_card", Some(premultiplied), true, LessEqual),
            (Kind::Loose, false) => ("vs_loose", "fs_loose", Some(premultiplied), true, LessEqual),
            (Kind::FadedDepth, false) => ("vs_main", "fs_cut", None, true, LessEqual),
            (Kind::Faded, false) => ("vs_main", "fs_faded", Some(premultiplied), false, LessEqual),
            (Kind::Pane, false) => ("vs_pane", "fs_pane", Some(premultiplied), false, LessEqual),
            (Kind::Terrain, false) => ("vs_main", "fs_terrain", None, true, Less),
            (Kind::Glow, false) => ("vs_main", "fs_glow", Some(added), false, LessEqual),
            (Kind::Outline, false) => ("vs_main", "fs_outline", Some(largest), false, Always),
            (Kind::OutlineCard, false) => ("vs_card", "fs_outline_card", Some(largest), false, Always),
        };
        let vs = if skinned && !shadow { "vs_skin" } else { vs };
        let mask = if kind == Kind::FadedDepth { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL };
        let targets = [Some(wgpu::ColorTargetState { format: COLOR_FORMAT, blend, write_mask: mask })];
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene pipeline"),
            layout: Some(if shadow { &self.shadow_pipeline_layout } else { &self.main_layout }),
            vertex: wgpu::VertexState { module: &self.module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: Some(write), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &self.module, entry_point: Some(fs), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The context's scene shaders ([`Shader`], by their source's hash) and the threads making their
/// pipelines ahead; dropped with the context, it stops them and waits for the pipeline each is
/// making (a driver compiling while its device goes away crashed before: `lib.rs`, [`crate::free_ended`]).
#[derive(Default)]
pub(crate) struct Shaders {
    list: Vec<(u64, Arc<Shader>)>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Drop for Shaders {
    fn drop(&mut self) {
        for (_, s) in &self.list {
            s.lock().stop = true;
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// How many threads make pipelines ahead.
const THREADS: usize = 2;

fn hash_of(wgsl: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    wgsl.hash(&mut h);
    h.finish()
}

/// The context's shader of `wgsl`, made when it is the first pass of it.
fn shader(wgsl: &str) -> Result<Arc<Shader>, Error> {
    let ctx = get_context();
    let key = hash_of(wgsl);
    if let Some((_, s)) = ctx.shaders.list.iter().find(|(k, _)| *k == key) {
        return Ok(s.clone());
    }
    let s = Arc::new(Shader::new(&ctx.gpu, wgsl)?);
    ctx.shaders.list.push((key, s.clone()));
    Ok(s)
}

/// Makes the pipelines a pass of `wgsl` draws with ([`Key::all`] for each of `samples`) before a
/// frame asks for them, on threads beside whatever this thread does next (loading). A frame that asks for one not made yet makes it then (or waits for
/// the thread making it). Fails only when the shader doesn't compile.
pub fn prepare(wgsl: &str, samples: &[u32]) -> Result<(), Error> {
    let s = shader(wgsl)?;
    {
        let mut m = s.lock();
        for &n in samples {
            for k in Key::all(n) {
                if !m.done.contains_key(&k) && !m.busy.contains(&k) && !m.todo.contains(&k) {
                    m.todo.push_back(k);
                }
            }
        }
    }
    let ctx = get_context();
    ctx.shaders.threads.retain(|t| !t.is_finished());
    while ctx.shaders.threads.len() < THREADS {
        let s = s.clone();
        match std::thread::Builder::new().name("gfx-pipelines".into()).spawn(move || while s.make_next() {}) {
            Ok(t) => ctx.shaders.threads.push(t),
            Err(_) => break,
        }
    }
    Ok(())
}

/// Pipelines a drawing had to make or wait for since the program started (made ahead, none: tests).
static ON_THE_SPOT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many pipelines a drawing had to make itself, or wait for while a thread made them, since
/// the program started (tests: what [`prepare`] made ahead is only taken).
pub fn made_on_the_spot() -> usize {
    ON_THE_SPOT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pipelines made and asked for ahead but not made yet, of every scene shader of this context.
pub fn prepared() -> (usize, usize) {
    get_context().shaders.list.iter().fold((0, 0), |(done, left), (_, s)| {
        let m = s.lock();
        (done + m.done.len(), left + m.todo.len() + m.busy.len())
    })
}

/// The matrix the draw list draws through now (the camera's, or the screen's pixel grid), in
/// OpenGL's clip space: where something drawn now lands.
pub fn current_matrix() -> glam::Mat4 {
    get_context().gl.projection()
}
