//! OWL/JSON.

use std::pin::Pin;

use futures_util::{Stream, StreamExt, stream};
use owl_json_codec::{DocumentError, OwlJsonReader, ReadError, ReadOptions};
use owl_structural_model::{
    DeclarationContext, DocumentBytes, DocumentItem, DocumentSyntax, FormatError, FormatInput,
    ImportIri, OntologyFormat, OntologyHeader, OpenedDocument,
};
use rdf_structural_model::DocumentPosition;
use thiserror::Error;

/// Reads OWL 2 in JSON, in the pretty form and the line form.
#[derive(Debug, Clone, Copy, Default)]
pub struct OwlJsonFormat;

/// An error whose line is known, and said by the [`FormatError`] around it.
#[derive(Debug, Error)]
#[error("{}, {}: {}", .0.code(), .0.path(), .0.kind())]
struct OnLine(Box<DocumentError>);

impl OwlJsonFormat {
    /// The error with its place. Among the axioms of the pretty form the codec
    /// knows the byte and not the line; its own message says which byte.
    fn error(error: ReadError) -> FormatError {
        let ReadError::Document(error) = error else {
            return FormatError::decode(error);
        };
        let place = error.position();
        match place.line() {
            Some(line) => FormatError::decode(OnLine(error))
                .at(Some(DocumentPosition::new(place.offset(), line))),
            None => FormatError::decode(ReadError::Document(error)),
        }
    }
}

impl OntologyFormat for OwlJsonFormat {
    type Items<S, D>
        = Pin<Box<dyn Stream<Item = Result<DocumentItem, FormatError>> + Send>>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::OwlJson
    }

    async fn open<S, D>(
        &self,
        mut input: FormatInput<'_, S>,
        _: D,
    ) -> Result<OpenedDocument<Self::Items<S, D>>, FormatError>
    where
        S: DocumentBytes + 'static,
        D: DeclarationContext + 'static,
    {
        let scope = input.location().iri().clone();
        let mut reader = OwlJsonReader::new(input.read().await?, scope, ReadOptions::default());
        let (id, imports, annotations) = {
            let header = reader.header().await.map_err(Self::error)?;
            // bounded: the header of one document, within the limits of the codec.
            let imports = header.imports().iter();
            (
                header.ontology_id().clone(),
                imports
                    .map(|import| ImportIri::new(import.iri().clone()))
                    .collect(),
                header.annotations().to_vec(),
            )
        };
        let annotations = stream::iter(annotations)
            .map(|annotation| Ok(DocumentItem::OntologyAnnotation(Box::new(annotation))));
        // Boxed, because `try_unfold` moves its state at every axiom.
        let axioms = stream::try_unfold(Box::new(reader), async |mut reader| {
            match reader.next_axiom().await {
                Ok(entry) => {
                    Ok(entry.map(|entry| (DocumentItem::Axiom(entry.into_axiom()), reader)))
                }
                Err(error) => Err(Self::error(error)),
            }
        });
        let header = OntologyHeader::new(id, imports);
        Ok(OpenedDocument::new(
            header,
            Box::pin(annotations.chain(axioms)),
        ))
    }
}
