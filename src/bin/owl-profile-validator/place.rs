//! How files are named in messages.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use owl_ontology_pool::FileLocation;
use owl_structural_model::DocumentLocation;

use crate::input::SpooledInput;

/// A file as people know it: relative to the working directory when it lies
/// below it, absolute otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName(String);

impl FileName {
    /// What standard input is called.
    pub const STANDARD_INPUT: &str = "standard input";

    /// The name of a path.
    pub fn of(path: &Path) -> Self {
        if SpooledInput::is_at(path) {
            return Self::standard_input();
        }
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let below = std::env::current_dir()
            .ok()
            .and_then(|here| absolute.strip_prefix(here).ok().map(Path::to_path_buf))
            .filter(|relative| !relative.as_os_str().is_empty());
        Self(below.unwrap_or(absolute).display().to_string())
    }

    /// The name of a document's location, which is the location itself when
    /// it is not a file.
    pub fn at(location: &DocumentLocation) -> Self {
        Self::path_at(location).map_or_else(
            || Self(location.iri().as_str().to_owned()),
            |path| Self::of(&path),
        )
    }

    /// The file of a document's location.
    pub fn path_at(location: &DocumentLocation) -> Option<PathBuf> {
        FileLocation::try_from_location(location)
            .ok()
            .map(|file| file.path().to_path_buf())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Standard input.
    pub fn standard_input() -> Self {
        Self(Self::STANDARD_INPUT.to_owned())
    }
}

impl fmt::Display for FileName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
