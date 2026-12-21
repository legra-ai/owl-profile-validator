//! The single entry point: is this imports closure in an OWL 2 profile, or
//! does it satisfy the OWL 2 DL restrictions?
//!
//! [`MembershipScan`] runs every check that applies to a [`Target`] in one
//! streaming pass and returns a typed [`Verdict`]. Given a [`TargetSet`] it
//! answers several targets from the same pass, running each check once, and
//! returns [`Verdicts`]. [`CheckKind`] is the registry that says which
//! checks each target needs.

mod budget;
mod check_kind;
mod closure_checks;
mod documents;
mod error;
mod item;
mod local_checks;
mod registry;
mod run;
mod scan;
mod selection;
mod sink;
mod tally;
mod target;
mod target_set;
mod verdict;
mod verdicts;
mod violation;

pub use budget::CheckBudget;
pub use check_kind::{Applicability, CheckKind, CheckScope, CheckSubject};
pub use error::MembershipError;
pub use item::{ClosureInputError, ClosureItem, OntologyAnnotationPosition, Site};
pub use scan::MembershipScan;
pub use selection::TargetSelection;
pub use sink::{DiscardViolations, SinkFlow, StopAtFirstViolation, ViolationSink};
pub use target::Target;
pub use target_set::TargetSet;
pub use verdict::{CheckOutcome, MembershipReport, UndecidedReason, Verdict, ViolationCount};
pub use verdicts::Verdicts;
pub use violation::{Evidence, Violation};
