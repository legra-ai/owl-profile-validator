//! All formats as one.

use owl_functional_codec::FunctionalFormat;
use owl_json_codec::OwlJsonFormat;
use owl_manchester_codec::ManchesterFormat;
use owl_rdf_mapping::{Limits, MappingRefusals, RdfFormat as MappedFormat};

use super::{
    json_ld::JsonLdFormat, n3::N3Source, owl_xml::OwlXmlFormat, rdf::RdfFormat,
    rdf_xml::RdfXmlSource, rdfa::RdfaSource, turtle::TurtleSource,
};

/// The syntaxes in which axioms are written as such.
type OwlFormats = (
    FunctionalFormat,
    OwlXmlFormat,
    ManchesterFormat,
    OwlJsonFormat,
);

/// The syntaxes of RDF.
type RdfFormats = (
    RdfFormat<TurtleSource>,
    RdfFormat<RdfXmlSource>,
    MappedFormat<JsonLdFormat>,
    RdfFormat<N3Source>,
    RdfFormat<RdfaSource>,
);

/// Every format that the tool reads.
pub type Formats = (OwlFormats, RdfFormats);

/// Puts the formats together.
pub struct SupportedFormats;

impl SupportedFormats {
    /// Every format; `refusals` decides about RDF statements that have no
    /// meaning in OWL 2, and `limits` says how large an RDF axiom may be.
    pub fn observing(refusals: &MappingRefusals, limits: Limits) -> Formats {
        (
            OwlFormats::default(),
            (
                RdfFormat::new(refusals.clone(), limits),
                RdfFormat::new(refusals.clone(), limits),
                MappedFormat::new(JsonLdFormat)
                    .with_refusals(refusals.clone())
                    .with_limits(limits),
                RdfFormat::new(refusals.clone(), limits),
                RdfFormat::new(refusals.clone(), limits),
            ),
        )
    }
}
