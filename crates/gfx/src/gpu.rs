//! The wgpu device and the few objects everything shares.

use std::sync::Arc;

use crate::texture::{FilterMode, Wrap};
use crate::Error;

/// Every colour picture this crate draws into or samples from.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Depth buffers of render targets and screens.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct Gpu {
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub nearest: wgpu::Sampler,
    pub linear: wgpu::Sampler,
    /// The samplers of textures that don't clamp to their edges ([`Gpu::sampler`]): by filter,
    /// then the wrap across and down ([`Wrap`]'s numbers), made when first asked for.
    wrapping: [std::sync::OnceLock<wgpu::Sampler>; 18],
    /// Group 1 of every pipeline: the draw call's texture and its sampler.
    pub texture_layout: wgpu::BindGroupLayout,
    /// Group 1 of the 3D scene's main pass (`scene.rs`): the draw's texture and its emissive
    /// texture ([`crate::texture::Texture2D::set_emissive`]), each with its sampler.
    pub scene_layout: wgpu::BindGroupLayout,
    /// Group 0 of every pipeline: the uniform block, at a moving offset.
    pub uniform_layout: wgpu::BindGroupLayout,
}

impl Gpu {
    pub fn new(device: Arc<wgpu::Device>, queue: Arc<wgpu::Queue>) -> Gpu {
        let nearest = make_sampler(&device, FilterMode::Nearest, (Wrap::Clamp, Wrap::Clamp));
        let linear = make_sampler(&device, FilterMode::Linear, (Wrap::Clamp, Wrap::Clamp));
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("gfx texture"), entries: &texture_entries(1) });
        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("gfx scene texture"), entries: &texture_entries(2) });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gfx uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None },
                count: None,
            }],
        });
        Gpu { device, queue, nearest, linear, wrapping: Default::default(), texture_layout, scene_layout, uniform_layout }
    }

    /// The sampler of a texture filtered with `filter` that wraps as `wrap` says (across, down).
    pub fn sampler(&self, filter: FilterMode, wrap: (Wrap, Wrap)) -> &wgpu::Sampler {
        match wrap {
            (Wrap::Clamp, Wrap::Clamp) if filter == FilterMode::Nearest => &self.nearest,
            (Wrap::Clamp, Wrap::Clamp) => &self.linear,
            _ => self.wrapping[filter as usize * 9 + wrap.0 as usize * 3 + wrap.1 as usize].get_or_init(|| make_sampler(&self.device, filter, wrap)),
        }
    }
}

/// A sampler: `filter` between pixels (and between mipmap levels when linear; textures with
/// mipmaps, `Texture2D::from_image_mipmapped`, blend between them), `wrap` past the edges.
fn make_sampler(device: &wgpu::Device, filter: FilterMode, (u, v): (Wrap, Wrap)) -> wgpu::Sampler {
    let mode = |w: Wrap| match w {
        Wrap::Clamp => wgpu::AddressMode::ClampToEdge,
        Wrap::Repeat => wgpu::AddressMode::Repeat,
        Wrap::Mirror => wgpu::AddressMode::MirrorRepeat,
    };
    let linear = filter == FilterMode::Linear;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("gfx sampler"),
        address_mode_u: mode(u),
        address_mode_v: mode(v),
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: if linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
        min_filter: if linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
        mipmap_filter: if linear { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
        ..Default::default()
    })
}

/// Layout entries of `n` textures, each followed by its sampler (bindings 2k and 2k + 1).
pub fn texture_entries(n: usize) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut v = Vec::with_capacity(n * 2);
    for k in 0..n as u32 {
        v.push(wgpu::BindGroupLayoutEntry {
            binding: k * 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        });
        v.push(wgpu::BindGroupLayoutEntry { binding: k * 2 + 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
    }
    v
}

/// The backend the engine draws with on this platform: Vulkan on Linux and Windows, Metal on macOS
/// (0.42.0: no DirectX 12, no OpenGL; the Windows game players get is the one tested under Proton).
/// `WGPU_BACKEND` may narrow it (to none: the game then says that no graphics driver was found), never
/// widen it.
pub fn backends() -> wgpu::Backends {
    let own = if cfg!(target_os = "macos") { wgpu::Backends::METAL } else { wgpu::Backends::VULKAN };
    wgpu::Backends::from_env().map_or(own, |asked| asked & own)
}

/// The instance's options: wgpu's (and its environment variables' flags), with [`backends`].
pub fn instance_descriptor() -> wgpu::InstanceDescriptor {
    wgpu::InstanceDescriptor { backends: backends(), ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() }
}

/// What a player is told is needed to draw: a graphics driver with this platform's backend.
pub fn driver_needed() -> &'static str {
    if cfg!(target_os = "macos") {
        "a Metal graphics driver is needed"
    } else {
        "a graphics driver with Vulkan is needed"
    }
}

