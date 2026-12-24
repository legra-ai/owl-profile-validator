//! Local OWL 2 EL class grammar.

use owl_structural_model::{
    Axiom, BlankNodeId, ClassExpression, ClassExpressionKind, Individual, ObjectPropertyExpression,
    OwlLiteral,
};

use crate::cooperative::Cooperation;
use crate::cursor_stack::CursorStack;

/// A failed rule in the OWL 2 EL class-expression grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElClassCondition {
    DisallowedKind(ClassExpressionKind),
    NominalArity { actual: usize },
    InverseObjectProperty,
    AnonymousIndividual,
}

/// The exact source expression and enclosing structural axiom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElClassViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub expression: &'a ClassExpression<L, B>,
    pub condition: ElClassCondition,
}

/// Find the first local OWL 2 EL class-expression violation.
///
/// Checks the class grammar in sections 2.2.1 through 2.2.3 and 6.1 of OWL 2
/// Profiles (Second Edition). Data ranges, object properties and individuals
/// outside class expressions, axiom forms, and global conditions are separate
/// checks. Exactly one source occurrence is required in an object enumeration.
pub async fn check_el_class_expressions<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<ElClassViolation<'_, L, B>> {
    match axiom {
        Axiom::SubClassOf {
            sub_class,
            super_class,
            ..
        } => match check_expression(axiom, std::slice::from_ref(sub_class)).await {
            Some(violation) => Some(violation),
            None => check_expression(axiom, std::slice::from_ref(super_class)).await,
        },
        Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
            check_expression(axiom, classes).await
        }
        Axiom::ObjectPropertyDomain { domain, .. } | Axiom::DataPropertyDomain { domain, .. } => {
            check_expression(axiom, std::slice::from_ref(domain)).await
        }
        Axiom::ObjectPropertyRange { range, .. } => {
            check_expression(axiom, std::slice::from_ref(range)).await
        }
        Axiom::HasKey { class, .. } | Axiom::ClassAssertion { class, .. } => {
            check_expression(axiom, std::slice::from_ref(class)).await
        }
        _ => None,
    }
}

async fn check_expression<'a, L, B>(
    axiom: &'a Axiom<L, B>,
    roots: &'a [ClassExpression<L, B>],
) -> Option<ElClassViolation<'a, L, B>> {
    let mut cooperation = Cooperation::new();
    let mut stack = CursorStack::of(roots.iter());
    while let Some(cursor) = stack.last_mut() {
        let Some(expression) = cursor.next() else {
            stack.pop();
            continue;
        };
        cooperation.tick().await;
        let condition = match expression {
            ClassExpression::Named(_)
            | ClassExpression::DataSomeValuesFrom { .. }
            | ClassExpression::DataHasValue { .. } => continue,
            ClassExpression::ObjectIntersectionOf(operands) => {
                stack.push(operands.iter());
                continue;
            }
            ClassExpression::ObjectOneOf(individuals) => match individuals.as_slice() {
                [Individual::Named(_)] => continue,
                [Individual::Anonymous(_)] => ElClassCondition::AnonymousIndividual,
                _ => ElClassCondition::NominalArity {
                    actual: individuals.len(),
                },
            },
            ClassExpression::ObjectSomeValuesFrom { property, filler } => {
                if matches!(property, ObjectPropertyExpression::InverseOf(_)) {
                    ElClassCondition::InverseObjectProperty
                } else {
                    stack.push(std::slice::from_ref(filler.as_ref()).iter());
                    continue;
                }
            }
            ClassExpression::ObjectHasValue {
                property,
                individual,
            } => {
                if matches!(property, ObjectPropertyExpression::InverseOf(_)) {
                    ElClassCondition::InverseObjectProperty
                } else if matches!(individual, Individual::Anonymous(_)) {
                    ElClassCondition::AnonymousIndividual
                } else {
                    continue;
                }
            }
            ClassExpression::ObjectHasSelf { property } => {
                if matches!(property, ObjectPropertyExpression::InverseOf(_)) {
                    ElClassCondition::InverseObjectProperty
                } else {
                    continue;
                }
            }
            _ => ElClassCondition::DisallowedKind(expression.kind()),
        };
        return Some(ElClassViolation {
            axiom,
            expression,
            condition,
        });
    }
    None
}

/// An inverse property used as a direct operand in an EL axiom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElAxiomObjectPropertyViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub property: &'a ObjectPropertyExpression,
}

/// Check direct object property expressions under OWL 2 Profiles section 2.2.2.
///
/// Includes chain members and key properties. The class-expression checker
/// covers nested property expressions. Axiom forms, including
/// InverseObjectProperties, are checked independently.
pub async fn check_el_axiom_object_properties<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<ElAxiomObjectPropertyViolation<'_, L, B>> {
    let property = find_axiom_object_property(axiom, is_inverse).await?;
    Some(ElAxiomObjectPropertyViolation { axiom, property })
}

pub(crate) async fn find_axiom_object_property<L, B>(
    axiom: &Axiom<L, B>,
    predicate: impl Fn(&&ObjectPropertyExpression) -> bool,
) -> Option<&ObjectPropertyExpression> {
    Cooperation::find_map(direct_object_properties(axiom), |property| {
        predicate(&property).then_some(property)
    })
    .await
}

/// The direct object property operands of `axiom` in source order.
///
/// Includes chain members and key properties. A caller walks them with
/// [`Cooperation::find_map`] so a wide axiom yields to the executor.
pub(crate) fn direct_object_properties<L, B>(
    axiom: &Axiom<L, B>,
) -> impl Iterator<Item = &ObjectPropertyExpression> {
    use Axiom::*;
    use owl_structural_model::SubObjectPropertyExpression;

    let (operands, last): (
        &[ObjectPropertyExpression],
        Option<&ObjectPropertyExpression>,
    ) = match axiom {
        SubObjectPropertyOf {
            sub_property,
            super_property,
            ..
        } => {
            let sub = match sub_property {
                SubObjectPropertyExpression::Property(property) => std::slice::from_ref(property),
                SubObjectPropertyExpression::Chain(chain) => chain.as_slice(),
            };
            (sub, Some(super_property))
        }
        FunctionalObjectProperty { property, .. }
        | InverseFunctionalObjectProperty { property, .. }
        | ReflexiveObjectProperty { property, .. }
        | IrreflexiveObjectProperty { property, .. }
        | SymmetricObjectProperty { property, .. }
        | AsymmetricObjectProperty { property, .. }
        | TransitiveObjectProperty { property, .. }
        | ObjectPropertyDomain { property, .. }
        | ObjectPropertyRange { property, .. }
        | ObjectPropertyAssertion { property, .. }
        | NegativeObjectPropertyAssertion { property, .. } => {
            (std::slice::from_ref(property), None)
        }
        EquivalentObjectProperties { properties, .. }
        | DisjointObjectProperties { properties, .. } => (properties.as_slice(), None),
        InverseObjectProperties { properties, .. } => (properties.as_slice(), None),
        HasKey { properties, .. } => (properties.object_properties(), None),
        _ => (&[], None),
    };
    operands.iter().chain(last)
}

fn is_inverse(expression: &&ObjectPropertyExpression) -> bool {
    matches!(expression, ObjectPropertyExpression::InverseOf(_))
}
