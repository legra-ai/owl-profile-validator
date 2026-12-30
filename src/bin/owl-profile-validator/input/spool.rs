//! An ontology read from standard input.

use std::{
    convert::Infallible,
    fmt, io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use owl_structural_model::{DocumentSource, FormatInput};
use serde::{Deserialize, Serialize};
use sort_governor::{ReplayCursor, ReplayWriter, SorterError};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::{Mutex, mpsc},
};

use super::RecognizedSyntax;

/// One record of the copy on disk.
#[derive(Serialize, Deserialize)]
pub(super) struct Piece(
    // bounded: `SpooledInput::PIECE` bytes.
    #[serde(with = "serde_bytes")] pub(super) Vec<u8>,
);

/// Standard input copied to an encrypted temporary file.
///
/// An ontology is read more than once: first for its declarations, then for
/// its statements. A pipe can be read only once, so it is copied to disk,
/// and only an input smaller than [`Self::PIECE`] stays in memory. The key of
/// the file is only in the memory of this process, and every part of the
/// file is checked when it is read.
pub struct SpooledInput {
    /// What the input goes by among the files of a run; no file has it.
    path: PathBuf,
    /// Creates its file at the first full piece.
    file: ReplayWriter<Piece>,
    /// Ends when nothing reads the file any more.
    in_use: Option<mpsc::Receiver<Infallible>>,
}

/// All of standard input, to be read from its start as often as needed.
#[derive(Clone)]
pub struct StandardInput(Arc<Copied>);

pub(super) struct Copied {
    path: PathBuf,
    // bounded: `RecognizedSyntax::HEAD_BYTES`.
    head: Vec<u8>,
    size: u64,
    digest: [u8; 32],
    /// The first of the full pieces, which are on disk.
    pub(super) start: ReplayCursor<Piece>,
    pub(super) pieces: u64,
    // bounded: less than `SpooledInput::PIECE` bytes.
    pub(super) tail: Vec<u8>,
    /// Held for one read of the file: all readers share its memory. Only a
    /// task of its own holds it, never a reader that may be left waiting.
    pub(super) turn: Mutex<()>,
    /// Dropped last, after `start`: then the file can be removed.
    _in_use: mpsc::Sender<Infallible>,
}

impl SpooledInput {
    /// What the names of these inputs start with.
    const PREFIX: &str = "owl-profile-validator-stdin-";
    /// Bytes of one record of the file.
    const PIECE: usize = 256 << 10;
    /// The most memory one operation on the file takes: the piece, its
    /// encoding and the buffers of the file, about three pieces, with room
    /// for long paths.
    const FILE_MEMORY: u64 = 1 << 20;
    /// How long the last read of one piece may take.
    const LAST_READ: Duration = Duration::from_secs(10);

