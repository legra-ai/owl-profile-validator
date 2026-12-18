//! The validator's entry point over the closure: one `MembershipScan` per
//! target, all fed by the same pass.
//!
//! The harness assembles no verdict itself. Which checks run for a target is
//! the library's decision; this module only records what each scan reports.

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

use owl_profile_validator::{
    CheckBudget, CheckKind, ClosureInputError, ClosureItem, MembershipError, MembershipScan,
    SinkFlow, Target, Verdict, Violation, ViolationSink,
};

use crate::summary::summarize;

/// The work budget given to every closure check: far above FIBO's needs, so
/// exhaustion is a finding about the check rather than about the input.
pub const GENEROUS_BUDGET: CheckBudget = CheckBudget::new(1 << 40);

/// Keeps the first violation of each check as one line and drops the rest:
/// the scan's report already counts them.
#[derive(Debug)]
struct FirstPerCheck {
    // bounded: one line per check kind.
    first: [Option<String>; CheckKind::COUNT],
}

impl ViolationSink for FirstPerCheck {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_>) -> Result<SinkFlow, Self::Error> {
        let slot = &mut self.first[violation.check() as usize];
        if slot.is_none() {
            *slot = Some(format!(
                "{}: {}",
                violation.site,
                summarize(&violation.evidence)
            ));
        }
        Ok(SinkFlow::Continue)
    }
}

/// The scan of one target and the time spent inside it.
struct TargetScan {
    scan: MembershipScan,
    sink: FirstPerCheck,
    elapsed: Duration,
}

impl TargetScan {
    fn new(target: Target, budget: CheckBudget) -> Self {
        Self {
            scan: MembershipScan::new(target, budget),
            sink: FirstPerCheck {
                first: [const { None }; CheckKind::COUNT],
            },
            elapsed: Duration::ZERO,
        }
    }

    async fn observe(&mut self, item: &ClosureItem) -> Result<(), ClosureInputError> {
        let start = Instant::now();
        let observed = self.scan.observe(item, &mut self.sink).await;
        self.elapsed += start.elapsed();
        match observed {
            // The sink never stops the scan.
            Ok(SinkFlow::Continue | SinkFlow::Stop) => Ok(()),
            Err(MembershipError::Input(error)) => Err(error),
            Err(MembershipError::Source(never) | MembershipError::Sink(never)) => match never {},
        }
    }

    async fn finish(mut self) -> TargetReport {
        let start = Instant::now();
        let verdict = match self.scan.finish(&mut self.sink).await {
            Ok(verdict) => verdict,
            Err(never) => match never {},
        };
        TargetReport {
            verdict,
            elapsed: self.elapsed + start.elapsed(),
            first: self.sink.first,
        }
    }
}

/// What the scan of one target concluded.
#[derive(Debug)]
pub struct TargetReport {
    pub verdict: Verdict,
    /// Wall time inside the scan, over all items.
    pub elapsed: Duration,
    first: [Option<String>; CheckKind::COUNT],
}

impl TargetReport {
    #[must_use]
    pub fn target(&self) -> Target {
        self.verdict.report().target()
    }

    /// The first violation `check` reported, as one line.
    #[must_use]
    pub fn first_violation(&self, check: CheckKind) -> Option<&str> {
        self.first[check as usize].as_deref()
    }
}

/// One scan per target, observing the same pass over the closure.
pub struct TargetScans {
    // bounded: one scan per target.
    scans: Vec<TargetScan>,
}

impl TargetScans {
    #[must_use]
    pub fn new(budget: CheckBudget) -> Self {
        Self {
            scans: Target::ALL
                .into_iter()
                .map(|target| TargetScan::new(target, budget))
                .collect(),
        }
    }

    /// Offer the next item of the closure to every scan; the caller drops it
    /// afterwards.
    ///
    /// # Errors
    ///
    /// Returns the protocol error when the closure is not one contiguous
    /// run of items per document, header first.
    pub async fn observe(&mut self, item: &ClosureItem) -> Result<(), ClosureInputError> {
        for scan in &mut self.scans {
            scan.observe(item).await?;
        }
        Ok(())
    }

    /// The verdict of every target.
    pub async fn finish(self) -> Vec<TargetReport> {
        // bounded: one report per target.
        let mut reports = Vec::with_capacity(self.scans.len());
        for scan in self.scans {
            reports.push(scan.finish().await);
        }
        reports
    }
}
