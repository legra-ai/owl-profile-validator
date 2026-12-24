//! Lexical spaces of the predefined OWL 2 datatypes: the datatype map of
//! Structural Specification §4, and `rdfs:Literal`.

use rdf_reasoning::{
    NumericLexicalError, RdfXmlLiteralError, RdfXmlLiteralValue, XsdAnyUriError, XsdBinaryError,
    XsdBooleanError, XsdCalendarError, XsdDatatype, XsdInterpretationError, XsdStringError,
};
use rdf_structural_model::LanguageTag;

const RDFS_LITERAL: &str = "http://www.w3.org/2000/01/rdf-schema#Literal";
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

/// A predefined datatype whose lexical space is known: a member of the OWL 2
/// datatype map, or `rdfs:Literal`.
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
    /// `rdfs:Literal`, which has no lexical forms. It is a datatype (§5.2)
    /// but not one of §4, where lexical spaces are defined, and a datatype
    /// map "does not contain the datatype rdfs:Literal" (Direct Semantics
    /// §2.1). It can be a data range, never the datatype of a literal.
    RdfsLiteral,
}

/// The validator could not decide membership because the literal exceeds a
/// representation or resource limit; this is not proof of ill-typedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undecided;

impl LexicalSpace {
    /// The lexical space of a datatype map member or of `rdfs:Literal`, or
    /// `None` for any other datatype IRI.
    #[must_use]
    pub fn of(datatype: &str) -> Option<Self> {
        match datatype {
            OWL_REAL => Some(Self::Real),
            OWL_RATIONAL => Some(Self::Rational),
            RDF_PLAIN_LITERAL => Some(Self::PlainLiteral),
            RDF_XML_LITERAL => Some(Self::XmlLiteral),
            RDFS_LITERAL => Some(Self::RdfsLiteral),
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
            Self::Real | Self::RdfsLiteral => Ok(false),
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
        // Digits with an optional sign are valid for both types, however
        // large the number, so there is no need to compute its value.
        if matches!(datatype, XsdDatatype::Integer | XsdDatatype::Decimal)
            && Self::is_signed_digits(lexical)
        {
            return Ok(true);
        }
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
        Self::is_signed_digits(numerator)
            && Self::is_digits(denominator)
            && denominator.bytes().any(|byte| byte != b'0')
    }

    /// `[+-]?[0-9]+`: the lexical form of `xsd:integer`.
    fn is_signed_digits(text: &str) -> bool {
        Self::is_digits(text.strip_prefix(['+', '-']).unwrap_or(text))
    }

    fn is_digits(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
    }
}