    /// A name of its own in the temporary directory; nothing is written yet.
    pub fn create() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let name = format!("{}{}-{nanos}", Self::PREFIX, std::process::id());
        let directory = std::env::temp_dir();
        Self {
            path: directory.join(name),
            file: ReplayWriter::with_temp_dir(&directory, Self::FILE_MEMORY),
            in_use: None,
        }
    }

    /// Whether `path` is the name of this process's standard input, which
    /// messages call by its real name.
    pub fn is_at(path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(Self::PREFIX))
            .and_then(|rest| rest.split('-').next())
            .is_some_and(|process| process == std::process::id().to_string())
    }

    /// Copy `input` until it ends. After an error, or when the returned
    /// future is dropped, only [`Self::remove`] is of use.
    pub async fn fill(&mut self, mut input: impl AsyncRead + Unpin) -> io::Result<StandardInput> {
        let mut digest = blake3::Hasher::new();
        let mut head = Vec::new();
        let (mut size, mut pieces) = (0, 0);
        let tail = loop {
            let piece = Self::next_piece(&mut input).await?;
            digest.update(&piece);
            size += piece.len() as u64;
            if pieces == 0 {
                head = piece[..piece.len().min(RecognizedSyntax::HEAD_BYTES)].to_vec();
            }
            if piece.len() < Self::PIECE {
                break piece;
            }
            let retained = size_of::<Piece>() + piece.capacity();
            let written = self.file.append_with_size(Piece(piece), retained).await;
            written.map_err(StandardInput::error)?;
            pieces += 1;
        };
        let (in_use, unused) = mpsc::channel(1);
        self.in_use = Some(unused);
        Ok(StandardInput(Arc::new(Copied {
            path: self.path.clone(),
            head,
            size,
            digest: *digest.finalize().as_bytes(),
            start: self.file.prefix_cursor().map_err(StandardInput::error)?,
            pieces,
            tail,
            turn: Mutex::default(),
            _in_use: in_use,
        })))
    }

    /// The next [`Self::PIECE`] bytes of `input`, or fewer at its end.
    async fn next_piece(input: &mut (impl AsyncRead + Unpin)) -> io::Result<Vec<u8>> {
        let mut piece = vec![0; Self::PIECE];
        let mut read = 0;
        while read < Self::PIECE {
            match input.read(&mut piece[read..]).await? {
                0 => break,
                more => read += more,
            }
        }
        piece.truncate(read);
        Ok(piece)
    }

    /// Delete the temporary file. Every [`StandardInput`] of it, and every
    /// reader, has to be dropped before. A read that was going on then is
    /// waited for, but not longer than [`Self::LAST_READ`].
    pub async fn remove(&mut self) -> io::Result<()> {
        if let Some(in_use) = &mut self.in_use {
            // When it is still in use, removing it below is the error.
            let _ = tokio::time::timeout(Self::LAST_READ, in_use.recv()).await;
        }
        self.file.abort().await.map_err(|error| {
            let directory = self.path.parent().unwrap_or(&self.path).display();
            io::Error::other(format!(
                "its encrypted copy in {directory} could not be removed: {error}"
            ))
        })
    }
}

impl StandardInput {
    /// What the input goes by among the files of a run.
    pub fn path(&self) -> &Path {
        &self.0.path
    }

    /// Its first bytes, to recognize the syntax.
    pub fn head(&self) -> &[u8] {
        &self.0.head
    }

    /// Its size in bytes.
    pub fn size(&self) -> u64 {
        self.0.size
    }

    /// The BLAKE3 digest of its bytes.
    pub fn digest(&self) -> [u8; 32] {
        self.0.digest
    }

    /// It, as a format reads it.
    pub fn for_format<'a>(&self, source: &'a DocumentSource) -> FormatInput<'a, Self> {
        // A codec that asks for one number may hold the whole document, as it
        // does for one statement that is as long as the document.
        let size = usize::try_from(self.size()).unwrap_or(usize::MAX);
        let size = NonZeroUsize::new(size).unwrap_or(NonZeroUsize::MIN);
        FormatInput::new(self.clone(), source.location(), source.syntax()).with_held_bytes(size)
    }

    pub(super) fn copied(&self) -> &Copied {
        &self.0
    }

    pub(super) fn error(error: SorterError) -> io::Error {
        match error {
            SorterError::FileChanged(_) => io::Error::new(
                io::ErrorKind::InvalidData,
                "its temporary copy was changed while it was being checked; run the check again",
            ),
            error => io::Error::other(error),
        }
    }
}

