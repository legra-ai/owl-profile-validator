use owl_structural_model::{DataRange, DataRangeKind, OwlLiteral};

use crate::Profile;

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
pub fn check_data_range<L>(
    profile: Profile,
    root: &DataRange<L>,
) -> Option<DataRangeViolation<'_, L>> {
    let mut cursors = vec![std::slice::from_ref(root).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        let condition = match range {
            DataRange::Datatype(datatype) if admits_datatype(profile, datatype.as_str()) => {
                continue;
            }
            DataRange::Datatype(_) => DataRangeCondition::UnsupportedDatatype,
            DataRange::DataIntersectionOf(operands) => {
                cursors.push(operands.iter());
                continue;
            }
            DataRange::DataOneOf(operands) if profile == Profile::El => {
                if operands.len() == 1 {
                    continue;
                }
                DataRangeCondition::EnumerationArity {
                    actual: operands.len(),
                }
            }
            _ => DataRangeCondition::DisallowedKind(range.kind()),
        };
        return Some(DataRangeViolation {
            profile,
            range,
            condition,
        });
    }
    None
}

fn admits_datatype(profile: Profile, iri: &str) -> bool {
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
