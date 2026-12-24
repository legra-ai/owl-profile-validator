//! The statements of a document, or none for a missing import.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use futures_core::Stream;
use owl_ontology_pool::{DocumentItems, LoaderError};
use owl_structural_model::DocumentItem;

/// The body stream of [`ImportLoader`](super::ImportLoader).
#[derive(Debug)]
pub struct ImportItems(Option<DocumentItems>);

impl ImportItems {
    /// A document that was found.
    pub fn of(items: DocumentItems) -> Self {
        Self(Some(items))
    }

    /// The stand-in for a missing import: no statements.
    pub const fn none() -> Self {
        Self(None)
    }
}

impl Stream for ImportItems {
    type Item = Result<DocumentItem, LoaderError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match &mut self.0 {
            Some(items) => Pin::new(items).poll_next(context),
            None => Poll::Ready(None),
        }
    }
}
