//! Resting in the background: while the window is not in use, the editor
//! lets go of the graphics card's memory that only drawing needs, so that
//! another program, such as the game, has it.
//!
//! - While the window is the one in use, nothing is let go.
//!
//! - While it is shown but another window is in use, the system keeps
//!   showing the last frame drawn. A moment after the last frame
//!   ([`SETTLE`]), the pictures that frames are drawn into and the shadow
//!   map are let go: about 160 MB at 1600 by 900 with 8 samples a pixel.
//!   A frame is still drawn when something asks for one, such as the
//!   pointer passing over the window, and it makes them again first.
//!   Nothing is drawn on time with no event: something that moves, such
//!   as a hologram's bands, stops, and so does the console's caret.
//!   Drawing a hologram would make the pictures again 60 times a second,
//!   and the point of resting is that the card is free for the program in
//!   use. It moves again as soon as the window is in use.
//!
//! - While it is minimised, nothing is drawn, and the same is let go at
//!   once. After a minute minimised ([`BRICKS_AFTER`]), the forms' bricks
//!   are let go as well, and the first frame after it comes back gives them
//!   to the card again. That frame takes longer: 0.2 s for a million bricks,
//!   against 0.06 s with the bricks kept, and the bricks of a million take
//!   only about 16 MB. So a window minimised for a moment comes back as
//!   quickly as one behind another window.
//!
//! A launch argument (`--no-rest`) and the console (`/rest off`) turn it
//! off. Hidden mode never rests. This file is the plain logic, with no
//! window, so that the tests can step it through every state; the window
//! ([`crate::window`]) feeds it events and does what it says.

use std::time::Duration;
use web_time::Instant;

/// How long after its last frame a window that is shown but not in use
/// lets go of what it draws into. Long enough that the pointer passing over
/// it, a frame now and then, does not make and let go of 160 MB each time.
pub const SETTLE: Duration = Duration::from_secs(1);

/// How long a window stays minimised before its bricks are let go too.
pub const BRICKS_AFTER: Duration = Duration::from_secs(60);

/// What has been let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Freed {
    Nothing,
    /// The pictures frames are drawn into, and the shadow map.
    Drawing,
    /// Those and every brick.
    Bricks,
}

/// How the window is seen, from the events the system sends.
#[derive(Debug)]
pub struct Rest {
    /// Whether the window is the one in use.
    focused: bool,
    /// Whether the window is minimised: on Windows its size is then 0, and
    /// elsewhere the system says it is hidden.
    zero: bool,
    hidden: bool,
    /// When the window last drew, or last changed how it is seen.
    since: Instant,
    freed: Freed,
}

impl Rest {
    pub fn new(now: Instant) -> Rest {
        Rest { focused: true, zero: false, hidden: false, since: now, freed: Freed::Nothing }
    }

    pub fn focused(&mut self, focused: bool, now: Instant) {
        (self.focused, self.since) = (focused, now);
    }

    /// The window's new size is 0 or not.
    pub fn sized(&mut self, zero: bool, now: Instant) {
        (self.zero, self.since) = (zero, now);
    }

    /// The system says the window is hidden, or shown again.
    pub fn hidden(&mut self, hidden: bool, now: Instant) {
        (self.hidden, self.since) = (hidden, now);
    }

    fn minimised(&self) -> bool {
        self.zero || self.hidden
    }

    /// A frame has been drawn, which made again whatever it needed.
    pub fn drew(&mut self, now: Instant) {
        (self.freed, self.since) = (Freed::Nothing, now);
    }

    /// Whether a frame asked for is drawn: never while minimised and
    /// resting (`on`).
    pub fn draws(&self, on: bool) -> bool {
        !(on && self.minimised())
    }

    /// Whether frames are drawn on time with no event to draw them: for
    /// something in view that moves, or for the panel's timers, such as a
    /// caret's blink. Only while the window is in use, or always if resting
    /// is off: a window not in use draws when something happens to it.
    pub fn timed(&self, on: bool) -> bool {
        !on || self.focused && !self.minimised()
    }

