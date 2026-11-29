//! What goes wrong on the card once it is open: the device lost, its
//! memory run out, or a call it refused.
//!
//! wgpu gives an error that no error scope caught to a handler, and its
//! own handler panics, which would close the editor with its unsaved work.
//! So every device is given a handler here that keeps the error instead,
//! for the program to say and to act on between frames (see
//! [`Faults::take`]). A lost device is kept the same way.
//! https://docs.rs/wgpu/30.0.2/wgpu/struct.Device.html#method.on_uncaptured_error
//! https://docs.rs/wgpu/30.0.2/wgpu/struct.Device.html#method.set_device_lost_callback

use std::collections::BTreeSet;
use std::sync::Mutex;

/// One thing that went wrong on the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The device was lost, with wgpu's reason and message: the driver
    /// was reset or updated, the card taken away, or the device ended.
    /// Nothing more can be drawn with it.
    Lost(String),
    /// The card's memory ran out. What was being made was not made.
    OutOfMemory,
    /// The card refused a call, with wgpu's description.
    Error(String),
}

/// The faults heard and not yet taken.
#[derive(Debug, Default)]
pub struct Faults(Mutex<Heard>);

#[derive(Debug, Default)]
struct Heard {
    new: Vec<Fault>,
    /// Why the device was lost, once it has been: it stays lost.
    lost: Option<String>,
    /// Every fault heard so far, so that one repeated at every frame is
    /// kept once and not every frame, which would fill the memory and the
    /// log.
    seen: BTreeSet<String>,
}

/// The most different faults kept in a session: past this, more are
/// dropped, since the program has said plenty already.
const MOST: usize = 64;

impl Faults {
    /// Keeps a fault, unless the same one was heard before. Called from
    /// wgpu's handlers, on whichever thread wgpu calls them, so it must
    /// not panic: a lock left poisoned by a panic elsewhere is still used.
    pub fn heard(&self, fault: Fault) {
        let mut heard = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Fault::Lost(why) = &fault {
            heard.lost.get_or_insert_with(|| why.clone());
        }
        let key = format!("{fault:?}");
        if heard.seen.len() < MOST && heard.seen.insert(key) {
            heard.new.push(fault);
        }
    }

    /// Keeps an error that wgpu's handler was given.
    pub fn error(&self, error: wgpu::Error) {
        self.heard(match error {
            wgpu::Error::OutOfMemory { .. } => Fault::OutOfMemory,
            other => Fault::Error(other.to_string()),
        });
    }

    /// The faults heard since the last time they were taken, oldest first.
    pub fn take(&self) -> Vec<Fault> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).new)
    }

    /// Why the device was lost, if it was. Unlike [`Faults::take`], this
    /// answers the same every time: a lost device never draws again.
    pub fn lost(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).lost.clone()
    }

    /// Hands every fault on this device to `self` from now on.
    pub fn listen(self: &std::sync::Arc<Faults>, device: &wgpu::Device) {
        let faults = self.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |error| faults.error(error)));
        let faults = self.clone();
        device.set_device_lost_callback(move |reason, message| {
            faults.heard(Fault::Lost(format!("{reason:?}: {message}")))
        });
    }
}

/// A future's result if it has one already, without waiting. On the
/// desktop wgpu answers an error scope at once, so this is its answer.
/// https://doc.rust-lang.org/std/task/struct.Waker.html#method.noop
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn at_once<F: std::future::Future>(future: F) -> Option<F::Output> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        std::task::Poll::Ready(output) => Some(output),
        std::task::Poll::Pending => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each fault is kept once, however often it is heard, and is taken
    /// once.
    #[test]
    fn a_fault_is_kept_once() {
        let faults = Faults::default();
        for _ in 0..3 {
            faults.heard(Fault::OutOfMemory);
            faults.heard(Fault::Error("refused".into()));
        }
        assert_eq!(faults.take(), [Fault::OutOfMemory, Fault::Error("refused".into())]);
        assert_eq!(faults.take(), []);
        faults.heard(Fault::OutOfMemory);
        assert_eq!(faults.take(), [], "heard before");
        // A lost device stays lost.
        assert_eq!(faults.lost(), None);
        faults.heard(Fault::Lost("Unknown: reset".into()));
        faults.heard(Fault::Lost("Destroyed: later".into()));
        assert_eq!(faults.take().len(), 2);
        assert_eq!((faults.lost(), faults.lost()), (Some("Unknown: reset".into()), Some("Unknown: reset".into())));
    }

    /// Past the most kept, more faults are dropped and do not grow without
    /// end.
    #[test]
    fn only_so_many_faults_are_kept() {
        let faults = Faults::default();
        for n in 0..2 * MOST {
            faults.heard(Fault::Error(n.to_string()));
        }
        assert_eq!(faults.take().len(), MOST);
    }
}
