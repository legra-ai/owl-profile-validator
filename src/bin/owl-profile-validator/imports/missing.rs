//! Imports for which no local file was found.

use std::path::PathBuf;

use iri_rfc3987::IriRef;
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
    /// What the user can do about it, and where the importing document says
    /// that a copy is.
    pub fn hint(&self) -> String {
        let mut hint = self.advice();
        let mut stated = self.import.stated_locations();
        let named: Vec<_> = stated
            .by_ref()
            .take(Self::NAMED)
            .map(IriRef::as_str)
            .collect();
        if !named.is_empty() {
            let more = Self::more(stated.len());
            hint.push_str(" The ontology that imports it says that a copy is at ");
            hint.push_str(&named.join(" or "));
            hint.push_str(&more);
            hint.push('.');
        }
        hint
    }

    /// How many files or places one hint names.
    const NAMED: usize = 3;

    fn more(count: usize) -> String {
        match count {
            0 => String::new(),
            more => format!(" and {more} more"),
        }
    }

    fn advice(&self) -> String {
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
                    .take(Self::NAMED)
                    .map(|path| FileName::of(path).to_string())
                    .collect();
                let more = Self::more(paths.len().saturating_sub(names.len()));
                format!(
                    "Several files declare it: {}{more}. Say which one to use in a --catalog.",
                    names.join(", ")
                )
            }
        }
    }
}
