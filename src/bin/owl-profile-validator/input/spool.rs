//! An ontology read from standard input.

use std::{
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use tokio::{fs::OpenOptions, io::AsyncWriteExt};

/// Standard input copied to a temporary file.
///
/// An ontology is read more than once: first for its declarations, then for
/// its statements. A pipe can be read only once, so it is copied to disk,
/// never to memory.
#[derive(Debug)]
pub struct SpooledInput {
    path: PathBuf,
}

impl SpooledInput {
    /// What the names of these files start with.
    const PREFIX: &str = "owl-profile-validator-stdin-";

    /// A file name of its own in the temporary directory; nothing is
    /// written yet.
    pub fn create() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let name = format!("{}{}-{nanos}", Self::PREFIX, std::process::id());
        Self {
            path: std::env::temp_dir().join(name),
        }
    }

    /// Whether `path` is the copy of this process's standard input, which
    /// messages call by its real name.
    pub fn is_at(path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(Self::PREFIX))
            .and_then(|rest| rest.split('-').next())
            .is_some_and(|process| process == std::process::id().to_string())
    }

    /// Copy standard input until it ends.
    pub async fn fill(&self) -> io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&self.path).await?;
        tokio::io::copy(&mut tokio::io::stdin(), &mut file).await?;
        file.flush().await
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Delete the temporary file.
    pub async fn remove(&self) -> io::Result<()> {
        match tokio::fs::remove_file(&self.path).await {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}
