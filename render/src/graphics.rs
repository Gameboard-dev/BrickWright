//! How the picture is drawn: what the editor's Graphics menu chooses among,
//! within what the card can do.
//!
//! Five things can be chosen. How many samples a pixel has, which smooths
//! the edges of bricks: more costs a graphics card little and a processor a
//! great deal. How large the scene is drawn, as a share of the picture each
//! way, before it is stretched over the picture: half each way is a quarter
//! of the pixels, a quarter of the work for a processor, at the cost of a
//! coarser picture. Whether bricks cast shadows, and whether those shadows
//! are hard or soft. Whether corners are darkened by ambient occlusion. And
//! whether plastic has its sheen.
//!
//! What the card can do is found when it is opened ([`Allowed::of`]): the
//! sample counts it can draw into the picture's format and the depth's,
//! whether it draws on the processor, where what costs every pixel time
//! is off unless it is asked for, and whether its shadows are slow.

use crate::Gpu;

/// The depth format of the picture, which a sample count must suit too.
const DEPTH: wgpu::TextureFormat = crate::scene::pipelines::DEPTH;

/// What the picture is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graphics {
    /// How many samples a pixel has: 1, 2, 4 or 8, as the card offers.
    pub samples: u32,
    /// How large the scene is drawn, in percent of the picture each way:
    /// [`FULL_SCALE`] for the picture's own size, down to [`LEAST_SCALE`]
    /// in steps of [`SCALE_STEP`].
    pub scale: u32,
    /// Whether bricks cast shadows, and of what kind.
    pub shadows: Shadows,
    /// Whether the light from round the build is darkened where surfaces
    /// meet, in corners and under overhangs (see `occlusion.rs`).
    pub occlusion: bool,
    /// Whether plastic reflects a little light, as real plastic does (see
    /// `plastic` in `shaders/scene/materials.wgsl`); without it, it is lit matt.
    pub sheen: bool,
}

/// Whether bricks cast shadows, and of what kind. One choice of three, so
/// that soft shadows without shadows can't be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shadows {
    None,
    /// Each point is in shadow or not.
    Hard,
    /// Sharp near what casts them and softer farther away (see `sunlight`
    /// in `shaders/common.wgsl`).
    Soft,
}

impl Shadows {
    /// The choices, in the order of the menu.
    pub const ALL: [Shadows; 3] = [Shadows::None, Shadows::Hard, Shadows::Soft];

    /// Whether there are shadows at all.
    pub fn cast(self) -> bool {
        self != Shadows::None
    }
}

/// The scale of the picture's own size, in percent.
pub const FULL_SCALE: u32 = 100;

/// The smallest scale the scene may be drawn at, in percent each way: a
/// sixteenth of the pixels, past which a form is too coarse to work on.
pub const LEAST_SCALE: u32 = 25;

/// The step a scale is held to, in percent: few enough steps that each
/// changes the picture visibly.
pub const SCALE_STEP: u32 = 5;

/// The sample counts any card might offer, fewest first.
const SAMPLE_COUNTS: [u32; 4] = [1, 2, 4, 8];

/// What a card can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Allowed {
    /// The sample counts it can draw, fewest first; 1 always.
    pub samples: Vec<u32>,
    /// Whether it draws on the processor, where each pixel costs time.
    pub software: bool,
    /// Whether shadows make its frames much slower, so that they are off
    /// unless asked for. Windows' software renderer, WARP, is: at 1600 by
    /// 900, shadows make a frame of the 200,000 brick landscape take 82 ms
    /// where it takes 51, and a sphere's 13 where it takes 9. Mesa's
    /// lavapipe, on the processor too, is not: 5 ms without, 5 to 7 with.
    pub slow_shadows: bool,
    /// Whether it is a graphics card of its own, apart from the processor,
    /// which has time to spare for smoothing.
    pub discrete: bool,
}

