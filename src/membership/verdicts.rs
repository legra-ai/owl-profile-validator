//! The answer of a scan over a set of targets: one verdict per target.

use crate::membership::{target::Target, target_set::TargetSet, verdict::Verdict};

/// One [`Verdict`] for each target of a scan over a
/// [`TargetSet`](crate::TargetSet).
///
/// Every verdict has its own report with one outcome per check, exactly as
/// a scan for that target alone would give it: a check all targets share
/// ran once and its outcome is in every report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdicts {
    targets: TargetSet,
    // bounded: one verdict per target, at most four, in the order of
    // `Target::ALL`.
    verdicts: Vec<Verdict>,
    documents: usize,
    axioms: u64,
}

impl Verdicts {
    pub(super) fn new(
        targets: TargetSet,
        verdicts: Vec<Verdict>,
        documents: usize,
        axioms: u64,
    ) -> Self {
        Self {
            targets,
            verdicts,
            documents,
            axioms,
        }
    }

    /// The targets the scan answered.
    #[must_use]
    pub const fn targets(&self) -> TargetSet {
        self.targets
    }

    /// The verdict for `target`; `None` when the scan was not asked about
    /// it.
    #[must_use]
    pub fn verdict(&self, target: Target) -> Option<&Verdict> {
        self.iter().find(|verdict| verdict.target() == target)
    }

    /// True only when the scan was asked about `target` and its verdict is
    /// [`Verdict::Member`].
    #[must_use]
    pub fn is_member(&self, target: Target) -> bool {
        self.verdict(target).is_some_and(Verdict::is_member)
    }

    /// The targets the closure is a member of.
    pub fn members(&self) -> impl Iterator<Item = Target> + '_ {
        self.iter()
            .filter(|verdict| verdict.is_member())
            .map(Verdict::target)
    }

    /// Every verdict, in the order of [`Target::ALL`]. Each names its
    /// target: [`Verdict::target`].
    pub fn iter(&self) -> std::slice::Iter<'_, Verdict> {
        self.verdicts.iter()
    }

    /// How many ontology documents the scan saw.
    #[must_use]
    pub const fn documents(&self) -> usize {
        self.documents
    }

    /// How many axioms the scan saw.
    #[must_use]
    pub const fn axioms(&self) -> u64 {
        self.axioms
    }
}

impl IntoIterator for Verdicts {
    type Item = Verdict;
    type IntoIter = std::vec::IntoIter<Verdict>;

    fn into_iter(self) -> Self::IntoIter {
        self.verdicts.into_iter()
    }
}

impl<'a> IntoIterator for &'a Verdicts {
    type Item = &'a Verdict;
    type IntoIter = std::slice::Iter<'a, Verdict>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
