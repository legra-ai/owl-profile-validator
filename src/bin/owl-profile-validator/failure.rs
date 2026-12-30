//! Why a run ended without an answer.

use std::{fmt, io, path::PathBuf};

use owl_ontology_pool::{DocumentDigest, LoaderError};
use owl_profile_validator::ClosureInputError;
use owl_rdf_mapping::{
    LimitReached, MappingError,
    index::{IndexCodecError, IndexedReadError},
};
use owl_structural_model::{DocumentLocation, FormatError, FormatErrorKind, RegistryError};
use thiserror::Error;

use crate::{
    exit::ExitStatus,
    imports::{ImportError, MissingImport},
    input::Unsniffable,
    place::FileName,
    report::OutputError,
    scan::Closure,
};

/// The registry error of this tool's loader.
pub type ClosureError = RegistryError<ImportError, DocumentDigest>;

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
    /// Reading or copying standard input.
    #[error("standard input: {0}")]
    StandardInput(#[source] io::Error),
    /// A directory without a single ontology file.
    #[error(
        "{}: no ontology files here (looked for .ttl, .nt, .n3, .rdf, .rdfs, .owl, .xml, .jsonld, .ofn, .fss, .owx, .omn, .owj and .owjl; name an HTML page to have it read)",
        FileName::of(.0)
    )]
    EmptyDirectory(PathBuf),
    /// A file whose syntax cannot be recognised.
    #[error("{0}")]
    Syntax(#[from] Unsniffable),
    /// Loading the closure.
    #[error("{}", Self::describe(.0))]
    Closure(#[source] ClosureError),
    /// A document could not be read while some of its imports are missing.
    /// Manchester syntax needs them to tell what a property is.
    #[error(
        "{failure}. The reason may be that these imports were not found: {}",
        Self::names(missing)
    )]
    Incomplete {
        #[source]
        failure: Box<Self>,
        // bounded: one entry per missing import.
        missing: Vec<MissingImport>,
    },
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
    pub fn status(&self) -> ExitStatus {
        match self {
            Self::File { .. } | Self::StandardInput(_) | Self::Output(_) | Self::Memory(_) => {
                ExitStatus::Io
            }
            Self::Interrupted => ExitStatus::Interrupted,
            Self::Incomplete { failure, .. } => failure.status(),
            Self::Closure(RegistryError::Source(ImportError::File(LoaderError::Io { .. })))
            | Self::Closure(RegistryError::ContentChanged { .. })
            | Self::Closure(RegistryError::Pool(_))
            | Self::Closure(RegistryError::Thrashing { .. })
            | Self::Protocol(_) => ExitStatus::Io,
            Self::Closure(RegistryError::Source(error))
                if error
                    .of_format()
                    .is_some_and(|(_, error)| Self::is_about_the_file(error)) =>
            {
                ExitStatus::Io
            }
            Self::EmptyDirectory(_) | Self::Syntax(_) | Self::Closure(_) => ExitStatus::Unreadable,
        }
    }

    /// Whether the reader of the output went away, which needs no message.
    pub const fn is_closed_output(&self) -> bool {
        matches!(self, Self::Output(OutputError::Closed))
    }

    /// The same failure, with the imports that `closure` misses if they may be
    /// its reason.
    pub fn within(self, closure: &Closure) -> Self {
        let missing = closure.missing();
        match &self {
            Self::Closure(RegistryError::Source(error))
                if !missing.is_empty()
                    && error
                        .of_format()
                        .is_some_and(|(_, error)| error.kind() == FormatErrorKind::Decode) =>
            {
                Self::Incomplete {
                    failure: Box::new(self),
                    missing: missing.to_vec(),
                }
            }
            _ => self,
        }
    }

    fn names(missing: &[MissingImport]) -> String {
        let names: Vec<_> = missing
            .iter()
            .map(|missing| format!("<{}>", missing.import.iri()))
            .collect();
        names.join(", ")
    }

    /// Whether the file failed, and not what is written in it.
    fn is_about_the_file(error: &FormatError) -> bool {
        matches!(
            error.kind(),
            FormatErrorKind::Source | FormatErrorKind::Changed
        )
    }

    /// Whether more memory would help. Only the limits that `--memory` raises
    /// are named: any other, also one that is added later, gets no advice.
    fn needs_memory(error: &FormatError) -> bool {
        let Some(cause) = error.cause() else {
            return false;
        };
        matches!(
            cause.downcast_ref(),
            Some(MappingError::Limit(LimitReached::AxiomBytes(_)))
        ) || matches!(
            cause.downcast_ref::<IndexedReadError<IndexCodecError>>(),
            Some(IndexedReadError::TermTooLarge { .. })
        )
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

    fn describe_source(error: &ImportError) -> String {
        if let Some((location, error)) = error.of_format() {
            return Self::describe_failure(location, error);
        }
        let ImportError::File(error) = error else {
            return error.to_string();
        };
        match error {
            LoaderError::Io { path, source } => format!("{}: {source}", FileName::of(path)),
            LoaderError::Header { location, reason } => {
                Self::describe_header(&FileName::at(location), reason)
            }
            other => other.to_string(),
        }
    }

    fn describe_header(file: &FileName, reason: impl fmt::Display) -> String {
        format!(
            "{file}: not one ontology: {reason}. In RDF, one statement such as \
             `<http://example.org/my-ontology> a owl:Ontology .` says that the file is one"
        )
    }

    fn describe_failure(location: &DocumentLocation, error: &FormatError) -> String {
        let file = FileName::at(location);
        match error.kind() {
            FormatErrorKind::Header => Self::describe_header(&file, error),
            FormatErrorKind::Changed => {
                format!("{file} changed while it was being checked; run the check again")
            }
            FormatErrorKind::Source => format!("{file}: {error}"),
            _ if Self::needs_memory(error) => {
                format!("{file}: cannot be read: {error}; give more with --memory")
            }
            _ => format!("{file}: cannot be read: {error}"),
        }
    }
}
