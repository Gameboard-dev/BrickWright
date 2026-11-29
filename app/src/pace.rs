//! The pace of frames while something in view moves, as a hologram's bands
//! do, and the time those frames show it at.
//!
//! Motion looks smooth when each frame moves it by as much as the time the
//! frame before it stayed on the screen. A screen shows a new frame only at
//! a refresh, so the time each frame stays up is a whole number of
//! refreshes. Two things used to break that. Frames were drawn on a timer
//! 30 times a second, counted from the end of the frame before, so they
//! came a little slower than every second refresh of a 60 Hz screen: most
//! stayed up for two refreshes and now and then one for three, and on a
//! 144 Hz screen they stayed up for four and five refreshes in turn. And
//! each frame took its time from the clock when it was drawn, so it moved
//! by however long the timer happened to take, never by the time it would
//! stay up.
//!
//! So there are two ways to pace frames, [`Way::Screen`] and
//! [`Way::Timer`]. Either way the time moves in whole steps of one
//! [`Pace::period`], never by what the clock says between frames. It is
//! kept in seconds as a 64-bit float, taken round the minute the moving
//! looks repeat in ([`MOVES_EVERY`]): a 32-bit float of the seconds since
//! the window opened holds them only to 8 ms after a day, which is a
//! quarter of a frame at 30 a second.

use brickwright_render::MOVES_EVERY;
use std::time::Duration;
use web_time::Instant;

/// How frames are paced while something moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// A frame at every refresh of the screen: the next is asked for as
    /// soon as one is done, and handing the card a frame waits while the
    /// card already holds two that the screen has yet to show (wgpu's
    /// `desired_maximum_frame_latency`), so the screen sets the pace. The
    /// time moves on by as many refreshes as passed since the frame before,
    /// at least one, since every frame shown stays up for one at least.
    /// https://docs.rs/wgpu/30.0.2/wgpu/struct.SurfaceConfiguration.html#structfield.desired_maximum_frame_latency
    Screen,
    /// A frame at every tick of a clock that ticks once a period, counted
    /// from when the window opened, for frames that don't wait for the
    /// screen. A frame is shown at the tick nearest when it is drawn, so
    /// that the time is the same however late the timer wakes, and a frame
    /// drawn between ticks for some other reason (the pointer moved) shows
    /// the tick nearest it.
    Timer,
}

/// The pace of frames, and the time of what moves.
pub struct Pace {
    pub way: Way,
    /// One step of the time, in seconds: a refresh of the screen, or a
    /// tick of the timer.
    pub period: f64,
    /// When the window opened, which the timer's ticks count from.
    opened: Instant,
    /// When the last frame was drawn.
    last: Instant,
    /// The time of what moves, in seconds, from 0 up to [`MOVES_EVERY`].
    time: f64,
}

impl Pace {
    pub fn new(opened: Instant) -> Pace {
        Pace { way: Way::Screen, period: 1.0 / 60.0, opened, last: opened, time: 0.0 }
    }

    /// The time to draw what moves at, for a frame begun at `at`, in
    /// seconds from 0 up to [`MOVES_EVERY`].
    pub fn time_at(&mut self, at: Instant) -> f32 {
        let period = self.period;
        self.time = match self.way {
            Way::Screen => {
                let refreshes = ((at - self.last).as_secs_f64() / period).round().max(1.0);
                self.time + refreshes * period
            }
            Way::Timer => self.tick(at) as f64 * period,
        }
        .rem_euclid(MOVES_EVERY as f64);
        self.last = at;
        self.time as f32
    }

    /// The tick of the timer nearest `at`, counted from when the window
    /// opened.
    fn tick(&self, at: Instant) -> u64 {
        ((at - self.opened).as_secs_f64() / self.period).round() as u64
    }

