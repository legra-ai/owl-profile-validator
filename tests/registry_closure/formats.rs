//! The formats that these tests read.

use owl_functional_codec::FunctionalFormat;
use owl_rdf_mapping::RdfFormat;
use rdf_turtle_codec::TurtleFormat;

/// Functional-Style Syntax and Turtle.
pub type Formats = (FunctionalFormat, RdfFormat<TurtleFormat>);

pub fn formats() -> Formats {
    Formats::default()
}
