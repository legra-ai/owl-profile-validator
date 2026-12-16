use owl_structural_model::{
    Axiom, BlankNodeId, ClassExpression, EntityKind, ObjectPropertyExpression, OwlLiteral,
};

use crate::{data_range::check_axiom_operands, el::find_axiom_object_property};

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
pub fn check_rl_predefined_properties<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<RlPredefinedPropertyViolation<'_, L, B>> {
    let (kind, property) = find_property_usage(axiom, true, is_excluded)?;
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
pub fn check_top_data_property_usage<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<TopDataPropertyViolation<'_, L, B>> {
    let (_, property) = find_property_usage(axiom, false, |kind, iri| {
        kind == EntityKind::DataProperty && iri == TOP_DATA_PROPERTY
    })?;
    Some(TopDataPropertyViolation { axiom, property })
}

fn find_property_usage<L, B>(
    axiom: &Axiom<L, B>,
    check_super_data_operand: bool,
    matches: impl Fn(EntityKind, &str) -> bool,
) -> Option<(EntityKind, &str)> {
    let found = |kind, property| matches(kind, property).then_some((kind, property));
    if let Axiom::Declaration { entity, .. } = axiom {
        return found(entity.kind(), entity.iri().as_str());
    }
    if let Some(property) = find_axiom_object_property(axiom, |property| {
        matches(EntityKind::ObjectProperty, object_iri(property))
    }) {
        return found(EntityKind::ObjectProperty, object_iri(property));
    }
    use Axiom::*;
    let direct_data = match axiom {
        SubDataPropertyOf {
            sub_property,
            super_property,
            ..
        } => found(EntityKind::DataProperty, sub_property.as_str()).or_else(|| {
            if check_super_data_operand {
                found(EntityKind::DataProperty, super_property.as_str())
            } else {
                None
            }
        }),
        DataPropertyDomain { property, .. }
        | DataPropertyRange { property, .. }
        | FunctionalDataProperty { property, .. }
        | DataPropertyAssertion { property, .. }
        | NegativeDataPropertyAssertion { property, .. } => {
            found(EntityKind::DataProperty, property.as_str())
        }
        EquivalentDataProperties { properties, .. } | DisjointDataProperties { properties, .. } => {
            properties
                .iter()
                .find_map(|property| found(EntityKind::DataProperty, property.as_str()))
        }
        HasKey { properties, .. } => properties
            .data_properties()
            .iter()
            .find_map(|property| found(EntityKind::DataProperty, property.as_str())),
        _ => None,
    };
    direct_data.or_else(|| {
        check_axiom_operands(
            axiom,
            |_| None,
            |_| None,
            |class| {
                use ClassExpression::*;
                match class {
                    ObjectSomeValuesFrom { property, .. }
                    | ObjectAllValuesFrom { property, .. }
                    | ObjectHasValue { property, .. }
                    | ObjectHasSelf { property, .. }
                    | ObjectMinCardinality { property, .. }
                    | ObjectMaxCardinality { property, .. }
                    | ObjectExactCardinality { property, .. } => {
                        found(EntityKind::ObjectProperty, object_iri(property))
                    }
                    DataSomeValuesFrom { properties, .. }
                    | DataAllValuesFrom { properties, .. } => properties
                        .iter()
                        .find_map(|property| found(EntityKind::DataProperty, property.as_str())),
                    DataMinCardinality { property, .. }
                    | DataMaxCardinality { property, .. }
                    | DataExactCardinality { property, .. }
                    | DataHasValue { property, .. } => {
                        found(EntityKind::DataProperty, property.as_str())
                    }
                    Named(_)
                    | ObjectIntersectionOf(_)
                    | ObjectUnionOf(_)
                    | ObjectComplementOf(_)
                    | ObjectOneOf(_) => None,
                }
            },
        )
    })
}

fn object_iri(property: &ObjectPropertyExpression) -> &str {
    match property {
        ObjectPropertyExpression::Named(iri) | ObjectPropertyExpression::InverseOf(iri) => {
            iri.as_str()
        }
    }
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
