//! The camera's controls: it orbits a point, and the point can fly.

use brickwright_render::glam::Vec3;
use brickwright_render::Camera;

/// A camera on a sphere round `target`.
#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    pub target: Vec3,
    /// Radians round the z axis.
    pub turn: f32,
    /// Radians above the ground.
    pub tilt: f32,
    pub distance: f32,
}

impl Orbit {
    /// The steepest tilt, just short of straight up or down, where "up on
    /// the screen" would stop meaning anything.
    const STEEPEST: f32 = 1.55;

    /// How many of a box's diagonals away the camera stands to take the
    /// whole box in: the ball round the box just fits the view's height.
    const FITS: f32 = 1.3;

    /// A camera that takes in the box from `low` to `high`. `view` is the
    /// `--view` argument: degrees of turn and tilt, and the distance as a
    /// multiple of the one that just fits the box in.
    pub fn framing(low: Vec3, high: Vec3, view: [f32; 3]) -> Orbit {
        Orbit {
            target: (low + high) / 2.0,
            turn: view[0].to_radians(),
            tilt: view[1].to_radians().clamp(-Self::STEEPEST, Self::STEEPEST),
            distance: (high - low).length().max(1.0) * Self::FITS * view[2],
        }
    }

    pub fn camera(&self) -> Camera {
        Camera::orbit(self.target, self.turn, self.tilt, self.distance)
    }

    /// Turns by a drag of `dx`, `dy` pixels.
    pub fn turn_by(&mut self, dx: f32, dy: f32) {
        self.turn -= dx * 0.006;
        self.tilt = (self.tilt + dy * 0.006).clamp(-Self::STEEPEST, Self::STEEPEST);
    }

    /// Moves nearer (positive) or farther by wheel notches.
    pub fn zoom_by(&mut self, notches: f32) {
        self.distance = (self.distance * 0.88f32.powf(notches)).clamp(2.0, 200_000.0);
    }

    /// Moves the target `right`, `forward` and `up`, each as a fraction of
    /// the distance, so a step looks the same size at any zoom. Forward is
    /// along the ground, whatever the tilt.
    pub fn move_by(&mut self, right: f32, forward: f32, up: f32) {
        let (sin, cos) = self.turn.sin_cos();
        let ahead = Vec3::new(-cos, -sin, 0.0);
        let aside = Vec3::new(-sin, cos, 0.0);
        self.target += self.distance * (aside * right + ahead * forward + Vec3::Z * up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_is_away_from_the_camera_and_right_is_to_its_right() {
        let mut orbit = Orbit::framing(Vec3::ZERO, Vec3::splat(10.0), [40.0, 30.0, 1.0]);
        let before = orbit.camera();
        let look = before.target - before.eye;
        orbit.move_by(0.0, 0.5, 0.0);
        let ahead = orbit.target - before.target;
        assert!(ahead.z.abs() < 1e-4, "forward stays on the ground");
        assert!(ahead.dot(look) > 0.0);
        orbit.move_by(0.5, 0.0, 0.0);
        let aside = orbit.target - before.target - ahead;
        assert!(look.cross(Vec3::Z).dot(aside) > 0.0);
    }
}
