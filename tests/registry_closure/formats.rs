//! The formats that these tests read.

#[path = "../../src/bin/owl-profile-validator/formats/rdf.rs"]
mod rdf;
#[path = "../../src/bin/owl-profile-validator/formats/turtle.rs"]
mod turtle;

use owl_functional_codec::FunctionalFormat;
use owl_rdf_mapping::{Limits, MappingRefusals};

/// Functional-Style Syntax and Turtle.
pub type Formats = (FunctionalFormat, rdf::RdfFormat<turtle::TurtleSource>);

pub fn formats() -> Formats {
    (
        FunctionalFormat,
        rdf::RdfFormat::new(MappingRefusals::Fail, Limits::default()),
    )
}
