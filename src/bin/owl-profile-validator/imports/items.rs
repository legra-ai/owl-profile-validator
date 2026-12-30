//! The statements of a document, or none for a missing import.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use futures_core::Stream;
use owl_ontology_pool::LoaderError;
use owl_structural_model::{DocumentItem, DocumentLocation, FormatError};

use super::ImportError;

/// The body stream of [`ImportLoader`](super::ImportLoader); `F` is that of a
/// file, `S` that of standard input.
#[derive(Debug)]
pub enum ImportItems<F, S> {
    /// A file.
    File(F),
    /// Standard input, which goes by this location.
    StandardInput(S, Box<DocumentLocation>),
    /// The stand-in for a missing import: no statements.
    None,
}

impl<F, S> Stream for ImportItems<F, S>
where
    F: Stream<Item = Result<DocumentItem, LoaderError>> + Unpin,
    S: Stream<Item = Result<DocumentItem, FormatError>> + Unpin,
{
    type Item = Result<DocumentItem, ImportError>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match &mut *self {
            Self::File(items) => Pin::new(items)
                .poll_next(context)
                .map(|item| item.map(|item| item.map_err(ImportError::from))),
            Self::StandardInput(items, location) => {
                Pin::new(items).poll_next(context).map(|item| {
                    item.map(|item| {
                        item.map_err(|error| ImportError::standard_input(location, error))
                    })
                })
            }
            Self::None => Poll::Ready(None),
        }
    }
}
