//! `RDFa` in HTML and XHTML pages.

use std::num::NonZeroUsize;

use futures_util::{Stream, future::Either, stream};
use owl_structural_model::{DocumentBytes, DocumentSyntax, FormatError, FormatInput};
use rdf_rdfa_codec::{ByteLimit, Config, HtmlReader, XhtmlReader};
use rdf_structural_model::Triple;
use tokio::io::BufReader;

use super::rdf::TripleSource;

/// `RDFa` in a page: XHTML if its name ends in `.xhtml`, HTML otherwise.
///
/// JSON-LD inside a page is not read.
#[derive(Debug, Clone, Copy, Default)]
pub struct RdfaSource;

impl RdfaSource {
    /// The deepest nesting of elements, as deep as browsers go.
    const DEPTH: NonZeroUsize = NonZeroUsize::new(512).expect("512 is not zero");
    const XHTML: &str = ".xhtml";

    fn is_xhtml(path: &str) -> bool {
        path.len()
            .checked_sub(Self::XHTML.len())
            .and_then(|start| path.get(start..))
            .is_some_and(|end| end.eq_ignore_ascii_case(Self::XHTML))
    }
}

impl TripleSource for RdfaSource {
    fn reads(syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::Rdfa
    }

    async fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> Result<impl Stream<Item = Result<Triple, FormatError>> + Send + use<S>, FormatError> {
        let iri = input.location().iri().clone();
        let is_xhtml = Self::is_xhtml(iri.as_str());
        let config = Config::new(iri, ByteLimit::new(input.held_bytes()), Self::DEPTH);
        let bytes = BufReader::new(input.read().await?);
        // Boxed, because `try_unfold` moves its state at every triple.
        Ok(if is_xhtml {
            let reader = Box::new(XhtmlReader::new(bytes, &config));
            Either::Left(stream::try_unfold(
                reader,
                async |mut reader| match reader.next().await {
                    Ok(triple) => Ok(triple.map(|triple| (triple, reader))),
                    Err(error) => Err(FormatError::decode(error).at(reader.error_position())),
                },
            ))
        } else {
            let reader = Box::new(HtmlReader::new(bytes, &config));
            Either::Right(stream::try_unfold(
                reader,
                async |mut reader| match reader.next().await {
                    Ok(triple) => Ok(triple.map(|triple| (triple, reader))),
                    Err(error) => Err(FormatError::decode(error).at(reader.error_position())),
                },
            ))
        })
    }
}
