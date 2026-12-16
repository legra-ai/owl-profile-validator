use owl_structural_model::{
    Axiom, BlankNodeId, BuiltInEntity, ClassExpression, ObjectPropertyExpression, OwlLiteral,
    SubObjectPropertyExpression,
};

use crate::{
    data_range::check_axiom_operands,
    property_hierarchy::{PropertyHierarchy, PropertyHierarchyWorkLimit, WorkBudget},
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
pub struct NonSimplePropertyViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub property: &'a ObjectPropertyExpression,
    pub position: SimplePropertyPosition,
}

/// Check the OWL 2 DL simple-property restriction of Structural
/// Specification §11.1.
///
/// Supply the complete axiom closure, including imports. A property is
/// composite when it is `owl:topObjectProperty` or `owl:bottomObjectProperty`,
/// or when it, or its inverse, is transitive or the superproperty of a
/// property chain. It is non-simple when a composite property reaches it
/// through the dependency relation `→` built from subproperty, equivalence,
/// inverse and symmetry axioms, which is closed under inverses. Non-simple
/// properties are rejected in cardinality and self restrictions, including
/// nested ones, and in functional, inverse-functional, irreflexive,
/// asymmetric and disjoint object property axioms. The diagnostic borrows the
/// first offending axiom and property expression.
///
/// One work unit covers an axiom visit, a dependency edge, or a reachability
/// step. Exhaustion returns an error. Auxiliary state is indexed by the
/// property vocabulary, never by the axiom count.
pub fn check_simple_object_properties<L, B>(
    axioms: &[Axiom<L, B>],
    max_work: usize,
) -> Result<Option<NonSimplePropertyViolation<'_, L, B>>, PropertyHierarchyWorkLimit> {
    let mut budget = WorkBudget::new(max_work);
    let mut hierarchy = PropertyHierarchy::default();
    // bounded: a property and its inverse enter together and only once, so
    // at most one entry per property node before the reachability walk.
    let mut composite = Vec::new();
    for axiom in axioms {
        budget.step()?;
        hierarchy.record(axiom, &mut budget)?;
        let property = match axiom {
            Axiom::TransitiveObjectProperty { property, .. }
            | Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Chain(_),
                super_property: property,
                ..
            } => property,
            _ => continue,
        };
        let node = hierarchy.vocabulary.intern(property);
        if !composite.contains(&node) {
            composite.extend([node, node.inverse()]);
        }
    }

    for builtin in [
        BuiltInEntity::TopObjectProperty,
        BuiltInEntity::BottomObjectProperty,
    ] {
        if let Some(node) = hierarchy.vocabulary.lookup_iri(builtin.as_str()) {
            composite.extend([node, node.inverse()]);
        }
    }

    // bounded: one flag per property node; the walk's stack holds at most
    // one entry per distinct dependency edge.
    let mut non_simple = vec![false; hierarchy.vocabulary.node_count()];
    while let Some(node) = composite.pop() {
        budget.step()?;
        if std::mem::replace(&mut non_simple[node.index()], true) {
            continue;
        }
        composite.extend(hierarchy.successors(node).iter().copied());
    }

    let is_non_simple = |property: &ObjectPropertyExpression| {
        is_top_or_bottom(property)
            || hierarchy
                .vocabulary
                .lookup(property)
                .is_some_and(|node| non_simple[node.index()])
    };
    for axiom in axioms {
        budget.step()?;
        if let Some((property, position)) = restricted_operand(axiom, &is_non_simple) {
            return Ok(Some(NonSimplePropertyViolation {
                axiom,
                property,
                position,
            }));
        }
    }
    Ok(None)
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

fn restricted_operand<'a, L, B>(
    axiom: &'a Axiom<L, B>,
    is_non_simple: &impl Fn(&ObjectPropertyExpression) -> bool,
) -> Option<(&'a ObjectPropertyExpression, SimplePropertyPosition)> {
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
            return check_axiom_operands(
                axiom,
                |_| None,
                |_| None,
                |class| restricted_class_operand(class, is_non_simple),
            );
        }
    };
    properties
        .iter()
        .find(|property| is_non_simple(property))
        .map(|property| (property, position))
}

fn restricted_class_operand<'a, L, B>(
    class: &'a ClassExpression<L, B>,
    is_non_simple: &impl Fn(&ObjectPropertyExpression) -> bool,
) -> Option<(&'a ObjectPropertyExpression, SimplePropertyPosition)> {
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
    is_non_simple(property).then_some((property, position))
}
