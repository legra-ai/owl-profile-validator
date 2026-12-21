//! The typed answer of a membership scan.

use std::fmt;

use crate::{
    ReopenedDocument,
    membership::{
        budget::CheckBudget,
        check_kind::{Applicability, CheckKind},
        item::Site,
        target::Target,
    },
};

/// How many violations a check reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ViolationCount(u64);

impl ViolationCount {
    pub(super) const ONE: Self = Self(1);

    /// The number of violations.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    pub(super) const fn incremented(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for ViolationCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Why a check could not say whether its rule holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndecidedReason {
    /// A closure-wide check spent its whole work budget.
    WorkLimit {
        /// The budget the check was given.
        budget: CheckBudget,
    },
    /// A literal exceeds a representation or resource limit of the lexical
    /// validator, so it is neither accepted nor reported as ill-typed.
    LiteralBeyondLimits {
        /// The first item holding such a literal.
        first: Site,
    },
    /// The sink stopped the scan, or stopped it for this target, before
    /// the check had seen the whole closure.
    Stopped,
    /// The documents of the closure were interleaved under a check that
    /// needs each document's axioms to be contiguous.
    DocumentReopened(ReopenedDocument),
    /// The scan has no code that runs this check. This is a defect of the
    /// library, reported instead of a silently positive verdict.
    NotExecuted,
}

impl fmt::Display for UndecidedReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkLimit { budget } => write!(formatter, "gave up after {budget}"),
            Self::LiteralBeyondLimits { first } => write!(
                formatter,
                "a literal exceeds the lexical validator's limits, first at {first}"
            ),
            Self::Stopped => formatter.write_str("the scan was stopped before the closure ended"),
            Self::DocumentReopened(reopened) => reopened.fmt(formatter),
            Self::NotExecuted => formatter.write_str("the scan did not execute the check"),
        }
    }
}

/// What one check contributed to a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The rule is not part of the target.
    NotApplicable,
    /// Another check of the scan applies the same rule.
    CoveredBy(CheckKind),
    /// The check saw the whole closure and found no violation.
    Passed,
    /// The check reported this many violations to the sink.
    Violated(ViolationCount),
    /// The check found no violation but could not finish.
    Undecided(UndecidedReason),
}

/// The outcome of every check of the crate for one scanned closure.
///
/// The report has a fixed size: one outcome per [`CheckKind`], whatever the
/// size of the closure. The violations themselves went to the sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipReport {
    target: Target,
    outcomes: [CheckOutcome; CheckKind::COUNT],
    documents: usize,
    axioms: u64,
}

impl MembershipReport {
    /// What the closure was validated against.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// The outcome of one check.
    #[must_use]
    pub const fn outcome(&self, check: CheckKind) -> CheckOutcome {
        self.outcomes[check.index()]
    }

    /// The outcome of every check, in the order of [`CheckKind::ALL`].
    pub fn outcomes(&self) -> impl Iterator<Item = (CheckKind, CheckOutcome)> + '_ {
        CheckKind::ALL
            .into_iter()
            .map(|check| (check, self.outcome(check)))
    }

    /// The checks that reported violations, with their counts.
    pub fn violated(&self) -> impl Iterator<Item = (CheckKind, ViolationCount)> + '_ {
        self.outcomes()
            .filter_map(|(check, outcome)| match outcome {
                CheckOutcome::Violated(count) => Some((check, count)),
                _ => None,
            })
    }

    /// The checks that could not finish, with their reasons.
    pub fn undecided(&self) -> impl Iterator<Item = (CheckKind, UndecidedReason)> + '_ {
        self.outcomes()
            .filter_map(|(check, outcome)| match outcome {
                CheckOutcome::Undecided(reason) => Some((check, reason)),
                _ => None,
            })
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

