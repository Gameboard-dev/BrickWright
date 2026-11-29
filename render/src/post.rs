//! One picture copied whole into another, pixel for pixel (see
//! `shaders/copy.wgsl`). Two passes do this:
//!
//! - The picture of the bricks, drawn into a texture of its own for the
//!   passes that are drawn from it afterwards (the reflections, see
//!   `ssr.rs`), is copied into the target. A frame with nothing of the kind
//!   in view draws its picture straight into the target and pays for none
//!   of this.
//!
//! - A scene drawn smaller than the picture, as a renderer that draws on
//!   the processor does, is stretched over the picture.

use crate::pipelines::{layout, module, pipeline, texture_entry, Recipe};

/// The copy and the stretch as one shader: each needs one triangle over the
/// picture, and they differ only in how many of the picture's pixels one of
/// what they read covers.
const COPY: &str =
    concat!(include_str!("shaders/screen.wgsl"), "\n", include_str!("shaders/copy.wgsl"));

/// What is made once: the two pipelines and the layout of what they read.
pub(crate) struct Post {
    copy: wgpu::RenderPipeline,
    upscale: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// The picture of the bricks before anything is drawn from it, remade when
/// its size changes.
pub(crate) struct Picture {
    pub view: wgpu::TextureView,
    /// What the copy reads.
    group: wgpu::BindGroup,
}

impl Post {
    /// The pipelines, for pictures of `format` with `samples` samples a
    /// pixel, of a scene drawn `shrink` times smaller each way where it is.
    /// The copy is drawn with the samples, so that what is drawn over it in
    /// the same pass is smoothed; the stretch, into the picture itself,
    /// with one.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
        shrink: u32,
    ) -> Post {
        let shader = module(device, "copy", COPY);
        let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
        let layout = layout(device, "copy", &[texture_entry(0, unfiltered, false)]);
        let copy = Recipe {
            label: "post copy",
            module: &shader,
            groups: &[Some(&layout)],
            vertex: "copy_vertex",
            instances: None,
            cull: None,
            fragment: Some(("copy_fragment", format.into())),
            constants: &[("shrink", 1.0)],
            depth: None,
            samples,
        };
        let stretch = [("shrink", shrink as f64)];
        let upscale = Recipe { label: "upscale", constants: &stretch, samples: 1, ..copy.clone() };
        Post { copy: pipeline(device, copy), upscale: pipeline(device, upscale), layout }
    }

    /// What a copy reads `view` through.
    pub fn source(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("copy"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            }],
        })
    }

    /// What the picture of the bricks, of `size` pixels in `format`, is
    /// drawn into and read from.
    pub fn picture(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> Picture {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = crate::gpu::picture(device, "picture", size, format, 1, usage, &[]);
        Picture { group: self.source(device, &view), view }
    }

    /// Copies `picture` into the pass's target as it is.
    pub fn copy(&self, pass: &mut wgpu::RenderPass, picture: &Picture) {
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &picture.group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Stretches a smaller scene, read through `source`, over the pass's
    /// target.
    pub fn upscale(&self, pass: &mut wgpu::RenderPass, source: &wgpu::BindGroup) {
        pass.set_pipeline(&self.upscale);
        pass.set_bind_group(0, source, &[]);
        pass.draw(0..3, 0..1);
    }
}
