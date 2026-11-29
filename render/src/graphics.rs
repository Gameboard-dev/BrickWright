//! How the picture is drawn: what the editor's Graphics menu chooses among,
//! within what the card can do.
//!
//! Six things can be chosen. How many samples a pixel has, which smooths
//! the edges of bricks: more costs a graphics card little and a processor a
//! great deal. How many times smaller each way than the picture the scene
//! is drawn and then stretched over it: a quarter of the pixels is a
//! quarter of the work for a processor, at the cost of a coarser picture.
//! Whether bricks cast shadows, and whether those shadows are soft. Whether
//! corners are darkened by ambient occlusion. And whether plastic has its
//! sheen.
//!
//! What the card can do is found when it is opened ([`Allowed::of`]): the
//! sample counts it can draw into the picture's format and the depth's,
//! whether it draws on the processor, where what costs every pixel time
//! is off unless it is asked for, and whether its shadows are slow.

use crate::Gpu;

/// The depth format of the picture, which a sample count must suit too.
const DEPTH: wgpu::TextureFormat = crate::pipelines::DEPTH;

/// What the picture is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graphics {
    /// How many samples a pixel has: 1, 2, 4 or 8, as the card offers.
    pub samples: u32,
    /// How many times smaller each way than the picture the scene is
    /// drawn: 1 for the picture's own size, up to [`MOST_SHRINK`].
    pub shrink: u32,
    /// Whether bricks cast shadows.
    pub shadows: bool,
    /// Whether shadows are sharp near what casts them and softer farther
    /// away (see `sunlight` in `shaders/common.wgsl`). Only with shadows.
    pub soft_shadows: bool,
    /// Whether the light from round the build is darkened where surfaces
    /// meet, in corners and under overhangs (see `occlusion.rs`).
    pub occlusion: bool,
    /// Whether plastic reflects a little light, as real plastic does (see
    /// `plastic` in `shaders/materials.wgsl`); without it, it is lit matt.
    pub sheen: bool,
}

/// The most times smaller each way the scene may be drawn: a sixteenth of
/// the pixels, past which a form is too coarse to work on.
pub const MOST_SHRINK: u32 = 4;

/// The sample counts any card might offer, fewest first.
const SAMPLE_COUNTS: [u32; 4] = [1, 2, 4, 8];

/// What a card can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Allowed {
    /// The sample counts it can draw, fewest first; 1 always.
    pub samples: Vec<u32>,
    /// Whether it draws on the processor, where each pixel costs time.
    pub software: bool,
    /// Whether shadows make its frames many times slower, so that they are
    /// off unless asked for. Windows' software renderer, WARP, is: shadows
    /// made a frame of a sphere at 1600 by 900 take about 165 ms where it
    /// took 11. Mesa's lavapipe, on the processor too, is not: 5 ms
    /// without, 5 to 7 with. Why WARP is slow is not known: a shadow map a
    /// sixteenth the size and a read with no blending were each no quicker.
    pub slow_shadows: bool,
    /// Whether it is a graphics card of its own, apart from the processor,
    /// which has time to spare for smoothing.
    pub discrete: bool,
}

impl Allowed {
    /// What the card can do, drawing pictures of `format`.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat) -> Allowed {
        let samples =
            SAMPLE_COUNTS.into_iter().filter(|n| *n == 1 || gpu.samples(*n, format, DEPTH));
        Allowed {
            samples: samples.collect(),
            software: gpu.software(),
            slow_shadows: gpu.software() && gpu.adapter.get_info().backend == wgpu::Backend::Dx12,
            discrete: gpu.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu,
        }
    }

    /// The best for this card: the scene at the picture's size, and as
    /// many samples a pixel as it can
    /// spare: on a graphics card of its own the most it offers up to eight,
    /// on graphics built into the processor up to four, and drawing on the
    /// processor one. One sample is what keeps the processor up: one cube
    /// on Windows' software renderer takes 11 ms a frame at 1600 by 900,
    /// where four took 50. Drawing the scene half as large each way would
    /// save another 6 ms, too little for how much coarser it looks.
    /// Shadows wherever they are not slow (see [`Allowed::slow_shadows`]).
    /// Soft shadows, ambient occlusion and plastic's sheen on a graphics
    /// card, and not on the processor, where each costs every pixel time.
    pub fn best(&self) -> Graphics {
        let most = match (self.software, self.discrete) {
            (true, _) => 1,
            (false, true) => 8,
            (false, false) => 4,
        };
        let samples = self.samples.iter().copied().filter(|n| *n <= most).max().unwrap_or(1);
        let card = !self.software;
        Graphics {
            samples,
            shrink: 1,
            shadows: !self.slow_shadows,
            soft_shadows: card,
            occlusion: card,
            sheen: card,
        }
    }

    /// `asked`, held to what the card can do: the most samples it offers
    /// up to those asked for, the shrink within its range, and soft shadows
    /// only with shadows.
    pub fn hold(&self, asked: Graphics) -> Graphics {
        let samples = self.samples.iter().copied().filter(|n| *n <= asked.samples).max();
        Graphics {
            samples: samples.unwrap_or(1),
            shrink: asked.shrink.clamp(1, MOST_SHRINK),
            shadows: asked.shadows,
            soft_shadows: asked.soft_shadows && asked.shadows,
            occlusion: asked.occlusion,
            sheen: asked.sheen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graphics(samples: u32, shrink: u32, shadows: bool) -> Graphics {
        Graphics { samples, shrink, shadows, soft_shadows: shadows, occlusion: true, sheen: true }
    }

    #[test]
    fn what_is_asked_is_held_to_what_the_card_can_do() {
        let card = Allowed {
            samples: vec![1, 2, 4],
            software: false,
            discrete: false,
            slow_shadows: false,
        };
        let best = card.best();
        assert_eq!(best, graphics(4, 1, true));
        // A card of its own takes the most it offers, up to eight.
        let own = Allowed { samples: vec![1, 2, 4, 8], discrete: true, ..card.clone() };
        assert_eq!(own.best().samples, 8);
        let built_in = Allowed { discrete: false, ..own.clone() };
        assert_eq!(built_in.best().samples, 4);
        assert_eq!(card.hold(graphics(8, 9, true)), graphics(4, MOST_SHRINK, true));
        assert_eq!(card.hold(graphics(3, 0, false)), graphics(2, 1, false));
        // Soft shadows are shadows made soft: with none, there are none.
        let asked = Graphics { shadows: false, ..graphics(4, 1, true) };
        assert!(!card.hold(asked).soft_shadows);
        // Windows' software renderer: no samples to spare, and none of
        // shadows, soft shadows, occlusion or sheen unless asked for; each
        // asked for is drawn.
        let warp =
            Allowed { samples: vec![1, 4], software: true, discrete: false, slow_shadows: true };
        let plain = Graphics { occlusion: false, sheen: false, ..graphics(1, 1, false) };
        assert_eq!(warp.best(), plain);
        let asked = warp.hold(graphics(4, 1, true));
        assert_eq!(
            asked,
            Graphics { samples: 4, ..graphics(4, 1, true) },
            "asked for, it is drawn"
        );
        // Mesa's lavapipe: on the processor too, but its shadows are quick,
        // so they are on; the rest is as WARP's.
        let lavapipe = Allowed { slow_shadows: false, ..warp };
        assert_eq!(lavapipe.best(), Graphics { shadows: true, ..plain });
    }
}
