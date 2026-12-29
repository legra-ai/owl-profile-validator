//! RDF/XML.

use futures_util::{Stream, stream};
use owl_structural_model::{DocumentBytes, DocumentSyntax, FormatError, FormatInput};
use rdf_structural_model::Triple;
use rdf_xml_codec::{Config, RdfXmlReader};
use tokio::io::BufReader;

use super::rdf::TripleSource;

/// RDF/XML.
#[derive(Debug, Clone, Copy, Default)]
pub struct RdfXmlSource;

impl TripleSource for RdfXmlSource {
    fn reads(syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::RdfXml
    }

    async fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> Result<impl Stream<Item = Result<Triple, FormatError>> + Send + use<S>, FormatError> {
        let iri = input.location().iri().clone();
        let config = Config::new(iri.clone(), iri, input.held_bytes());
        let reader = RdfXmlReader::new(BufReader::new(input.read().await?), config);
        // Boxed, because `try_unfold` moves its state at every triple.
        Ok(stream::try_unfold(
            Box::new(reader),
            async |mut reader| match reader.next_triple().await {
                Ok(triple) => Ok(triple.map(|triple| (triple, reader))),
                Err(error) => Err(FormatError::decode(error).at(reader.error_position())),
            },
        ))
    }
}
