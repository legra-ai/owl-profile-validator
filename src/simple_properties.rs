use std::{collections::HashMap, convert::Infallible};

use owl_structural_model::{
    Axiom, BuiltInEntity, ClassExpression, ObjectPropertyExpression, SubObjectPropertyExpression,
};

use crate::{
    first_occurrence::{Occurrence, OccurrenceCounter},
    operand_walk::{OperandVisitor, OperandWalk},
    property_hierarchy::{PropertyHierarchy, PropertyHierarchyWorkLimit, PropertyNode, WorkBudget},
    scan::{AxiomPosition, ClosureCheck},
};

/// A position where OWL 2 DL §11.1 admits only simple object properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SimplePropertyPosition {
    ObjectMinCardinality,
    ObjectMaxCardinality,
    ObjectExactCardinality,
    ObjectHasSelf,
    FunctionalObjectProperty,
    InverseFunctionalObjectProperty,
    IrreflexiveObjectProperty,
    AsymmetricObjectProperty,
    DisjointObjectProperties,
}

/// A non-simple object property expression in a restricted position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonSimplePropertyViolation {
    pub position: AxiomPosition,
    pub property: ObjectPropertyExpression,
    pub restriction: SimplePropertyPosition,
}

/// Checks the OWL 2 DL simple-property restriction of Structural
/// Specification §11.1.
///
/// Scan the complete axiom closure, including imports. A property is
/// composite when it is `owl:topObjectProperty` or `owl:bottomObjectProperty`,
/// or when it, or its inverse, is transitive or the superproperty of a
/// property chain. It is non-simple when a composite property reaches it
/// through the dependency relation `→` built from subproperty, equivalence,
/// inverse and symmetry axioms, which is closed under inverses. Non-simple
/// properties are rejected in cardinality and self restrictions, including
/// nested ones, and in functional, inverse-functional, irreflexive,
/// asymmetric and disjoint object property axioms. Simplicity depends on the
/// whole closure, so the check notes the first restricted occurrence of each
/// property expression and reports the earliest non-simple one when the
/// stream ends.
///
/// One work unit covers an axiom visit, a dependency edge, a reachability
/// step, or a final inspection of a restricted property. Exhaustion returns
/// an error. Auxiliary state is indexed by the property vocabulary, never by
/// the axiom count.
pub struct SimpleObjectProperties {
    budget: WorkBudget,
    hierarchy: PropertyHierarchy,
    // bounded: a property and its inverse enter together and only once, so
    // at most one entry per property node.
    composite: Vec<PropertyNode>,
    // bounded: one first restricted occurrence per property node.
    restricted:
        HashMap<PropertyNode, (Occurrence, ObjectPropertyExpression, SimplePropertyPosition)>,
}

impl SimpleObjectProperties {
    /// Allow at most `max_work` work units.
    #[must_use]
    pub fn new(max_work: usize) -> Self {
        Self {
            budget: WorkBudget::new(max_work),
            hierarchy: PropertyHierarchy::default(),
            composite: Vec::new(),
            restricted: HashMap::new(),
        }
    }

    fn mark_composite(&mut self, node: PropertyNode) {
        if !self.composite.contains(&node) {
            self.composite.extend([node, node.inverse()]);
        }
    }

    fn restrict(
        &mut self,
        occurrence: Occurrence,
        property: &ObjectPropertyExpression,
        position: SimplePropertyPosition,
    ) {
        let node = self.hierarchy.vocabulary.intern(property);
        self.restricted
            .entry(node)
            .or_insert_with(|| (occurrence, property.clone(), position));
    }

    /// The property nodes reachable from a composite property.
    fn non_simple(&mut self) -> Result<Vec<bool>, PropertyHierarchyWorkLimit> {
        for builtin in [
            BuiltInEntity::TopObjectProperty,
            BuiltInEntity::BottomObjectProperty,
        ] {
            if let Some(node) = self.hierarchy.vocabulary.lookup_iri(builtin.as_str()) {
                self.composite.extend([node, node.inverse()]);
            }
        }
        // bounded: one flag per property node; the walk's stack holds at most
        // one entry per distinct dependency edge.
        let mut non_simple = vec![false; self.hierarchy.vocabulary.node_count()];
        while let Some(node) = self.composite.pop() {
            self.budget.step()?;
            if std::mem::replace(&mut non_simple[node.index()], true) {
                continue;
            }
            self.composite
                .extend(self.hierarchy.successors(node).iter().copied());
        }
        Ok(non_simple)
    }
}

