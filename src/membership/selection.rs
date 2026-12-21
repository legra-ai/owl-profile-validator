//! What a scan is asked: one target or a set of targets.

use crate::membership::{
    target::Target,
    target_set::TargetSet,
    verdict::{Ledger, UndecidedReason, Verdict},
    verdicts::Verdicts,
};

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Target {}
    impl Sealed for super::TargetSet {}
}

/// The question of a [`MembershipScan`](crate::MembershipScan): a single
/// [`Target`], answered with one [`Verdict`], or a [`TargetSet`], answered
/// with one verdict per target in [`Verdicts`].
///
/// Both run the same scan. A single target is the one-element set; only the
/// shape of the answer differs. The trait is sealed: `Target` and
/// `TargetSet` are its only implementations.
pub trait TargetSelection: Copy + Send + Sync + sealed::Sealed {
    /// What the scan returns for this selection.
    type Answer;

    /// The targets the scan answers.
    fn targets(self) -> TargetSet;

    /// Shape the verdicts of a finished scan over [`Self::targets`].
    fn answer(self, verdicts: Verdicts) -> Self::Answer;
}

impl TargetSelection for TargetSet {
    type Answer = Verdicts;

    fn targets(self) -> TargetSet {
        self
    }

    fn answer(self, verdicts: Verdicts) -> Verdicts {
        verdicts
    }
}

impl TargetSelection for Target {
    type Answer = Verdict;

    fn targets(self) -> TargetSet {
        TargetSet::only(self)
    }

    /// The verdict for this target. Verdicts of a scan over other targets
    /// hold none; the answer is then undecided, with every check the target
    /// runs reported as not executed, never positive.
    fn answer(self, verdicts: Verdicts) -> Verdict {
        let (documents, axioms) = (verdicts.documents(), verdicts.axioms());
        verdicts
            .into_iter()
            .find(|verdict| verdict.target() == self)
            .unwrap_or_else(|| {
                Ledger::new(self).verdict(UndecidedReason::NotExecuted, documents, axioms)
            })
    }
}
