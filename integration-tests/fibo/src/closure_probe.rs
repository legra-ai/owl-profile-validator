//! Adapt each `ClosureCheck` to the uniform probe interface.
//!
//! Every check observes the same single pass over the closure, so no check
//! needs the closure to be buffered or re-read.

use std::fmt;

use owl_profile_validator::{AxiomPosition, ClosureCheck};
use owl_structural_model::Axiom;

use crate::{
    item::ClosureAxiom,
    probe::{Outcome, Probe, ProbeReport, Scope, Stopwatch, summarize},
};

type Observe<C> = fn(&mut C, AxiomPosition, &ClosureAxiom) -> Result<(), String>;
type Decided<C> = fn(&C) -> bool;
type Finish<C> = fn(C) -> Outcome;

/// One closure check behind the probe interface.
pub struct ClosureProbe<C> {
    name: &'static str,
    scope: Scope,
    check: Option<C>,
    stopwatch: Stopwatch,
    observed: u64,
    failure: Option<String>,
    observe: Observe<C>,
    decided: Decided<C>,
    finish: Finish<C>,
}

impl<C> ClosureProbe<C> {
    fn outcome<V: fmt::Debug, E: fmt::Debug>(verdict: Result<Option<V>, E>) -> Outcome {
        match verdict {
            Ok(None) => Outcome::Clean,
            Ok(Some(violation)) => Outcome::Violation {
                first: summarize(&violation),
                count: None,
            },
            Err(error) => Outcome::NoVerdict(summarize(&error)),
        }
    }
}

impl<C> ClosureProbe<C>
where
    C: ClosureCheck<Axiom> + 'static,
    C::Violation: fmt::Debug,
    C::Error: fmt::Debug,
{
    /// A check over plain axioms.
    #[must_use]
    pub fn over_axioms(name: &'static str, scope: Scope, check: C) -> Box<dyn Probe> {
        Box::new(Self {
            name,
            scope,
            check: Some(check),
            stopwatch: Stopwatch::default(),
            observed: 0,
            failure: None,
            observe: |check, position, item| {
                check
                    .observe(position, item.axiom())
                    .map_err(|error| summarize(&error))
            },
            decided: C::is_decided,
            finish: |check| Self::outcome(check.finish()),
        })
    }
}

/// A check over document-scoped axioms.
pub struct ScopedProbe;

impl ScopedProbe {
    /// Wrap a check that needs each axiom's document.
    #[must_use]
    pub fn boxed<C>(name: &'static str, scope: Scope, check: C) -> Box<dyn Probe>
    where
        C: ClosureCheck<ClosureAxiom> + 'static,
        C::Violation: fmt::Debug,
        C::Error: fmt::Debug,
    {
        Box::new(ClosureProbe {
            name,
            scope,
            check: Some(check),
            stopwatch: Stopwatch::default(),
            observed: 0,
            failure: None,
            observe: |check, position, item| {
                check
                    .observe(position, item)
                    .map_err(|error| summarize(&error))
            },
            decided: C::is_decided,
            finish: |check| ClosureProbe::<C>::outcome(check.finish()),
        })
    }
}

impl<C> Probe for ClosureProbe<C> {
    fn observe(&mut self, position: AxiomPosition, item: &ClosureAxiom) {
        let Some(check) = self.check.as_mut() else {
            return;
        };
        if (self.decided)(check) {
            return;
        }
        let observe = self.observe;
        self.observed += 1;
        if let Err(failure) = self.stopwatch.time(|| observe(check, position, item)) {
            self.failure = Some(failure);
            self.check = None;
        }
    }

    fn finish(mut self: Box<Self>) -> ProbeReport {
        let outcome = match (self.failure.take(), self.check.take()) {
            (Some(failure), _) => Outcome::NoVerdict(failure),
            (None, Some(check)) => {
                let finish = self.finish;
                self.stopwatch.time(|| finish(check))
            }
            (None, None) => Outcome::NoVerdict("check vanished".to_owned()),
        };
        ProbeReport {
            name: self.name,
            scope: self.scope,
            elapsed: self.stopwatch.elapsed(),
            observed: self.observed,
            outcome,
        }
    }
}
