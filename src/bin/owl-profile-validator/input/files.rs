//! The ontology files of a directory.

use std::{
    io,
    path::{Path, PathBuf},
};

use super::RecognizedSyntax;

/// How far a directory is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// The directory's own files.
    Itself,
    /// Its subdirectories' files as well.
    Everything,
}

/// Finds the files of a directory whose names are those of ontologies.
pub struct OntologyFiles;

impl OntologyFiles {
    /// The files under `directory`, in name order. Hidden files and
    /// directories are passed over, and links to directories are not
    /// followed, so a link cannot send the search in circles.
    pub async fn under(
        directory: &Path,
        depth: Depth,
    ) -> Result<Vec<PathBuf>, (PathBuf, io::Error)> {
        // bounded: one path per ontology file.
        let mut files = Vec::new();
        // bounded: the directories still to visit.
        let mut pending = vec![directory.to_path_buf()];
        while let Some(directory) = pending.pop() {
            let failed = |error| (directory.clone(), error);
            let mut entries = tokio::fs::read_dir(&directory).await.map_err(failed)?;
            while let Some(entry) = entries.next_entry().await.map_err(failed)? {
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let kind = entry.file_type().await.map_err(failed)?;
                let path = entry.path();
                if kind.is_dir() {
                    if depth == Depth::Everything {
                        pending.push(path);
                    }
                } else if RecognizedSyntax::is_candidate(&path) && Self::is_file(&path).await {
                    files.push(path);
                }
            }
        }
        files.sort();
        Ok(files)
    }

    /// A regular file, or a link to one. A dangling link is not.
    async fn is_file(path: &Path) -> bool {
        tokio::fs::metadata(path)
            .await
            .is_ok_and(|metadata| metadata.is_file())
    }
}
