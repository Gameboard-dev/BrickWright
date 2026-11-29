//! The camera's controls: the camera is flown.
//!
//! It turns where it stands, slides sideways, and flies the way it looks.
//! There is no point it circles: such a point is left behind when the
//! forms are moved, and makes the camera's speed depend on how far off the
//! point happens to be.
//!
//! Its direction is kept as a heading about the upright and a tilt from
//! level. The tilt stops at straight up and straight down: a camera that
//! went on over onto its back turned the world upside down, and the drags
//! that move and turn forms then went the wrong way. Its own "up" is
//! worked out from the two and is not fixed at the world's: with a fixed
//! up, a view straight up or down would have no way to tell left from
//! right.

use brickwright_render::Camera;
use brickwright_render::glam::Vec3;

/// Its usual speed, in microbricks a second, and how many times faster it
/// goes with Shift held: across a large build in a few seconds.
const SPEED: f32 = 80.0;
const FAST: f32 = 4.0;
/// Radians turned for each point the mouse moves.
const TURN: f32 = 0.005;
/// How long it takes to come most of the way to its speed, and to rest
/// again, in seconds. Long enough that a start is seen as a start and not
/// as a jump; short enough that the camera does not feel to drift.
const EASE: f32 = 0.07;
/// The speed below which a camera coming to rest is at rest, in
/// microbricks a second.
const REST: f32 = 0.5;
/// How much of the way to what the pointer is on one notch of the wheel
/// goes.
const NOTCH: f32 = 0.12;

#[derive(Clone, Copy, Debug)]
pub struct Fly {
    pub eye: Vec3,
    /// Which way it looks: radians round the upright from +x, and radians
    /// up from level.
    pub heading: f32,
    pub tilt: f32,
    /// How fast it is flying, in microbricks a second. Zero at rest.
    velocity: Vec3,
    /// The middle of what it was framed on, which [`Fly::swing`] turns it
    /// round.
    pivot: Vec3,
}

impl Fly {
    /// How many of a box's diagonals away the camera stands to take the
    /// whole box in: the ball round the box just fits the view's height.
    pub const FITS: f32 = 1.3;

    /// A camera that takes in the box from `low` to `high`. `view` is the
    /// `--view` argument: degrees round the box and above the ground that
    /// the camera stands at, and its distance as a multiple of the one
    /// that just fits the box in.
    pub fn framing(low: Vec3, high: Vec3, view: [f32; 3]) -> Fly {
        let pivot = (low + high) / 2.0;
        // It looks back at the box from where it stands: the other way
        // round, and down by as much as it stands up.
        let (heading, tilt) = (view[0].to_radians() + std::f32::consts::PI, -view[1].to_radians());
        let distance = (high - low).length().max(1.0) * Self::FITS * view[2];
        let mut fly = Fly { eye: pivot, heading, tilt, velocity: Vec3::ZERO, pivot };
        fly.eye -= fly.facing().0 * distance;
        fly
    }

    /// A camera at `view` degrees round and above, as `--view` gives them,
    /// that takes in every one of `points` and no more: its middle is the
    /// middle of where they fall across the picture and up it, and it
    /// stands as near as lets the nearest of them in, `MARGIN` clear of
    /// the picture's edge. The picture is square. A form's picture is
    /// taken so: framed on its bricks, not on its box, it fills the
    /// picture whatever its shape.
    pub fn fitting(points: &[Vec3], view: [f32; 2]) -> Fly {
        const MARGIN: f32 = 1.06;
        let (heading, tilt) = (view[0].to_radians() + std::f32::consts::PI, -view[1].to_radians());
        let mut fly =
            Fly { eye: Vec3::ZERO, heading, tilt, velocity: Vec3::ZERO, pivot: Vec3::ZERO };
        let (ahead, up) = fly.facing();
        let right = ahead.cross(up);
        // Each point across, up and along the way it looks.
        let on = |point: &Vec3| Vec3::new(right.dot(*point), up.dot(*point), ahead.dot(*point));
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        for point in points {
            (low, high) = (low.min(on(point)), high.max(on(point)));
        }
        let mut middle = (low + high) / 2.0;
        // A point a way across, or up, from the middle, and so far nearer
        // than it, is in the picture if the camera is far enough back for
        // the half of the field of view to reach it.
        let reach = (Camera::FOV / 2.0).tan() / MARGIN;
        let back = |middle: Vec3| {
            points.iter().fold(1.0f32, |back, point| {
                let off = on(point) - middle;
                back.max(off.x.abs().max(off.y.abs()) / reach - off.z)
            })
        };
        // Seen in perspective what is nearer looks larger, so the points
        // are not even about their middle in the picture: the middle is
        // moved, a few times over, by as far off the picture's middle as
        // the camera sees them.
        for _ in 0..4 {
            let far = back(middle);
            let mut seen = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
            for point in points {
                let off = on(point) - middle;
                let (x, y) = (off.x / (far + off.z), off.y / (far + off.z));
                seen = [seen[0].min(x), seen[1].max(x), seen[2].min(y), seen[3].max(y)];
            }
            middle.x += (seen[0] + seen[1]) / 2.0 * far;
            middle.y += (seen[2] + seen[3]) / 2.0 * far;
        }
        fly.pivot = right * middle.x + up * middle.y + ahead * middle.z;
        fly.eye = fly.pivot - ahead * back(middle);
        fly
    }

