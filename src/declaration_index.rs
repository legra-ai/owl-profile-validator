//! Declaration coverage state of OWL 2 Structural Specification §5.8.1,
//! indexed by the entity vocabulary of the closure.

use std::collections::HashMap;

use owl_structural_model::{AnnotationValue, Axiom, ClassExpression, DataRange, EntityKind};

use crate::{
    cooperative::Cooperation,
    declaration_disjointness::builtin_kind,
    el::direct_object_properties,
    literal::find_annotation,
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
    property_usage::{check_direct_data_properties, object_iri},
    scan::AxiomPosition,
    shared_cell::{SharedCell, SharedRefCell},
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

/// The first occurrence of an undeclared term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UseSite {
    pub(crate) position: AxiomPosition,
    order: u32,
    pub(crate) annotation: Option<AnnotationOrdinal>,
}

impl UseSite {
    fn key(&self) -> (AxiomPosition, u32) {
        (self.position, self.order)
    }
}

const KINDS: usize = 6;

fn kind_slot(kind: EntityKind) -> usize {
    match kind {
        EntityKind::Class => 0,
        EntityKind::ObjectProperty => 1,
        EntityKind::DataProperty => 2,
        EntityKind::AnnotationProperty => 3,
        EntityKind::NamedIndividual => 4,
        EntityKind::Datatype => 5,
    }
}

#[derive(Default)]
struct TermState {
    declared: [bool; KINDS],
    first_use: [Option<UseSite>; KINDS],
}

/// Caller-supplied visit allowance of a declaration coverage scan.
struct Visits {
    remaining: SharedCell<usize>,
}

impl Visits {
    fn visit(&self) -> Result<(), ()> {
        let next = self.remaining.get().checked_sub(1).ok_or(())?;
        self.remaining.set(next);
        Ok(())
    }
}

/// Declared terms and the first use of every term not yet declared.
pub(crate) struct DeclarationIndex {
    visits: Visits,
    limit: usize,
    // bounded: one entry per declared or used IRI of the closure vocabulary.
    terms: HashMap<VocabularyIri, TermState>,
}

/// The scan exhausted its visit allowance.
pub(crate) struct Exhausted;

impl DeclarationIndex {
    pub(crate) fn new(max_visits: usize) -> Self {
        Self {
            visits: Visits {
                remaining: SharedCell::new(max_visits),
            },
            limit: max_visits,
            terms: HashMap::new(),
        }
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    /// Index one axiom. Without a literal accessor only annotation
    /// properties are checked.
    pub(crate) async fn observe<L, B>(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
        literal_datatype: Option<&(dyn Fn(&L) -> &str + Sync)>,
    ) -> Result<(), Exhausted> {
        self.visits.visit().map_err(|()| Exhausted)?;
        if let Axiom::Declaration { entity, .. } = axiom {
            let state = self
                .terms
                .entry(VocabularyIri::copied(entity.iri().as_str()))
                .or_default();
            let slot = kind_slot(entity.kind());
            state.declared[slot] = true;
            state.first_use[slot] = None;
        }
        let uses = Uses {
            index: SharedRefCell::new(self),
            position,
            order: SharedCell::new(0),
        };
        uses.axiom(axiom, literal_datatype).await
    }

    /// The earliest use of a term that no declaration covers.
    pub(crate) fn first_missing(&self) -> Option<(EntityKind, VocabularyIri, UseSite)> {
        const ORDER: [EntityKind; KINDS] = [
            EntityKind::Class,
            EntityKind::ObjectProperty,
            EntityKind::DataProperty,
            EntityKind::AnnotationProperty,
            EntityKind::NamedIndividual,
            EntityKind::Datatype,
        ];
        self.terms
            .iter()
            .flat_map(|(iri, state)| {
                ORDER.into_iter().filter_map(move |kind| {
                    let slot = kind_slot(kind);
                    let site = state.first_use[slot].filter(|_| !state.declared[slot])?;
                    Some((kind, iri, site))
                })
            })
            .min_by_key(|(_, _, site)| site.key())
            .map(|(kind, iri, site)| (kind, iri.clone(), site))
    }

    fn record(&mut self, kind: EntityKind, iri: &str, site: UseSite) {
        if builtin_kind(iri) == Some(kind) {
            return;
        }
        let slot = kind_slot(kind);
        if let Some(state) = self.terms.get_mut(iri) {
            if !state.declared[slot] && state.first_use[slot].is_none() {
                state.first_use[slot] = Some(site);
            }
            return;
        }
        let mut state = TermState::default();
        state.first_use[slot] = Some(site);
        self.terms.insert(VocabularyIri::copied(iri), state);
    }
}

/// The term uses of one axiom, recorded in traversal order.
struct Uses<'i> {
    index: SharedRefCell<&'i mut DeclarationIndex>,
    position: AxiomPosition,
    order: SharedCell<u32>,
}

impl Uses<'_> {
    fn visit(&self) -> Option<Exhausted> {
        self.index.borrow().visits.visit().err().map(|()| Exhausted)
    }

    fn note(&self, kind: EntityKind, iri: &str, annotation: Option<AnnotationOrdinal>) {
        let order = self.order.get();
        self.order.set(order + 1);
        let site = UseSite {
            position: self.position,
            order,
            annotation,
        };
        self.index.borrow_mut().record(kind, iri, site);
    }

    /// Note an operand use after charging one visit.
    fn operand(&self, kind: EntityKind, iri: &str) -> Option<Exhausted> {
        self.visit().or_else(|| {
            self.note(kind, iri, None);
            None
        })
    }

    async fn axiom<L, B>(
        &self,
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
        let ordinal = SharedCell::new(0);
        match find_annotation(axiom.annotations().as_slice(), |annotation| {
            if let Some(exhausted) = self.visit() {
                return Some(exhausted);
            }
            let at = Some(AnnotationOrdinal(ordinal.get()));
            ordinal.set(ordinal.get() + 1);
            self.note(annotation_property, annotation.property().as_str(), at);
            let literal_datatype = literal_datatype?;
            let AnnotationValue::Literal(literal) = annotation.value() else {
                return None;
            };
            self.visit().or_else(|| {
                self.note(EntityKind::Datatype, literal_datatype(literal), at);
                None
            })
        })
        .await
        {
            Some(exhausted) => Err(exhausted),
            None => Ok(()),
        }
    }

    async fn logical_operands<L, B>(
        &self,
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
    uses: &'u Uses<'i>,
    literal_datatype: &'d (dyn Fn(&L) -> &str + Sync),
}

impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for OperandUses<'_, '_, '_, L> {
    type Found = Exhausted;

    fn class(&mut self, class: &'a ClassExpression<L, B>) -> Option<Exhausted> {
        self.uses.visit().or_else(|| {
            if let ClassExpression::Named(iri) = class {
                self.uses.note(EntityKind::Class, iri.as_str(), None);
            }
            None
        })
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