    /// What should have been let go by `now`.
    fn wanted(&self, on: bool, now: Instant) -> Freed {
        match () {
            _ if !on => Freed::Nothing,
            _ if self.minimised() && now - self.since >= BRICKS_AFTER => Freed::Bricks,
            _ if self.minimised() => Freed::Drawing,
            _ if self.focused => Freed::Nothing,
            _ if now - self.since >= SETTLE => Freed::Drawing,
            _ => Freed::Nothing,
        }
    }

    /// What is to be let go now, beyond what already has been, if anything:
    /// whoever asks lets it go and the rest takes it as done.
    pub fn due(&mut self, on: bool, now: Instant) -> Option<Freed> {
        let wanted = self.wanted(on, now);
        (wanted > self.freed).then(|| {
            self.freed = wanted;
            wanted
        })
    }

    /// When to ask [`Rest::due`] again, if something will be due later
    /// with nothing else happening.
    pub fn next(&self, on: bool) -> Option<Instant> {
        match () {
            _ if !on => None,
            _ if self.minimised() => {
                (self.freed < Freed::Bricks).then_some(self.since + BRICKS_AFTER)
            }
            _ if self.focused => None,
            _ => (self.freed < Freed::Drawing).then_some(self.since + SETTLE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window in use, then shown behind another, minimised and brought
    /// back: what is let go at each step, whether frames are drawn, and
    /// whether what moves moves.
    #[test]
    fn the_window_rests_as_it_is_seen() {
        let start = Instant::now();
        let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
        let mut rest = Rest::new(start);
        let on = true;
        assert_eq!(rest.due(on, at(10.0)), None, "in use, nothing is let go");
        assert!(rest.draws(on) && rest.timed(on));

        rest.focused(false, at(10.0));
        assert!(rest.draws(on) && !rest.timed(on), "behind another: drawn, still");
        assert_eq!(rest.due(on, at(10.5)), None, "not at once");
        assert_eq!(rest.next(on), Some(at(11.0)));
        assert_eq!(rest.due(on, at(11.0)), Some(Freed::Drawing), "a moment later");
        assert_eq!(rest.due(on, at(12.0)), None, "once");
        assert_eq!(rest.next(on), None);

        // The pointer passes over it: a frame makes the pictures again,
        // and they go again a moment after.
        rest.drew(at(20.0));
        assert_eq!(rest.due(on, at(20.5)), None);
        assert_eq!(rest.due(on, at(21.0)), Some(Freed::Drawing));

        // Minimised, as Windows says it: its size is 0. What it draws with
        // was let go already; its bricks go after a minute.
        rest.sized(true, at(30.0));
        assert!(!rest.draws(on) && !rest.timed(on));
        assert_eq!(rest.due(on, at(30.0)), None);
        assert_eq!(rest.next(on), Some(at(90.0)));
        assert_eq!(rest.due(on, at(89.0)), None);
        assert_eq!(rest.due(on, at(90.0)), Some(Freed::Bricks), "a minute on");
        assert_eq!(rest.due(on, at(100.0)), None);
        assert_eq!(rest.next(on), None);

        // Back, and in use: its first frame gives everything again.
        rest.sized(false, at(150.0));
        rest.focused(true, at(150.0));
        assert!(rest.draws(on) && rest.timed(on));
        rest.drew(at(150.1));
        assert_eq!(rest.due(on, at(160.0)), None);

        // Minimised from in use, as other systems say it: hidden. What it
        // draws with goes at once.
        rest.hidden(true, at(170.0));
        assert!(!rest.draws(on));
        assert_eq!(rest.due(on, at(170.0)), Some(Freed::Drawing));
        assert_eq!(rest.due(on, at(230.0)), Some(Freed::Bricks));
    }

    /// Turned off, the window never rests, whatever happens to it.
    #[test]
    fn off_it_never_rests() {
        let start = Instant::now();
        let mut rest = Rest::new(start);
        rest.focused(false, start);
        rest.sized(true, start);
        let late = start + Duration::from_secs(3600);
        assert_eq!(rest.due(false, late), None);
        assert_eq!(rest.next(false), None);
        assert!(rest.draws(false) && rest.timed(false));
    }
}
