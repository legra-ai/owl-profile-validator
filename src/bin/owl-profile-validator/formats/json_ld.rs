//! JSON-LD.

use futures_util::{Stream, stream};
use owl_structural_model::{DocumentBytes, DocumentSyntax, FormatError, FormatInput};
use rdf_jsonld_codec::{JsonLdReader, ReadOptions};
use rdf_structural_model::{GraphName, Quad, Triple};
use tokio::io::BufReader;

use super::rdf::TripleSource;

/// JSON-LD, without contexts from elsewhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonLdSource;

impl TripleSource for JsonLdSource {
    fn reads(syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::JsonLd
    }

    async fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> Result<impl Stream<Item = Result<Triple, FormatError>> + Send + use<S>, FormatError> {
        let iri = input.location().iri().clone();
        let options = ReadOptions {
            base: Some(iri.clone()),
            max_bytes: input.held_bytes().get(),
            ..ReadOptions::new(iri)
        };
        let bytes = BufReader::new(input.read().await?);
        let reader = JsonLdReader::new(bytes, options).map_err(FormatError::decode)?;
        Ok(stream::try_unfold(Box::new(reader), async |mut reader| {
            loop {
                match reader
                    .next_quad()
                    .await
                    .map(|quad| quad.map(Quad::into_parts))
                {
                    Ok(Some((triple, GraphName::Default))) => return Ok(Some((triple, reader))),
                    // Of a named graph.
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
