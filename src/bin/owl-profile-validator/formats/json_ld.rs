//! JSON-LD.

use owl_structural_model::{
    DocumentBytes, DocumentSyntax, FormatError, FormatInput, PassedOver, TripleFormat, TripleReader,
};
use rdf_jsonld_codec::{JsonLdReader, ReadOptions};
use rdf_structural_model::{GraphName, Triple};
use tokio::io::{AsyncRead, BufReader};

/// JSON-LD, without contexts from elsewhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonLdFormat;

/// The triples of the default graph; the statements of named graphs are
/// counted.
pub struct JsonLdTriples<R: AsyncRead + Unpin> {
    // Boxed, because its state is large.
    reader: Box<JsonLdReader<BufReader<R>>>,
    in_named_graphs: u64,
}

impl TripleFormat for JsonLdFormat {
    type Triples<S>
        = JsonLdTriples<S::Reader>
    where
        S: DocumentBytes + 'static;

    fn reads(&self, syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::JsonLd
    }

    async fn triples<S: DocumentBytes + 'static>(
        &self,
        input: &mut FormatInput<'_, S>,
    ) -> Result<Self::Triples<S>, FormatError> {
        let iri = input.location().iri().clone();
        let options = ReadOptions {
            base: Some(iri.clone()),
            max_bytes: input.held_bytes().get(),
            ..ReadOptions::new(iri)
        };
        let bytes = BufReader::new(input.read().await?);
        let reader = JsonLdReader::new(bytes, options).map_err(FormatError::decode)?;
        Ok(JsonLdTriples {
            reader: Box::new(reader),
            in_named_graphs: 0,
        })
    }
}

impl<R: AsyncRead + Send + Unpin> TripleReader for JsonLdTriples<R> {
    async fn next_triple(&mut self) -> Result<Option<Triple>, FormatError> {
        loop {
            match self.reader.next_quad().await {
                Ok(Some(quad)) => match quad.into_parts() {
                    (triple, GraphName::Default) => return Ok(Some(triple)),
                    _ => self.in_named_graphs += 1,
                },
                Ok(None) => return Ok(None),
                Err(error) => {
                    return Err(FormatError::decode(error).at(self.reader.error_position()));
                }
            }
        }
    }

    fn passed_over(&self) -> PassedOver {
        PassedOver::NOTHING.with_named_graph_statements(self.in_named_graphs)
    }
}
