//! One stream's reader thread and the bounded output it forwards.
//!
//! The reader applies the retention limit before a chunk enters the channel.
//! Applying it only when the channel is drained would leave the channel itself
//! growing with the child's total output for as long as the child runs, which is
//! exactly the unbounded memory the limit exists to prevent.

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::CommandFailure;

/// The most output retained for one stream.
///
/// The readers forward chunks while the child runs and nothing consumes them
/// until it exits, so an uncapped stream would grow without bound. A build that
/// somehow wrote gigabytes would then exhaust the host's memory before its
/// deadline; retaining a bounded prefix keeps the diagnostic and the deadline
/// meaningful.
pub(super) const MAX_RETAINED_BYTES: usize = 4 * 1024 * 1024;

/// Marks where retained output was cut off.
pub(super) const TRUNCATION_NOTE: &str =
    "\n[output truncated: the stream exceeded the retained limit]\n";

/// How long the output readers may take to finish after the child is gone.
///
/// A child that has exited has at most one pipe buffer of output still in flight,
/// so this is generous for reading it. It exists for the other case: a
/// grandchild that inherited the pipes can keep them open indefinitely, and
/// waiting on such a pipe for ever would defeat the deadline it must not outlive.
pub(super) const DRAIN_GRACE: Duration = Duration::from_secs(2);

/// One message from a stream's reader thread.
pub(super) enum ReaderEvent {
    /// Bytes from the child, within the retained limit.
    Chunk(Vec<u8>),
    /// The stream ran past [`MAX_RETAINED_BYTES`]; later bytes are discarded.
    Truncated,
}

/// One stream's reader thread and the bytes it has forwarded so far.
///
/// The thread forwards each chunk as it reads it rather than buffering the whole
/// stream, so a descendant that keeps the pipe open cannot hide what the child
/// already wrote.
pub(super) struct Reader {
    /// Events the thread has forwarded.
    chunks: Receiver<ReaderEvent>,
    /// The bytes collected from those chunks.
    collected: Vec<u8>,
    /// Whether output beyond [`MAX_RETAINED_BYTES`] was discarded.
    truncated: bool,
}

impl Reader {
    /// Starts a thread that forwards `stream`'s chunks until the pipe closes.
    pub(super) fn start(
        stream: Option<impl Read + Send + 'static>,
        name: &str,
    ) -> Result<Self, CommandFailure> {
        let source = stream.ok_or_else(|| {
            CommandFailure::Spawn(io::Error::other(format!("{name} was not captured")))
        })?;
        let (sender, chunks) = mpsc::channel();
        // A failed spawn must not leave the child running behind a released
        // lock, so it is reported through the same failure the caller already
        // handles by killing and reaping the child.
        std::thread::Builder::new()
            .name(format!("fixture-{name}-reader"))
            .spawn(move || forward_chunks(source, &sender))
            .map_err(|error| {
                CommandFailure::Spawn(io::Error::other(format!(
                    "could not start the {name} reader: {error}"
                )))
            })?;
        Ok(Self {
            chunks,
            collected: Vec::new(),
            truncated: false,
        })
    }

    /// Collects the forwarded chunks, waiting at most [`DRAIN_GRACE`] for more.
    ///
    /// The elapsed time is checked before each receive, because a channel with
    /// queued chunks answers even a zero timeout: a descendant that keeps the
    /// pipe busy would otherwise hold this loop, and the fixture lock with it,
    /// past the grace period.
    pub(super) fn finish(mut self) -> String {
        let started = Instant::now();
        while started.elapsed() < DRAIN_GRACE {
            let left = DRAIN_GRACE.saturating_sub(started.elapsed());
            match self.chunks.recv_timeout(left) {
                Ok(ReaderEvent::Chunk(chunk)) => self.collected.extend_from_slice(&chunk),
                Ok(ReaderEvent::Truncated) => self.truncated = true,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        let mut text = String::from_utf8_lossy(&self.collected).into_owned();
        if self.truncated {
            text.push_str(TRUNCATION_NOTE);
        }
        text
    }
}

/// Reads `source` to its end, forwarding at most [`MAX_RETAINED_BYTES`].
///
/// Bytes past the limit are read and discarded rather than left in the pipe: a
/// child that writes without bound would otherwise block once the pipe filled,
/// and a blocked child looks exactly like the hang the deadline exists to end.
/// The truncation is announced once, so the caller can tell a bounded prefix
/// from a complete log.
///
/// The loop ends when the pipe closes, when the reader is abandoned (the send
/// fails), or on a read error; an interrupted read is retried, because a signal
/// is not the end of the stream.
pub(super) fn forward_chunks(mut source: impl Read, sender: &mpsc::Sender<ReaderEvent>) {
    let mut buffer = [0_u8; 8_192];
    let mut forwarded = 0_usize;
    let mut is_truncated = false;
    while let Some(chunk) = read_chunk(&mut source, &mut buffer) {
        if is_truncated {
            continue;
        }
        if !forward_one(&chunk, &mut forwarded, &mut is_truncated, sender) {
            return;
        }
    }
}

/// Forwards one chunk within the limit, reporting whether the reader may go on.
///
/// Returns `false` when the receiver is gone, which ends the thread: nothing
/// will consume the rest of the stream.
fn forward_one(
    chunk: &[u8],
    forwarded: &mut usize,
    is_truncated: &mut bool,
    sender: &mpsc::Sender<ReaderEvent>,
) -> bool {
    let room = MAX_RETAINED_BYTES.saturating_sub(*forwarded);
    let keep = chunk.len().min(room);
    let Some(fitting) = chunk.get(..keep) else {
        return true;
    };
    let is_sent = fitting.is_empty() || sender.send(ReaderEvent::Chunk(fitting.to_vec())).is_ok();
    if !is_sent {
        return false;
    }
    *forwarded = forwarded.saturating_add(keep);
    if keep == chunk.len() {
        return true;
    }
    *is_truncated = true;
    sender.send(ReaderEvent::Truncated).is_ok()
}

/// Reads the next non-empty chunk, retrying an interrupted read.
///
/// Returns `None` at end of stream or on a read error: the caller is reporting a
/// build outcome, and a diagnostic about the pipe would displace the compiler's
/// own message.
fn read_chunk(source: &mut impl Read, buffer: &mut [u8; 8_192]) -> Option<Vec<u8>> {
    loop {
        match source.read(buffer) {
            Ok(0) => return None,
            Ok(read) => return buffer.get(..read).map(<[u8]>::to_vec),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
#[path = "command_reader_tests.rs"]
mod tests;
