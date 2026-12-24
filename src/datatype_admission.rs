//! The OWL 2 DL restriction on datatypes, Structural Specification §11.2:
//! each datatype occurring in the axiom closure is `rdfs:Literal`, a member
//! of the OWL 2 datatype map, or defined by a datatype definition axiom.

use std::collections::HashSet;

use owl_structural_model::{AnnotationValue, Axiom, DataRange, EntityKind, OwlLiteral};

use crate::{
    LexicalSpace,
    first_occurrence::{FirstOccurrences, OccurrenceCounter},
    literal::{find_annotation, owl_literal_datatype},
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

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
/// and literal datatypes, including literals in axiom annotations.
/// Ontology annotations are not part of the axiom closure; their literals
/// are checked by
/// [`check_ontology_annotation_datatype_admission`](crate::check_ontology_annotation_datatype_admission).
/// Ordinary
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

    /// True for `rdfs:Literal` and the datatypes of the OWL 2 datatype map,
    /// which need no datatype definition.
    pub(crate) fn is_predefined(datatype: &str) -> bool {
        LexicalSpace::of(datatype).is_some()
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
        counter: &mut OccurrenceCounter,
    ) -> Result<(), DatatypeAdmissionWorkLimit> {
        self.visit()?;
        let occurrence = counter.next();
        if !Self::is_predefined(datatype) && !self.defined.contains(datatype) {
            self.occurrences.record(datatype, occurrence, ());
        }
        Ok(())
    }
}

/// Notes the datatypes occurring in one axiom.
struct AxiomDatatypes<'c> {
    check: &'c mut DatatypeAdmission,
    counter: OccurrenceCounter,
}

impl AxiomDatatypes<'_> {
    fn note(&mut self, datatype: &str) -> Option<DatatypeAdmissionWorkLimit> {
        self.check.note(datatype, &mut self.counter).err()
    }
}

impl<'a, B: 'a> OperandVisitor<'a, OwlLiteral, B> for AxiomDatatypes<'_> {
    type Found = DatatypeAdmissionWorkLimit;

    fn range(&mut self, range: &'a DataRange) -> RangeVisit<Self::Found> {
        match range {
            DataRange::Datatype(iri)
            | DataRange::NaryDatatype { datatype: iri, .. }
            | DataRange::DatatypeRestriction { datatype: iri, .. } => self
                .note(iri.as_str())
                .map_or(RangeVisit::Descend, RangeVisit::Reject),
            _ => RangeVisit::Descend,
        }
    }

    fn literal(&mut self, literal: &'a OwlLiteral) -> Option<Self::Found> {
        self.note(owl_literal_datatype(literal))
    }
}

impl<B: Send + Sync + 'static> ClosureCheck<Axiom<OwlLiteral, B>> for DatatypeAdmission {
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
        let mut datatypes = AxiomDatatypes {
            check: self,
            counter: OccurrenceCounter::new(position),
        };
        if let Axiom::Declaration { entity, .. } = axiom
            && entity.kind() == EntityKind::Datatype
            && let Some(limit) = datatypes.note(entity.iri().as_str())
        {
            return Err(limit);
        }
        if let Some(limit) = OperandWalk::new(&mut datatypes).axiom(axiom).await {
            return Err(limit);
        }
        let found = find_annotation(
            axiom.annotations().as_slice(),
            |annotation| match annotation.value() {
                AnnotationValue::Literal(literal) => datatypes.note(owl_literal_datatype(literal)),
                _ => None,
            },
        )
        .await;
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
