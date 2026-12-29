//! The formats that the tool reads: those of the codecs, and
//! one file for each codec that has none yet.

mod json_ld;
mod n3;
mod owl_xml;
mod rdf;
mod rdf_xml;
mod rdfa;
mod supported;
mod turtle;

pub use supported::{Formats, SupportedFormats};