    /// How long after `now`, when a frame has been drawn, the next is
    /// due: at once on [`Way::Screen`], which the screen holds back, and
    /// at the next tick on [`Way::Timer`].
    pub fn wait(&self, now: Instant) -> Duration {
        match self.way {
            Way::Screen => Duration::ZERO,
            Way::Timer => {
                let since = (now - self.opened).as_secs_f64() / self.period;
                let next = (since.floor() + 1.0) * self.period;
                Duration::from_secs_f64(next).saturating_sub(now - self.opened)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of frames as a screen refreshing `hz` times a second shows
    /// them: for each, the refresh it is shown at and when it was begun,
    /// up to `late` seconds after the refresh before it. Some refreshes
    /// are passed over, as when a frame takes too long. The run begins
    /// `from` seconds after the window opened. Made from `seed`, so that
    /// each run is the same each time.
    fn run(seed: u64, hz: f64, late: f64, from: f64) -> Vec<(u64, f64)> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let first = (from * hz).round() as u64;
        let mut refresh = first;
        (0..400)
            .map(|_| {
                refresh += if next() < 0.1 { 2 } else { 1 };
                (refresh, refresh as f64 / hz + next() * late)
            })
            .collect()
    }

    /// The change of the time from one frame to the next, taken round the
    /// minute, so that a frame just after the minute begins again is a
    /// small step on from the one just before it.
    fn step(from: f32, to: f32) -> f64 {
        (to as f64 - from as f64).rem_euclid(MOVES_EVERY as f64)
    }

    /// What moves moves by as long as each frame stays on the screen: on a
    /// screen of 60 and of 144 Hz, frames begun up to a third of a refresh
    /// late and some refreshes passed over, across the minute's end where
    /// the time begins again, and after a day open. Each frame moves it by
    /// the refreshes since the frame before, to a tenth of a millisecond.
    #[test]
    fn what_moves_moves_by_the_time_each_frame_is_shown() {
        // The seed, the screen's rate, when the run begins, and whether it
        // runs past the end of a minute.
        let runs = [
            (1, 60.0, 55.0, true),
            (2, 144.0, 58.0, true),
            (3, 60.0, 86_400.0 - 3.0, true),
            (4, 59.94, 0.5, false),
        ];
        for (seed, hz, from, crosses) in runs {
            let opened = Instant::now();
            let mut pace = Pace::new(opened);
            pace.period = 1.0 / hz;
            let frames = run(seed, hz, 0.3 / hz, from);
            let times: Vec<(u64, f32)> = frames
                .iter()
                .map(|&(refresh, at)| (refresh, pace.time_at(opened + Duration::from_secs_f64(at))))
                .collect();
            let wrapped = times.windows(2).any(|w| w[1].1 < w[0].1);
            assert_eq!(wrapped, crosses, "whether the run crosses the minute's end");
            for pair in times.windows(2) {
                let ((before, from), (after, to)) = (pair[0], pair[1]);
                let shown = (after - before) as f64 / hz;
                let moved = step(from, to);
                assert!(
                    (moved - shown).abs() < 1e-4,
                    "{hz} Hz at {from} s: shown {shown} s, moved {moved} s"
                );
            }
        }
    }

    /// On the timer, a frame shows the tick nearest when it is begun,
    /// however late the timer wakes, and the next is due at the next tick.
    #[test]
    fn on_the_timer_each_frame_shows_its_tick() {
        let opened = Instant::now();
        let mut pace = Pace::new(opened);
        (pace.way, pace.period) = (Way::Timer, 1.0 / 30.0);
        let mut ticks = Vec::new();
        for (tick, late) in [(1, 0.002), (2, 0.0), (3, 0.009), (5, 0.001), (1800, 0.004)] {
            let at = opened + Duration::from_secs_f64(tick as f64 / 30.0 + late);
            ticks.push((tick, pace.time_at(at)));
            let wait = pace.wait(at).as_secs_f64();
            assert!((wait - (1.0 / 30.0 - late)).abs() < 1e-6, "due at the next tick: {wait}");
        }
        for pair in ticks.windows(2) {
            let ((before, from), (after, to)) = (pair[0], pair[1]);
            let shown = (after - before) as f64 / 30.0;
            assert!((step(from, to) - shown.rem_euclid(60.0)).abs() < 1e-4);
        }
    }
}
