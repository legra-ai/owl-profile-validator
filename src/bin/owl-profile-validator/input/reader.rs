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
use tokio::{
    io::{AsyncRead, ReadBuf},
    task::JoinHandle,
};

use super::spool::{Piece, StandardInput};

/// Reads standard input once, from its start, one piece at a time.
pub struct StandardInputReader {
    place: Place,
    state: State,
    /// How many pieces came from the file.
    read: u64,
}

/// Where a reader is in the file.
#[derive(Clone)]
struct Place {
    // Dropped before `input`, which says that the file is not used any more.
    cursor: ReplayCursor<Piece>,
    input: StandardInput,
}

enum State {
    /// The part of a piece from this place on is still to be given.
    // bounded: one piece.
    Giving(Vec<u8>, usize),
    /// Waiting for the file.
    Reading(PieceRead),
    /// The part of the tail from this place on is still to be given.
    Tail(usize),
}

/// The read of one piece, in a task of its own: it ends whether or not its
/// reader is asked for more, so that no reader waits for another. It is
/// given up when it is dropped.
struct PieceRead(JoinHandle<io::Result<(Place, Vec<u8>)>>);

impl PieceRead {
    fn begin(place: Place) -> Self {
        Self(tokio::spawn(place.next()))
    }
}

impl Drop for PieceRead {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Place {
    /// The piece here, and the place after it.
    async fn next(mut self) -> io::Result<(Self, Vec<u8>)> {
        let input = self.input.clone();
        let _turn = input.copied().turn.lock().await;
        match self.cursor.next_committed().await {
            Ok(ReplayStep::Item(piece)) => Ok((self, piece.0)),
            Ok(ReplayStep::AwaitingAppend | ReplayStep::Exhausted) => {
                Err(io::ErrorKind::UnexpectedEof.into())
            }
            Err(error) => Err(StandardInput::error(error)),
        }
    }
}

impl StandardInputReader {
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
        ready(Ok(StandardInputReader {
            place: Place {
                cursor: self.copied().start.clone(),
                input: self.clone(),
            },
            state: State::Giving(Vec::new(), 0),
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
                State::Giving(piece, at) => {
                    if Self::give(piece, at, buffer) {
                        return Poll::Ready(Ok(()));
                    }
                    if this.read == this.place.input.copied().pieces {
                        State::Tail(0)
                    } else {
                        State::Reading(PieceRead::begin(this.place.clone()))
                    }
                }
                State::Reading(piece) => {
                    let piece = done!(Pin::new(&mut piece.0).poll(context));
                    match piece.map_err(io::Error::other).flatten() {
                        Ok((place, piece)) => {
                            this.place = place;
                            this.read += 1;
                            State::Giving(piece, 0)
                        }
                        Err(error) => {
                            // Asked again, it reads the same piece again.
                            this.state = State::Giving(Vec::new(), 0);
                            return Poll::Ready(Err(error));
                        }
                    }
                }
                State::Tail(at) => {
                    Self::give(&this.place.input.copied().tail, at, buffer);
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
            .field("input", &self.place.input)
            .field("read", &self.read)
            .finish_non_exhaustive()
    }
}
