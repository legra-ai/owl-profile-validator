//! One reading of standard input from its copy.

use std::{
    fmt,
    future::ready,
    io,
    pin::Pin,
    task::{Context, Poll, ready as done},
};

use owl_structural_model::{BytesError, DocumentBytes};
use sort_governor::{ReplayCursor, ReplayStep};
use tokio::io::{AsyncRead, ReadBuf};

use super::spool::{Piece, StandardInput};

/// The next piece, and the place after it.
type Step = (ReplayCursor<Piece>, io::Result<Vec<u8>>);

/// Reads standard input once, from its start, one piece at a time.
pub struct StandardInputReader {
    input: StandardInput,
    state: State,
    /// How many pieces came from the file.
    read: u64,
}

enum State {
    /// The part of a piece from this place on is still to be given.
    // bounded: one piece.
    Giving(ReplayCursor<Piece>, Vec<u8>, usize),
    /// Waiting for the file.
    Reading(Pin<Box<dyn Future<Output = Step> + Send>>),
    /// The part of the tail from this place on is still to be given.
    Tail(usize),
}

impl StandardInputReader {
    /// Read the next piece of `input` at `cursor`.
    async fn step(input: StandardInput, mut cursor: ReplayCursor<Piece>) -> Step {
        let turn = input.copied().turn.lock().await;
        let piece = match cursor.next_committed().await {
            Ok(ReplayStep::Item(piece)) => Ok(piece.0),
            Ok(ReplayStep::AwaitingAppend | ReplayStep::Exhausted) => {
                Err(io::ErrorKind::UnexpectedEof.into())
            }
            Err(error) => Err(StandardInput::error(error)),
        };
        drop(turn);
        (cursor, piece)
    }

    /// Give `buffer` what fits of `bytes` after `at`; whether there was any.
    fn give(bytes: &[u8], at: &mut usize, buffer: &mut ReadBuf<'_>) -> bool {
        let rest = &bytes[*at..];
        let count = rest.len().min(buffer.remaining());
        buffer.put_slice(&rest[..count]);
        *at += count;
        !rest.is_empty()
    }
}

impl DocumentBytes for StandardInput {
    type Reader = StandardInputReader;

    fn open(&mut self) -> impl Future<Output = Result<StandardInputReader, BytesError>> + Send {
        let start = self.copied().start.clone();
        ready(Ok(StandardInputReader {
            input: self.clone(),
            state: State::Giving(start, Vec::new(), 0),
            read: 0,
        }))
    }
}

impl AsyncRead for StandardInputReader {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            this.state = match &mut this.state {
                State::Giving(cursor, piece, at) => {
                    if Self::give(piece, at, buffer) {
                        return Poll::Ready(Ok(()));
                    }
                    if this.read == this.input.copied().pieces {
                        State::Tail(0)
                    } else {
                        let step = Self::step(this.input.clone(), cursor.clone());
                        State::Reading(Box::pin(step))
                    }
                }
                State::Reading(step) => {
                    let (cursor, piece) = done!(step.as_mut().poll(context));
                    match piece {
                        Ok(piece) => {
                            this.read += 1;
                            State::Giving(cursor, piece, 0)
                        }
                        Err(error) => {
                            // Asked again, it reads the same piece again.
                            this.state = State::Giving(cursor, Vec::new(), 0);
                            return Poll::Ready(Err(error));
                        }
                    }
                }
                State::Tail(at) => {
                    Self::give(&this.input.copied().tail, at, buffer);
                    return Poll::Ready(Ok(()));
                }
            };
        }
    }
}

impl fmt::Debug for StandardInputReader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StandardInputReader")
            .field("input", &self.input)
            .field("read", &self.read)
            .finish_non_exhaustive()
    }
}
