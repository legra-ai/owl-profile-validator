//! The OWL 2 RL class-expression grammar and its axiom operand positions.

use owl_structural_model::{Axiom, BlankNodeId, ClassExpression, ClassExpressionKind, OwlLiteral};

use crate::cooperative::Cooperation;
use crate::cursor_stack::CursorStack;

/// The class grammar at the offending position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RlClassPosition {
    SubClass,
    SuperClass,
    Equivalent,
}

/// A failed rule in the OWL 2 RL class-expression grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RlClassCondition {
    DisallowedKind(ClassExpressionKind),
    OwlThing,
    MaximumCardinality,
}

/// The enclosing axiom and the exact expression that failed its position rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RlClassViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub expression: &'a ClassExpression<L, B>,
    pub position: RlClassPosition,
    pub condition: RlClassCondition,
}

/// Find the first local OWL 2 RL class-position violation.
///
/// Checks sections 4.2.3 and 4.2.5 of OWL 2 Profiles (Second Edition).
/// Axiom families, data ranges, entity restrictions, and global conditions
/// are separate checks.
pub async fn check_rl_class_positions<L, B>(
    axiom: &Axiom<L, B>,
) -> Option<RlClassViolation<'_, L, B>> {
    use RlClassPosition::{Equivalent, SubClass, SuperClass};

    let (classes, position) = match axiom {
        Axiom::SubClassOf {
            sub_class,
            super_class,
            ..
        } => {
            return match check(axiom, std::slice::from_ref(sub_class), SubClass).await {
                Some(violation) => Some(violation),
                None => check(axiom, std::slice::from_ref(super_class), SuperClass).await,
            };
        }
        Axiom::EquivalentClasses { classes, .. } => (classes.as_slice(), Equivalent),
        Axiom::DisjointClasses { classes, .. } => (classes.as_slice(), SubClass),
        Axiom::ObjectPropertyDomain { domain, .. } | Axiom::DataPropertyDomain { domain, .. } => {
            (std::slice::from_ref(domain), SuperClass)
        }
        Axiom::ObjectPropertyRange { range, .. } => (std::slice::from_ref(range), SuperClass),
        Axiom::ClassAssertion { class, .. } => (std::slice::from_ref(class), SuperClass),
        Axiom::HasKey { class, .. } => (std::slice::from_ref(class), SubClass),
        _ => return None,
    };
    check(axiom, classes, position).await
}

async fn check<'a, L, B>(
    axiom: &'a Axiom<L, B>,
    classes: &'a [ClassExpression<L, B>],
    position: RlClassPosition,
) -> Option<RlClassViolation<'a, L, B>> {
    use ClassExpression::{
        DataAllValuesFrom, DataHasValue, DataMaxCardinality, DataSomeValuesFrom, Named,
        ObjectAllValuesFrom, ObjectComplementOf, ObjectHasValue, ObjectIntersectionOf,
        ObjectMaxCardinality, ObjectOneOf, ObjectSomeValuesFrom, ObjectUnionOf,
    };
    use RlClassPosition::{SubClass, SuperClass};

    let mut cooperation = Cooperation::new();
    let mut stack = CursorStack::of((classes.iter(), position));
    while let Some((cursor, position)) = stack.last_mut() {
        let position = *position;
        let Some(expression) = cursor.next() else {
            stack.pop();
            continue;
        };
        cooperation.tick().await;
        let condition = match (position, expression) {
            (_, Named(_)) if expression.is_thing() => RlClassCondition::OwlThing,
            (_, Named(_) | ObjectHasValue { .. } | DataHasValue { .. })
            | (SubClass, ObjectOneOf(_) | DataSomeValuesFrom { .. })
            | (SuperClass, DataAllValuesFrom { .. }) => continue,
            (_, ObjectIntersectionOf(operands)) | (SubClass, ObjectUnionOf(operands)) => {
                stack.push((operands.iter(), position));
                continue;
            }
            (SubClass, ObjectSomeValuesFrom { filler, .. }) => {
                if !filler.is_thing() {
                    stack.push((std::slice::from_ref(filler.as_ref()).iter(), SubClass));
                }
                continue;
            }
            (SuperClass, ObjectComplementOf(operand)) => {
                stack.push((std::slice::from_ref(operand.as_ref()).iter(), SubClass));
                continue;
            }
            (SuperClass, ObjectAllValuesFrom { filler, .. }) => {
                stack.push((std::slice::from_ref(filler.as_ref()).iter(), SuperClass));
                continue;
            }
            (
                SuperClass,
                ObjectMaxCardinality {
                    filler,
                    cardinality,
                    ..
                },
            ) if matches!(cardinality.as_str(), "0" | "1") => {
                if !filler.is_thing() {
                    stack.push((std::slice::from_ref(filler.as_ref()).iter(), SubClass));
                }
                continue;
            }
            (SuperClass, DataMaxCardinality { cardinality, .. })
                if matches!(cardinality.as_str(), "0" | "1") =>
            {
                continue;
            }
            (SuperClass, ObjectMaxCardinality { .. } | DataMaxCardinality { .. }) => {
                RlClassCondition::MaximumCardinality
            }
            _ => RlClassCondition::DisallowedKind(expression.kind()),
        };
        return Some(RlClassViolation {
            axiom,
            expression,
            position,
            condition,
        });
    }
    None
}
