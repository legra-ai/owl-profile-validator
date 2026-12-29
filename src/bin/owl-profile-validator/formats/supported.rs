//! All formats as one.

use owl_functional_codec::FunctionalFormat;
use owl_json_codec::OwlJsonFormat;
use owl_manchester_codec::ManchesterFormat;
use owl_rdf_mapping::{Limits, MappingRefusals, RdfFormat};
use rdf_jsonld_codec::JsonLdFormat;
use rdf_line_codec::NTriplesFormat;
use rdf_n3_codec::N3Format;
use rdf_rdfa_codec::RdfaFormat;
use rdf_turtle_codec::TurtleFormat;
use rdf_xml_codec::RdfXmlFormat;

use super::owl_xml::OwlXmlFormat;

/// The syntaxes in which axioms are written as such.
type OwlFormats = (
    FunctionalFormat,
    OwlXmlFormat,
    ManchesterFormat,
    OwlJsonFormat,
);

/// The syntaxes of RDF.
type RdfFormats = (
    RdfFormat<TurtleFormat>,
    RdfFormat<NTriplesFormat>,
    RdfFormat<RdfXmlFormat>,
    RdfFormat<JsonLdFormat>,
    RdfFormat<N3Format>,
    RdfFormat<RdfaFormat>,
);

/// Every format that the tool reads.
pub type Formats = (OwlFormats, RdfFormats);

/// Puts the formats together.
pub struct SupportedFormats;

impl SupportedFormats {
    /// Every format; `refusals` decides about RDF statements that have no
    /// meaning in OWL 2, and `limits` says how large an RDF axiom may be.
    ///
    /// A property without a declaration is never read as an annotation
    /// property: the tool says what the standard says.
    pub fn observing(refusals: &MappingRefusals, limits: Limits) -> Formats {
        (
            OwlFormats::default(),
            (
                Self::mapped(refusals, limits),
                Self::mapped(refusals, limits),
                Self::mapped(refusals, limits),
                Self::mapped(refusals, limits),
                Self::mapped(refusals, limits),
                Self::mapped(refusals, limits),
            ),
        )
    }

    fn mapped<T: Default>(refusals: &MappingRefusals, limits: Limits) -> RdfFormat<T> {
        RdfFormat::new(T::default())
            .with_refusals(refusals.clone())
            .with_limits(limits)
    }
}
