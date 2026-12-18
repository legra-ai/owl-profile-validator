//! The work budget of the closure-wide checks.

use std::fmt;

/// The work budget given to each closure-wide check of a membership scan.
///
/// Every closure-wide check counts its own units of work (axiom visits,
/// operand visits, graph edges; each check documents its unit) and gives up
/// when it has spent this many. A check that gives up makes the verdict
/// undecided, never positive. A budget of a few times the closure's axiom
/// count is a reasonable start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CheckBudget(usize);

impl CheckBudget {
    /// A budget that no closure can exhaust.
    pub const UNLIMITED: Self = Self(usize::MAX);

    /// Allow each closure-wide check at most `units` units of work.
    #[must_use]
    pub const fn new(units: usize) -> Self {
        Self(units)
    }

    /// The units of work each closure-wide check may spend.
    #[must_use]
    pub const fn units(self) -> usize {
        self.0
    }
}

impl fmt::Display for CheckBudget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} work units", self.0)
    }
}
