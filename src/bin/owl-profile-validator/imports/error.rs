//! Why an ontology could not be found or read.

use owl_ontology_pool::LoaderError;
use owl_structural_model::{DocumentLocation, FormatError};

use crate::place::FileName;

/// Why [`ImportLoader`](super::ImportLoader) could not find or read an
/// ontology.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// Finding or reading a file.
    #[error(transparent)]
    File(#[from] LoaderError),
    /// Reading the ontology on standard input.
    #[error("{}: {error}", FileName::at(location))]
    StandardInput {
        location: Box<DocumentLocation>,
        #[source]
        error: FormatError,
    },
}

impl ImportError {
    /// Standard input, which goes by `location`, could not be read.
    pub fn standard_input(location: &DocumentLocation, error: FormatError) -> Self {
        Self::StandardInput {
            location: Box::new(location.clone()),
            error,
        }
    }

    /// The document that a format could not read, and why.
    pub fn of_format(&self) -> Option<(&DocumentLocation, &FormatError)> {
        match self {
            Self::File(LoaderError::Format(failure)) => Some((failure.location(), failure.error())),
            Self::File(_) => None,
            Self::StandardInput { location, error } => Some((location, error)),
        }
    }
}
