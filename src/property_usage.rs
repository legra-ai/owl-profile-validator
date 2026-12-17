use owl_structural_model::{Axiom, BlankNodeId, EntityKind, ObjectPropertyExpression, OwlLiteral};

use crate::{
    cooperative::Cooperation,
    el::find_axiom_object_property,
    operand_walk::{OperandVisitor, OperandWalk},
};

const TOP_DATA_PROPERTY: &str = "http://www.w3.org/2002/07/owl#topDataProperty";

/// A predefined property used in a property position forbidden in OWL 2 RL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RlPredefinedPropertyViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub kind: EntityKind,
    pub property: &'a str,
}

/// Check the four predefined properties excluded by OWL 2 Profiles section
/// 4.2.1 in their object/data property positions, including declarations,
/// keys, chains, inverse expressions and nested class restrictions.
/// Other uses of the same IRI, such as annotation values, are separate.
pub async fn check_rl_predefined_properties<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<RlPredefinedPropertyViolation<'_, L, B>> {
    let (kind, property) = find_property_usage(axiom, true, is_excluded).await?;
    Some(RlPredefinedPropertyViolation {
        axiom,
        kind,
        property,
    })
}

/// A use of owl:topDataProperty in a disallowed data property position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopDataPropertyViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub property: &'a str,
}

/// Check the OWL 2 DL top data property restriction from Structural
/// Specification §11.2, which also applies to OWL 2 profiles.
///
/// The superproperty operand of a SubDataPropertyOf axiom is permitted by
/// this restriction. OWL RL additionally excludes that position; check its
/// predefined-property restrictions separately. The caller applies this
/// check to each axiom in the axiom closure.
pub async fn check_top_data_property_usage<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<TopDataPropertyViolation<'_, L, B>> {
    let (_, property) = find_property_usage(axiom, false, is_top_data_property).await?;
    Some(TopDataPropertyViolation { axiom, property })
}

/// A property position test. A plain `fn` pointer rather than a closure: a
/// closure-typed visitor held across the walk's await points makes the
/// future fail the `Send` check with "implementation is not general enough".
type PropertyTest = fn(EntityKind, &str) -> bool;

async fn find_property_usage<L, B>(
    axiom: &Axiom<L, B>,
    check_super_data_operand: bool,
    matches: PropertyTest,
) -> Option<(EntityKind, &str)> {
    if let Axiom::Declaration { entity, .. } = axiom {
        return ClassProperties(matches).found(entity.kind(), entity.iri().as_str());
    }
    if let Some(property) = find_axiom_object_property(axiom, |property| {
        matches(EntityKind::ObjectProperty, object_iri(property))
    })
    .await
    {
        return ClassProperties(matches).found(EntityKind::ObjectProperty, object_iri(property));
    }
    if let Some(usage) = check_direct_data_properties(axiom, check_super_data_operand, |iri| {
        ClassProperties(matches).found(EntityKind::DataProperty, iri)
    })
    .await
    {
        return Some(usage);
    }
    OperandWalk::new(&mut ClassProperties(matches))
        .axiom(axiom)
        .await
}

/// Inspects the properties of every nested class restriction.
struct ClassProperties(PropertyTest);

impl ClassProperties {
    fn found<'a>(&self, kind: EntityKind, iri: &'a str) -> Option<(EntityKind, &'a str)> {
        (self.0)(kind, iri).then_some((kind, iri))
    }
}

impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for ClassProperties {
    type Found = (EntityKind, &'a str);

    fn class_property(&mut self, kind: EntityKind, iri: &'a str) -> Option<Self::Found> {
        self.found(kind, iri)
    }
}

/// Visit the direct data property operands of `axiom` in source order,
/// yielding cooperatively.
pub(crate) async fn check_direct_data_properties<'a, L, B, V>(
    axiom: &'a Axiom<L, B>,
    check_super_data_operand: bool,
    mut check: impl FnMut(&'a str) -> Option<V>,
) -> Option<V> {
    use Axiom::*;
    let properties = match axiom {
        SubDataPropertyOf {
            sub_property,
            super_property,
            ..
        } => {
            return check(sub_property.as_str()).or_else(|| {
                if check_super_data_operand {
                    check(super_property.as_str())
                } else {
                    None
                }
            });
        }
        DataPropertyDomain { property, .. }
        | DataPropertyRange { property, .. }
        | FunctionalDataProperty { property, .. }
        | DataPropertyAssertion { property, .. }
        | NegativeDataPropertyAssertion { property, .. } => return check(property.as_str()),
        EquivalentDataProperties { properties, .. } | DisjointDataProperties { properties, .. } => {
            properties.as_slice()
        }
        HasKey { properties, .. } => properties.data_properties(),
        _ => return None,
    };
    Cooperation::find_map(properties, |property| check(property.as_str())).await
}

pub(crate) fn object_iri(property: &ObjectPropertyExpression) -> &str {
    match property {
        ObjectPropertyExpression::Named(iri) | ObjectPropertyExpression::InverseOf(iri) => {
            iri.as_str()
        }
    }
}

fn is_top_data_property(kind: EntityKind, iri: &str) -> bool {
    kind == EntityKind::DataProperty && iri == TOP_DATA_PROPERTY
}

fn is_excluded(kind: EntityKind, iri: &str) -> bool {
    matches!(
        (kind, iri),
        (
            EntityKind::ObjectProperty,
            "http://www.w3.org/2002/07/owl#topObjectProperty"
                | "http://www.w3.org/2002/07/owl#bottomObjectProperty"
        ) | (
            EntityKind::DataProperty,
            TOP_DATA_PROPERTY | "http://www.w3.org/2002/07/owl#bottomDataProperty"
        )
    )
}
