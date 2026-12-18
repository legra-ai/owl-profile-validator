//! EDM Council's published FIBO Quickstart file and its local cache.
//!
//! The Quickstart is one Turtle document holding FIBO merged with the
//! ontologies it imports. It is published under a `latest` address, so the
//! bytes are whatever the publisher serves on the day of the download.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use tokio::{fs, io::AsyncReadExt, process::Command};

use crate::source::FetchError;

/// A published merged file, named by its address.
#[derive(Debug, Clone, Copy)]
pub struct Quickstart {
    pub url: &'static str,
    file_name: &'static str,
}

/// The SHA-256 digest of a downloaded file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sha256Digest([u8; 32]);

impl fmt::Display for Sha256Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

/// A merged file on disk, identified by its size and digest because its
/// address is not pinned.
#[derive(Debug, Clone)]
pub struct MergedFile {
    pub path: PathBuf,
    /// Where the file was published, or `None` for a caller-supplied file.
    pub url: Option<&'static str>,
    pub bytes: u64,
    pub sha256: Sha256Digest,
}

impl Quickstart {
    /// The production (released maturity) Quickstart of FIBO's `master`.
    pub const PROD: Self = Self {
        url: "https://spec.edmcouncil.org/fibo/ontology/master/latest/prod.fibo-quickstart.ttl",
        file_name: "prod.fibo-quickstart.ttl",
    };

    /// The file under `cache`, downloaded with `curl` on first use. A cached
    /// copy is reused as it is; delete it to download the current one.
    ///
    /// # Errors
    ///
    /// Returns a description of the failed download or file step.
    pub async fn fetch(self, cache: &Path) -> Result<MergedFile, FetchError> {
        let directory = cache.join("fibo-quickstart");
        let path = directory.join(self.file_name);
        if !Self::is_file(&path).await {
            fs::create_dir_all(&directory)
                .await
                .map_err(|e| FetchError::io(&directory, &e))?;
            let staging = directory.join(format!("{}.partial", self.file_name));
            let mut command = Command::new("curl");
            command
                .args([
                    "--fail",
                    "--silent",
                    "--show-error",
                    "--location",
                    "--output",
                ])
                .arg(&staging)
                .arg(self.url);
            let status = command
                .status()
                .await
                .map_err(|e| FetchError::command(&command, &e))?;
            if !status.success() {
                return Err(FetchError::command(&command, &status));
            }
            fs::rename(&staging, &path)
                .await
                .map_err(|e| FetchError::io(&path, &e))?;
        }
        MergedFile::describe(path, Some(self.url)).await
    }

    async fn is_file(path: &Path) -> bool {
        fs::metadata(path)
            .await
            .is_ok_and(|metadata| metadata.is_file())
    }
}

impl MergedFile {
    /// Measure the size and SHA-256 digest of the file at `path`, streamed.
    ///
    /// # Errors
    ///
    /// Returns the I/O failure.
    pub async fn describe(path: PathBuf, url: Option<&'static str>) -> Result<Self, FetchError> {
        let mut file = fs::File::open(&path)
            .await
            .map_err(|e| FetchError::io(&path, &e))?;
        let mut hasher = Sha256::new();
        let mut bytes = 0u64;
        // bounded: one fixed read buffer.
        let mut buffer = vec![0u8; 1 << 16];
        loop {
            let read = file
                .read(&mut buffer)
                .await
                .map_err(|e| FetchError::io(&path, &e))?;
            if read == 0 {
                break;
            }
            bytes += read as u64;
            hasher.update(&buffer[..read]);
        }
        Ok(Self {
            path,
            url,
            bytes,
            sha256: Sha256Digest(hasher.finalize().into()),
        })
    }
}
