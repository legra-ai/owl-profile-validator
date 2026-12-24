//! Cooperative yielding for long-running checks.
//!
//! A check never assumes its inputs stay in memory, so it runs inside an
//! executor next to the work that loads and evicts them. Long loops hand
//! control back to the executor every [`Cooperation::UNITS_PER_YIELD`] units of
//! work, even when every input is immediately ready, so a wide axiom or an
//! always-ready stream cannot starve other tasks. The library depends on no
//! runtime: the yield wakes its own task and returns `Pending` once.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

/// Counts units of work and yields to the executor at a fixed interval.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Cooperation {
    units: usize,
}

impl Cooperation {
    /// Units of work between two yields.
    pub(crate) const UNITS_PER_YIELD: usize = 256;

    /// Start counting from zero.
    pub(crate) const fn new() -> Self {
        Self { units: 0 }
    }

    /// Account for one unit of work, yielding once the interval is reached.
    ///
    /// The count happens in the call. The returned future is ready at once
    /// for all but one unit per interval.
    #[inline]
    pub(crate) fn tick(&mut self) -> Yield {
        self.units += 1;
        if self.units < Self::UNITS_PER_YIELD {
            return Yield { pending: false };
        }
        self.units = 0;
        Yield { pending: true }
    }

    /// The first `Some` of `check` over `items`, yielding every
    /// [`Self::UNITS_PER_YIELD`] items.
    pub(crate) async fn find_map<I: IntoIterator, V>(
        items: I,
        mut check: impl FnMut(I::Item) -> Option<V>,
    ) -> Option<V> {
        let mut cooperation = Self::new();
        for item in items {
            if let Some(found) = check(item) {
                return Some(found);
            }
            cooperation.tick().await;
        }
        None
    }
}

/// Hands control back to the executor once when `pending`: wakes its own task
/// and returns `Pending`, then is ready.
#[must_use = "a yield does nothing until awaited"]
pub(crate) struct Yield {
    pending: bool,
}

impl Future for Yield {
    type Output = ();

    #[inline]
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if !self.pending {
            return Poll::Ready(());
        }
        self.pending = false;
        context.waker().wake_by_ref();
        Poll::Pending
    }
}