    /// The direction it looks in, and which way is up for it: a quarter
    /// turn of tilt further on.
    fn facing(&self) -> (Vec3, Vec3) {
        let (sin, cos) = self.heading.sin_cos();
        let at = |tilt: f32| Vec3::new(cos * tilt.cos(), sin * tilt.cos(), tilt.sin());
        (at(self.tilt), at(self.tilt + std::f32::consts::FRAC_PI_2))
    }

    pub fn camera(&self) -> Camera {
        let (view, up) = self.facing();
        Camera { eye: self.eye, target: self.eye + view, up, fov: Camera::FOV }
    }

    /// Turns it where it stands by a drag of `dx`, `dy` points. Its tilt
    /// stops at straight up and straight down, however far the drag goes
    /// on (see the top of this file).
    pub fn turn_by(&mut self, dx: f32, dy: f32) {
        const STRAIGHT: f32 = std::f32::consts::FRAC_PI_2;
        self.heading -= TURN * dx;
        self.tilt = (self.tilt - TURN * dy).clamp(-STRAIGHT, STRAIGHT);
    }

    /// Slides it sideways and up and down by a drag of `dx`, `dy` points
    /// on a screen `height` points high, so that a point `depth` away
    /// stays under the pointer.
    pub fn slide_by(&mut self, dx: f32, dy: f32, depth: f32, height: f32) {
        let (view, up) = self.facing();
        // How much of the world one point of the screen covers at `depth`.
        let scale = depth * 2.0 * (Camera::FOV / 2.0).tan() / height.max(1.0);
        self.eye += (up * dy - view.cross(up) * dx) * scale;
    }

    /// Moves it nearer (positive) or farther by wheel notches, along
    /// `towards`, to something `depth` away.
    pub fn zoom_by(&mut self, notches: f32, towards: Vec3, depth: f32) {
        self.eye += towards * depth * (1.0 - (1.0 - NOTCH).powf(notches));
    }

    /// Flies it for a frame of `seconds`. `wish` is the keys held: right,
    /// forward and up, each -1, 0 or 1. Forward is the way the camera
    /// looks, tilt and all, so that looking at something and flying forward
    /// goes to it; right is level; up is straight up.
    ///
    /// It eases to its speed and to rest. Returns whether it is still
    /// moving, which is whether another frame must follow at once.
    pub fn fly(&mut self, wish: [f32; 3], fast: bool, seconds: f32) -> bool {
        let (view, up) = self.facing();
        let right = view.cross(up);
        let level = Vec3::new(right.x, right.y, 0.0).normalize_or_zero();
        let way = (level * wish[0] + view * wish[1] + Vec3::Z * wish[2]).normalize_or_zero();
        let wanted = way * SPEED * if fast { FAST } else { 1.0 };
        if wanted == Vec3::ZERO && self.velocity == Vec3::ZERO {
            return false;
        }
        // From rest, the time since the last frame is how long the camera
        // sat still, not how long it has flown: it counts for nothing.
        let seconds = if self.velocity == Vec3::ZERO { 0.0 } else { seconds };
        // The speed closes on the one wanted by the same share in the same
        // time, whatever the frame rate.
        // https://en.wikipedia.org/wiki/Exponential_smoothing
        self.velocity += (wanted - self.velocity) * (1.0 - (-seconds / EASE).exp());
        if wanted == Vec3::ZERO && self.velocity.length() < REST {
            self.velocity = Vec3::ZERO;
            return false;
        }
        // The least speed that is not rest, so that the next frame counts.
        if self.velocity == Vec3::ZERO {
            self.velocity = way * REST;
        }
        self.eye += self.velocity * seconds;
        true
    }

