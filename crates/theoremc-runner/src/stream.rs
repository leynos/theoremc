//! Pipe reading and bounded retention.
//!
//! Each pipe is drained on its own thread so a full pipe cannot block the
//! wait loop. A reader that stays blocked after the shared grace is detached,
//! and the caller reports incomplete streams rather than waiting without a
//! bound. A `Truncate` stream keeps the most recent bytes so a diagnostic can
//! still see the end of a long message.

use std::{
    collections::VecDeque,
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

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
/// long message.
fn read_stream(
    mut pipe: impl Read,
    limit: StreamLimit,
    overflow: &AtomicBool,
) -> io::Result<CapturedStream> {
    let limit_bytes = u64::try_from(limit.bytes).unwrap_or(u64::MAX);
    let mut bytes = VecDeque::new();
    let mut bytes_seen: u64 = 0;
    let mut buffer = [0u8; READ_BUFFER_BYTES];
    let mut retention = Retention {
        limit,
        bytes: &mut bytes,
        overflow,
    };
    loop {
        let count = match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        bytes_seen = bytes_seen.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        let chunk = buffer.get(..count).unwrap_or_default();
        if retention.retain(chunk, bytes_seen) {
            break;
        }
    }
    Ok(CapturedStream::new(
        bytes.into_iter().collect(),
        bytes_seen,
        limit_bytes,
    ))
}

/// Retain bytes under one stream's policy.
struct Retention<'a> {
    /// The bound and policy.
    limit: StreamLimit,
    /// Bytes retained so far.
    bytes: &'a mut VecDeque<u8>,
    /// Set when a `Fail` bound is crossed.
    overflow: &'a AtomicBool,
}

impl Retention<'_> {
    /// Retain one chunk; return whether the run must stop.
    fn retain(&mut self, chunk: &[u8], bytes_seen: u64) -> bool {
        let limit_bytes = u64::try_from(self.limit.bytes).unwrap_or(u64::MAX);
        if self.limit.policy == OverflowPolicy::Fail && bytes_seen > limit_bytes {
            self.overflow.store(true, Ordering::SeqCst);
            return true;
        }
        match self.limit.policy {
            OverflowPolicy::Fail => retain_prefix(self.bytes, chunk, self.limit.bytes),
            OverflowPolicy::Truncate => retain_tail(self.bytes, chunk, self.limit.bytes),
        }
        false
    }
}

/// Append as much of a chunk as fits, keeping the prefix.
fn retain_prefix(bytes: &mut VecDeque<u8>, chunk: &[u8], limit: usize) {
    let room = limit.saturating_sub(bytes.len());
    if let Some(part) = chunk.get(..room.min(chunk.len())) {
        bytes.extend(part);
    }
}

/// Append a chunk and keep only the most recent `limit` bytes.
fn retain_tail(bytes: &mut VecDeque<u8>, chunk: &[u8], limit: usize) {
    bytes.extend(chunk);
    if bytes.len() > limit {
        let excess = bytes.len().saturating_sub(limit);
        bytes.drain(..excess);
    }
}

#[cfg(test)]
#[path = "stream_property_tests.rs"]
mod property_tests;
