use std::collections::HashMap;

use owl_structural_model::{Axiom, BlankNodeId, OwlDatatype, OwlLiteral, VocabularyTerm};

use crate::{
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

/// Why a datatype definition violates the OWL 2 DL axiom closure rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatatypeDefinitionViolation {
    PredefinedDatatype {
        definition: AxiomPosition,
        datatype: VocabularyIri,
    },
    MultipleDefinitions {
        datatype: VocabularyIri,
        first: AxiomPosition,
        second: AxiomPosition,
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
            "datatype check exceeded {} axiom visits",
            self.limit
        )
    }
}

impl std::error::Error for DatatypeDefinitionLimit {}

/// Checks definition eligibility and uniqueness under OWL 2 Structural
/// Specification §11.2.
///
/// Scan the complete axiom closure, including imports. The datatype map and
/// rdfs:Literal are predefined. Other datatype definitions are unique by
/// structural axiom equality, including annotations. Repeating the same
/// axiom in the input still consumes work but does not count twice as a
/// definition. The limit counts axiom visits and does not measure the cost
/// of structural equality. The check stops pulling input at the first
/// violation.
///
/// Uniqueness is structural, so the check retains the first definition of
/// each defined datatype to compare later definitions against: one
/// `DatatypeDefinition` axiom per defined datatype IRI. Datatype occurrences
/// without definitions and cyclic definitions require separate checks.
pub struct DatatypeDefinitions<L = OwlLiteral, B = BlankNodeId> {
    seen: usize,
    limit: usize,
    // bounded: one definition per defined datatype IRI, the datatype
    // vocabulary of the closure; needed for structural uniqueness.
    definitions: HashMap<VocabularyIri, (AxiomPosition, Axiom<L, B>)>,
    violation: Option<DatatypeDefinitionViolation>,
}

impl<L, B> DatatypeDefinitions<L, B> {
    /// Allow at most `max_axioms` observed axioms.
    #[must_use]
    pub fn new(max_axioms: usize) -> Self {
        Self {
            seen: 0,
            limit: max_axioms,
            definitions: HashMap::new(),
            violation: None,
        }
    }

    fn define(
        &mut self,
        position: AxiomPosition,
        datatype: &str,
        axiom: &Axiom<L, B>,
    ) -> Option<DatatypeDefinitionViolation>
    where
        L: Clone + Eq,
        B: Clone + Eq,
    {
        if datatype == "http://www.w3.org/2000/01/rdf-schema#Literal"
            || OwlDatatype::catalog()
                .iter()
                .any(|term| term.as_str() == datatype)
        {
            return Some(DatatypeDefinitionViolation::PredefinedDatatype {
                definition: position,
                datatype: VocabularyIri::copied(datatype),
            });
        }
        match self.definitions.get(datatype) {
            None => {
                self.definitions
                    .insert(VocabularyIri::copied(datatype), (position, axiom.clone()));
                None
            }
            Some((first, definition)) if definition != axiom => {
                Some(DatatypeDefinitionViolation::MultipleDefinitions {
                    datatype: VocabularyIri::copied(datatype),
                    first: *first,
                    second: position,
                })
            }
            Some(_) => None,
        }
    }
}

impl<L: Clone + Eq + Send + Sync, B: Clone + Eq + Send + Sync> ClosureCheck<Axiom<L, B>>
    for DatatypeDefinitions<L, B>
{
    type Violation = DatatypeDefinitionViolation;
    type Error = DatatypeDefinitionLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        if self.seen == self.limit {
            return Err(DatatypeDefinitionLimit { limit: self.limit });
        }
        self.seen += 1;
        if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
            self.violation = self.define(position, datatype.as_str(), axiom);
        }
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.violation.is_some()
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self.violation)
    }
}
