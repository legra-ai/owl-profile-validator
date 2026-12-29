//! The formats that the tool reads: one file for each codec.

mod functional;
mod json_ld;
mod manchester;
mod n3;
mod owl_json;
mod owl_xml;
mod rdf;
mod rdf_xml;
mod rdfa;
mod supported;
mod turtle;

pub use supported::{Formats, SupportedFormats};
