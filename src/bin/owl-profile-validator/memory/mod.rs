//! How much memory the pool of decoded ontologies may use.

#[cfg(target_os = "linux")]
mod cgroup;
mod pool_budget;
mod system;

pub use pool_budget::PoolBudget;
