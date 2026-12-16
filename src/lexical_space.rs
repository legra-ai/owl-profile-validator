//! Lexical spaces of the OWL 2 datatype map, Structural Specification §4.

use rdf_reasoning::{
    NumericLexicalError, RdfXmlLiteralError, RdfXmlLiteralValue, XsdAnyUriError, XsdBinaryError,
    XsdBooleanError, XsdCalendarError, XsdDatatype, XsdInterpretationError, XsdStringError,
};
use rdf_structural_model::LanguageTag;

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const OWL_REAL: &str = "http://www.w3.org/2002/07/owl#real";
const OWL_RATIONAL: &str = "http://www.w3.org/2002/07/owl#rational";
const RDF_PLAIN_LITERAL: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral";
const RDF_XML_LITERAL: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral";

/// The XML Schema datatypes of the OWL 2 datatype map (§§4.1–4.7).
const MAP_XSD: [&str; 29] = [
    "decimal",
    "integer",
    "nonNegativeInteger",
    "nonPositiveInteger",
    "positiveInteger",
    "negativeInteger",
    "long",
    "int",
    "short",
    "byte",
    "unsignedLong",
    "unsignedInt",
    "unsignedShort",
    "unsignedByte",
    "double",
    "float",
    "string",
    "normalizedString",
    "token",
    "language",
    "Name",
    "NCName",
    "NMTOKEN",
    "boolean",
    "hexBinary",
    "base64Binary",
    "anyURI",
    "dateTime",
    "dateTimeStamp",
];

/// A datatype of the OWL 2 datatype map with a checkable lexical space.
///
/// `rdfs:Literal` is absent: §4 gives it no lexical space of its own, and
/// RDF 1.1 does not define it as a datatype with a lexical-to-value mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LexicalSpace {
    /// An XML Schema datatype of the map.
    Xsd(XsdDatatype),
    /// `owl:real`, which provides no lexical forms (§4.1).
    Real,
    /// `owl:rational`: `numerator '/' denominator` (§4.1).
    Rational,
    /// `rdf:PlainLiteral`: `text '@' languageTag?` (§4.3).
    PlainLiteral,
    /// `rdf:XMLLiteral` (§4.8).
    XmlLiteral,
}

/// The validator could not decide membership because the literal exceeds a
/// representation or resource limit; this is not proof of ill-typedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undecided;

impl LexicalSpace {
    /// The lexical space of a datatype map member, or `None` for any other
    /// datatype IRI.
    #[must_use]
    pub fn of(datatype: &str) -> Option<Self> {
        match datatype {
            OWL_REAL => Some(Self::Real),
            OWL_RATIONAL => Some(Self::Rational),
            RDF_PLAIN_LITERAL => Some(Self::PlainLiteral),
            RDF_XML_LITERAL => Some(Self::XmlLiteral),
            _ => {
                let local = datatype.strip_prefix(XSD)?;
                if !MAP_XSD.contains(&local) {
                    return None;
                }
                XsdDatatype::try_from_iri(datatype).ok().map(Self::Xsd)
            }
        }
    }

    /// Whether `lexical` belongs to this lexical space.
    ///
    /// # Errors
    /// Returns [`Undecided`] when a representation or resource limit stops
    /// the decision.
    pub fn admits(self, lexical: &str) -> Result<bool, Undecided> {
        match self {
            Self::Xsd(datatype) => Self::xsd_admits(datatype, lexical),
            Self::Real => Ok(false),
            Self::Rational => Ok(Self::rational_admits(lexical)),
            Self::PlainLiteral => Ok(lexical
                .rsplit_once('@')
                .is_some_and(|(_, tag)| tag.is_empty() || LanguageTag::try_new(tag).is_ok())),
            Self::XmlLiteral => match RdfXmlLiteralValue::parse_lexical(lexical) {
                Ok(_) => Ok(true),
                Err(RdfXmlLiteralError::InvalidLexical) => Ok(false),
                Err(_) => Err(Undecided),
            },
        }
    }

    fn xsd_admits(datatype: XsdDatatype, lexical: &str) -> Result<bool, Undecided> {
        use XsdInterpretationError as E;
        match datatype.interpret(lexical) {
            Ok(_) => Ok(true),
            Err(
                E::Numeric(
                    NumericLexicalError::InvalidLexicalForm | NumericLexicalError::OutOfRange,
                )
                | E::String(XsdStringError::InvalidLexical)
                | E::Boolean(XsdBooleanError::InvalidLexical)
                | E::Binary(XsdBinaryError::InvalidLexical)
                | E::AnyUri(XsdAnyUriError::InvalidLexical)
                | E::Calendar(XsdCalendarError::InvalidLexical),
            ) => Ok(false),
            Err(_) => Err(Undecided),
        }
    }

    /// `numerator '/' denominator`: an `xsd:integer` numerator and a nonzero
    /// unsigned denominator. Whitespace is not part of any lexical form.
    fn rational_admits(lexical: &str) -> bool {
        let Some((numerator, denominator)) = lexical.split_once('/') else {
            return false;
        };
        let digits =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        let unsigned = numerator.strip_prefix(['+', '-']).unwrap_or(numerator);
        digits(unsigned) && digits(denominator) && denominator.bytes().any(|byte| byte != b'0')
    }
}
