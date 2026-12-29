//! Turtle and N-Triples.

use std::num::NonZeroUsize;

use futures_util::{Stream, stream};
use owl_structural_model::{DocumentBytes, DocumentSyntax, FormatError, FormatInput};
use rdf_structural_model::{DatasetItem, Triple};
use rdf_turtle_codec::{RdfVersion, ReadLimits, Syntax, TurtleReader};
use tokio::io::BufReader;

use super::rdf::TripleSource;

/// Turtle, and N-Triples, which is a part of it.
#[derive(Debug, Clone, Copy, Default)]
pub struct TurtleSource;

impl TurtleSource {
    const LIMITS: ReadLimits = ReadLimits {
        token_bytes: NonZeroUsize::new(1 << 20).expect("1 MiB is not zero"),
        prefixes: 4096,
    };
}

impl TripleSource for TurtleSource {
    fn reads(syntax: DocumentSyntax) -> bool {
        matches!(syntax, DocumentSyntax::Turtle | DocumentSyntax::NTriples)
    }

    async fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> Result<impl Stream<Item = Result<Triple, FormatError>> + Send + use<S>, FormatError> {
        let iri = input.location().iri().clone();
        let bytes = BufReader::new(input.read().await?);
        let (syntax, version) = (Syntax::Turtle, RdfVersion::V12);
        let reader = TurtleReader::new(bytes, syntax, version, iri.clone(), Self::LIMITS)
            .with_base(iri)
            .map_err(FormatError::decode)?;
        Ok(stream::try_unfold(Box::new(reader), async |mut reader| {
            loop {
                match reader.next_item().await {
                    Ok(Some(DatasetItem::Quad(quad))) => {
                        return Ok(Some((quad.into_parts().0, reader)));
                    }
                    // A prefix or a base.
                    Ok(Some(_)) => {}
                    Ok(None) => return Ok(None),
                    Err(error) => {
                        return Err(FormatError::decode(error).at(reader.error_position()));
                    }
                }
            }
        }))
    }
}
