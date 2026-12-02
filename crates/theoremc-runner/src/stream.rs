//! Pipe reading and bounded retention.
//!
//! Each pipe is drained on its own thread so a full pipe cannot block the
//! wait loop. A reader that stays blocked after the shared grace is detached,
//! and the caller reports incomplete streams rather than waiting without a
//! bound. Retention is delegated to the capture kernel, so a `Fail` stream
//! keeps a prefix, a `Truncate` stream keeps a suffix, and a `Bookend` stream
//! keeps both ends without an unbounded buffer.

use std::{
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

use crate::capture::CaptureAccount;
use crate::{CapturedStream, CommandError, OverflowPolicy, StreamLimit};

/// Read buffer size for each pipe.
const READ_BUFFER_BYTES: usize = 8 * 1024;

/// One stream reader that signals completion over a channel.
pub(crate) struct Reader {
    /// Receives one completion signal.
    receiver: Receiver<()>,
    /// Owns the reader thread.
    handle: JoinHandle<io::Result<CapturedStream>>,
}

impl Reader {
    /// Start one reader thread for a pipe.
    pub(crate) fn spawn<R>(
        pipe: R,
        limit: StreamLimit,
        overflow: Arc<AtomicBool>,
    ) -> io::Result<Self>
    where
        R: Read + Send + 'static,
    {
        let (sender, receiver) = mpsc::channel();
        let handle = thread::Builder::new()
            .name(String::from("theoremc-stream"))
            .spawn(move || {
                let stream = read_stream(pipe, limit, &overflow);
                // A detached runner stops receiving, which is not an error.
                sender.send(()).ok();
                stream
            })?;
        Ok(Self { receiver, handle })
    }
}

/// Wait for one reader within the shared grace, or detach it.
pub(crate) fn collect(
    reader: Reader,
    grace_deadline: Instant,
) -> Result<Option<CapturedStream>, CommandError> {
    let remaining = grace_deadline.saturating_duration_since(Instant::now());
    match reader.receiver.recv_timeout(remaining) {
        Ok(()) | Err(RecvTimeoutError::Disconnected) => match reader.handle.join() {
            Ok(Ok(stream)) => Ok(Some(stream)),
            Ok(Err(source)) => Err(CommandError::Io { source }),
            Err(_) => Err(CommandError::Io {
                source: io::Error::other("a stream reader panicked"),
            }),
        },
        Err(RecvTimeoutError::Timeout) => {
            // The thread may still be blocked on a pipe a grandchild holds.
            // Dropping the handle detaches it; the run reports incomplete
            // streams rather than waiting without a bound.
            drop(reader.handle);
            Ok(None)
        }
    }
}

/// Read one pipe into a bounded [`CapturedStream`].
///
/// A `Fail` stream keeps its prefix and stops at the bound; a `Truncate`
/// stream keeps the most recent bytes, so a diagnostic still sees the end of a
/// long message; a `Bookend` stream keeps both ends.
fn read_stream(
    mut pipe: impl Read,
    limit: StreamLimit,
    overflow: &AtomicBool,
) -> io::Result<CapturedStream> {
    let limit_bytes = u64::try_from(limit.bytes).unwrap_or(u64::MAX);
    let (head_limit, tail_limit) = limit.retention();
    let mut account = CaptureAccount::new(head_limit, tail_limit);
    let mut buffer = [0u8; READ_BUFFER_BYTES];
    loop {
        let count = match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let chunk = buffer.get(..count).unwrap_or_default();
        account.push(chunk);
        if limit.policy == OverflowPolicy::Fail && account.seen() > limit_bytes {
            overflow.store(true, Ordering::SeqCst);
            break;
        }
    }
    let seen = account.seen();
    let (head, tail) = account.finish();
    Ok(CapturedStream::from_bookends(head, tail, seen, limit_bytes))
}

#[cfg(test)]
#[path = "stream_property_tests.rs"]
mod property_tests;
