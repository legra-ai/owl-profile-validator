//! Declaration coverage state of OWL 2 Structural Specification §5.8.1,
//! indexed by the entity vocabulary of the closure.

use std::collections::HashMap;

use owl_structural_model::{
    AnnotationValue, Axiom, ClassExpression, DataRange, Entity, EntityKind,
};

use crate::{
    cooperative::Cooperation,
    declaration_disjointness::builtin_kind,
    el::direct_object_properties,
    literal::find_annotation,
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
    property_usage::{check_direct_data_properties, object_iri},
    scan::AxiomPosition,
    term_uses::{Term, UseSite},
    vocabulary_iri::VocabularyIri,
};

/// The zero-based visit order of a nested annotation within its axiom:
/// depth first, each annotation before its own annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnnotationOrdinal(u32);

impl AnnotationOrdinal {
    pub(crate) const fn new(ordinal: u32) -> Self {
        Self(ordinal)
    }
}

impl AnnotationOrdinal {
    /// The zero-based visit order.
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.0
    }
}

/// Which declarations and uses an index covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// Annotation properties only.
    AnnotationProperties,
    /// Every kind that §5.8.1 requires a declaration for: all but named
    /// individuals.
    Entities,
}

impl Coverage {
    const fn includes(self, kind: EntityKind) -> bool {
        match self {
            Self::AnnotationProperties => matches!(kind, EntityKind::AnnotationProperty),
            Self::Entities => !matches!(kind, EntityKind::NamedIndividual),
        }
    }
}

/// Declared terms and the first use of every term not yet declared.
pub(crate) struct DeclarationIndex {
    /// What is left of the caller's visit allowance.
    remaining: usize,
    limit: usize,
    coverage: Coverage,
    // bounded: one entry per declared or used IRI of the closure vocabulary.
    terms: HashMap<VocabularyIri, Term>,
}

/// The scan exhausted its visit allowance.
pub(crate) struct Exhausted;

impl DeclarationIndex {
    pub(crate) fn new(max_visits: usize, coverage: Coverage) -> Self {
        Self {
            remaining: max_visits,
            limit: max_visits,
            coverage,
            terms: HashMap::new(),
        }
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    fn visit(&mut self) -> Result<(), Exhausted> {
        self.remaining = self.remaining.checked_sub(1).ok_or(Exhausted)?;
        Ok(())
    }

    /// Index one axiom. Without a literal accessor only annotation
    /// properties are checked.
    pub(crate) async fn observe<L, B>(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
        literal_datatype: Option<&(dyn Fn(&L) -> &str + Sync)>,
    ) -> Result<(), Exhausted> {
        self.visit()?;
        if let Axiom::Declaration { entity, .. } = axiom {
            self.declare(entity);
        }
        let mut uses = Uses {
            index: self,
            position,
            order: 0,
        };
        uses.axiom(axiom, literal_datatype).await
    }

    fn declare(&mut self, entity: &Entity) {
        if !self.coverage.includes(entity.kind()) {
            return;
        }
        self.term(entity.iri().as_str()).cover(entity.kind());
    }

    /// The state of a name, which is copied only when it is new.
    fn term(&mut self, iri: &str) -> &mut Term {
        if !self.terms.contains_key(iri) {
            self.terms
                .insert(VocabularyIri::copied(iri), Term::default());
        }
        self.terms.get_mut(iri).expect("inserted above")
    }

    /// The earliest use of a term that no declaration covers.
    pub(crate) fn first_missing(&self) -> Option<(EntityKind, VocabularyIri, UseSite)> {
        self.terms
            .iter()
            .flat_map(|(iri, term)| {
                term.undeclared()
                    .map(move |used| (used.kind, iri, used.site))
            })
            .min_by_key(|(_, _, site)| site.key())
            .map(|(kind, iri, site)| (kind, iri.clone(), site))
    }

    fn record(&mut self, kind: EntityKind, iri: &str, site: UseSite) {
        if let Some(term) = self.terms.get(iri)
            && term.is_covered(kind)
        {
            return;
        }
        let builtin = builtin_kind(iri) == Some(kind);
        let term = self.term(iri);
        if builtin {
            // OWL 2 declares its own names (§5.8.1, Table 5). Remembering
            // that saves the catalog search at the next use.
            term.cover(kind);
        } else {
            term.note(kind, site);
        }
    }
}

/// The term uses of one axiom, recorded in traversal order.
struct Uses<'i> {
    index: &'i mut DeclarationIndex,
    position: AxiomPosition,
    order: u32,
}

