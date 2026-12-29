//! The formats that the tool reads: those of the codecs, and one for OWL/XML,
//! whose codec has none yet.

mod owl_xml;
mod supported;

pub use supported::{Formats, SupportedFormats};
