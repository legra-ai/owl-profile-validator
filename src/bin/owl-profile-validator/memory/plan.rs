//! What the memory of a run is for.

use std::io;

use owl_ontology_pool::MemoryBudget;

use super::system::SystemMemory;
use crate::args::MemorySize;

/// Divides the memory that the user asked for, or a share of what the machine
/// or container has.
///
/// One half is for the pool. One run reads each ontology once, and at most
/// once more to quote a statement a whole-ontology rule blames afterwards.
/// Keeping decoded ontologies only saves that second reading, so a small share
/// is enough.
///
/// The other half is the most that one RDF axiom may take while it is read.
/// A run has one document open at a time.
#[derive(Debug, Clone, Copy)]
pub struct MemoryPlan(MemoryBudget);

impl MemoryPlan {
    const SHARE: u64 = 8;
    const MOST: u64 = 256 << 20;
    const LEAST: u64 = 8 << 20;

    /// A plan for `asked`, or for a share of the detected memory.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when the memory cannot be detected.
    pub async fn choose(asked: Option<MemorySize>) -> io::Result<Self> {
        let bytes = match asked {
            Some(size) => size.bytes(),
            None => Self::share_of(SystemMemory::detect().await?.bytes()),
        };
        Ok(Self(MemoryBudget::bytes(bytes)))
    }

    /// For the ontologies that are kept.
    pub const fn pool(self) -> MemoryBudget {
        self.half()
    }

    /// For the axiom that is being read.
    pub const fn axiom(self) -> MemoryBudget {
        self.half()
    }

    /// The bytes of a plan whose pool has `bytes`.
    pub const fn for_pool(bytes: u64) -> u64 {
        bytes.saturating_mul(2)
    }

    const fn half(self) -> MemoryBudget {
        MemoryBudget::bytes(self.0.limit().get() / 2)
    }

    fn share_of(memory: u64) -> u64 {
        (memory / Self::SHARE).clamp(Self::LEAST, Self::MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryPlan;

    #[test]
    fn small_containers_get_an_eighth_and_large_machines_the_most() {
        assert_eq!(MemoryPlan::share_of(512 << 20), 64 << 20);
        assert_eq!(MemoryPlan::share_of(64 << 30), 256 << 20);
        assert_eq!(MemoryPlan::share_of(1 << 20), 8 << 20);
    }
}
