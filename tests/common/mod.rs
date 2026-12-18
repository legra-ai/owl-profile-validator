//! Drive closure checks over in-memory fixtures as asynchronous streams.
// Each test crate uses the subset of helpers its checks need.
#![allow(dead_code)]

use std::convert::Infallible;

use futures_util::stream;
use owl_profile_validator::{ClosureCheck, DocumentId, ScopedAxiom};
use owl_structural_model::Axiom;

/// Scan `items` in order as a stream that cannot fail.
pub async fn scan<I, C>(check: C, items: &[I]) -> Result<Option<C::Violation>, C::Error>
where
    I: Clone + Send + Sync,
    C: ClosureCheck<I> + Send,
    C::Violation: Send,
    C::Error: Send,
{
    check
        .scan(stream::iter(items.iter().cloned().map(Ok::<_, Infallible>)))
        .await
        .map_err(|error| error.into_check_error())
}

/// Place each document's axioms, in order, into one scoped closure.
pub fn documents<L: Clone, B: Clone>(documents: &[&[Axiom<L, B>]]) -> Vec<ScopedAxiom<L, B>> {
    documents
        .iter()
        .enumerate()
        .flat_map(|(index, axioms)| {
            axioms
                .iter()
                .cloned()
                .map(move |axiom| ScopedAxiom::new(DocumentId::new(index), axiom))
        })
        .collect()
}

pub mod closure;
