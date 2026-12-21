//! Why a membership scan ended without a verdict.

use std::{convert::Infallible, fmt};

use crate::membership::item::ClosureInputError;

/// Why a membership scan ended without a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipError<S, K> {
    /// The closure source failed.
    Source(S),
    /// The violation sink failed.
    Sink(K),
    /// The closure stream did not follow the document protocol.
    Input(ClosureInputError),
}

impl<K> MembershipError<Infallible, K> {
    /// The same error for a caller whose own closure source can fail:
    /// [`MembershipScan::observe`](crate::MembershipScan::observe) has no
    /// source, so its error names none.
    #[must_use]
    pub fn with_source<S>(self) -> MembershipError<S, K> {
        match self {
            Self::Source(never) => match never {},
            Self::Sink(error) => MembershipError::Sink(error),
            Self::Input(error) => MembershipError::Input(error),
        }
    }
}

impl<S: fmt::Display, K: fmt::Display> fmt::Display for MembershipError<S, K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => write!(formatter, "closure source failed: {error}"),
            Self::Sink(error) => write!(formatter, "violation sink failed: {error}"),
            Self::Input(error) => error.fmt(formatter),
        }
    }
}

impl<S: std::error::Error, K: std::error::Error> std::error::Error for MembershipError<S, K> {}
