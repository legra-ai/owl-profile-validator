//! The formats that these tests read, from the command-line tool.

#[path = "../../src/bin/owl-profile-validator/formats/functional.rs"]
mod functional;
#[path = "../../src/bin/owl-profile-validator/formats/rdf.rs"]
mod rdf;
#[path = "../../src/bin/owl-profile-validator/formats/turtle.rs"]
mod turtle;

use owl_rdf_mapping::{Limits, MappingRefusals};

/// Functional-Style Syntax and Turtle.
pub type Formats = (
    functional::FunctionalFormat,
    rdf::RdfFormat<turtle::TurtleSource>,
);

pub fn formats() -> Formats {
    (
        functional::FunctionalFormat,
        rdf::RdfFormat::new(MappingRefusals::Fail, Limits::default()),
    )
}
