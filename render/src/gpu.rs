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
//! built on its llvmpipe rasterizer: where it is the only device, it is the
//! one opened, and `software` asks for it on purpose.
//! https://docs.mesa3d.org/drivers/llvmpipe.html

/// A way the card was opened that does less than the usual way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// Vulkan was not there, and DirectX 12 draws instead.
    DirectX,
    /// No graphics card could draw, and the processor draws, slowly.
    Software,
}

/// Why a card could not be opened, with the error wgpu gave. The program
/// says it in words, with what to do (see `app/src/shell.rs`): this crate
/// has no words of its own.
#[derive(Debug)]
pub enum GpuError {
    /// The window could not be drawn to: wgpu made no surface for it.
    Surface(wgpu::CreateSurfaceError),
    /// No card of the backends tried was found.
    NoCard(wgpu::RequestAdapterError),
    /// The card, by name, was found but would not open a device.
    Refused { card: String, error: wgpu::RequestDeviceError },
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
}

/// The ways to open a card, in the order they are tried: the backends, and
/// whether only a software renderer will do, with what each gives up.
/// With `software`, only the software renderer is tried: to see the
/// program as a computer with no card sees it.
fn ways(software: bool) -> Vec<(wgpu::Backends, bool, Vec<Fallback>)> {
    #[cfg(target_arch = "wasm32")]
    let usual = wgpu::Backends::BROWSER_WEBGPU;
    #[cfg(target_os = "macos")]
    let usual = wgpu::Backends::METAL;
    #[cfg(all(not(target_os = "macos"), not(target_arch = "wasm32")))]
    let usual = wgpu::Backends::VULKAN;
    if software {
        #[cfg(windows)]
        let usual = wgpu::Backends::DX12;
        return vec![(usual, true, vec![Fallback::Software])];
    }
    #[allow(unused_mut)]
    let mut ways = vec![(usual, false, Vec::new())];
    #[cfg(windows)]
    ways.extend([
        (wgpu::Backends::DX12, false, vec![Fallback::DirectX]),
        (wgpu::Backends::DX12, true, vec![Fallback::DirectX, Fallback::Software]),
    ]);
    ways
}

impl Gpu {
    /// Opens the fastest card that can draw to the window `target`, and the
    /// window's surface with it, trying each way in turn (see the top of
    /// this file). Asynchronous because a browser answers later; the
    /// desktop program just waits for it.
    pub async fn for_window<T>(
        target: T,
        software: bool,
    ) -> Result<(Gpu, wgpu::Surface<'static>), GpuError>
    where
        T: Into<wgpu::SurfaceTarget<'static>> + Clone,
    {
        // Why the last way tried failed: the one said if none works.
        let mut why = None;
        for (backends, software, fallbacks) in ways(software) {
            let instance = instance(backends);
            let surface = match instance.create_surface(target.clone()) {
                Ok(surface) => surface,
                Err(e) => {
                    why = Some(GpuError::Surface(e));
                    continue;
                }
            };
            match Gpu::open(&instance, Some(&surface), software, fallbacks).await {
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
        for (backends, software, fallbacks) in ways(software) {
            match Gpu::open(&instance(backends), None, software, fallbacks).await {
                Ok(gpu) => return Ok(gpu),
                Err(e) => why = Some(e),
            }
        }
        Err(why.expect("one way is always tried"))
    }

    pub(crate) async fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        software: bool,
        fallbacks: Vec<Fallback>,
    ) -> Result<Gpu, GpuError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                force_fallback_adapter: software,
                ..Default::default()
            })
            .await
            .map_err(GpuError::NoCard)?;
        let info = adapter.get_info();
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
                ..Default::default()
            })
            .await
            .map_err(|error| GpuError::Refused { card: info.name.clone(), error })?;
        let name = format!("{} ({:?})", info.name, info.backend);
        let mut fallbacks = fallbacks;
        // A card that is the processor, as a Linux computer with no card
        // but Mesa's lavapipe has, is drawing in software however it was
        // opened.
        if info.device_type == wgpu::DeviceType::Cpu && !fallbacks.contains(&Fallback::Software) {
            fallbacks.push(Fallback::Software);
        }
        Ok(Gpu { adapter, device, queue, name, fallbacks })
    }

    /// Whether the card is the processor: a software renderer, WARP or
    /// lavapipe, for which each pixel drawn costs time.
    pub fn software(&self) -> bool {
        self.fallbacks.contains(&Fallback::Software)
    }

    /// Whether the card can smooth edges by drawing `samples` samples a
    /// pixel into pictures of `format`, with depth in `depth`.
    pub fn samples(
        &self,
        samples: u32,
        format: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
    ) -> bool {
        // What the device was opened with decides, not what the card could
        // do: a device opened without the card's own format features
        // refuses a pipeline of any sample count past WebGPU's promise.
        let features = self.device.features();
        let can = |format: wgpu::TextureFormat| match features.contains(ADAPTER_FORMATS) {
            true => self.adapter.get_texture_format_features(format),
            false => format.guaranteed_format_features(features),
        };
        let resolves = samples == 1
            || can(format).flags.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE);
        resolves
            && [format, depth].into_iter().all(|f| can(f).flags.sample_count_supported(samples))
    }
}

/// The feature that lets a device use what its card can do with a texture
/// format past what WebGPU promises every card, such as 8 samples a pixel.
/// [wgpu's documentation of it](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html#associatedconstant.TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES).
const ADAPTER_FORMATS: wgpu::Features = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;

/// An instance that looks for cards of these backends only.
pub(crate) fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    wgpu::Instance::new(descriptor)
}

