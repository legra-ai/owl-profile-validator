//! Imports for which no local file was found.

use std::path::PathBuf;

use owl_structural_model::ImportIri;

use crate::place::FileName;

/// An import that could not be loaded.
#[derive(Debug, Clone)]
pub struct MissingImport {
    /// The imported ontology.
    pub import: ImportIri,
    /// The first file found importing it.
    pub importer: Option<FileName>,
    /// Why no file was chosen.
    pub why: WhyMissing,
}

/// Why no file was chosen for an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhyMissing {
    /// No catalog names it and no file searched declares it.
    NotFound,
    /// A catalog names a file that does not exist.
    CatalogTarget(PathBuf),
    /// Several files declare it.
    // bounded: the files declaring one ontology.
    Ambiguous(Vec<PathBuf>),
}

impl MissingImport {
    /// What the user can do about it, as one sentence.
    pub fn hint(&self) -> String {
        match &self.why {
            WhyMissing::NotFound => {
                "Save a copy next to your ontology, or name the directory that has one with --search."
                    .to_owned()
            }
            WhyMissing::CatalogTarget(path) => format!(
                "The catalog says it is in {}, but there is no such file.",
                FileName::of(path)
            ),
            WhyMissing::Ambiguous(paths) => {
                let names: Vec<_> = paths
                    .iter()
                    .take(3)
                    .map(|path| FileName::of(path).to_string())
                    .collect();
                let more = match paths.len().saturating_sub(names.len()) {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                format!(
                    "Several files declare it: {}{more}. Say which one to use in a --catalog.",
                    names.join(", ")
                )
            }
        }
    }
}
