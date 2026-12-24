//! The ontologies named on the command line.

mod discover;
mod files;
mod spool;
mod syntax;

pub use discover::{InputFile, Inputs};
pub use files::{Depth, OntologyFiles};
pub use spool::SpooledInput;
pub use syntax::{RecognizedSyntax, SyntaxError, Unsniffable};
