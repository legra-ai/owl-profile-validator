//! The OWL 2 QL class-expression grammar and its axiom operand positions.

use owl_structural_model::{Axiom, BlankNodeId, ClassExpression, ClassExpressionKind, OwlLiteral};

const OWL_THING: &str = "http://www.w3.org/2002/07/owl#Thing";

/// The class grammar required at the offending position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QlClassPosition {
    SubClass,
    SuperClass,
    Assertion,
}

/// A condition of the local OWL 2 QL class-expression grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QlClassCondition {
    DisallowedKind(ClassExpressionKind),
    ExpectedOwlThingFiller,
    ExpectedNamedFiller,
}

/// The enclosing axiom and the source expression that failed its local rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QlClassViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub expression: &'a ClassExpression<L, B>,
    pub position: QlClassPosition,
    pub condition: QlClassCondition,
}

/// Find the first OWL 2 QL class-position violation in source operand order.
///
/// Checks sections 3.2.3 and 3.2.5 of OWL 2 Profiles (Second Edition). This
/// screen checks class syntax only. Use the axiom-form screen separately.
/// Datatypes, data range operands, individual forms and global restrictions
/// are outside this check.
pub fn check_ql_class_positions<L, B>(axiom: &Axiom<L, B>) -> Option<QlClassViolation<'_, L, B>> {
    match axiom {
        Axiom::SubClassOf {
            sub_class,
            super_class,
            ..
        } => check_subclass(axiom, sub_class).or_else(|| check_superclass(axiom, super_class)),
        Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
            classes
                .iter()
                .find_map(|class| check_subclass(axiom, class))
        }
        Axiom::ObjectPropertyDomain { domain, .. } | Axiom::DataPropertyDomain { domain, .. } => {
            check_superclass(axiom, domain)
        }
        Axiom::ObjectPropertyRange { range, .. } => check_superclass(axiom, range),
        Axiom::ClassAssertion { class, .. } if !matches!(class, ClassExpression::Named(_)) => {
            Some(QlClassViolation {
                axiom,
                expression: class,
                position: QlClassPosition::Assertion,
                condition: QlClassCondition::DisallowedKind(class.kind()),
            })
        }
        _ => None,
    }
}

fn check_subclass<'a, L, B>(
    axiom: &'a Axiom<L, B>,
    class: &'a ClassExpression<L, B>,
) -> Option<QlClassViolation<'a, L, B>> {
    let (expression, condition) = match class {
        ClassExpression::Named(_) | ClassExpression::DataSomeValuesFrom { .. } => return None,
        ClassExpression::ObjectSomeValuesFrom { filler, .. } => {
            if matches!(filler.as_ref(), ClassExpression::Named(iri) if iri.as_str() == OWL_THING) {
                return None;
            }
            (filler.as_ref(), QlClassCondition::ExpectedOwlThingFiller)
        }
        _ => (class, QlClassCondition::DisallowedKind(class.kind())),
    };
    Some(QlClassViolation {
        axiom,
        expression,
        position: QlClassPosition::SubClass,
        condition,
    })
}

fn check_superclass<'a, L, B>(
    axiom: &'a Axiom<L, B>,
    class: &'a ClassExpression<L, B>,
) -> Option<QlClassViolation<'a, L, B>> {
    // Each open intersection needs one cursor regardless of its width.
    let mut stack = vec![std::slice::from_ref(class).iter()];
    while let Some(cursor) = stack.last_mut() {
        let Some(class) = cursor.next() else {
            stack.pop();
            continue;
        };
        let (expression, condition) = match class {
            ClassExpression::Named(_) | ClassExpression::DataSomeValuesFrom { .. } => continue,
            ClassExpression::ObjectIntersectionOf(operands) => {
                stack.push(operands.iter());
                continue;
            }
            ClassExpression::ObjectComplementOf(operand) => {
                if let Some(violation) = check_subclass(axiom, operand) {
                    return Some(violation);
                }
                continue;
            }
            ClassExpression::ObjectSomeValuesFrom { filler, .. } => {
                if matches!(filler.as_ref(), ClassExpression::Named(_)) {
                    continue;
                }
                (filler.as_ref(), QlClassCondition::ExpectedNamedFiller)
            }
            _ => (class, QlClassCondition::DisallowedKind(class.kind())),
        };
        return Some(QlClassViolation {
            axiom,
            expression,
            position: QlClassPosition::SuperClass,
            condition,
        });
    }
    None
}