    /// Turns it round the middle of what it was framed on, by an angle in
    /// radians: for measuring frames while every side goes by.
    pub fn swing(&mut self, by: f32) {
        let (sin, cos) = by.sin_cos();
        let from = self.eye - self.pivot;
        self.eye = self.pivot
            + Vec3::new(from.x * cos - from.y * sin, from.x * sin + from.y * cos, from.z);
        self.heading += by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_render::glam::Vec2;

    /// Fitted to the corners of a thin arch seen from a corner, the camera
    /// has every corner in the picture, and the picture's middle is the
    /// middle of where they fall in it, to within a hundredth of it.
    #[test]
    fn a_fitted_picture_is_full_and_centred() {
        let corners: Vec<Vec3> = (0..8)
            .map(|c| {
                Vec3::new([-24.0, 24.0][c & 1], [-3.0, 3.0][c >> 1 & 1], [0.0, 34.0][c >> 2 & 1])
            })
            .collect();
        for view in [[-70.0, 35.0], [-45.0, 35.0], [0.0, 0.0], [30.0, 80.0]] {
            let fly = Fly::fitting(&corners, view);
            let seen = crate::view::View::new(&fly.camera(), Vec2::splat(200.0));
            let at: Vec<_> =
                corners.iter().map(|c| seen.on_screen(*c).expect("in front")).collect();
            let (low, high) =
                at.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(l, h), p| {
                    (l.min(*p), h.max(*p))
                });
            assert!(
                low.min_element() >= 0.0 && high.max_element() <= 200.0,
                "{view:?}: {low} {high}"
            );
            let middle = (low + high) / 2.0;
            assert!((middle.x - 100.0).abs() < 2.0, "{view:?}: across {middle}");
            assert!(
                (middle.y - 100.0).abs() < 2.0 || (high.y - low.y) < (high.x - low.x),
                "{view:?}: up {middle}"
            );
        }
    }

    fn fly() -> Fly {
        Fly::framing(Vec3::ZERO, Vec3::splat(10.0), [40.0, 30.0, 1.0])
    }

    #[test]
    fn it_starts_looking_at_the_middle_of_the_box_from_above() {
        let fly = fly();
        let (view, up) = fly.facing();
        let to_middle = (Vec3::splat(5.0) - fly.eye).normalize();
        assert!(view.dot(to_middle) > 0.9999 && fly.eye.z > 5.0, "{fly:?}");
        assert!(up.z > 0.0 && view.dot(up).abs() < 1e-5);
    }

    #[test]
    fn forward_is_the_way_it_looks_and_right_is_level() {
        let mut camera = fly();
        let (start, view) = (camera.eye, camera.facing().0);
        // From rest, the first frame only starts it.
        assert!(camera.fly([0.0, 1.0, 0.0], false, 0.016) && camera.eye == start);
        camera.fly([0.0, 1.0, 0.0], false, 0.016);
        assert!((camera.eye - start).normalize().dot(view) > 0.9999, "tilt and all");
        let mut camera = fly();
        for _ in 0..3 {
            camera.fly([1.0, 0.0, 0.0], false, 0.016);
        }
        let aside = camera.eye - start;
        assert!(aside.z.abs() < 1e-4 && view.cross(Vec3::Z).dot(aside) > 0.0, "{aside:?}");
    }

