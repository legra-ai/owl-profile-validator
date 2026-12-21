//! Which checks one scan executes, and which targets each execution counts
//! against.

use crate::{
    Profile,
    membership::{
        check_kind::{CheckKind, CheckScope, CheckSubject},
        target_set::TargetSet,
    },
};

impl CheckKind {
    /// The targets of `selected` whose membership needs this check to pass.
    pub(super) fn counts_against(self, selected: TargetSet) -> Option<TargetSet> {
        TargetSet::from_targets(selected.iter().filter(|target| self.runs_for(*target)))
    }
}

/// One execution of a per-item check within a scan.
///
/// An OWL 2 DL check judges an item the same way for every target, so the
/// scan executes it once and its findings count against every selected
/// target. A profile rule is judged per profile: a check that EL, QL and RL
/// all have (with different datatype lists, for instance) is executed once
/// for each selected profile, and each execution counts against that
/// profile alone.
#[derive(Debug, Clone, Copy)]
pub(super) struct CheckRun {
    check: CheckKind,
    /// The profile whose rule this execution applies; `None` for an OWL 2 DL
    /// check.
    profile: Option<Profile>,
    targets: TargetSet,
}

impl CheckRun {
    /// Every execution of the checks on `subject` that a scan over
    /// `selected` needs, in the order of [`CheckKind::ALL`].
    pub(super) fn of(subject: CheckSubject, selected: TargetSet) -> Vec<Self> {
        // bounded: at most one run per check and profile, whatever the input.
        let mut runs = Vec::new();
        for check in CheckKind::ALL {
            if check.subject() != subject {
                continue;
            }
            let Some(targets) = check.counts_against(selected) else {
                continue;
            };
            match check.scope() {
                CheckScope::OwlDl => runs.push(Self {
                    check,
                    profile: None,
                    targets,
                }),
                CheckScope::ProfileGrammar => runs.extend(targets.iter().map(|target| Self {
                    check,
                    profile: target.profile(),
                    targets: TargetSet::only(target),
                })),
            }
        }
        runs
    }

    pub(super) const fn check(&self) -> CheckKind {
        self.check
    }

    pub(super) const fn profile(&self) -> Option<Profile> {
        self.profile
    }

    /// The targets a finding of this execution counts against.
    pub(super) const fn targets(&self) -> TargetSet {
        self.targets
    }
}
