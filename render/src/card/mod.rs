//! The graphics card, as wgpu gives it.
//!
//! The card is opened the usual way first: Vulkan on Windows and Linux,
//! Metal on macOS, WebGPU in a browser. A Windows computer without Vulkan,
//! as a virtual machine or a remote desktop often is, is tried again with
//! DirectX 12, and failing that with Windows' own software renderer, which
//! draws on the processor (WARP). What was given up on the way is kept in
//! [`Gpu::fallbacks`], so that the program can say so.
//! https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp
//!
//! On Linux, Mesa's lavapipe is a Vulkan device that draws on the processor,
//! built on its llvmpipe rasterizer. Where Vulkan finds only that, OpenGL is
//! tried for a card before it: a card whose Vulkan driver is missing or
//! broken often still has OpenGL, and in WSL Mesa reaches the card through
//! OpenGL alone (its d3d12 driver). Lavapipe is the last way, and
//! `software` asks for it on purpose.
//! https://docs.mesa3d.org/drivers/llvmpipe.html
//! https://docs.mesa3d.org/drivers/d3d12.html

pub mod faults;
// Reading a picture back waits for the card, which a browser forbids.
#[cfg(not(target_arch = "wasm32"))]
pub mod offscreen;

/// A way the card was opened that does less than the usual way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// Vulkan was not there, and DirectX 12 draws instead.
    DirectX,
    /// Vulkan found no card, and OpenGL draws on one instead.
    OpenGl,
    /// No graphics card could draw, and the processor draws, slowly.
    Software,
}

/// A way to open a card: the backends looked in, whether only a software
/// renderer will do (`software`) or only a real card (`card_only`), and
/// what this way gives up next to the usual one.
struct Way {
    backends: wgpu::Backends,
    software: bool,
    card_only: bool,
    fallbacks: Vec<Fallback>,
}

const fn way(backends: wgpu::Backends, software: bool, card_only: bool) -> Way {
    Way { backends, software, card_only, fallbacks: Vec::new() }
}

impl Way {
    fn giving_up(mut self, fallbacks: &[Fallback]) -> Way {
        self.fallbacks = fallbacks.to_vec();
        self
    }
}

/// Why a card could not be opened, with the error wgpu gave. The program
/// says it in words, with what to do (see `app/src/run/shell.rs`): this crate
/// has no words of its own.
#[derive(Debug)]
pub enum GpuError {
    /// The window could not be drawn to: wgpu made no surface for it.
    Surface(wgpu::CreateSurfaceError),
    /// No card of the backends tried was found.
    NoCard(wgpu::RequestAdapterError),
    /// The card, by name, was found but would not open a device.
    Refused { card: String, error: wgpu::RequestDeviceError },
    /// A way that takes only a real card found, by name, only one that
    /// draws on the processor.
    OnlyProcessor { card: String },
}

/// Why a picture could not be read back from the card.
#[derive(Debug)]
pub enum ReadError {
    /// The card did not finish the copy.
    Unfinished(wgpu::PollError),
    /// The copy finished but its bytes could not be reached.
    Unmapped(wgpu::MapRangeError),
}

/// A device to draw with and the queue that feeds it.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The card and the backend in words, for logs and reports.
    pub name: String,
    /// What was given up to open it, in the order it was given up.
    pub fallbacks: Vec<Fallback>,
    /// What has gone wrong on the card since it was opened (see
    /// [`crate::Faults`]).
    pub faults: std::sync::Arc<crate::Faults>,
}

/// The ways to open a card, in the order they are tried (see the top of
/// this file). With `software`, only the software renderer is tried: to
/// see the program as a computer with no card sees it.
fn ways(software: bool) -> Vec<Way> {
    #[cfg(target_arch = "wasm32")]
    let usual = wgpu::Backends::BROWSER_WEBGPU;
    #[cfg(target_os = "macos")]
    let usual = wgpu::Backends::METAL;
    #[cfg(all(not(target_os = "macos"), not(target_arch = "wasm32")))]
    let usual = wgpu::Backends::VULKAN;
    if software {
        #[cfg(windows)]
        let usual = wgpu::Backends::DX12;
        return vec![way(usual, true, false).giving_up(&[Fallback::Software])];
    }
    #[cfg(windows)]
    let ways = vec![
        way(usual, false, false),
        way(wgpu::Backends::DX12, false, false).giving_up(&[Fallback::DirectX]),
        way(wgpu::Backends::DX12, true, false).giving_up(&[Fallback::DirectX, Fallback::Software]),
    ];
    #[cfg(target_os = "linux")]
    let ways = vec![
        way(usual, false, true),
        way(wgpu::Backends::GL, false, true).giving_up(&[Fallback::OpenGl]),
        way(usual, true, false).giving_up(&[Fallback::Software]),
    ];
    #[cfg(not(any(windows, target_os = "linux")))]
    let ways = vec![way(usual, false, false)];
    ways
}

