//! All formats as one.

use owl_rdf_mapping::MappingRefusals;

use super::{
    functional::FunctionalFormat, json_ld::JsonLdSource, manchester::ManchesterFormat,
    n3::N3Source, owl_json::OwlJsonFormat, owl_xml::OwlXmlFormat, rdf::RdfFormat,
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
    RdfFormat<JsonLdSource>,
    RdfFormat<N3Source>,
    RdfFormat<RdfaSource>,
);

/// Every format that the tool reads.
pub type Formats = (OwlFormats, RdfFormats);

/// Puts the formats together.
pub struct SupportedFormats;

impl SupportedFormats {
    /// Every format; `refusals` decides about RDF statements that have no
    /// meaning in OWL 2.
    pub fn observing(refusals: &MappingRefusals) -> Formats {
        (
            OwlFormats::default(),
            (
                RdfFormat::new(refusals.clone()),
                RdfFormat::new(refusals.clone()),
                RdfFormat::new(refusals.clone()),
                RdfFormat::new(refusals.clone()),
                RdfFormat::new(refusals.clone()),
            ),
        )
    }
}
