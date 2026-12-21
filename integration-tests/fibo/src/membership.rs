//! The validator's entry point over the closure: one `MembershipScan` for
//! all four targets, fed by one pass.
//!
//! The harness assembles no verdict itself. Which checks run for a target is
//! the library's decision; this module only records what each scan reports.

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

use owl_profile_validator::{
    CheckBudget, CheckKind, ClosureInputError, ClosureItem, MembershipError, MembershipScan,
    SinkFlow, Target, TargetSet, Verdict, Violation, ViolationSink,
};
use owl_structural_model::BlankNodeId;

use crate::summary::summarize;

/// The work budget given to every closure check: far above FIBO's needs, so
/// exhaustion is a finding about the check rather than about the input.
pub const GENEROUS_BUDGET: CheckBudget = CheckBudget::new(1 << 40);

/// The first violation of each check, as one line.
type FirstLines = [Option<String>; CheckKind::COUNT];

/// Keeps, per target, the first violation of each check as one line and
/// drops the rest: the scan's reports already count them.
#[derive(Debug)]
struct FirstPerCheck {
    // bounded: one line per target and check kind, in `Target::ALL` order.
    first: [FirstLines; Target::ALL.len()],
}

impl ViolationSink for FirstPerCheck {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_>) -> Result<SinkFlow, Self::Error> {
        let check = violation.check() as usize;
        // bounded: rendered at most once per violation, and only for a
        // check without a line yet.
        let mut line = None;
        for (target, first) in Target::ALL.into_iter().zip(&mut self.first) {
            let slot = &mut first[check];
            if violation.targets.contains(target) && slot.is_none() {
                let line = line.get_or_insert_with(|| {
                    format!("{}: {}", violation.site, summarize(&violation.evidence))
                });
                *slot = Some(line.clone());
            }
        }
        Ok(SinkFlow::Continue)
    }
}

/// What the scan concluded for one target.
#[derive(Debug)]
pub struct TargetReport {
    pub verdict: Verdict,
    first: FirstLines,
}

impl TargetReport {
    #[must_use]
    pub fn target(&self) -> Target {
        self.verdict.target()
    }

    /// The first violation `check` reported against this target, as one
    /// line.
    #[must_use]
    pub fn first_violation(&self, check: CheckKind) -> Option<&str> {
        self.first[check as usize].as_deref()
    }
}

/// The reports of every target and the time the one scan took.
#[derive(Debug)]
pub struct ScanReport {
    /// One report per target, in `Target::ALL` order.
    pub targets: Vec<TargetReport>,
    /// Wall time inside the scan, over all items and all targets.
    pub elapsed: Duration,
}

/// One scan answering all four targets from a single pass over the closure.
pub struct AllTargetsScan {
    scan: MembershipScan<BlankNodeId, TargetSet>,
    sink: FirstPerCheck,
    elapsed: Duration,
}

impl AllTargetsScan {
    #[must_use]
    pub fn new(budget: CheckBudget) -> Self {
        Self {
            scan: MembershipScan::new(TargetSet::ALL, budget),
            sink: FirstPerCheck {
                first: [const { [const { None }; CheckKind::COUNT] }; Target::ALL.len()],
            },
            elapsed: Duration::ZERO,
        }
    }

    /// Offer the next item of the closure to the scan; the caller drops it
    /// afterwards.
    ///
    /// # Errors
    ///
    /// Returns the protocol error when the closure is not one contiguous
    /// run of items per document, header first.
    pub async fn observe(&mut self, item: &ClosureItem) -> Result<(), ClosureInputError> {
        let start = Instant::now();
        let observed = self.scan.observe(item, &mut self.sink).await;
        self.elapsed += start.elapsed();
        match observed {
            // The sink never stops a target.
            Ok(SinkFlow::Continue | SinkFlow::StopFor(_) | SinkFlow::Stop) => Ok(()),
            Err(MembershipError::Input(error)) => Err(error),
            Err(MembershipError::Source(never) | MembershipError::Sink(never)) => match never {},
        }
    }

    /// The verdict of every target.
    pub async fn finish(mut self) -> ScanReport {
        let start = Instant::now();
        let verdicts = match self.scan.finish(&mut self.sink).await {
            Ok(verdicts) => verdicts,
            Err(never) => match never {},
        };
        let elapsed = self.elapsed + start.elapsed();
        // One line set per target of `Target::ALL`, which is the order of
        // the verdicts of a scan over all targets.
        let targets = verdicts
            .into_iter()
            .zip(self.sink.first)
            .map(|(verdict, first)| TargetReport { verdict, first })
            .collect();
        ScanReport { targets, elapsed }
    }
}
