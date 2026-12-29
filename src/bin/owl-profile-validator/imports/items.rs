//! The statements of a document, or none for a missing import.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use futures_core::Stream;
use owl_ontology_pool::LoaderError;
use owl_structural_model::DocumentItem;

/// The body stream of [`ImportLoader`](super::ImportLoader); `I` is that of a
/// file.
#[derive(Debug)]
pub struct ImportItems<I>(Option<I>);

impl<I> ImportItems<I> {
    /// A document that was found.
    pub const fn of(items: I) -> Self {
        Self(Some(items))
    }

    /// The stand-in for a missing import: no statements.
    pub const fn none() -> Self {
        Self(None)
    }
}

impl<I: Stream<Item = Result<DocumentItem, LoaderError>> + Unpin> Stream for ImportItems<I> {
    type Item = Result<DocumentItem, LoaderError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match &mut self.0 {
            Some(items) => Pin::new(items).poll_next(context),
            None => Poll::Ready(None),
        }
    }
}
