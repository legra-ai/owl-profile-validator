//! Why a run ended without an answer.

use std::{io, path::PathBuf};

use owl_ontology_pool::{DocumentDigest, LoaderError};
use owl_profile_validator::ClosureInputError;
use owl_structural_model::{DocumentLocation, DocumentSyntax, RegistryError};
use thiserror::Error;

use crate::{exit::ExitStatus, input::Unsniffable, place::FileName, report::OutputError};

/// The registry error of this tool's loader.
pub type ClosureError = RegistryError<LoaderError, DocumentDigest>;

/// Why a run ended without an answer.
#[derive(Debug, Error)]
pub enum Failure {
    /// A file or directory named on the command line, or its search path.
    #[error("{}: {source}", FileName::of(path))]
    File {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// Reading or spooling standard input.
    #[error("standard input: {0}")]
    StandardInput(#[source] io::Error),
    /// A directory without a single ontology file.
    #[error(
        "{}: no ontology files here (looked for .ttl, .nt, .rdf, .rdfs, .owl, .xml, .jsonld, .ofn, .fss and .owx)",
        FileName::of(.0)
    )]
    EmptyDirectory(PathBuf),
    /// A file whose syntax cannot be recognised.
    #[error("{0}")]
    Syntax(#[from] Unsniffable),
    /// Loading the closure.
    #[error("{}", Self::describe(.0))]
    Closure(#[source] ClosureError),
    /// The scan rejected the order of its input: a defect of this tool.
    #[error("internal error, please report it: {0}")]
    Protocol(#[from] ClosureInputError),
    /// Writing the result.
    #[error(transparent)]
    Output(#[from] OutputError),
    /// Finding out how much memory there is.
    #[error("cannot tell how much memory is available ({0}); set it with --memory")]
    Memory(#[source] io::Error),
    /// The user interrupted the run.
    #[error("interrupted")]
    Interrupted,
}

impl Failure {
    /// The exit status of the failure.
    pub const fn status(&self) -> ExitStatus {
        match self {
            Self::File { .. } | Self::StandardInput(_) | Self::Output(_) | Self::Memory(_) => {
                ExitStatus::Io
            }
            Self::Interrupted => ExitStatus::Interrupted,
            Self::Closure(RegistryError::Source(LoaderError::Io { .. }))
            | Self::Closure(RegistryError::ContentChanged { .. })
            | Self::Closure(RegistryError::Pool(_))
            | Self::Closure(RegistryError::Thrashing { .. })
            | Self::Protocol(_) => ExitStatus::Io,
            Self::EmptyDirectory(_) | Self::Syntax(_) | Self::Closure(_) => ExitStatus::Unreadable,
        }
    }

    /// Whether the reader of the output went away, which needs no message.
    pub const fn is_closed_output(&self) -> bool {
        matches!(self, Self::Output(OutputError::Closed))
    }

    fn describe(error: &ClosureError) -> String {
        match error {
            RegistryError::Source(error) => Self::describe_source(error),
            RegistryError::ContentChanged { source_doc, .. } => format!(
                "{} changed while it was being checked; run the check again",
                FileName::at(source_doc.location())
            ),
            RegistryError::Thrashing { ontology, .. } => format!(
                "not enough memory to keep {ontology} loaded; give more with --memory ({error})"
            ),
            RegistryError::ImportGraph(_) => {
                format!("{error}: an imported ontology must have an ontology IRI")
            }
            other => other.to_string(),
        }
    }

    fn describe_source(error: &LoaderError) -> String {
        let at = |location: &DocumentLocation| FileName::at(location);
        match error {
            LoaderError::Io { path, source } => format!("{}: {source}", FileName::of(path)),
            LoaderError::Header { location, reason } => format!(
                "{}: not one ontology: {reason}. Add a statement such as \
                 `<http://example.org/my-ontology> a owl:Ontology .`",
                at(location)
            ),
            LoaderError::Decode { location, source } => {
                format!("{}: cannot be read: {source}", at(location))
            }
            LoaderError::UnsupportedSyntax(DocumentSyntax::Manchester) => {
                "Manchester syntax (.omn) is not supported; save the ontology as Turtle, RDF/XML, \
                 OWL/XML or functional syntax"
                    .to_owned()
            }
            other => other.to_string(),
        }
    }
}