    #[test]
    fn it_eases_to_its_speed_and_to_rest_and_shift_is_four_times_as_fast() {
        let mut camera = fly();
        let mut steps = Vec::new();
        for _ in 0..120 {
            let before = camera.eye;
            camera.fly([0.0, 1.0, 0.0], false, 0.01);
            steps.push((camera.eye - before).length());
        }
        assert!(
            steps.windows(2).all(|pair| pair[1] >= pair[0]),
            "never slower while a key is held"
        );
        assert!(steps[1] < 0.2 * steps[119], "it starts gently: {} of {}", steps[1], steps[119]);
        assert!((steps[119] / 0.01 - SPEED).abs() < 0.5, "and reaches its speed");
        // A long frame after rest is not a long stride.
        let mut late = fly();
        late.fly([0.0, 1.0, 0.0], false, 0.1);
        assert_eq!(late.eye, fly().eye);
        // Let go, it comes to rest and says so.
        let mut frames = 0;
        while camera.fly([0.0; 3], false, 0.01) {
            frames += 1;
            assert!(frames < 100, "it never came to rest");
        }
        assert!(frames > 3, "it does not stop dead");
        assert!(
            !camera.fly([0.0; 3], false, 0.01),
            "at rest, nothing moves and no frame is asked for"
        );

        let mut fast = fly();
        for _ in 0..120 {
            fast.fly([0.0, 1.0, 0.0], true, 0.01);
        }
        assert!((fast.velocity.length() - SPEED * FAST).abs() < 2.0);
    }

    #[test]
    fn it_stops_at_straight_up_and_down_and_the_hand_leads() {
        // Dragged up and up, or down and down, it stops looking straight up
        // or straight down, never on its back: its up never points down.
        for (dy, straight) in [(-10.0, Vec3::Z), (10.0, -Vec3::Z)] {
            let mut camera = fly();
            for _ in 0..200 {
                camera.turn_by(0.0, dy);
                let (view, up) = camera.facing();
                assert!(view.dot(up).abs() < 1e-5 && (up.length() - 1.0).abs() < 1e-5);
                assert!(up.z > -1e-5, "on its back: up is {up}");
            }
            assert!(camera.facing().0.dot(straight) > 1.0 - 1e-5, "{}", camera.tilt);
            // Straight up or down, a drag sideways turns its heading as it
            // does level, so the turn carries on smoothly as it tilts back.
            let heading = camera.heading;
            camera.turn_by(10.0, 0.0);
            assert_eq!(camera.heading, heading - TURN * 10.0);
            // And a drag back the other way tilts it back at once.
            camera.turn_by(0.0, -dy);
            assert!(camera.facing().0.dot(straight) < 1.0 - 1e-5);
        }
        // Level, a drag to the right turns the view to the right.
        let mut level = fly();
        let right = level.facing().0.cross(level.facing().1);
        let before = level.facing().0;
        level.turn_by(10.0, 0.0);
        assert!((level.facing().0 - before).dot(right) > 0.0);
    }

    #[test]
    fn a_slide_keeps_what_was_grabbed_under_the_pointer() {
        let mut camera = fly();
        let (view, up) = camera.facing();
        let (start, depth, height) = (camera.eye, 50.0, 800.0);
        camera.slide_by(100.0, 0.0, depth, height);
        let moved = camera.eye - start;
        // The pointer went right, so the scene must: the camera goes left.
        assert!(moved.dot(view.cross(up)) < 0.0 && moved.dot(view).abs() < 1e-3);
        let wanted = 100.0 * depth * 2.0 * (Camera::FOV / 2.0).tan() / height;
        assert!((moved.length() - wanted).abs() < 1e-3);
        // The wheel goes a share of the way to what the pointer is on.
        let mut camera = fly();
        camera.zoom_by(1.0, view, 50.0);
        assert!(((camera.eye - start).length() - 50.0 * NOTCH).abs() < 1e-3);
    }

    #[test]
    fn a_swing_goes_round_the_middle_and_keeps_looking_at_it() {
        let mut camera = fly();
        let far = (camera.eye - camera.pivot).length();
        camera.swing(1.3);
        let to_middle = (camera.pivot - camera.eye).normalize();
        assert!(camera.facing().0.dot(to_middle) > 0.9999);
        assert!(((camera.eye - camera.pivot).length() - far).abs() < 1e-3);
    }
}
