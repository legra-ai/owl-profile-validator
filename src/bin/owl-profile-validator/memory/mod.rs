//! How much memory a run may use, and for what.

#[cfg(target_os = "linux")]
mod cgroup;
mod plan;
mod shortage;
mod system;

pub use plan::MemoryPlan;
pub use shortage::MemoryShortage;
