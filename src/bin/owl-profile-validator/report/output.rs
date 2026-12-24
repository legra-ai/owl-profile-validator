//! Standard output, written as fast as its reader takes it.

use std::{
    io,
    time::{Duration, Instant},
};

use tokio::io::{AsyncWriteExt, BufWriter, Stdout};

/// Why the result could not be written.
#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    /// The reader went away, as `head` does once it has enough.
    #[error("the reader of the output closed it")]
    Closed,
    /// Any other failure, such as a full disk.
    #[error("cannot write the result: {0}")]
    Io(#[source] io::Error),
    /// A record that cannot be written as JSON: a defect of this tool.
    #[error("internal error, please report it: {0}")]
    Json(#[from] serde_json::Error),
}

impl From<io::Error> for OutputError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::BrokenPipe {
            Self::Closed
        } else {
            Self::Io(error)
        }
    }
}

/// Buffered standard output that never holds text back for long.
///
/// Every write is awaited, so a reader that stops reading stops the scan.
#[derive(Debug)]
pub struct Output {
    stdout: BufWriter<Stdout>,
    /// When the oldest text still in the buffer was written.
    waiting_since: Option<Instant>,
}

impl Output {
    const BUFFER_BYTES: usize = 32 * 1024;
    const LONGEST_WAIT: Duration = Duration::from_millis(50);

    pub fn new() -> Self {
        Self {
            stdout: BufWriter::with_capacity(Self::BUFFER_BYTES, tokio::io::stdout()),
            waiting_since: None,
        }
    }

    pub async fn write(&mut self, text: &str) -> Result<(), OutputError> {
        self.stdout.write_all(text.as_bytes()).await?;
        self.waiting_since.get_or_insert_with(Instant::now);
        self.tick().await
    }

    /// Pass on text that has waited long enough.
    pub async fn tick(&mut self) -> Result<(), OutputError> {
        match self.waiting_since {
            Some(since) if since.elapsed() >= Self::LONGEST_WAIT => self.flush().await,
            _ => Ok(()),
        }
    }

    pub async fn flush(&mut self) -> Result<(), OutputError> {
        self.waiting_since = None;
        Ok(self.stdout.flush().await?)
    }
}
