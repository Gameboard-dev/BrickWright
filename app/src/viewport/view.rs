//! The view's geometry: between the screen and the world.
//!
//! Handles, rulers and picking all need the same two things: where a point
//! of the world is on the screen, and which ray of the world a point of the
//! screen looks along. Both come from the camera's one matrix.

use brickwright_render::glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
use brickwright_render::Camera;

/// The camera's view of a screen of some size, in points.
#[derive(Clone, Copy)]
pub struct View {
    to_clip: Mat4,
    from_clip: Mat4,
    size: Vec2,
    pub eye: Vec3,
}

impl View {
    pub fn new(camera: &Camera, size: Vec2) -> View {
        let to_clip = camera.view_proj(size.x / size.y.max(1.0));
        View { to_clip, from_clip: to_clip.inverse(), size, eye: camera.eye }
    }

    /// Where a point of the world is on the screen, or `None` if it is
    /// behind the camera.
    pub fn on_screen(&self, world: Vec3) -> Option<Vec2> {
        let clip = self.to_clip * world.extend(1.0);
        (clip.w > 0.0).then(|| {
            let ndc = clip.xy() / clip.w;
            Vec2::new((ndc.x * 0.5 + 0.5) * self.size.x, (0.5 - ndc.y * 0.5) * self.size.y)
        })
    }

    /// How many microbricks one point of the screen is across at a place
    /// in the world: what is drawn a set size on the screen is that many
    /// times this in the world there.
    pub fn span(&self, world: Vec3) -> f32 {
        // Up the screen, a microbrick at depth w covers `up / w` of the
        // half-height, where `up` is how long the matrix's second row is.
        let up = self.to_clip.row(1).xyz().length();
        (self.to_clip * world.extend(1.0)).w * 2.0 / (up * self.size.y)
    }

    /// The direction a point of the screen looks along, from the eye.
    pub fn ray(&self, screen: Vec2) -> Vec3 {
        let ndc = Vec2::new(screen.x / self.size.x * 2.0 - 1.0, 1.0 - screen.y / self.size.y * 2.0);
        // Depth runs from 1 at the camera towards 0 far away; any depth
        // between gives a point on the ray.
        let far = self.from_clip * ndc.extend(0.5).extend(1.0);
        (far.xyz() / far.w - self.eye).normalize()
    }

    /// Where the ray through a point of the screen comes nearest to a line
    /// of the world, as a distance along the line from `on_line`. This is
    /// how a handle follows the mouse along its axis.
    pub fn along(&self, screen: Vec2, on_line: Vec3, axis: Vec3) -> f32 {
        let ray = self.ray(screen);
        // The nearest points of two lines: where the line between them is
        // at right angles to both.
        let between = on_line - self.eye;
        let (a, b, c) = (axis.dot(axis), axis.dot(ray), ray.dot(ray));
        let (d, e) = (axis.dot(between), ray.dot(between));
        let denominator = a * c - b * b;
        if denominator.abs() < 1e-6 {
            return 0.0;
        }
        (b * e - c * d) / denominator
    }

    /// Where the ray through a point of the screen meets the plane through
    /// `point` with the normal `normal`, if it does in front of the eye.
    pub fn on_plane(&self, screen: Vec2, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let ray = self.ray(screen);
        let facing = ray.dot(normal);
        let t = (point - self.eye).dot(normal) / facing;
        (facing.abs() > 1e-6 && t > 0.0).then(|| self.eye + ray * t)
    }

    /// Where the ray through a point of the screen meets the level plane at
    /// height `z`, if it does.
    pub fn on_level(&self, screen: Vec2, z: f32) -> Option<Vec3> {
        self.on_plane(screen, Vec3::new(0.0, 0.0, z), Vec3::Z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        let camera = Camera::orbit(Vec3::new(3.0, -2.0, 5.0), 0.7, 0.5, 120.0);
        View::new(&camera, Vec2::new(1280.0, 720.0))
    }

    #[test]
    fn a_point_seen_on_the_screen_is_on_the_ray_through_it() {
        let view = view();
        for world in [Vec3::ZERO, Vec3::new(20.0, -30.0, 4.0), Vec3::new(-15.0, 8.0, 40.0)] {
            let screen = view.on_screen(world).expect("in front of the camera");
            let to_point = (world - view.eye).normalize();
            assert!(view.ray(screen).dot(to_point) > 0.99999, "{world:?}");
        }
        // The target is in the middle of the screen.
        let middle = view.on_screen(Vec3::new(3.0, -2.0, 5.0)).unwrap();
        assert!((middle - Vec2::new(640.0, 360.0)).length() < 0.5, "{middle:?}");
    }

    #[test]
    fn the_mouse_finds_its_place_along_an_axis_and_on_the_ground() {
        let view = view();
        let on_line = Vec3::new(1.0, 2.0, 3.0);
        for distance in [-12.0, 0.0, 7.5] {
            let screen = view.on_screen(on_line + Vec3::Z * distance).unwrap();
            assert!((view.along(screen, on_line, Vec3::Z) - distance).abs() < 0.01, "{distance}");
        }
        let ground = Vec3::new(14.0, -9.0, 2.0);
        let found = view.on_level(view.on_screen(ground).unwrap(), 2.0).unwrap();
        assert!((found - ground).length() < 0.01, "{found:?}");
    }
}
