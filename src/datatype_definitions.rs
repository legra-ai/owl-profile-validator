use std::collections::{HashMap, hash_map::Entry};

use owl_structural_model::{Axiom, BlankNodeId, OwlDatatype, OwlLiteral, VocabularyTerm};

/// Why a datatype definition violates the OWL 2 DL axiom closure rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatatypeDefinitionViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    PredefinedDatatype {
        definition: &'a Axiom<L, B>,
    },
    MultipleDefinitions {
        first: &'a Axiom<L, B>,
        second: &'a Axiom<L, B>,
    },
}

/// The check could not complete within the caller's axiom limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatatypeDefinitionLimit {
    pub limit: usize,
}

impl std::fmt::Display for DatatypeDefinitionLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "datatype definition check exceeded {} axioms",
            self.limit
        )
    }
}

impl std::error::Error for DatatypeDefinitionLimit {}

/// Check definition eligibility and uniqueness under OWL 2 Structural
/// Specification §11.2.
///
/// Supply the complete axiom closure, including imports. The datatype map
/// and rdfs:Literal are predefined. Other datatype definitions are unique
/// by structural axiom equality, including annotations. Repeating the same
/// axiom in the input still consumes work but does not count twice as a
/// definition. The check borrows at most one definition per seen datatype.
/// The limit counts axiom visits and does not measure the cost of structural
/// equality on caller-owned axioms.
///
/// Datatype occurrences without definitions and cyclic definitions require
/// separate checks.
pub fn check_datatype_definitions<L: Eq, B: Eq>(
    axioms: &[Axiom<L, B>],
    max_axioms: usize,
) -> Result<Option<DatatypeDefinitionViolation<'_, L, B>>, DatatypeDefinitionLimit> {
    let mut definitions = HashMap::new();
    for (index, axiom) in axioms.iter().enumerate() {
        if index == max_axioms {
            return Err(DatatypeDefinitionLimit { limit: max_axioms });
        }
        let Axiom::DatatypeDefinition { datatype, .. } = axiom else {
            continue;
        };
        if datatype.as_str() == "http://www.w3.org/2000/01/rdf-schema#Literal"
            || OwlDatatype::from_iri(datatype).is_some()
        {
            return Ok(Some(DatatypeDefinitionViolation::PredefinedDatatype {
                definition: axiom,
            }));
        }
        match definitions.entry(datatype) {
            Entry::Vacant(entry) => {
                entry.insert(axiom);
            }
            Entry::Occupied(entry) if *entry.get() != axiom => {
                return Ok(Some(DatatypeDefinitionViolation::MultipleDefinitions {
                    first: entry.get(),
                    second: axiom,
                }));
            }
            Entry::Occupied(_) => {}
        }
    }
    Ok(None)
}
