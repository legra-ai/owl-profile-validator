//! Adapt each `ClosureCheck` to the uniform probe interface.
//!
//! Every check observes the same single pass over the closure, so no check
//! needs the closure to be buffered or re-read. Each observation and the
//! final verdict are awaited and timed.

use std::{fmt, marker::PhantomData};

use owl_profile_validator::{AxiomPosition, ClosureCheck};
use owl_structural_model::Axiom;

use crate::{
    item::ClosureAxiom,
    probe::{Outcome, Probe, ProbeFuture, ProbeReport, Scope, Stopwatch, summarize},
};

/// Which part of a closure item a check observes.
pub trait View: Send + 'static {
    type Item;
    fn of(item: &ClosureAxiom) -> &Self::Item;
}

/// The plain axiom.
pub struct AxiomView;

impl View for AxiomView {
    type Item = Axiom;
    fn of(item: &ClosureAxiom) -> &Axiom {
        item.axiom()
    }
}

/// The axiom together with its document.
pub struct ScopedView;

impl View for ScopedView {
    type Item = ClosureAxiom;
    fn of(item: &ClosureAxiom) -> &ClosureAxiom {
        item
    }
}

/// One closure check behind the probe interface.
pub struct ClosureProbe<C, V> {
    name: &'static str,
    scope: Scope,
    check: Option<C>,
    stopwatch: Stopwatch,
    observed: u64,
    failure: Option<String>,
    view: PhantomData<V>,
}

impl<C, V> ClosureProbe<C, V>
where
    V: View,
    C: ClosureCheck<V::Item> + Send + 'static,
    C::Violation: fmt::Debug + Send,
    C::Error: fmt::Debug + Send,
{
    fn boxed(name: &'static str, scope: Scope, check: C) -> Box<dyn Probe> {
        Box::new(Self {
            name,
            scope,
            check: Some(check),
            stopwatch: Stopwatch::default(),
            observed: 0,
            failure: None,
            view: PhantomData,
        })
    }

    fn outcome(verdict: Result<Option<C::Violation>, C::Error>) -> Outcome {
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

impl<C> ClosureProbe<C, AxiomView>
where
    C: ClosureCheck<Axiom> + Send + 'static,
    C::Violation: fmt::Debug + Send,
    C::Error: fmt::Debug + Send,
{
    /// A check over plain axioms.
    #[must_use]
    pub fn over_axioms(name: &'static str, scope: Scope, check: C) -> Box<dyn Probe> {
        Self::boxed(name, scope, check)
    }
}

impl<C> ClosureProbe<C, ScopedView>
where
    C: ClosureCheck<ClosureAxiom> + Send + 'static,
    C::Violation: fmt::Debug + Send,
    C::Error: fmt::Debug + Send,
{
    /// A check that needs each axiom's document.
    #[must_use]
    pub fn over_scoped_axioms(name: &'static str, scope: Scope, check: C) -> Box<dyn Probe> {
        Self::boxed(name, scope, check)
    }
}

impl<C, V> Probe for ClosureProbe<C, V>
where
    V: View,
    C: ClosureCheck<V::Item> + Send + 'static,
    C::Violation: fmt::Debug + Send,
    C::Error: fmt::Debug + Send,
{
    fn observe<'a>(
        &'a mut self,
        position: AxiomPosition,
        item: &'a ClosureAxiom,
    ) -> ProbeFuture<'a, ()> {
        Box::pin(async move {
            let Some(check) = self.check.as_mut() else {
                return;
            };
            if check.is_decided() {
                return;
            }
            self.observed += 1;
            let observed = self
                .stopwatch
                .time(check.observe(position, V::of(item)))
                .await;
            if let Err(error) = observed {
                self.failure = Some(summarize(&error));
                self.check = None;
            }
        })
    }

    fn finish(mut self: Box<Self>) -> ProbeFuture<'static, ProbeReport> {
        Box::pin(async move {
            let outcome = match (self.failure.take(), self.check.take()) {
                (Some(failure), _) => Outcome::NoVerdict(failure),
                (None, Some(check)) => Self::outcome(self.stopwatch.time(check.finish()).await),
                (None, None) => Outcome::NoVerdict("check vanished".to_owned()),
            };
            ProbeReport {
                name: self.name,
                scope: self.scope,
                elapsed: self.stopwatch.elapsed(),
                observed: self.observed,
                outcome,
            }
        })
    }
}
