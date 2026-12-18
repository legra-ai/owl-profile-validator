//! The single entry point: is this imports closure in an OWL 2 profile, or
//! does it satisfy the OWL 2 DL restrictions?
//!
//! [`MembershipScan`] runs every check that applies to a [`Target`] in one
//! streaming pass and returns a typed [`Verdict`]. [`CheckKind`] is the
//! registry that says which checks those are.

mod budget;
mod check_kind;
mod closure_checks;
mod documents;
mod item;
mod local_checks;
mod registry;
mod scan;
mod sink;
mod target;
mod verdict;
mod violation;

pub use budget::CheckBudget;
pub use check_kind::{Applicability, CheckKind, CheckScope, CheckSubject};
pub use item::{ClosureInputError, ClosureItem, OntologyAnnotationPosition, Site};
pub use scan::{MembershipError, MembershipScan};
pub use sink::{DiscardViolations, SinkFlow, StopAtFirstViolation, ViolationSink};
pub use target::Target;
pub use verdict::{CheckOutcome, MembershipReport, UndecidedReason, Verdict, ViolationCount};
pub use violation::{Evidence, Violation};
