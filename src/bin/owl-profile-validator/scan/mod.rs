//! One pass over the closure of the given ontologies.

mod answers;
mod closure;
mod driver;
mod refusals;
mod sink;

pub use answers::{Answer, Answers, TargetAnswer};
pub use closure::{Closure, Handle, Rivals, Unread};
pub use driver::Scan;
pub use refusals::{RefusalExample, RefusalGroup, Refusals};
