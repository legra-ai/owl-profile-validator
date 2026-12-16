//! One document graph read together with the closure's entity typing.
//!
//! The reverse mapper requires explicit `owl:ObjectProperty` and
//! `owl:DatatypeProperty` typing for properties used in restrictions and
//! assertions, and FIBO declares most properties in imported documents. The
//! mapper leaves supplying that context to the caller, so each document is
//! read with the closure-wide `rdf:type` triples of named entities layered
//! under it. That layer is bounded by the closure's vocabulary.

use owl_rdf_mapping::{Pattern, RdfRead, TripleCursor};
use rdf_structural_model::Triple;

use crate::graph::{DocumentGraph, GraphCursor, OversizedTerm};

/// A document graph with the closure's entity typing beneath it.
pub struct TypedDocument<'a> {
    document: &'a DocumentGraph,
    typing: &'a DocumentGraph,
}

impl<'a> TypedDocument<'a> {
    #[must_use]
    pub fn new(document: &'a DocumentGraph, typing: &'a DocumentGraph) -> Self {
        Self { document, typing }
    }
}

/// Document rows first, then typing rows the document does not repeat.
pub struct TypedCursor<'a> {
    document: GraphCursor<'a>,
    typing: GraphCursor<'a>,
    graph: &'a DocumentGraph,
}

impl TripleCursor for TypedCursor<'_> {
    type Error = OversizedTerm;

    async fn next(&mut self) -> Result<Option<Triple>, Self::Error> {
        if let Some(triple) = self.document.next().await? {
            return Ok(Some(triple));
        }
        while let Some(triple) = self.typing.next().await? {
            if !self.graph.contains(&triple) {
                return Ok(Some(triple));
            }
        }
        Ok(None)
    }
}

impl RdfRead for TypedDocument<'_> {
    type Error = OversizedTerm;
    type Cursor<'b>
        = TypedCursor<'b>
    where
        Self: 'b;

    async fn query(
        &self,
        pattern: Pattern,
        max_term_bytes: usize,
    ) -> Result<Self::Cursor<'_>, Self::Error> {
        Ok(TypedCursor {
            document: self.document.matching(pattern.clone(), max_term_bytes),
            typing: self.typing.matching(pattern, max_term_bytes),
            graph: self.document,
        })
    }
}
