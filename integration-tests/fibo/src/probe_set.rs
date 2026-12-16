//! Fan one axiom stream out to every probe.

use owl_profile_validator::AxiomPosition;

use crate::{
    item::ClosureAxiom,
    probe::{Probe, ProbeReport},
};

/// All probes, observing the same pass over the closure.
pub struct ProbeSet {
    // bounded: a fixed list of checks.
    probes: Vec<Box<dyn Probe>>,
    next: u64,
}

impl ProbeSet {
    #[must_use]
    pub fn new(probes: Vec<Box<dyn Probe>>) -> Self {
        Self { probes, next: 0 }
    }

    /// Offer the next axiom to every probe, then drop it.
    pub fn observe(&mut self, item: &ClosureAxiom) {
        let position = AxiomPosition::new(self.next);
        self.next += 1;
        for probe in &mut self.probes {
            probe.observe(position, item);
        }
    }

    /// The verdict of every probe.
    #[must_use]
    pub fn finish(self) -> Vec<ProbeReport> {
        self.probes
            .into_iter()
            .map(|probe| probe.finish())
            .collect()
    }
}
