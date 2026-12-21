//! Where a membership scan delivers its violations.

use std::convert::Infallible;

use owl_structural_model::BlankNodeId;

use crate::membership::{target_set::TargetSet, violation::Violation};

/// What a sink wants after a violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SinkFlow {
    /// Keep scanning and report further violations.
    Continue,
    /// Stop working for these targets and go on for the others. Checks
    /// that count only against stopped targets are dropped, and further
    /// violations no longer name those targets. Stopping the last target
    /// stops the scan.
    StopFor(TargetSet),
    /// Stop the whole scan: the caller has seen enough for every target.
    ///
    /// A stopped target is never a member. It is "not a member" when a
    /// violation counting against it was reported, and undecided otherwise.
    Stop,
}

/// Receives the violations of a membership scan, one at a time.
///
/// A closure never fits in memory, and neither does the list of its
/// violations: a large ontology outside a profile can violate it in most of
/// its axioms. The scan therefore keeps no violation. It hands each one to
/// the sink and waits for the returned future before it looks at the next
/// item, so a slow sink (a file, a channel, a database) slows the scan down
/// instead of filling a buffer. The sink decides what to keep: a count, the
/// first few, or everything written elsewhere.
///
/// The future must be `Send`, like every future of this crate.
pub trait ViolationSink<B = BlankNodeId> {
    /// Why the sink could not take a violation. A sink error ends the scan.
    type Error;

    /// Take one violation.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when it cannot take the violation.
    fn report(
        &mut self,
        violation: Violation<'_, B>,
    ) -> impl Future<Output = Result<SinkFlow, Self::Error>> + Send;
}

/// A sink that drops every violation: the verdict and its per-check counts
/// are all the caller wants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiscardViolations;

impl<B: Send + Sync> ViolationSink<B> for DiscardViolations {
    type Error = Infallible;

    async fn report(&mut self, _violation: Violation<'_, B>) -> Result<SinkFlow, Self::Error> {
        Ok(SinkFlow::Continue)
    }
}

/// A sink that stops each target at its first violation: the caller only
/// wants to know, per target, whether the closure is a member.
///
/// A violation that counts against several targets stops them all; the scan
/// goes on for the targets without a violation so far and ends as soon as
/// none is left. With a single target that is the first violation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StopAtFirstViolation;

impl<B: Send + Sync> ViolationSink<B> for StopAtFirstViolation {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_, B>) -> Result<SinkFlow, Self::Error> {
        Ok(SinkFlow::StopFor(violation.targets))
    }
}
