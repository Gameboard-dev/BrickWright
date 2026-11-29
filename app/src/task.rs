//! Work that may take long, done off the window's thread, with a bar that
//! shows how far it has got and how long is left.
//!
//! The window must go on drawing while a large world is read or written,
//! so such work is handed to a thread of its own. The work says how far it
//! is, as a share from 0 to 1, and the window asks each frame whether it
//! is done. The time left is what the time taken so far gives for the
//! share still to do.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

/// How far a task has got: handed to its work, which sets it.
#[derive(Clone, Default)]
pub struct Progress(Arc<AtomicU32>);

impl Progress {
    /// Says the work is this far, from 0 to 1.
    pub fn set(&self, share: f32) {
        self.0.store((share.clamp(0.0, 1.0) * Self::WHOLE) as u32, Ordering::Relaxed);
    }

    fn share(&self) -> f32 {
        self.0.load(Ordering::Relaxed) as f32 / Self::WHOLE
    }

    /// The share is kept as a whole number of this many parts.
    const WHOLE: f32 = 10_000.0;
}

/// A task under way: what it is called, how far it is, and its result
/// once it has one.
pub struct Task<T> {
    what: String,
    progress: Progress,
    began: Instant,
    done: mpsc::Receiver<Result<T, String>>,
}

impl<T: Send + 'static> Task<T> {
    /// Starts `work` on a thread of its own.
    ///
    /// Work that panics ends as a failure, with the panic's message. Were
    /// the panic left to end the thread, no result would ever come, and
    /// the panel, which runs one task at a time, would refuse every later
    /// one. A file made to do harm can make a reader panic.
    /// https://doc.rust-lang.org/std/panic/fn.catch_unwind.html
    pub fn start(what: String, work: impl FnOnce(&Progress) -> T + Send + 'static) -> Task<T> {
        let (progress, (send, done)) = (Progress::default(), mpsc::channel());
        let theirs = progress.clone();
        std::thread::spawn(move || {
            // The work's state is dropped with the thread, and nothing it
            // touched is used again, so no broken state can be seen.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&theirs)));
            // If the window has gone, there is nobody to tell.
            drop(send.send(result.map_err(|panic| said(panic.as_ref()))))
        });
        Task { what, progress, began: Instant::now(), done }
    }

    /// The task's result, once, when it is done: what the work gave, or
    /// what stopped it.
    pub fn finished(&self) -> Option<Result<T, String>> {
        self.done.try_recv().ok()
    }

    /// Draws the task's bar (see [`bar`]).
    pub fn show(&self, ctx: &egui::Context, view: egui::Rect) {
        bar(ctx, view, &self.what, self.progress.share(), self.began);
    }
}

/// What a panic said: its message, which `panic!` gives as a `&str` or a
/// `String`, or words saying it gave none.
fn said(panic: &(dyn std::any::Any + Send)) -> String {
    let message = panic
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned());
    crate::text::words!("panel", "task_failed", why = message.unwrap_or_default())
}

/// A bar at the top right of the view, under the tools, for work called
/// `what` that began at `began` and is a `share` done, with the time left
/// beneath it. Asks for another frame, so that the bar moves.
pub fn bar(ctx: &egui::Context, view: egui::Rect, what: &str, share: f32, began: Instant) {
    let taken = began.elapsed().as_secs_f32();
    // Nothing can be said of the time left until some of it is done.
    let left = (share > 0.01).then(|| span((taken * (1.0 - share) / share).ceil() as u64));
    egui::Area::new(egui::Id::unique(("task", what)))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(view.right_top() + egui::vec2(-12.0, BELOW_TOOLS))
        .show(ctx, |ui| {
            crate::ui::console_frame().show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.label(what);
                ui.add(egui::ProgressBar::new(share).desired_width(WIDTH));
                ui.label(crate::ui::small(left.unwrap_or_default()));
            });
        });
    ctx.request_repaint();
}

/// How wide the bar is, and how far below the top of the view it stands,
/// which is under the tools, in points.
const WIDTH: f32 = 220.0;
const BELOW_TOOLS: f32 = 86.0;

/// A length of time in words, from seconds: hours, minutes and seconds,
/// each only if it is not nothing. "5 secs", "2 mins, 5 secs", "1 hr".
pub fn span(seconds: u64) -> String {
    use crate::text::words;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let parts = [
        (hours, words!("panel", "hour", count = hours), words!("panel", "hours", count = hours)),
        (minutes, words!("panel", "minute", count = minutes), words!("panel", "minutes", count = minutes)),
        (seconds, words!("panel", "second", count = seconds), words!("panel", "seconds", count = seconds)),
    ];
    let said = |(count, one, many): (u64, String, String)| if count == 1 { one } else { many };
    let shown: Vec<String> = parts.into_iter().filter(|part| part.0 > 0).map(said).collect();
    match shown.is_empty() {
        true => words!("panel", "seconds", count = 0),
        false => shown.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_names_only_the_units_it_has() {
        use crate::text::words;
        assert_eq!(span(5), words!("panel", "seconds", count = 5));
        assert_eq!(span(1), words!("panel", "second", count = 1));
        let (two, five) = (words!("panel", "minutes", count = 2), words!("panel", "seconds", count = 5));
        assert_eq!(span(125), format!("{two}, {five}"));
        assert_eq!(span(3600), words!("panel", "hour", count = 1));
        let (hours, one) = (words!("panel", "hours", count = 2), words!("panel", "minute", count = 1));
        let second = words!("panel", "second", count = 1);
        assert_eq!(span(2 * 3600 + 61), format!("{hours}, {one}, {second}"));
        assert_eq!(span(0), words!("panel", "seconds", count = 0));
    }

    #[test]
    fn a_task_says_how_far_it_is_and_gives_its_result_once() {
        let (go, wait) = mpsc::channel::<()>();
        let task = Task::start("counting".into(), move |progress| {
            progress.set(0.5);
            let _ = wait.recv();
            7
        });
        while task.progress.share() < 0.5 {
            std::thread::yield_now();
        }
        assert!(task.finished().is_none(), "not while it is working");
        go.send(()).unwrap();
        let result = loop {
            match task.finished() {
                Some(result) => break result,
                None => std::thread::yield_now(),
            }
        };
        assert_eq!((result, task.finished()), (Ok(7), None));
    }

    /// Work that panics, as a reader given a hostile file may, ends as a
    /// failure that says so; a task left with no result would block every
    /// later Open and Save as World.
    #[test]
    fn a_task_that_panics_ends_as_a_failure() {
        let task: Task<u32> = Task::start("failing".into(), |_| panic!("capacity overflow"));
        // Far longer than a panic takes; without the fix no result comes.
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
        let result = loop {
            match task.finished() {
                Some(result) => break result,
                None if Instant::now() < deadline => std::thread::yield_now(),
                None => panic!("the task never ended"),
            }
        };
        let why = result.expect_err("it failed");
        assert_eq!(why, crate::text::words!("panel", "task_failed", why = "capacity overflow"));
    }
}
