//! Uniform, timed observers over the axiom stream.

use std::{
    fmt,
    future::Future,
    pin::Pin,
    time::{Duration, Instant},
};

use owl_profile_validator::{AxiomPosition, Profile};

use crate::{compact::compact_iris, item::ClosureAxiom};

/// The language whose conditions a probe screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// OWL 2 DL global restrictions, which every profile inherits.
    Dl,
    /// One profile's own grammar.
    Profile(Profile),
}

impl fmt::Display for Scope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dl => formatter.write_str("DL"),
            Self::Profile(profile) => write!(formatter, "{profile:?}"),
        }
    }
}

/// How a probe ended.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// No violation in the observed closure.
    Clean,
    /// The first violation and, for per-axiom probes, how many axioms failed.
    Violation { first: String, count: Option<u64> },
    /// The check could not reach a verdict, for example on budget exhaustion.
    NoVerdict(String),
}

/// What one probe measured.
#[derive(Debug, Clone)]
pub struct ProbeReport {
    pub name: &'static str,
    pub scope: Scope,
    pub elapsed: Duration,
    pub observed: u64,
    pub outcome: Outcome,
}

/// A boxed `Send` future, so that probes of different types share one list.
pub type ProbeFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// An observer of the closure, fed one axiom at a time.
///
/// Both steps are asynchronous and awaited by the caller: a check may consult
/// a store or index that has to load data before it can answer.
pub trait Probe: Send {
    /// Observe the next axiom; a probe that has decided ignores it.
    fn observe<'a>(
        &'a mut self,
        position: AxiomPosition,
        item: &'a ClosureAxiom,
    ) -> ProbeFuture<'a, ()>;
    /// The verdict after the last axiom.
    fn finish(self: Box<Self>) -> ProbeFuture<'static, ProbeReport>;
}

/// Accumulates the wall time spent inside one probe.
#[derive(Debug, Default)]
pub struct Stopwatch {
    elapsed: Duration,
}

impl Stopwatch {
    /// Await `work` and add the time until it completes.
    pub async fn time<F: Future>(&mut self, work: F) -> F::Output {
        let start = Instant::now();
        let value = work.await;
        self.elapsed += start.elapsed();
        value
    }

    /// The accumulated duration.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }
}

/// Shorten a diagnostic to one readable line.
#[must_use]
pub fn summarize(evidence: &impl fmt::Debug) -> String {
    const LIMIT: usize = 400;
    let text = compact_iris(&format!("{evidence:?}"));
    if text.len() <= LIMIT {
        return text;
    }
    let mut end = LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}