/// May a software renderer (llvmpipe, lavapipe, SwiftShader) be used? Players get a message instead;
/// tests and CI set `RUSTPG_ALLOW_SOFTWARE=1`.
pub fn software_allowed() -> bool {
    std::env::var("RUSTPG_ALLOW_SOFTWARE").is_ok_and(|v| v != "0" && !v.is_empty())
}

/// What the engine needs of a device: wgpu's downlevel limits (what every Vulkan and Metal driver
/// offers: storage buffers among them, which the scene's bones are read from), with the largest
/// textures the adapter has. The editor asks eframe for the same device (`studio/src/main.rs`).
pub fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("gfx device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }
}

/// What `adapter` lacks of what the engine needs ([`device_descriptor`]), said for a player; None
/// when it has it all.
pub fn lacks(adapter: &wgpu::Adapter) -> Option<String> {
    let mut missing: Vec<String> = Vec::new();
    let needed = wgpu::Limits::downlevel_defaults();
    needed.check_limits_with_fail_fn(&adapter.limits(), false, |name, want, has| missing.push(format!("{name} {want} (it has {has})")));
    // (The scene's skinning reads the bones from a storage buffer in the vertex stage.)
    if !adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::VERTEX_STORAGE) {
        missing.push("storage buffers in vertex shaders".into());
    }
    let i = adapter.get_info();
    (!missing.is_empty()).then(|| format!("the graphics driver ({}, {:?}) can't draw this: it lacks {}; {}", i.name, i.backend, missing.join(", "), driver_needed()))
}

/// What was last drawn with ([`note_adapter`]).
static ADAPTER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Notes the card a device was made on, for [`adapter_said`].
pub(crate) fn note_adapter(i: &wgpu::AdapterInfo) {
    *ADAPTER.lock().unwrap_or_else(|e| e.into_inner()) = format!("{} ({:?}, {:?}, driver {} {})", i.name, i.backend, i.device_type, i.driver, i.driver_info);
}

/// The graphics card, its backend and its driver, in a line (a game's log): "" before there is a device.
pub fn adapter_said() -> String {
    ADAPTER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The device's limits that the engine leans on, in a line (`RUSTPG_GFX_INFO=1`).
pub fn limits_said(device: &wgpu::Device) -> String {
    let l = device.limits();
    format!(
        "device limits: texture side {}, sampled textures a stage {}, storage buffers a stage {} ({} bytes a binding), uniform binding {} bytes, bind groups {}",
        l.max_texture_dimension_2d, l.max_sampled_textures_per_shader_stage, l.max_storage_buffers_per_shader_stage, l.max_storage_buffer_binding_size, l.max_uniform_buffer_binding_size, l.max_bind_groups
    )
}

/// Picks the adapter for `surface` (or any, without one). A software adapter is an error unless
/// [`software_allowed`], and so is one that [`lacks`] what the engine needs.
pub async fn adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<wgpu::Adapter, Error> {
    let a = any_adapter(instance, surface).await?;
    match lacks(&a) {
        Some(why) => Err(Error::Gpu(why)),
        None => Ok(a),
    }
}

async fn any_adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<wgpu::Adapter, Error> {
    let real = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: surface, apply_limit_buckets: false }).await;
    let is_cpu = |a: &wgpu::Adapter| a.get_info().device_type == wgpu::DeviceType::Cpu;
    match real {
        Ok(a) if !is_cpu(&a) || software_allowed() => Ok(a),
        Ok(a) => Err(Error::Gpu(format!("only a software renderer was found ({}); a graphics driver is needed", a.get_info().name))),
        Err(e) if software_allowed() => {
            instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::None, force_fallback_adapter: true, compatible_surface: surface, apply_limit_buckets: false }).await.map_err(|e2| Error::Gpu(format!("{e}; {e2}")))
        }
        Err(e) => Err(Error::Gpu(format!("no graphics driver to draw with was found ({}). Details: {e}", driver_needed()))),
    }
}