impl<L: Send + Sync + 'static, B: Send + Sync + 'static> ClosureCheck<Axiom<L, B>>
    for SimpleObjectProperties
{
    type Violation = NonSimplePropertyViolation;
    type Error = PropertyHierarchyWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        self.budget.step()?;
        self.hierarchy.record(axiom, &mut self.budget)?;
        if let Axiom::TransitiveObjectProperty { property, .. }
        | Axiom::SubObjectPropertyOf {
            sub_property: SubObjectPropertyExpression::Chain(_),
            super_property: property,
            ..
        } = axiom
        {
            let node = self.hierarchy.vocabulary.intern(property);
            self.mark_composite(node);
        }
        RestrictedOperands {
            check: self,
            counter: OccurrenceCounter::new(position),
        }
        .axiom(axiom)
        .await;
        Ok(())
    }

    async fn finish(mut self) -> Result<Option<Self::Violation>, Self::Error> {
        let non_simple = self.non_simple()?;
        let mut earliest: Option<&(Occurrence, ObjectPropertyExpression, SimplePropertyPosition)> =
            None;
        for (node, occurrence) in &self.restricted {
            self.budget.step()?;
            let offending = is_top_or_bottom(&occurrence.1)
                || non_simple.get(node.index()).copied() == Some(true);
            if offending && earliest.is_none_or(|known| occurrence.0 < known.0) {
                earliest = Some(occurrence);
            }
        }
        Ok(earliest.map(
            |(occurrence, property, position)| NonSimplePropertyViolation {
                position: occurrence.position,
                property: property.clone(),
                restriction: *position,
            },
        ))
    }
}

/// `owl:topObjectProperty` and `owl:bottomObjectProperty` are composite in
/// either polarity (§11.1).
fn is_top_or_bottom(property: &ObjectPropertyExpression) -> bool {
    let (ObjectPropertyExpression::Named(iri) | ObjectPropertyExpression::InverseOf(iri)) =
        property;
    [
        BuiltInEntity::TopObjectProperty,
        BuiltInEntity::BottomObjectProperty,
    ]
    .iter()
    .any(|builtin| builtin.as_str() == iri.as_str())
}

/// Notes every property expression of one axiom in a position restricted to
/// simple properties.
struct RestrictedOperands<'c> {
    check: &'c mut SimpleObjectProperties,
    counter: OccurrenceCounter,
}

impl RestrictedOperands<'_> {
    fn note(&mut self, property: &ObjectPropertyExpression, position: SimplePropertyPosition) {
        self.check.restrict(self.counter.next(), property, position);
    }

    async fn axiom<L, B>(&mut self, axiom: &Axiom<L, B>) {
        use SimplePropertyPosition as Position;
        let (properties, position) = match axiom {
            Axiom::FunctionalObjectProperty { property, .. } => (
                std::slice::from_ref(property),
                Position::FunctionalObjectProperty,
            ),
            Axiom::InverseFunctionalObjectProperty { property, .. } => (
                std::slice::from_ref(property),
                Position::InverseFunctionalObjectProperty,
            ),
            Axiom::IrreflexiveObjectProperty { property, .. } => (
                std::slice::from_ref(property),
                Position::IrreflexiveObjectProperty,
            ),
            Axiom::AsymmetricObjectProperty { property, .. } => (
                std::slice::from_ref(property),
                Position::AsymmetricObjectProperty,
            ),
            Axiom::DisjointObjectProperties { properties, .. } => {
                (properties.as_slice(), Position::DisjointObjectProperties)
            }
            _ => {
                OperandWalk::new(self).axiom(axiom).await;
                return;
            }
        };
        for property in properties {
            self.note(property, position);
        }
    }
}

impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for RestrictedOperands<'_> {
    type Found = Infallible;

    fn class(&mut self, class: &'a ClassExpression<L, B>) -> Option<Self::Found> {
        use SimplePropertyPosition as Position;
        let (property, position) = match class {
            ClassExpression::ObjectMinCardinality { property, .. } => {
                (property, Position::ObjectMinCardinality)
            }
            ClassExpression::ObjectMaxCardinality { property, .. } => {
                (property, Position::ObjectMaxCardinality)
            }
            ClassExpression::ObjectExactCardinality { property, .. } => {
                (property, Position::ObjectExactCardinality)
            }
            ClassExpression::ObjectHasSelf { property } => (property, Position::ObjectHasSelf),
            _ => return None,
        };
        self.note(property, position);
        None
    }
}