impl Allowed {
    /// What the card can do, drawing pictures of `format`.
    pub fn of(gpu: &Gpu, format: wgpu::TextureFormat) -> Allowed {
        let samples = SAMPLE_COUNTS.into_iter().filter(|n| *n == 1 || gpu.samples(*n, format, DEPTH));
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
    /// Shadows wherever they are not slow (see [`Allowed::slow_shadows`]):
    /// soft on a graphics card, and hard on the processor, where softening
    /// them costs every pixel time. Ambient occlusion and plastic's sheen on
    /// a graphics card, and not on the processor, for the same reason.
    pub fn best(&self) -> Graphics {
        let most = match (self.software, self.discrete) {
            (true, _) => 1,
            (false, true) => 8,
            (false, false) => 4,
        };
        let samples = self.samples.iter().copied().filter(|n| *n <= most).max().unwrap_or(1);
        let card = !self.software;
        let shadows = match (self.slow_shadows, card) {
            (true, _) => Shadows::None,
            (false, true) => Shadows::Soft,
            (false, false) => Shadows::Hard,
        };
        Graphics { samples, scale: FULL_SCALE, shadows, occlusion: card, sheen: card }
    }

    /// `asked`, held to what the card can do: the most samples it offers
    /// up to those asked for, and the scale within its range, at the
    /// nearest of its steps.
    pub fn hold(&self, asked: Graphics) -> Graphics {
        let samples = self.samples.iter().copied().filter(|n| *n <= asked.samples).max();
        let scale = asked.scale.clamp(LEAST_SCALE, FULL_SCALE);
        let scale = (scale + SCALE_STEP / 2) / SCALE_STEP * SCALE_STEP;
        Graphics { samples: samples.unwrap_or(1), scale, ..asked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graphics(samples: u32, scale: u32, shadows: Shadows) -> Graphics {
        Graphics { samples, scale, shadows, occlusion: true, sheen: true }
    }

    #[test]
    fn what_is_asked_is_held_to_what_the_card_can_do() {
        let card = Allowed { samples: vec![1, 2, 4], software: false, discrete: false, slow_shadows: false };
        let best = card.best();
        assert_eq!(best, graphics(4, FULL_SCALE, Shadows::Soft));
        // A card of its own takes the most it offers, up to eight.
        let own = Allowed { samples: vec![1, 2, 4, 8], discrete: true, ..card.clone() };
        assert_eq!(own.best().samples, 8);
        let built_in = Allowed { discrete: false, ..own.clone() };
        assert_eq!(built_in.best().samples, 4);
        assert_eq!(card.hold(graphics(8, 900, Shadows::Hard)), graphics(4, FULL_SCALE, Shadows::Hard));
        assert_eq!(card.hold(graphics(3, 0, Shadows::None)), graphics(2, LEAST_SCALE, Shadows::None));
        // Windows' software renderer: no samples to spare, and none of
        // shadows, occlusion or sheen unless asked for; each asked for is
        // drawn.
        let warp = Allowed { samples: vec![1, 4], software: true, discrete: false, slow_shadows: true };
        let plain = Graphics { occlusion: false, sheen: false, ..graphics(1, FULL_SCALE, Shadows::None) };
        assert_eq!(warp.best(), plain);
        let asked = graphics(4, FULL_SCALE, Shadows::Soft);
        assert_eq!(warp.hold(asked), asked, "asked for, it is drawn");
        // Mesa's lavapipe: on the processor too, but its shadows are quick,
        // so they are on, hard; the rest is as WARP's.
        let lavapipe = Allowed { slow_shadows: false, ..warp };
        assert_eq!(lavapipe.best(), Graphics { shadows: Shadows::Hard, ..plain });
    }

    /// Every scale asked for is held to one the renderer draws: within its
    /// range, on a step, and the nearest such to what was asked.
    #[test]
    fn every_scale_is_held_to_the_nearest_step_in_range() {
        let card = Allowed { samples: vec![1], software: false, discrete: false, slow_shadows: false };
        for asked in 0..=200 {
            let held = card.hold(graphics(1, asked, Shadows::None)).scale;
            assert!((LEAST_SCALE..=FULL_SCALE).contains(&held), "{asked}: {held}");
            assert_eq!(held % SCALE_STEP, 0, "{asked}: {held}");
            let wanted = asked.clamp(LEAST_SCALE, FULL_SCALE);
            assert!(held.abs_diff(wanted) <= SCALE_STEP / 2, "{asked}: {held}");
        }
    }
}
