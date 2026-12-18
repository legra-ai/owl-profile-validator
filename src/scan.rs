//! Incremental closure scans: a check observes one axiom at a time, pulled
//! from an asynchronous source under back-pressure, and keeps only state
//! bounded by the vocabulary of the closure.

use std::{fmt, future::poll_fn, pin::pin};

use futures_core::Stream;

use crate::cooperative::Cooperation;

/// The zero-based ordinal of an item in the scanned input stream.
///
/// Diagnostics name the offending axiom by this position instead of borrowing
/// it, so the caller can map it back to its own source location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AxiomPosition(u64);

impl AxiomPosition {
    /// The position of the first item of a stream.
    pub const FIRST: Self = Self(0);

    /// Name the item at a zero-based ordinal.
    #[must_use]
    pub const fn new(ordinal: u64) -> Self {
        Self(ordinal)
    }

    /// The zero-based ordinal of the item.
    #[must_use]
    pub const fn ordinal(self) -> u64 {
        self.0
    }

    pub(crate) fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl fmt::Display for AxiomPosition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "axiom #{}", self.0)
    }
}

/// Why a scan stopped without a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError<S, C> {
    /// The axiom source failed.
    Source(S),
    /// The check failed, for example by exhausting its work budget.
    Check(C),
}

impl<C> ScanError<std::convert::Infallible, C> {
    /// The check error of a scan over a source that cannot fail.
    pub fn into_check_error(self) -> C {
        match self {
            Self::Source(never) => match never {},
            Self::Check(error) => error,
        }
    }
}

impl<S: fmt::Display, C: fmt::Display> fmt::Display for ScanError<S, C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => write!(formatter, "axiom source failed: {error}"),
            Self::Check(error) => error.fmt(formatter),
        }
    }
}

impl<S: std::error::Error, C: std::error::Error> std::error::Error for ScanError<S, C> {}

/// A check over a whole axiom closure that consumes its input one item at a
/// time and never retains the items themselves.
///
/// Every step is asynchronous: an implementation may consult a store or an
/// index that has to reload evicted data before it can answer. Every future
/// is `Send`, so a scan can be spawned on a multi-threaded executor.
pub trait ClosureCheck<Item> {
    /// The owned evidence of the first violation.
    type Violation;
    /// Why the check could not reach a verdict.
    type Error;

    /// Observe the next item of the closure.
    ///
    /// # Errors
    ///
    /// Returns the check's error when it cannot reach a verdict.
    fn observe(
        &mut self,
        position: AxiomPosition,
        item: &Item,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// True once further items cannot change the verdict.
    fn is_decided(&self) -> bool {
        false
    }

    /// The verdict after the last observed item.
    ///
    /// # Errors
    ///
    /// Returns the check's error when it cannot reach a verdict.
    fn finish(self) -> impl Future<Output = Result<Option<Self::Violation>, Self::Error>> + Send;

    /// Pull the closure from `items` one item at a time and return the verdict.
    ///
    /// The next item is requested only after the previous one has been
    /// observed and dropped, and pulling stops as soon as the verdict is
    /// decided. The scan hands control back to the executor at a fixed
    /// interval, even when the stream always has its next item ready.
    fn scan<S, E>(
        mut self,
        items: S,
    ) -> impl Future<Output = Result<Option<Self::Violation>, ScanError<E, Self::Error>>> + Send
    where
        Self: Sized + Send,
        Item: Send + Sync,
        Self::Violation: Send,
        Self::Error: Send,
        E: Send,
        S: Stream<Item = Result<Item, E>> + Send,
    {
        async move {
            let mut items = pin!(items);
            let mut position = AxiomPosition::FIRST;
            let mut cooperation = Cooperation::new();
            while !self.is_decided() {
                let Some(item) = poll_fn(|context| items.as_mut().poll_next(context)).await else {
                    break;
                };
                let item = item.map_err(ScanError::Source)?;
                self.observe(position, &item)
                    .await
                    .map_err(ScanError::Check)?;
                position = position.next();
                cooperation.tick().await;
            }
            self.finish().await.map_err(ScanError::Check)
        }
    }
}
