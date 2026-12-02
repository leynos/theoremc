//! Cancellation signals shared between a caller and the runner.
//!
//! A signal is a cloneable handle over one atomic flag. A request carrying a
//! raised signal is refused before any process is created; cancelling a
//! running child is roadmap 4.4.2.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A cloneable cancellation flag.
///
/// # Examples
///
/// ```
/// use theoremc_runner::CancellationSignal;
///
/// let signal = CancellationSignal::new();
/// assert!(!signal.is_cancelled());
/// signal.cancel();
/// assert!(signal.is_cancelled());
/// ```
#[derive(Clone, Debug, Default)]
pub struct CancellationSignal {
    /// The shared flag.
    cancelled: Arc<AtomicBool>,
}

impl CancellationSignal {
    /// Build a signal that has not been raised.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Raise the signal for every clone of this handle.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Return whether the signal has been raised.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}
