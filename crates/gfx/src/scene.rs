//! The 3D study's pass (`RUSTPG2D_3D`, the engine's `render/study3d.rs`): meshes kept on the card
//! ([`SceneMesh`]), each drawn many times in one call ([`Instance`]), into a picture of its own with
//! a depth buffer, after a depth-only pass from the sun into a shadow map that the picture's
//! shaders read through a comparison sampler. Edges are smoothed by 4x MSAA or by drawing at twice
//! the size each way ([`Smoothing`]). Nothing else uses this module: the study may delete or grow it.
//!
//! The shader is the caller's (WGSL), one module with these entry points and bindings:
//!
//! ```wgsl
//! @group(0) @binding(0) var<uniform> g: Globals;          // the caller's struct, at most 256 bytes
//! @group(1) @binding(0) var Texture: texture_2d<f32>;     // the draw's texture (white without one)
//! @group(1) @binding(1) var TextureSampler: sampler;
//! @group(2) @binding(0) var ShadowMap: texture_depth_2d;  // the main pass only
//! @group(2) @binding(1) var ShadowSampler: sampler_comparison;  // less-or-equal: 1 = lit
//! // vertex: @location(0) position, (1) uv, (2) colour, (3) normal (the batch's `Vertex`);
//! // instance: @location(4..=7) the matrix's columns, (8) tint, (9) extra (`Instance`)
//! // vs_main + fs_solid / fs_ground, vs_card + fs_card (the main pass); vs_shadow / vs_shadow_card + fs_shadow (the shadow pass)
//! ```

use std::ops::Range;

use crate::batch::Vertex;
use crate::gpu::{Gpu, COLOR_FORMAT, DEPTH_FORMAT};
use crate::texture::{FilterMode, Texture2D};
use crate::{get_context, Error};

/// A mesh on the graphics card: its vertices and 32-bit indices, uploaded once.
pub struct SceneMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl SceneMesh {
    pub fn new(vertices: &[Vertex], indices: &[u32]) -> SceneMesh {
        let gpu = &get_context().gpu;
        let buffer = |label, bytes: &[u8], usage: wgpu::BufferUsages| {
            let b = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (bytes.len() as u64).max(4).next_multiple_of(4), usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            gpu.queue.write_buffer(&b, 0, bytes);
            b
        };
        SceneMesh { vertices: buffer("scene vertices", bytemuck::cast_slice(vertices), wgpu::BufferUsages::VERTEX), indices: buffer("scene indices", bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX), count: indices.len() as u32 }
    }

    /// Bytes it takes on the card.
    pub fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }
}

/// One copy of a mesh: its matrix (columns), a tint and four numbers of the shader's own.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
    pub extra: [f32; 4],
}

/// How a draw reaches the picture in the main pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Opaque (`fs_solid`): no blending, depth written.
    Solid,
    /// A shade over what is drawn (`fs_ground`, premultiplied): depth tested, not written.
    Ground,
    /// An upright picture (`fs_card`, premultiplied): depth tested and written.
    Card,
}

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
    fn samples(self) -> u32 {
        if self == Smoothing::Msaa4 { 4 } else { 1 }
    }

    /// How many times larger than the screen the picture is drawn each way.
    pub fn factor(self) -> u32 {
        if self == Smoothing::Super2 { 2 } else { 1 }
    }
}

/// One draw: `instances` of the frame's list with `mesh` and `texture`.
pub struct SceneDraw<'a> {
    pub mesh: &'a SceneMesh,
    pub texture: Option<&'a Texture2D>,
    pub instances: Range<u32>,
    pub kind: Kind,
    /// Drawn into the shadow map too.
    pub casts: bool,
}