impl Gpu {
    /// Opens the fastest card that can draw to the window `target`, and the
    /// window's surface with it, trying each way in turn (see the top of
    /// this file). Asynchronous because a browser answers later; the
    /// desktop program just waits for it.
    pub async fn for_window<T>(target: T, software: bool) -> Result<(Gpu, wgpu::Surface<'static>), GpuError>
    where
        T: Into<wgpu::SurfaceTarget<'static>>
            + wgpu::rwh::HasDisplayHandle
            + std::fmt::Debug
            + Clone
            + Send
            + Sync
            + 'static,
    {
        // Why the last way tried failed: the one said if none works.
        let mut why: Option<GpuError> = None;
        for way in ways(software) {
            // OpenGL draws to a window only through the window system's own
            // connection, which Wayland needs given as the instance is made.
            // The other backends pass it by.
            let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(target.clone()));
            descriptor.backends = way.backends;
            let instance = wgpu::Instance::new(descriptor);
            let surface = match instance.create_surface(target.clone()) {
                Ok(surface) => surface,
                Err(e) => {
                    why = Some(GpuError::Surface(e));
                    continue;
                },
            };
            match Gpu::open(&instance, Some(&surface), way).await {
                Ok(gpu) => return Ok((gpu, surface)),
                Err(e) => why = Some(e),
            }
        }
        Err(why.expect("one way is always tried"))
    }

    /// Opens any card, for drawing pictures with no window, trying each way
    /// in turn.
    pub async fn hidden(software: bool) -> Result<Gpu, GpuError> {
        let mut why = None;
        for way in ways(software) {
            match Gpu::open(&instance(way.backends), None, way).await {
                Ok(gpu) => return Ok(gpu),
                Err(e) => why = Some(e),
            }
        }
        Err(why.expect("one way is always tried"))
    }

