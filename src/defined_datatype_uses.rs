use std::convert::Infallible;

use owl_structural_model::{Axiom, DataRange, OwlLiteral};

use crate::{
    DatatypeDefinitionLimit,
    first_occurrence::{FirstOccurrences, OccurrenceCounter},
    literal::{check_annotation_literals, owl_literal_datatype},
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
    scan::{AxiomPosition, ClosureCheck},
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
}

/// Notes the restricted datatypes and literal datatypes of one axiom.
struct AxiomUses<'c> {
    uses: &'c mut FirstOccurrences<DefinedDatatypeOperand>,
    counter: OccurrenceCounter,
}

impl AxiomUses<'_> {
    fn note(&mut self, datatype: &str, operand: DefinedDatatypeOperand) {
        self.uses.record(datatype, self.counter.next(), operand);
    }

    fn note_literal(&mut self, literal: &OwlLiteral) {
        self.note(
            owl_literal_datatype(literal),
            DefinedDatatypeOperand::Literal,
        );
    }
}

impl<'a, B: 'a> OperandVisitor<'a, OwlLiteral, B> for AxiomUses<'_> {
    type Found = Infallible;

    fn range(&mut self, range: &'a DataRange) -> RangeVisit<Self::Found> {
        if let DataRange::DatatypeRestriction { datatype, .. } = range {
            self.note(datatype.as_str(), DefinedDatatypeOperand::Restriction);
        }
        RangeVisit::Descend
    }

    fn literal(&mut self, literal: &'a OwlLiteral) -> Option<Self::Found> {
        self.note_literal(literal);
        None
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
        let mut counter = OccurrenceCounter::new(position);
        if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
            self.definitions
                .record(datatype.as_str(), counter.next(), ());
        }
        let mut uses = AxiomUses {
            uses: &mut self.uses,
            counter,
        };
        OperandWalk::new(&mut uses).axiom(axiom).await;
        check_annotation_literals(axiom.annotations().as_slice(), |_, literal| {
            uses.note_literal(literal);
            None::<Infallible>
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
