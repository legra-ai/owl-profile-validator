//! The ontologies named on the command line.

mod discover;
mod files;
mod reader;
mod spool;
mod syntax;

pub use discover::{InputFile, Inputs};
pub use files::{Depth, OntologyFiles};
pub use spool::{SpooledInput, StandardInput};
pub use syntax::{RecognizedSyntax, SyntaxError, Unsniffable};
