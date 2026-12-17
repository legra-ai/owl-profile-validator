//! An operand visitor assembled from per-node closures.

use std::marker::PhantomData;

use owl_structural_model::{ClassExpression, DataRange};

use crate::operand_walk::{OperandVisitor, RangeVisit};

/// Inspects class expressions, data ranges and literals with closures. A
/// range the range closure accepts is descended into.
pub(crate) struct OperandClosures<C, R, F, V> {
    class: C,
    range: R,
    literal: F,
    found: PhantomData<fn() -> V>,
}

impl<C, R, F, V> OperandClosures<C, R, F, V> {
    pub(crate) fn new(class: C, range: R, literal: F) -> Self {
        Self {
            class,
            range,
            literal,
            found: PhantomData,
        }
    }
}

impl<'a, L: 'a, B: 'a, C, R, F, V> OperandVisitor<'a, L, B> for OperandClosures<C, R, F, V>
where
    C: FnMut(&'a ClassExpression<L, B>) -> Option<V>,
    R: FnMut(&'a DataRange<L>) -> Option<V>,
    F: FnMut(&'a L) -> Option<V>,
{
    type Found = V;

    fn class(&mut self, class: &'a ClassExpression<L, B>) -> Option<V> {
        (self.class)(class)
    }

    fn range(&mut self, range: &'a DataRange<L>) -> RangeVisit<V> {
        (self.range)(range).map_or(RangeVisit::Descend, RangeVisit::Reject)
    }

    fn literal(&mut self, literal: &'a L) -> Option<V> {
        (self.literal)(literal)
    }
}