impl Uses<'_> {
    fn visit(&mut self) -> Option<Exhausted> {
        self.index.visit().err()
    }

    fn note(&mut self, kind: EntityKind, iri: &str, annotation: Option<AnnotationOrdinal>) {
        let order = self.order;
        self.order += 1;
        let site = UseSite {
            position: self.position,
            order,
            annotation,
        };
        self.index.record(kind, iri, site);
    }

    /// Note an operand use after charging one visit.
    fn operand(&mut self, kind: EntityKind, iri: &str) -> Option<Exhausted> {
        let exhausted = self.visit();
        if exhausted.is_none() {
            self.note(kind, iri, None);
        }
        exhausted
    }

    async fn axiom<L, B>(
        &mut self,
        axiom: &Axiom<L, B>,
        literal_datatype: Option<&(dyn Fn(&L) -> &str + Sync)>,
    ) -> Result<(), Exhausted> {
        let annotation_property = EntityKind::AnnotationProperty;
        match axiom {
            Axiom::AnnotationAssertion { property, .. }
            | Axiom::AnnotationPropertyDomain { property, .. }
            | Axiom::AnnotationPropertyRange { property, .. } => {
                self.note(annotation_property, property.as_str(), None);
            }
            Axiom::SubAnnotationPropertyOf {
                sub_property,
                super_property,
                ..
            } => {
                self.note(annotation_property, sub_property.as_str(), None);
                self.note(annotation_property, super_property.as_str(), None);
            }
            _ => {}
        }
        if let Some(literal_datatype) = literal_datatype
            && let Some(exhausted) = self.logical_operands(axiom, literal_datatype).await
        {
            return Err(exhausted);
        }
        let mut ordinal = 0;
        match find_annotation(axiom.annotations().as_slice(), |annotation| {
            if let Some(exhausted) = self.visit() {
                return Some(exhausted);
            }
            let at = Some(AnnotationOrdinal(ordinal));
            ordinal += 1;
            self.note(annotation_property, annotation.property().as_str(), at);
            let literal_datatype = literal_datatype?;
            let AnnotationValue::Literal(literal) = annotation.value() else {
                return None;
            };
            let exhausted = self.visit();
            if exhausted.is_none() {
                self.note(EntityKind::Datatype, literal_datatype(literal), at);
            }
            exhausted
        })
        .await
        {
            Some(exhausted) => Err(exhausted),
            None => Ok(()),
        }
    }

    async fn logical_operands<L, B>(
        &mut self,
        axiom: &Axiom<L, B>,
        literal_datatype: &(dyn Fn(&L) -> &str + Sync),
    ) -> Option<Exhausted> {
        let head = match axiom {
            Axiom::DisjointUnion { class, .. } => self.operand(EntityKind::Class, class.as_str()),
            Axiom::DatatypeDefinition { datatype, .. } => {
                self.operand(EntityKind::Datatype, datatype.as_str())
            }
            _ => None,
        };
        if head.is_some() {
            return head;
        }
        if let Some(exhausted) =
            Cooperation::find_map(direct_object_properties(axiom), |property| {
                self.operand(EntityKind::ObjectProperty, object_iri(property))
            })
            .await
        {
            return Some(exhausted);
        }
        if let Some(exhausted) = check_direct_data_properties(axiom, true, |iri| {
            self.operand(EntityKind::DataProperty, iri)
        })
        .await
        {
            return Some(exhausted);
        }
        let mut operands = OperandUses {
            uses: self,
            literal_datatype,
        };
        OperandWalk::new(&mut operands).axiom(axiom).await
    }
}

/// Notes the terms used by the nested operands of one axiom.
struct OperandUses<'u, 'i, 'd, L> {
    uses: &'u mut Uses<'i>,
    literal_datatype: &'d (dyn Fn(&L) -> &str + Sync),
}

impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for OperandUses<'_, '_, '_, L> {
    type Found = Exhausted;

    fn class(&mut self, class: &'a ClassExpression<L, B>) -> Option<Exhausted> {
        let exhausted = self.uses.visit();
        if exhausted.is_none()
            && let ClassExpression::Named(iri) = class
        {
            self.uses.note(EntityKind::Class, iri.as_str(), None);
        }
        exhausted
    }

    fn class_property(&mut self, kind: EntityKind, iri: &'a str) -> Option<Exhausted> {
        self.uses.operand(kind, iri)
    }

    fn range(&mut self, range: &'a DataRange<L>) -> RangeVisit<Exhausted> {
        if let Some(exhausted) = self.uses.visit() {
            return RangeVisit::Reject(exhausted);
        }
        if let DataRange::Datatype(iri)
        | DataRange::NaryDatatype { datatype: iri, .. }
        | DataRange::DatatypeRestriction { datatype: iri, .. } = range
        {
            self.uses.note(EntityKind::Datatype, iri.as_str(), None);
        }
        RangeVisit::Descend
    }

    fn literal(&mut self, literal: &'a L) -> Option<Exhausted> {
        self.uses
            .operand(EntityKind::Datatype, (self.literal_datatype)(literal))
    }
}