/// Picks among `adapters` as [`adapter`] does, for an embedder that is handed the list (the editor's
/// eframe: `WgpuSetupCreateNew::native_adapter_selector`): one that can draw on `surface`, a graphics
/// card before a software renderer (a discrete card first), a software one only when
/// [`software_allowed`], and none that [`lacks`] what the engine needs. The error is the game's own.
pub fn choose(adapters: &[wgpu::Adapter], surface: Option<&wgpu::Surface<'_>>) -> Result<wgpu::Adapter, String> {
    let kinds: Vec<(wgpu::DeviceType, bool)> = adapters.iter().map(|a| (a.get_info().device_type, surface.is_none_or(|s| a.is_surface_supported(s)))).collect();
    let best = match best_of(&kinds, software_allowed()) {
        Ok(k) => &adapters[k],
        Err(None) => return Err(Error::Gpu(format!("no graphics driver to draw with was found ({}). Details: no adapter can draw in the window", driver_needed())).to_string()),
        Err(Some(k)) => return Err(Error::Gpu(format!("only a software renderer was found ({}); a graphics driver is needed", adapters[k].get_info().name)).to_string()),
    };
    match lacks(best) {
        Some(why) => Err(Error::Gpu(why).to_string()),
        None => Ok(best.clone()),
    }
}

/// Which of the adapters (its kind, whether it can draw on the surface) [`choose`] takes: a discrete
/// card before an integrated one, a virtual one, any other, and a software renderer last and only
/// when `software` is allowed. `Err(Some(k))`: only software renderer `k` was there; `Err(None)`: none.
fn best_of(kinds: &[(wgpu::DeviceType, bool)], software: bool) -> Result<usize, Option<usize>> {
    let rank = |t: wgpu::DeviceType| match t {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Other => 3,
        wgpu::DeviceType::Cpu => 4,
    };
    let best = kinds.iter().enumerate().filter(|(_, (_, fits))| *fits).min_by_key(|(_, (t, _))| rank(*t)).map(|(k, (t, _))| (k, *t));
    match best {
        None => Err(None),
        Some((k, wgpu::DeviceType::Cpu)) if !software => Err(Some(k)),
        Some((k, _)) => Ok(k),
    }
}

/// A device without a window, for drawing off screen.
pub fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), Error> {
    headless_parts().map(|(_, _, device, queue)| (device, queue))
}

/// [`headless_device`] with the instance and adapter it came from (for an embedder that wants them
/// too: the editor's tests give egui's renderer the device the engine draws with).
pub fn headless_parts() -> Result<(wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue), Error> {
    // One at a time: the Vulkan loader crashes (a segfault in `vkEnumerateInstanceExtensionProperties`) when several
    // threads make their first instance at once, as the tests of one binary do.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let instance = wgpu::Instance::new(instance_descriptor());
    pollster::block_on(async {
        let adapter = adapter(&instance, None).await?;
        let (device, queue) = adapter.request_device(&device_descriptor(&adapter)).await.map_err(|e| Error::Gpu(e.to_string()))?;
        note_adapter(&adapter.get_info());
        if std::env::var_os("RUSTPG_GFX_INFO").is_some() {
            let i = adapter.get_info();
            crate::logging::warn!("[gfx] {} ({:?}, {:?}, driver {} {}); off screen", i.name, i.backend, i.device_type, i.driver, i.driver_info);
            crate::logging::warn!("[gfx] {}", limits_said(&device));
        }
        Ok((instance, adapter, device, queue))
    })
}

#[cfg(test)]
mod tests {
    use super::best_of;
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};

    /// The editor's window takes a card before a software renderer whatever the driver lists first,
    /// and a software renderer only when it is allowed.
    #[test]
    fn a_card_goes_before_a_software_renderer() {
        assert_eq!(best_of(&[(Cpu, true), (IntegratedGpu, true), (DiscreteGpu, true)], false), Ok(2));
        assert_eq!(best_of(&[(Cpu, true), (IntegratedGpu, true)], false), Ok(1));
        // A card that can't draw in the window is no choice.
        assert_eq!(best_of(&[(DiscreteGpu, false), (IntegratedGpu, true)], false), Ok(1));
        assert_eq!(best_of(&[(Cpu, true)], false), Err(Some(0)));
        assert_eq!(best_of(&[(DiscreteGpu, false), (Cpu, true)], false), Err(Some(1)));
        assert_eq!(best_of(&[(Cpu, true)], true), Ok(0));
        assert_eq!(best_of(&[(Cpu, true), (DiscreteGpu, true)], true), Ok(1));
        assert_eq!(best_of(&[], true), Err(None));
        assert_eq!(best_of(&[(DiscreteGpu, false)], true), Err(None));
    }
}
