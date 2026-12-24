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
    let (kind, property) = PropertyRule::RlPredefined.find(axiom).await?;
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
    let (_, property) = PropertyRule::TopDataProperty.find(axiom).await?;
    Some(TopDataPropertyViolation { axiom, property })
}

/// A rule that forbids predefined properties in property positions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PropertyRule {
    /// OWL 2 Profiles §4.2.1: none of the four predefined properties.
    RlPredefined,
    /// Structural Specification §11.2: `owl:topDataProperty` only as the
    /// super-property of a `SubDataPropertyOf`.
    TopDataProperty,
}

impl PropertyRule {
    fn forbids(self, kind: EntityKind, iri: &str) -> bool {
        match self {
            Self::RlPredefined => is_excluded(kind, iri),
            Self::TopDataProperty => is_top_data_property(kind, iri),
        }
    }

    fn found(self, kind: EntityKind, iri: &str) -> Option<(EntityKind, &str)> {
        self.forbids(kind, iri).then_some((kind, iri))
    }

    /// The first forbidden property use in `axiom`.
    async fn find<L, B>(mut self, axiom: &Axiom<L, B>) -> Option<(EntityKind, &str)> {
        if let Axiom::Declaration { entity, .. } = axiom {
            return self.found(entity.kind(), entity.iri().as_str());
        }
        let forbids_every_position = self == Self::RlPredefined;
        if forbids_every_position
            && let Some(property) = find_axiom_object_property(axiom, |property| {
                self.forbids(EntityKind::ObjectProperty, object_iri(property))
            })
            .await
        {
            return self.found(EntityKind::ObjectProperty, object_iri(property));
        }
        if let Some(usage) = check_direct_data_properties(axiom, forbids_every_position, |iri| {
            self.found(EntityKind::DataProperty, iri)
        })
        .await
        {
            return Some(usage);
        }
        OperandWalk::new(&mut self).axiom(axiom).await
    }
}

/// Inspects the properties of every nested class restriction.
impl<'a, L: 'a, B: 'a> OperandVisitor<'a, L, B> for PropertyRule {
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
