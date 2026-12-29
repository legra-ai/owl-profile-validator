//! When a run needed more memory than it was given.

use std::fmt;

use owl_ontology_pool::{ApproxBytes, PoolStats};

use super::MemoryPlan;

/// The names that the ontologies declare took more memory than the pool has.
/// They must all be there to read an RDF document that imports them, so the
/// run goes on above its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryShortage {
    declarations: ApproxBytes,
    pool: ApproxBytes,
}

impl MemoryShortage {
    /// The shortage of a pool, if it has one.
    pub fn of(stats: &PoolStats) -> Option<Self> {
        stats.declarations_exceed_budget().then(|| Self {
            declarations: stats.declarations(),
            pool: stats.budget().limit(),
        })
    }

    /// The smallest `--memory` in whole mebibytes that has room for the names.
    const fn enough(self) -> u64 {
        MemoryPlan::for_pool(self.declarations.get()).div_ceil(1 << 20)
    }
}

impl fmt::Display for MemoryShortage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "The names that these ontologies declare took {:.1} MB of memory, more than the \
             {:.1} MB that --memory leaves for them. This changes no answer, but the run used \
             more memory than you allowed. Use --memory {}M or more.",
            self.declarations.mebibytes(),
            self.pool.mebibytes(),
            self.enough()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ApproxBytes, MemoryShortage};

    #[test]
    fn it_names_a_size_whose_half_has_room_for_the_names() {
        let shortage = |bytes| MemoryShortage {
            declarations: ApproxBytes::new(bytes),
            pool: ApproxBytes::new(4 << 20),
        };
        assert_eq!(shortage(5 << 20).enough(), 10);
        assert_eq!(shortage((5 << 20) + 1).enough(), 11);
        let text = shortage(5 << 20).to_string();
        assert!(text.contains("took 5.0 MB"), "{text}");
        assert!(text.contains("the 4.0 MB that"), "{text}");
        assert!(text.ends_with("Use --memory 10M or more."), "{text}");
    }
}