/// What a frame draws: a picture of `width` x `height` screen pixels (times the smoothing's
/// factor), the shadow map's side (0: none), the shader's globals, every instance, the draws in
/// order (solids first, the ground, then the cards from back to front).
pub struct SceneFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub smoothing: Smoothing,
    pub shadow_size: u32,
    pub globals: &'a [u8],
    pub instances: &'a [Instance],
    pub draws: &'a [SceneDraw<'a>],
}

struct Targets {
    key: (u32, u32, Smoothing),
    /// What is shown: the resolved or supersampled picture.
    picture: Texture2D,
    /// The multisampled colour (MSAA only).
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

struct Shadow {
    size: u32,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// The pass with its pipelines, targets and buffers (kept between frames).
pub struct Scene {
    module: wgpu::ShaderModule,
    shadow_layout: wgpu::BindGroupLayout,
    main_layout: wgpu::PipelineLayout,
    shadow_pipeline_layout: wgpu::PipelineLayout,
    pipelines: std::collections::HashMap<(Kind, bool, u32), wgpu::RenderPipeline>,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
    targets: Option<Targets>,
    shadow: Option<Shadow>,
    /// A 1 x 1 shadow map that says "lit", bound when there is none.
    no_shadow: Shadow,
    comparison: wgpu::Sampler,
}

const GLOBALS: u64 = 256;

impl Scene {
    pub fn new(wgsl: &str) -> Result<Scene, Error> {
        let gpu = &get_context().gpu;
        #[cfg(not(target_arch = "wasm32"))]
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(Error::Shader(e.to_string()));
        }
        let globals_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene globals"),
            entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }],
        });
        let shadow_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene shadow map"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let main_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("scene main"), bind_group_layouts: &[Some(&globals_layout), Some(&gpu.texture_layout), Some(&shadow_layout)], ..Default::default() });
        let shadow_pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("scene shadow"), bind_group_layouts: &[Some(&globals_layout), Some(&gpu.texture_layout)], ..Default::default() });
        let globals = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("scene globals"), size: GLOBALS, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let globals_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scene globals"), layout: &globals_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }] });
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
        let no_shadow = Self::shadow_map(gpu, &shadow_layout, &comparison, 1);
        // (Cleared to the far end once: everything is lit.)
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene no shadow") });
        drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene no shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &no_shadow.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
            ..Default::default()
        }));
        gpu.queue.submit([enc.finish()]);
        Ok(Scene { module, shadow_layout, main_layout, shadow_pipeline_layout, pipelines: Default::default(), globals, globals_bind, instances: None, targets: None, shadow: None, no_shadow, comparison })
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
        Shadow { size, view, bind }
    }

    /// The pipeline of `kind` in the main pass with `samples`, or in the shadow pass.
    fn pipeline(&mut self, gpu: &Gpu, kind: Kind, shadow: bool, samples: u32) -> wgpu::RenderPipeline {
        if let Some(p) = self.pipelines.get(&(kind, shadow, samples)) {
            return p.clone();
        }
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32x4];
        let instance_attrs = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
        let buffers = [
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vertex_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &instance_attrs }),
        ];
        let premultiplied = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add } };
        let (vs, fs, blend, write) = match (kind, shadow) {
            (Kind::Card, true) => ("vs_shadow_card", "fs_shadow", None, true),
            (_, true) => ("vs_shadow", "fs_shadow", None, true),
            (Kind::Solid, false) => ("vs_main", "fs_solid", None, true),
            (Kind::Ground, false) => ("vs_main", "fs_ground", Some(premultiplied), false),
            (Kind::Card, false) => ("vs_card", "fs_card", Some(premultiplied), true),
        };
        let targets = [Some(wgpu::ColorTargetState { format: COLOR_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })];
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene pipeline"),
            layout: Some(if shadow { &self.shadow_pipeline_layout } else { &self.main_layout }),
            vertex: wgpu::VertexState { module: &self.module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH_FORMAT, depth_write_enabled: Some(write), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &self.module, entry_point: Some(fs), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert((kind, shadow, samples), pipeline.clone());
        pipeline
    }

    fn targets(&mut self, gpu: &Gpu, w: u32, h: u32, smoothing: Smoothing) {
        let key = (w, h, smoothing);
        if self.targets.as_ref().is_some_and(|t| t.key == key) {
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
        self.targets = Some(Targets { key, picture, msaa, depth });
    }

    /// Bytes the pass's own pictures take on the card (colour, depth, shadow map).
    pub fn bytes(&self) -> u64 {
        let t = self.targets.as_ref().map_or(0, |t| {
            let (w, h, s) = t.key;
            let px = (w * s.factor()) as u64 * (h * s.factor()) as u64;
            px * 4 + px * 4 * s.samples() as u64 + px * 4 * s.samples() as u64
        });
        t + self.shadow.as_ref().map_or(0, |s| s.size as u64 * s.size as u64 * 4)
    }

    /// Draws `frame` and gives the picture (the screen's size times the smoothing's factor,
    /// premultiplied, clear where nothing was drawn). Everything drawn before through the draw
    /// list is sent to the card first.
    pub fn draw(&mut self, frame: &SceneFrame) -> Texture2D {
        crate::flush();
        let ctx = get_context();
        let gpu = &ctx.gpu;
        self.targets(gpu, frame.width.max(1), frame.height.max(1), frame.smoothing);
        if frame.shadow_size > 0 && self.shadow.as_ref().is_none_or(|s| s.size != frame.shadow_size) {
            self.shadow = Some(Self::shadow_map(gpu, &self.shadow_layout, &self.comparison, frame.shadow_size));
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
        let samples = frame.smoothing.samples();
        let shadow_pipes: Vec<Option<wgpu::RenderPipeline>> = frame.draws.iter().map(|d| (d.casts && frame.shadow_size > 0).then(|| self.pipeline(gpu, d.kind, true, 1))).collect();
        let pipes: Vec<wgpu::RenderPipeline> = frame.draws.iter().map(|d| self.pipeline(gpu, d.kind, false, samples)).collect();
        let white = ctx.gl.white_texture.clone();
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
            return t.picture.clone();
        };
        let draw_all = |pass: &mut wgpu::RenderPass, pick: &dyn Fn(usize) -> Option<wgpu::RenderPipeline>| {
            pass.set_vertex_buffer(1, instances.slice(..));
            for (k, d) in frame.draws.iter().enumerate() {
                let Some(p) = pick(k) else { continue };
                if d.instances.is_empty() || d.mesh.count == 0 {
                    continue;
                }
                pass.set_pipeline(&p);
                pass.set_bind_group(1, d.texture.unwrap_or(&white).bind_group(gpu), &[]);
                pass.set_vertex_buffer(0, d.mesh.vertices.slice(..));
                pass.set_index_buffer(d.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..d.mesh.count, 0, d.instances.clone());
            }
        };
        if let (Some(shadow), true) = (&self.shadow, frame.shadow_size > 0) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &shadow.view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            draw_all(&mut pass, &|k| shadow_pipes[k].clone());
        }
        {
            let t = self.targets.as_ref().unwrap();
            let (view, resolve) = match &t.msaa {
                Some(m) => (m, Some(t.picture.view())),
                None => (t.picture.view(), None),
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: resolve, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            let shadow = self.shadow.as_ref().filter(|_| frame.shadow_size > 0).unwrap_or(&self.no_shadow);
            pass.set_bind_group(2, &shadow.bind, &[]);
            draw_all(&mut pass, &|k| Some(pipes[k].clone()));
        }
        gpu.queue.submit([enc.finish()]);
        self.targets.as_ref().unwrap().picture.clone()
    }
}

/// The matrix the draw list draws through now (the camera's, or the screen's pixel grid), in
/// OpenGL's clip space: where something drawn now lands.
pub fn current_matrix() -> glam::Mat4 {
    get_context().gl.projection()
}
