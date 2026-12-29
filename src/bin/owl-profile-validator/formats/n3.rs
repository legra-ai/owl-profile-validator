//! Notation3.

use std::num::NonZeroUsize;

use futures_util::{Stream, stream};
use iri_rfc3987::Iri;
use owl_structural_model::{DocumentBytes, DocumentSyntax, FormatError, FormatInput};
use rdf_n3_codec::{Item, N3Reader, ReadLimits, Term as N3Term};
use rdf_structural_model::{Subject, Term, Triple};
use tokio::io::BufReader;

use super::rdf::TripleSource;

/// Notation3, as far as a document is an RDF graph.
///
/// OWL 2 gives no meaning to a formula, such as a rule, or to a variable. A
/// document with one of those is refused: without it, it would say something
/// else.
#[derive(Debug, Clone, Copy, Default)]
pub struct N3Source;

impl N3Source {
    const LIMITS: ReadLimits = ReadLimits {
        token_bytes: NonZeroUsize::new(1 << 20).expect("1 MiB is not zero"),
        prefixes: 4096,
    };
    const FORMULA: &str = "a formula or rule of Notation3 has no meaning in OWL 2";
    const NOT_RDF: &str = "a statement with a variable, or without an IRI as its predicate and an \
                           IRI or blank node as its subject, has no meaning in OWL 2";

    /// The statement in the terms of RDF, with the blank nodes of `scope`.
    fn triple(terms: [N3Term<'_>; 3], scope: &Iri<String>) -> Result<Triple, FormatError> {
        let [subject, predicate, object] = terms;
        let subject = match subject {
            N3Term::Iri(iri) => Subject::Iri(iri.to_iri()),
            N3Term::BlankNode(node) => {
                Subject::BlankNode(node.to_blank_node(scope).map_err(FormatError::decode)?)
            }
            _ => return Err(FormatError::refused(Self::NOT_RDF)),
        };
        let N3Term::Iri(predicate) = predicate else {
            return Err(FormatError::refused(Self::NOT_RDF));
        };
        let object = match object {
            N3Term::Iri(iri) => Term::Iri(iri.to_iri()),
            N3Term::BlankNode(node) => {
                Term::BlankNode(node.to_blank_node(scope).map_err(FormatError::decode)?)
            }
            N3Term::Literal(literal) => {
                Term::Literal(literal.to_literal().map_err(FormatError::decode)?)
            }
            N3Term::Triple(triple) => Term::triple(Self::triple(triple.terms(), scope)?),
            N3Term::Variable(_) => return Err(FormatError::refused(Self::NOT_RDF)),
            N3Term::Formula(_) => return Err(FormatError::refused(Self::FORMULA)),
        };
        Ok(Triple::new(subject, predicate.to_iri(), object))
    }
}

impl TripleSource for N3Source {
    fn reads(syntax: DocumentSyntax) -> bool {
        syntax == DocumentSyntax::N3
    }

    async fn triples<S: DocumentBytes + 'static>(
        input: &mut FormatInput<'_, S>,
    ) -> Result<impl Stream<Item = Result<Triple, FormatError>> + Send + use<S>, FormatError> {
        let scope = input.location().iri().clone();
        let bytes = BufReader::new(input.read().await?);
        let reader = N3Reader::new(bytes, Self::LIMITS)
            .with_base(scope.clone())
            .with_item_positions();
        // Boxed, because `try_unfold` moves its state at every triple.
        let state = Box::new((reader, scope));
        Ok(stream::try_unfold(state, async |mut state| {
            let (reader, scope) = &mut *state;
            loop {
                let triple = match reader.lend_item().await {
                    Ok(Some(Item::Statement(statement))) => Self::triple(
                        [statement.subject, statement.predicate, statement.object],
                        scope,
                    ),
                    // Its variable is refused where a statement uses it.
                    Ok(Some(Item::Quantifier(_))) => continue,
                    Ok(Some(Item::FormulaStart { .. } | Item::FormulaEnd { .. })) => {
                        Err(FormatError::refused(Self::FORMULA))
                    }
                    Ok(None) => return Ok(None),
                    Err(error) => {
                        return Err(FormatError::decode(error).at(reader.error_position()));
                    }
                };
                return match triple {
                    Ok(triple) => Ok(Some((triple, state))),
                    Err(error) => Err(error.at(reader.item_position())),
                };
            }
        }))
    }
}
