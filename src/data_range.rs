use owl_structural_model::{Axiom, BlankNodeId, DataRange, DataRangeKind, OwlLiteral};

use crate::{
    Profile,
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
};

/// Why a data range is excluded by a profile's structural grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataRangeCondition {
    DisallowedKind(DataRangeKind),
    UnsupportedDatatype,
    EnumerationArity { actual: usize },
}

/// Evidence borrowed from the exact offending range, including nested operands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRangeViolation<'a, L = OwlLiteral> {
    pub profile: Profile,
    pub range: &'a DataRange<L>,
    pub condition: DataRangeCondition,
}

/// Find the first structural violation within a caller-supplied data range.
///
/// Applies the data range productions and predefined datatype lists in sections
/// 2.2.1, 2.2.4, 3.2.1, 3.2.4, 4.2.1, and 4.2.4 of OWL 2 Profiles (Second
/// Edition). The caller supplies range occurrences from axioms and their class
/// expressions. Literal datatypes, lexical forms, and global restrictions are
/// separate checks.
pub async fn check_data_range<L>(
    profile: Profile,
    root: &DataRange<L>,
) -> Option<DataRangeViolation<'_, L>> {
    OperandWalk::<L, (), _>::new(&mut DataRangeRules { profile })
        .range(root)
        .await
}

/// The data range productions of one profile, applied one node at a time.
struct DataRangeRules {
    profile: Profile,
}

impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for DataRangeRules {
    type Found = DataRangeViolation<'a, L>;

    fn range(&mut self, range: &'a DataRange<L>) -> RangeVisit<Self::Found> {
        let profile = self.profile;
        let condition = match range {
            DataRange::Datatype(datatype) if admits_datatype(profile, datatype.as_str()) => {
                return RangeVisit::Skip;
            }
            // No profile's datatype map, nor OWL 2 DL's, has a datatype of
            // arity two or more; only an extended datatype map supplies one.
            DataRange::Datatype(_) | DataRange::NaryDatatype { .. } => {
                DataRangeCondition::UnsupportedDatatype
            }
            DataRange::DataIntersectionOf(_) => return RangeVisit::Descend,
            DataRange::DataOneOf(operands) if profile == Profile::El => {
                if operands.len() == 1 {
                    return RangeVisit::Skip;
                }
                DataRangeCondition::EnumerationArity {
                    actual: operands.len(),
                }
            }
            _ => DataRangeCondition::DisallowedKind(range.kind()),
        };
        RangeVisit::Reject(DataRangeViolation {
            profile,
            range,
            condition,
        })
    }
}

pub(crate) fn admits_datatype(profile: Profile, iri: &str) -> bool {
    match iri {
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral"
        | "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral"
        | "http://www.w3.org/2000/01/rdf-schema#Literal" => return true,
        "http://www.w3.org/2002/07/owl#real" | "http://www.w3.org/2002/07/owl#rational" => {
            return profile != Profile::Rl;
        }
        _ => {}
    }

    match iri.strip_prefix("http://www.w3.org/2001/XMLSchema#") {
        Some(
            "decimal" | "integer" | "nonNegativeInteger" | "string" | "normalizedString" | "token"
            | "Name" | "NCName" | "NMTOKEN" | "hexBinary" | "base64Binary" | "anyURI" | "dateTime"
            | "dateTimeStamp",
        ) => true,
        Some(
            "nonPositiveInteger" | "positiveInteger" | "negativeInteger" | "long" | "int" | "short"
            | "byte" | "unsignedLong" | "unsignedInt" | "unsignedShort" | "unsignedByte" | "float"
            | "double" | "language" | "boolean",
        ) => profile == Profile::Rl,
        _ => false,
    }
}

/// The enclosing axiom and exact offending data range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxiomDataRangeViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub violation: DataRangeViolation<'a, L>,
}

/// Apply the local data-range rules to an axiom's explicit ranges, including
/// ranges nested within class expressions. This does not check the surrounding
/// class grammar, declared datatype entities, or literal contents.
pub async fn check_axiom_data_ranges<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AxiomDataRangeViolation<'_, L, B>> {
    let violation = OperandWalk::new(&mut DataRangeRules { profile })
        .axiom(axiom)
        .await?;
    Some(AxiomDataRangeViolation { axiom, violation })
}
