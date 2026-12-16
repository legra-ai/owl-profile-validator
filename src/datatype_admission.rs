//! The OWL 2 DL restriction on datatypes, Structural Specification §11.2:
//! each datatype occurring in the axiom closure is `rdfs:Literal`, a member
//! of the OWL 2 datatype map, or defined by a datatype definition axiom.

use std::{cell::RefCell, collections::HashSet};

use owl_structural_model::{AnnotationValue, Axiom, DataRange, EntityKind, OwlLiteral};

use crate::{
    LexicalSpace,
    data_range::check_axiom_operands,
    first_occurrence::{FirstOccurrences, OccurrenceCounter},
    literal::{check_range_operands, find_annotation, owl_literal_datatype},
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

const RDFS_LITERAL: &str = "http://www.w3.org/2000/01/rdf-schema#Literal";

/// A datatype outside the datatype map that no axiom of the closure defines,
/// at its first occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndefinedDatatype {
    pub position: AxiomPosition,
    pub datatype: VocabularyIri,
}

/// The check exhausted its caller-supplied visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatatypeAdmissionWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for DatatypeAdmissionWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "datatype admission check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for DatatypeAdmissionWorkLimit {}

/// Checks the §11.2 restriction on datatypes over the complete axiom
/// closure, including imports. Occurrences are datatype declarations, named
/// data ranges and restricted datatypes (nested in class expressions too),
/// and literal datatypes, including literals in axiom annotations. Ordinary
/// language-tagged literals have the datatype `rdf:PlainLiteral`. A
/// definition may follow the occurrences it admits, so the verdict is the
/// earliest occurrence of a datatype still undefined when the stream ends.
/// State holds the defined datatypes and the first occurrence of each
/// datatype outside the map, never an axiom. Whether a definition is unique
/// or acyclic is checked by `DatatypeDefinitions` and `DatatypeDefinitionOrder`.
///
/// The budget counts axiom visits and each visited data range, literal and
/// annotation.
pub struct DatatypeAdmission {
    remaining: usize,
    limit: usize,
    // bounded: one entry per defined datatype IRI.
    defined: HashSet<VocabularyIri>,
    occurrences: FirstOccurrences<()>,
}

impl DatatypeAdmission {
    /// Allow at most `max_visits` visits.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self {
            remaining: max_visits,
            limit: max_visits,
            defined: HashSet::new(),
            occurrences: FirstOccurrences::default(),
        }
    }

    fn visit(&mut self) -> Result<(), DatatypeAdmissionWorkLimit> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or(DatatypeAdmissionWorkLimit { limit: self.limit })?;
        Ok(())
    }

    fn note(
        &mut self,
        datatype: &str,
        counter: &OccurrenceCounter,
    ) -> Result<(), DatatypeAdmissionWorkLimit> {
        self.visit()?;
        let occurrence = counter.next();
        if datatype != RDFS_LITERAL
            && LexicalSpace::of(datatype).is_none()
            && !self.defined.contains(datatype)
        {
            self.occurrences.record(datatype, occurrence, ());
        }
        Ok(())
    }
}

impl<B> ClosureCheck<Axiom<OwlLiteral, B>> for DatatypeAdmission {
    type Violation = UndefinedDatatype;
    type Error = DatatypeAdmissionWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<OwlLiteral, B>,
    ) -> Result<(), Self::Error> {
        self.visit()?;
        if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
            self.defined
                .insert(VocabularyIri::copied(datatype.as_str()));
        }
        let counter = OccurrenceCounter::new(position);
        let state = RefCell::new(self);
        let note = |datatype: &str| state.borrow_mut().note(datatype, &counter).err();
        let found = match axiom {
            Axiom::Declaration { entity, .. } if entity.kind() == EntityKind::Datatype => {
                note(entity.iri().as_str())
            }
            _ => None,
        }
        .or_else(|| {
            let note_literal = |literal| note(owl_literal_datatype(literal));
            check_axiom_operands(
                axiom,
                |range| {
                    check_range_operands(
                        range,
                        &|range| match range {
                            DataRange::Datatype(iri)
                            | DataRange::DatatypeRestriction { datatype: iri, .. } => {
                                note(iri.as_str())
                            }
                            _ => None,
                        },
                        &note_literal,
                    )
                },
                note_literal,
                |_| None,
            )
        })
        .or_else(|| {
            find_annotation(
                axiom.annotations().as_slice(),
                |annotation| match annotation.value() {
                    AnnotationValue::Literal(literal) => note(owl_literal_datatype(literal)),
                    _ => None,
                },
            )
        });
        found.map_or(Ok(()), Err)
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self
            .occurrences
            .earliest(|datatype| !self.defined.contains(datatype.as_str()))
            .map(|(datatype, occurrence, ())| UndefinedDatatype {
                position: occurrence.position,
                datatype: datatype.clone(),
            }))
    }
}