impl fmt::Debug for StandardInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StandardInput")
            .field("size", &self.0.size)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, ReadBuf};

    use super::*;
    use owl_structural_model::DocumentBytes;

    const PIECE: usize = SpooledInput::PIECE;

    /// Gives a few bytes at a time, as a pipe does.
    struct Drops<'a>(&'a [u8]);

    impl AsyncRead for Drops<'_> {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buffer: &mut ReadBuf<'_>,
        ) -> std::task::Poll<io::Result<()>> {
            let count = self.0.len().min(buffer.remaining()).min(7919);
            buffer.put_slice(&self.0[..count]);
            self.0 = &self.0[count..];
            std::task::Poll::Ready(Ok(()))
        }
    }

    async fn read(input: &StandardInput) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut reader = input.clone().open().await.unwrap();
        reader.read_to_end(&mut bytes).await?;
        Ok(bytes)
    }

    #[tokio::test]
    async fn every_reading_gives_the_whole_input() {
        for size in [0, 1, PIECE - 1, PIECE, PIECE + 1, 3 * PIECE + 10] {
            let bytes: Vec<u8> = (0..size).map(|at| (at % 251) as u8).collect();
            let mut spooled = SpooledInput::create();
            let input = spooled.fill(Drops(&bytes)).await.unwrap();
            assert_eq!(input.size(), size as u64);
            assert_eq!(input.digest(), *blake3::hash(&bytes).as_bytes());
            assert!(bytes.starts_with(input.head()));
            // Several readers at once, each from the start.
            let (one, two, three) = tokio::join!(read(&input), read(&input), read(&input));
            for read in [one, two, three, read(&input).await] {
                assert!(read.unwrap() == bytes, "{size}");
            }
            drop(input);
            spooled.remove().await.unwrap();
        }
    }

    /// Ask `reader` for a byte once, which starts a read of the file.
    async fn begin(reader: &mut (impl AsyncRead + Unpin)) {
        let mut byte = [0];
        let mut begun = std::pin::pin!(reader.read(&mut byte));
        let pending = std::future::poll_fn(|context| {
            std::task::Poll::Ready(begun.as_mut().poll(context).is_pending())
        });
        assert!(pending.await, "nothing was begun");
    }

    /// A reader that nobody asks for more does not hold up the others, and
    /// goes on where it was.
    #[tokio::test]
    async fn a_reader_that_waits_does_not_stop_another() {
        let bytes: Vec<u8> = (0..3 * PIECE + 10).map(|at| (at % 251) as u8).collect();
        let mut spooled = SpooledInput::create();
        let input = spooled.fill(bytes.as_slice()).await.unwrap();
        // More of them than there are files that may be open at once.
        let mut waiting = Vec::new();
        for _ in 0..5 {
            let mut reader = input.clone().open().await.unwrap();
            begin(&mut reader).await;
            waiting.push(reader);
        }
        let other = tokio::time::timeout(Duration::from_secs(20), read(&input));
        assert!(other.await.expect("the other reader waits").unwrap() == bytes);
        for mut reader in waiting {
            let mut read = Vec::new();
            reader.read_to_end(&mut read).await.unwrap();
            assert!(read == bytes);
        }
        drop(input);
        spooled.remove().await.unwrap();
    }

    /// The copy can be removed right after readers were dropped in the
    /// middle of a read.
    #[tokio::test]
    async fn dropped_readers_do_not_keep_the_copy() {
        for _ in 0..20 {
            let mut spooled = SpooledInput::create();
            let input = spooled.fill(vec![7; 2 * PIECE].as_slice()).await.unwrap();
            for _ in 0..3 {
                begin(&mut input.clone().open().await.unwrap()).await;
            }
            drop(input);
            spooled.remove().await.unwrap();
        }
    }

    /// A reader that a removed file stops says so each time it is asked, and
    /// never that the input ends there.
    #[tokio::test]
    async fn a_lost_copy_is_an_error_every_time() {
        let mut spooled = SpooledInput::create();
        let bytes = vec![7; 2 * PIECE];
        let input = spooled.fill(bytes.as_slice()).await.unwrap();
        let mut reader = input.clone().open().await.unwrap();
        let mut first = vec![0; PIECE];
        reader.read_exact(&mut first).await.unwrap();
        // Nothing can be read any more, as after a failed write.
        drop(spooled);
        for _ in 0..3 {
            assert!(reader.read(&mut [0; 10]).await.is_err());
        }
    }

    #[tokio::test]
    async fn an_unfinished_copy_is_removed() {
        let mut spooled = SpooledInput::create();
        let (ours, theirs) = tokio::io::duplex(64);
        {
            let filling = spooled.fill(ours);
            let waited = tokio::time::timeout(Duration::from_millis(20), filling);
            assert!(waited.await.is_err());
        }
        drop(theirs);
        spooled.remove().await.unwrap();
        assert!(spooled.fill(&b"more"[..]).await.is_err());
    }
}
