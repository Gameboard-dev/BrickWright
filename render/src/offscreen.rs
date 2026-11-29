//! A picture drawn with no window: for screenshots, tests and measurements.

use crate::{Gpu, ReadError};

/// A texture to draw into and read back.
pub struct Offscreen {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// The same picture seen as plain bytes, with no sRGB conversion: for
    /// what gives its colours in sRGB already, as egui's panel does. Where
    /// the card can't see a texture both ways, the picture's own view
    /// again (see [`Gpu::panel_format`]).
    pub plain: wgpu::TextureView,
    pub size: (u32, u32),
}

impl Offscreen {
    /// The format every offscreen picture has: sRGB bytes, as a PNG holds.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    pub fn new(gpu: &Gpu, size: (u32, u32)) -> Offscreen {
        Offscreen::of(gpu, Self::FORMAT, size)
    }

    /// An offscreen picture of another format: a window's own, so that what
    /// draws to the window can draw a screenshot too.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Offscreen {
        let panel = gpu.panel_format(format);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: if panel == format { &[] } else { std::slice::from_ref(&panel) },
        });
        let view = texture.create_view(&Default::default());
        let plain = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(panel),
            ..Default::default()
        });
        Offscreen { texture, view, plain, size }
    }

    /// The picture as rows of red, green, blue, alpha bytes, top row first.
    /// Waits for the card, so it is for hidden runs, not for a live window.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>, ReadError> {
        let (width, height) = self.size;
        // A copy's rows must start on multiples of 256 bytes.
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let stride = (4 * width).div_ceil(align) * align;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen read"),
            size: (stride * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| ());
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(ReadError::Unfinished)?;
        let data = buffer.get_mapped_range(..).map_err(ReadError::Unmapped)?;
        let rows = data.chunks(stride as usize).map(|row| &row[..4 * width as usize]);
        let mut pixels: Vec<u8> = rows.flatten().copied().collect();
        // A window's format may keep blue first; a picture has red first.
        let blue_first = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Bgra8UnormSrgb];
        if blue_first.contains(&self.texture.format()) {
            pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
        }
        Ok(pixels)
    }
}