/// The answer of a membership scan.
///
/// The three outcomes are separate on purpose. "No violation found" is only
/// [`Member`](Self::Member) when every check of the target saw the whole
/// closure and finished; a check that gave up makes the answer
/// [`Undecided`](Self::Undecided), never positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every check of the target passed: the closure is in the profile, or
    /// satisfies the OWL 2 DL restrictions.
    Member(MembershipReport),
    /// At least one check reported a violation. One violation settles the
    /// answer, whatever the other checks did.
    NonMember(MembershipReport),
    /// No check reported a violation, but at least one could not finish.
    Undecided(MembershipReport),
}

impl Verdict {
    /// The outcome of every check.
    #[must_use]
    pub const fn report(&self) -> &MembershipReport {
        match self {
            Self::Member(report) | Self::NonMember(report) | Self::Undecided(report) => report,
        }
    }

    /// What the closure was validated against.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.report().target()
    }

    /// True only for [`Verdict::Member`].
    #[must_use]
    pub const fn is_member(&self) -> bool {
        matches!(self, Self::Member(_))
    }
}

/// The running outcome of every check for one target during a scan.
#[derive(Debug)]
pub(super) struct Ledger {
    target: Target,
    entries: [Entry; CheckKind::COUNT],
}

#[derive(Debug, Clone, Copy)]
enum Entry {
    Settled(CheckOutcome),
    /// A check the scan runs that has neither reported nor given up so far.
    Pending,
}

impl Ledger {
    pub(super) fn new(target: Target) -> Self {
        Self {
            target,
            entries: CheckKind::ALL.map(|check| match check.applicability(target) {
                Applicability::Runs => Entry::Pending,
                Applicability::CoveredBy(other) => Entry::Settled(CheckOutcome::CoveredBy(other)),
                Applicability::NotApplicable => Entry::Settled(CheckOutcome::NotApplicable),
            }),
        }
    }

    pub(super) const fn target(&self) -> Target {
        self.target
    }

    /// Count one violation of `check`. A violation outranks an earlier
    /// undecided outcome.
    pub(super) fn violated(&mut self, check: CheckKind) {
        let entry = &mut self.entries[check.index()];
        *entry = Entry::Settled(CheckOutcome::Violated(match entry {
            Entry::Settled(CheckOutcome::Violated(count)) => count.incremented(),
            _ => ViolationCount::ONE,
        }));
    }

    /// Record that `check` cannot finish, unless it already has an outcome.
    pub(super) fn undecided(&mut self, check: CheckKind, reason: UndecidedReason) {
        let entry = &mut self.entries[check.index()];
        if matches!(entry, Entry::Pending) {
            *entry = Entry::Settled(CheckOutcome::Undecided(reason));
        }
    }

    /// Record that `check` saw the whole closure, unless it already has an
    /// outcome.
    pub(super) fn passed(&mut self, check: CheckKind) {
        let entry = &mut self.entries[check.index()];
        if matches!(entry, Entry::Pending) {
            *entry = Entry::Settled(CheckOutcome::Passed);
        }
    }

    /// The verdict, with every still pending check given `unsettled`.
    pub(super) fn verdict(
        self,
        unsettled: UndecidedReason,
        documents: usize,
        axioms: u64,
    ) -> Verdict {
        let outcomes = self.entries.map(|entry| match entry {
            Entry::Settled(outcome) => outcome,
            Entry::Pending => CheckOutcome::Undecided(unsettled),
        });
        let any = |wanted: fn(&CheckOutcome) -> bool| outcomes.iter().any(wanted);
        let violated = any(|outcome| matches!(outcome, CheckOutcome::Violated(_)));
        let undecided = any(|outcome| matches!(outcome, CheckOutcome::Undecided(_)));
        let report = MembershipReport {
            target: self.target,
            outcomes,
            documents,
            axioms,
        };
        if violated {
            Verdict::NonMember(report)
        } else if undecided {
            Verdict::Undecided(report)
        } else {
            Verdict::Member(report)
        }
    }
}
