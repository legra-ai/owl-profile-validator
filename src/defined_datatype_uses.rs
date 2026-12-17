use owl_structural_model::{Axiom, ClassExpression, DataRange, OwlLiteral};

use crate::{
    DatatypeDefinitionLimit,
    first_occurrence::{FirstOccurrences, Occurrence, OccurrenceCounter},
    literal::{check_annotation_literals, owl_literal_datatype},
    operand_closures::OperandClosures,
    operand_walk::OperandWalk,
    scan::{AxiomPosition, ClosureCheck},
    shared_cell::SharedRefCell,
    vocabulary_iri::VocabularyIri,
};

/// A structural operand requiring a datatype with lexical forms or facets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinedDatatypeOperand {
    Restriction,
    Literal,
}

/// The first offending use of a defined datatype and its first definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinedDatatypeUse {
    pub position: AxiomPosition,
    pub datatype: VocabularyIri,
    pub definition: AxiomPosition,
    pub operand: DefinedDatatypeOperand,
}

/// Checks the defined-datatype restriction and literal rules in OWL 2
/// Structural Specification §9.4 throughout a scanned axiom closure.
///
/// Scan all axioms including imports. The check notes the first definition
/// of each datatype and the first restriction or literal operand of each
/// datatype, in nested class and range operands and axiom annotations. A
/// definition may follow the uses it forbids, so the verdict is the earliest
/// use of a datatype defined anywhere in the closure. Plain named range uses
/// are allowed. State holds positions per datatype IRI, never an axiom. The
/// budget counts axiom visits, independently of the cost of traversing
/// nested operands. Ontology annotations outside axioms and the validity of
/// the definitions are separate checks.
pub struct DefinedDatatypeUses {
    seen: usize,
    limit: usize,
    definitions: FirstOccurrences<()>,
    uses: FirstOccurrences<DefinedDatatypeOperand>,
}

impl DefinedDatatypeUses {
    /// Allow at most `max_axiom_visits` observed axioms.
    #[must_use]
    pub fn new(max_axiom_visits: usize) -> Self {
        Self {
            seen: 0,
            limit: max_axiom_visits,
            definitions: FirstOccurrences::default(),
            uses: FirstOccurrences::default(),
        }
    }

    fn note(&mut self, datatype: &str, occurrence: Occurrence, operand: DefinedDatatypeOperand) {
        self.uses.record(datatype, occurrence, operand);
    }
}

impl<B: Send + Sync + 'static> ClosureCheck<Axiom<OwlLiteral, B>> for DefinedDatatypeUses {
    type Violation = DefinedDatatypeUse;
    type Error = DatatypeDefinitionLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<OwlLiteral, B>,
    ) -> Result<(), Self::Error> {
        if self.seen == self.limit {
            return Err(DatatypeDefinitionLimit { limit: self.limit });
        }
        self.seen += 1;
        let counter = OccurrenceCounter::new(position);
        if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
            self.definitions
                .record(datatype.as_str(), counter.next(), ());
        }
        let state = SharedRefCell::new(self);
        let note = |datatype: &str, operand| {
            state.borrow_mut().note(datatype, counter.next(), operand);
            None::<()>
        };
        let note_literal = |literal: &OwlLiteral| {
            note(
                owl_literal_datatype(literal),
                DefinedDatatypeOperand::Literal,
            )
        };
        let note_restriction = |range: &DataRange| match range {
            DataRange::DatatypeRestriction { datatype, .. } => {
                note(datatype.as_str(), DefinedDatatypeOperand::Restriction)
            }
            _ => None,
        };
        OperandWalk::new(&mut OperandClosures::new(
            |_: &ClassExpression<OwlLiteral, B>| None,
            note_restriction,
            note_literal,
        ))
        .axiom(axiom)
        .await;
        check_annotation_literals(axiom.annotations().as_slice(), |_, literal| {
            note_literal(literal)
        })
        .await;
        Ok(())
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self
            .uses
            .earliest(|datatype| self.definitions.contains(datatype.as_str()))
            .map(|(datatype, occurrence, operand)| DefinedDatatypeUse {
                position: occurrence.position,
                datatype: datatype.clone(),
                definition: self
                    .definitions
                    .get(datatype.as_str())
                    .map(|(definition, ())| definition.position)
                    .expect("filtered to defined datatypes"),
                operand: *operand,
            }))
    }
}
