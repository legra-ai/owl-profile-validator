//! The IRIs an ontology file goes by, read from its header alone.

use std::{num::NonZeroUsize, path::Path};

use iri_rfc3987::Iri;
use owl_structural_model::{
    BytesError, DocumentSource, FormatError, FormatInput, OntologyFormat, OntologyId, ReadOnce,
};
use tokio::fs::File;

use crate::{formats::Formats, input::StandardInput};

/// The ontology IRI and version IRI a file declares.
///
/// Many files may lie next to an ontology, some of them very large, so a
/// format reads no further than it needs for the name.
#[derive(Debug)]
pub struct DeclaredIris(Option<OntologyId>);

impl DeclaredIris {
    /// Read the name of the ontology in the file at `path`.
    pub async fn read(
        path: &Path,
        source: &DocumentSource,
        formats: &Formats,
    ) -> Result<Self, FormatError> {
        let file = File::open(path).await.map_err(BytesError::from)?;
        let size = file.metadata().await.map_err(BytesError::from)?.len();
        // A codec that asks for one number may hold the whole file, as it does
        // for one statement that is as long as the file.
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let size = NonZeroUsize::new(size).unwrap_or(NonZeroUsize::MIN);
        let input = FormatInput::new(ReadOnce::new(file), source.location(), source.syntax())
            .with_held_bytes(size);
        formats.name(input).await.map(Self)
    }

    /// Read the name of the ontology on standard input.
    pub async fn of_standard_input(
        input: &StandardInput,
        source: &DocumentSource,
        formats: &Formats,
    ) -> Result<Self, FormatError> {
        formats.name(input.for_format(source)).await.map(Self)
    }

    /// The IRIs an import may use for the file.
    pub fn iris(&self) -> impl Iterator<Item = &Iri<String>> {
        self.0
            .iter()
            .flat_map(|id| id.ontology_iri().into_iter().chain(id.version_iri()))
    }
}
