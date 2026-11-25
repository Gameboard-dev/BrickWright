//! The graphics card, as wgpu gives it.

/// A device to draw with and the queue that feeds it.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The card and the backend in words, for logs and reports.
    pub name: String,
}

impl Gpu {
    /// Opens the fastest card that can draw to `surface`, or any card when
    /// there is no surface (hidden mode). Asynchronous because a browser
    /// answers later; the desktop program just waits for it.
    pub async fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Gpu, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| {
                format!("no graphics card that Brickwright can use was found ({e}). It needs Vulkan on the desktop or WebGPU in the browser; update the graphics driver or the browser.")
            })?;
        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("brickwright"),
                // The card's own limits, not WebGPU's lowest: a large
                // landscape's tiles are larger than the lowest allows.
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await
            .map_err(|e| {
                format!(
                    "the graphics card {} refused to start ({e}); update its driver.",
                    info.name
                )
            })?;
        Ok(Gpu { adapter, device, queue, name: format!("{} ({:?})", info.name, info.backend) })
    }
}