    async fn open(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>, way: Way) -> Result<Gpu, GpuError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: way.software,
                ..Default::default()
            })
            .await
            .map_err(GpuError::NoCard)?;
        let info = adapter.get_info();
        if way.card_only && info.device_type == wgpu::DeviceType::Cpu {
            return Err(GpuError::OnlyProcessor { card: info.name });
        }
        let fallbacks = way.fallbacks;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("brickwright"),
                // The card's own limits, not WebGPU's lowest: a large
                // landscape's tiles are larger than the lowest allows.
                required_limits: adapter.limits(),
                // What the card itself can do with each texture format, where
                // it can say: without it the device is held to what WebGPU
                // promises every card, 1 and 4 samples a pixel, whatever the
                // card offers (see `samples`).
                required_features: adapter.features() & ADAPTER_FORMATS,
                // Memory is taken from the system in blocks of 8 to 64 MiB,
                // not 128 to 256 MiB: a block is given back only once all
                // in it is let go, and the last block is kept, so with the
                // larger blocks a window resting in the background (see
                // `Renderer::rest`) gave back nothing it let go.
                // https://docs.rs/wgpu/30.0.2/wgpu/enum.MemoryHints.html
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .map_err(|error| GpuError::Refused { card: info.name.clone(), error })?;
        let name = format!("{} ({:?})", info.name, info.backend);
        let mut fallbacks = fallbacks;
        // Who made the driver, and its version: an OpenGL driver says both
        // in one line, as Mesa's "4.6 (Core Profile) Mesa 26.0.8" does, so a
        // report shows how up to date the system's driver is.
        let name = match info.driver_info.is_empty() {
            true => name,
            false => format!("{name}, {}", info.driver_info),
        };
        // A card that is the processor, as a Linux computer with no card
        // but Mesa's lavapipe has, is drawing in software however it was
        // opened.
        if info.device_type == wgpu::DeviceType::Cpu && !fallbacks.contains(&Fallback::Software) {
            fallbacks.push(Fallback::Software);
        }
        // Every device has its faults kept, from the start: wgpu's own
        // handler would panic at the first.
        let faults = std::sync::Arc::new(crate::Faults::default());
        faults.listen(&device);
        Ok(Gpu { adapter, device, queue, name, fallbacks, faults })
    }

    /// Whether the card is the processor: a software renderer, WARP or
    /// lavapipe, for which each pixel drawn costs time.
    pub fn software(&self) -> bool {
        self.fallbacks.contains(&Fallback::Software)
    }

    /// Whether one texture can be seen in two formats that differ only in
    /// sRGB, as a plain view of an sRGB picture. Every backend can but
    /// OpenGL.
    /// https://docs.rs/wgpu/30.0.2/wgpu/struct.DownlevelFlags.html#associatedconstant.VIEW_FORMATS
    pub fn views_both_ways(&self) -> bool {
        let flags = self.adapter.get_downlevel_capabilities().flags;
        flags.contains(wgpu::DownlevelFlags::VIEW_FORMATS)
    }

    /// The format egui's panel draws through into a picture of `format`.
    /// Its colours are sRGB already, so a plain view of the picture takes
    /// them as they are, which is quickest; where the card cannot give one
    /// (see [`Gpu::views_both_ways`]), the picture's own format, which
    /// egui's shader then converts for.
    pub fn panel_format(&self, format: wgpu::TextureFormat) -> wgpu::TextureFormat {
        match self.views_both_ways() {
            true => format.remove_srgb_suffix(),
            false => format,
        }
    }

    /// Whether the card can smooth edges by drawing `samples` samples a
    /// pixel into pictures of `format`, with depth in `depth`, and the
    /// faces seen through into theirs (see `transparency.rs`).
    pub fn samples(&self, samples: u32, format: wgpu::TextureFormat, depth: wgpu::TextureFormat) -> bool {
        // What the device was opened with decides, not what the card could
        // do: a device opened without the card's own format features
        // refuses a pipeline of any sample count past WebGPU's promise.
        let features = self.device.features();
        let can = |format: wgpu::TextureFormat| match features.contains(ADAPTER_FORMATS) {
            true => self.adapter.get_texture_format_features(format),
            false => format.guaranteed_format_features(features),
        };
        let colours = [format, crate::effects::transparency::SUM, crate::effects::transparency::WEIGHTS];
        let resolve = wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE;
        let resolves = samples == 1 || colours.into_iter().all(|f| can(f).flags.contains(resolve));
        resolves && colours.into_iter().chain([depth]).all(|f| can(f).flags.sample_count_supported(samples))
    }
}

/// The feature that lets a device use what its card can do with a texture
/// format past what WebGPU promises every card, such as 8 samples a pixel.
/// [wgpu's documentation of it](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html#associatedconstant.TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES).
const ADAPTER_FORMATS: wgpu::Features = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;

/// A picture on the card to draw into or read: a 2D texture of `size`
/// pixels with `samples` samples a pixel and one level of detail, seen
/// whole through the view returned (`view.texture()` is the texture).
/// `also` is the other formats it may be seen in. Every picture the
/// renderer makes is made here, so they differ only in what they are given.
pub(crate) fn picture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
    also: &[wgpu::TextureFormat],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: also,
    });
    texture.create_view(&Default::default())
}

/// A buffer of `usage` holding `bytes`, as wgpu's `create_buffer_init`
/// makes it: mapped as it is made, written, and unmapped, which copies the
/// bytes once. `create_buffer_init` panics where the mapping fails, as it
/// does when the card has run out of memory or been lost. Here the buffer
/// is then left empty and unusable, and the failure reaches the device's
/// handler (see [`crate::Faults`]), so the editor goes on.
/// https://docs.rs/wgpu/30.0.2/wgpu/util/trait.DeviceExt.html#tymethod.create_buffer_init
pub(crate) fn filled(device: &wgpu::Device, label: &str, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    // A buffer's size is a whole number of 4 bytes, and never 0.
    let align = wgpu::COPY_BUFFER_ALIGNMENT;
    let size = (bytes.len() as u64).div_ceil(align).max(1) * align;
    let buffer =
        device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: true });
    if let Ok(mut mapped) = buffer.get_mapped_range_mut(..) {
        mapped.slice(..bytes.len()).copy_from_slice(bytes);
    }
    buffer.unmap();
    buffer
}

/// An instance that looks for cards of these backends only.
fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    wgpu::Instance::new(descriptor)
}
