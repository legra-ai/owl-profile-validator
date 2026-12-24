//! The memory budget of the ontology pool.

use std::io;

use owl_ontology_pool::MemoryBudget;

use super::system::SystemMemory;
use crate::args::MemorySize;

/// Chooses the budget of the pool: what the user asked for, or a share of
/// what the machine or container has.
///
/// One run reads each ontology once, and at most once more to quote a
/// statement a whole-ontology rule blames afterwards. Keeping decoded
/// ontologies only saves that second reading, so a small share is enough.
pub struct PoolBudget;

impl PoolBudget {
    const SHARE: u64 = 8;
    const MOST: u64 = 256 << 20;
    const LEAST: u64 = 8 << 20;

    /// The budget: `asked`, or a share of the detected memory.
    ///
    /// # Errors
    ///
    /// Returns the I/O error when the memory cannot be detected.
    pub async fn choose(asked: Option<MemorySize>) -> io::Result<MemoryBudget> {
        let bytes = match asked {
            Some(size) => size.bytes(),
            None => Self::share_of(SystemMemory::detect().await?.bytes()),
        };
        Ok(MemoryBudget::bytes(bytes))
    }

    fn share_of(memory: u64) -> u64 {
        (memory / Self::SHARE).clamp(Self::LEAST, Self::MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::PoolBudget;

    #[test]
    fn small_containers_get_an_eighth_and_large_machines_the_most() {
        assert_eq!(PoolBudget::share_of(512 << 20), 64 << 20);
        assert_eq!(PoolBudget::share_of(64 << 30), 256 << 20);
        assert_eq!(PoolBudget::share_of(1 << 20), 8 << 20);
    }
}
