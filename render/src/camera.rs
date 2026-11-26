//! The camera and the sun: the two views a frame is drawn from.

// wgpu's clip space is DirectX's: y up, depth 0 to 1.
use glam::camera::rh::proj::directx as proj;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec3, Vec4};

/// Where the camera is and what it looks at, in the world (z is up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    /// Which way is up in the picture. Not always the world's up: a camera
    /// tilted over backwards has its own.
    pub up: Vec3,
    /// The vertical field of view, in radians.
    pub fov: f32,
}

impl Camera {
    /// The usual vertical field of view, in radians.
    pub const FOV: f32 = 0.8;

    /// The nearest distance drawn, in microbricks.
    const NEAR: f32 = 0.5;

    /// A camera that orbits `target`: `turn` round the z axis and `tilt`
    /// above the ground, both in radians, from `distance` away.
    pub fn orbit(target: Vec3, turn: f32, tilt: f32, distance: f32) -> Camera {
        let (st, ct) = tilt.sin_cos();
        let (sy, cy) = turn.sin_cos();
        let eye = target + distance * Vec3::new(ct * cy, ct * sy, st);
        Camera { eye, target, up: Vec3::Z, fov: Self::FOV }
    }

    /// World to clip space. Depth is reversed with no far plane (1 at the
    /// near plane, towards 0 far away): a float depth buffer is then precise
    /// at every distance, so a landscape thousands of microbricks across
    /// needs no tuning of near and far.
    /// https://developer.nvidia.com/content/depth-precision-visualized
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        proj::perspective_infinite_reverse(self.fov, aspect, Self::NEAR)
            * look_at_mat4(self.eye, self.target, self.up)
    }
}

/// The sun: a direction, and the view from it that the shadow map is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The direction towards the sun.
    pub to_sun: Vec3,
}

impl Default for Sun {
    fn default() -> Sun {
        Sun { to_sun: Vec3::new(0.45, -0.6, 1.0).normalize() }
    }
}

impl Sun {
    /// World to the shadow map, fitted to the box from `low` to `high` so
    /// that every texel of the map lies on the scene.
    pub fn proj(&self, low: Vec3, high: Vec3) -> Mat4 {
        let centre = (low + high) / 2.0;
        let radius = (high - low).length() / 2.0 + 1.0;
        let view = look_at_mat4(centre + self.to_sun * radius, centre, Vec3::Z);
        // Deep enough to reach the ground behind the lowest brick, where
        // that brick's shadow falls.
        proj::orthographic(-radius, radius, -radius, radius, 0.0, 4.0 * radius) * view
    }
}

/// Whether the box from `low` to `high`, placed by `to_clip`, is wholly
/// outside the view: all eight corners beyond one edge of the screen, or all
/// behind the camera. A box that fails this may still be out of view (it is
/// a quick test, not an exact one), which only costs a draw.
pub fn out_of_view(to_clip: Mat4, low: Vec3, high: Vec3) -> bool {
    let corners: [Vec4; 8] = std::array::from_fn(|c| {
        let pick = |a: usize| if c >> a & 1 == 1 { high[a] } else { low[a] };
        to_clip * Vec4::new(pick(0), pick(1), pick(2), 1.0)
    });
    let all = |beyond: fn(Vec4) -> bool| corners.iter().all(|&c| beyond(c));
    all(|c| c.x < -c.w)
        || all(|c| c.x > c.w)
        || all(|c| c.y < -c.w)
        || all(|c| c.y > c.w)
        || all(|c| c.w < 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_in_front_are_kept_and_boxes_aside_or_behind_are_not() {
        // Looking along +x from the origin.
        let camera = Camera { eye: Vec3::ZERO, target: Vec3::X, up: Vec3::Z, fov: Camera::FOV };
        let clip = camera.view_proj(1.5);
        let unit = |at: Vec3| (at - Vec3::ONE, at + Vec3::ONE);
        let seen = |at: Vec3| !out_of_view(clip, unit(at).0, unit(at).1);
        assert!(seen(Vec3::new(50.0, 0.0, 0.0)));
        assert!(seen(Vec3::new(50.0, 20.0, 10.0)));
        assert!(!seen(Vec3::new(-50.0, 0.0, 0.0)), "behind");
        assert!(!seen(Vec3::new(50.0, 200.0, 0.0)), "far to the left");
        assert!(!seen(Vec3::new(50.0, 0.0, -200.0)), "far below");
        // A box the camera is inside is in view.
        assert!(!out_of_view(clip, Vec3::splat(-9.0), Vec3::splat(9.0)));
    }
}
