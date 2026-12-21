//! The running outcome of every check for every target of a scan, and the
//! targets the scan is still working for.

use crate::membership::{
    check_kind::CheckKind,
    sink::SinkFlow,
    target::Target,
    target_set::TargetSet,
    verdict::{Ledger, UndecidedReason},
    verdicts::Verdicts,
};

/// One ledger per selected target.
///
/// A finding is written to the ledger of every target it counts against
/// that is still active. A target the sink has stopped keeps what it had:
/// its violations make it a non-member, and every check that had not ended
/// by then is reported as stopped, never as passed.
#[derive(Debug)]
pub(super) struct Tally {
    selected: TargetSet,
    /// The targets the sink has not stopped; `None` once it stopped all.
    active: Option<TargetSet>,
    /// Indexed by [`Target::index`]; present for the selected targets.
    ledgers: [Option<Ledger>; Target::ALL.len()],
}

impl Tally {
    pub(super) fn new(selected: TargetSet) -> Self {
        Self {
            selected,
            active: Some(selected),
            ledgers: Target::ALL
                .map(|target| selected.contains(target).then(|| Ledger::new(target))),
        }
    }

    pub(super) const fn selected(&self) -> TargetSet {
        self.selected
    }

    /// The targets the scan is still working for.
    pub(super) const fn active(&self) -> Option<TargetSet> {
        self.active
    }

    /// The targets of `targets` the scan is still working for.
    pub(super) fn live(&self, targets: TargetSet) -> Option<TargetSet> {
        self.active?.intersection(targets)
    }

    /// The active targets whose membership needs `check` to pass.
    pub(super) fn live_for(&self, check: CheckKind) -> Option<TargetSet> {
        self.live(check.counts_against(self.selected)?)
    }

    /// Apply what the sink asked for after a violation.
    pub(super) fn heed(&mut self, flow: SinkFlow) {
        self.active = match flow {
            SinkFlow::Continue => self.active,
            SinkFlow::StopFor(stopped) => self.active.and_then(|active| active.without(stopped)),
            SinkFlow::Stop => None,
        };
    }

    fn each(&mut self, targets: TargetSet, mut record: impl FnMut(&mut Ledger)) {
        for target in targets.iter() {
            if let Some(ledger) = &mut self.ledgers[target.index()] {
                record(ledger);
            }
        }
    }

    /// Count one violation of `check` against `targets`.
    pub(super) fn violated(&mut self, check: CheckKind, targets: TargetSet) {
        self.each(targets, |ledger| ledger.violated(check));
    }

    /// Record that `check` cannot finish for `targets`.
    pub(super) fn undecided(
        &mut self,
        check: CheckKind,
        targets: TargetSet,
        reason: UndecidedReason,
    ) {
        self.each(targets, |ledger| ledger.undecided(check, reason));
    }

    /// Record that `check` saw the whole closure for `targets`.
    pub(super) fn passed(&mut self, check: CheckKind, targets: TargetSet) {
        self.each(targets, |ledger| ledger.passed(check));
    }

    /// One verdict per selected target. A check still pending was cut short
    /// by the sink for a stopped target; for an active one the scan has no
    /// code that ran it.
    pub(super) fn verdicts(self, documents: usize, axioms: u64) -> Verdicts {
        let active = self.active;
        let verdicts = self
            .ledgers
            .into_iter()
            .flatten()
            .map(|ledger| {
                let stopped = active.is_none_or(|active| !active.contains(ledger.target()));
                let unsettled = if stopped {
                    UndecidedReason::Stopped
                } else {
                    UndecidedReason::NotExecuted
                };
                ledger.verdict(unsettled, documents, axioms)
            })
            .collect();
        Verdicts::new(self.selected, verdicts, documents, axioms)
    }
}
