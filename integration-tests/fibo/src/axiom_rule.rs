//! Per-axiom profile checks behind the probe interface.

use owl_profile_validator::AxiomPosition;
use owl_structural_model::Axiom;

use crate::{
    item::ClosureAxiom,
    probe::{Outcome, Probe, ProbeReport, Scope, Stopwatch},
};

/// The first violation's summary, if the axiom violates the rule.
pub type Rule = Box<dyn Fn(&Axiom) -> Option<String>>;

/// A per-axiom check applied to every axiom of the closure.
pub struct AxiomRule {
    name: &'static str,
    scope: Scope,
    rule: Rule,
    stopwatch: Stopwatch,
    observed: u64,
    violations: u64,
    first: Option<String>,
}

impl AxiomRule {
    /// Wrap a rule; every violation is counted, the first one is kept.
    #[must_use]
    pub fn boxed(name: &'static str, scope: Scope, rule: Rule) -> Box<dyn Probe> {
        Box::new(Self {
            name,
            scope,
            rule,
            stopwatch: Stopwatch::default(),
            observed: 0,
            violations: 0,
            first: None,
        })
    }
}

impl Probe for AxiomRule {
    fn observe(&mut self, position: AxiomPosition, item: &ClosureAxiom) {
        self.observed += 1;
        let rule = &self.rule;
        if let Some(summary) = self.stopwatch.time(|| rule(item.axiom())) {
            self.violations += 1;
            if self.first.is_none() {
                self.first = Some(format!("{position} in {}: {summary}", item.document()));
            }
        }
    }

    fn finish(self: Box<Self>) -> ProbeReport {
        let outcome = match self.first {
            None => Outcome::Clean,
            Some(first) => Outcome::Violation {
                first,
                count: Some(self.violations),
            },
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
