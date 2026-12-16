use std::cell::Cell;

use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, BlankNodeId, ClassExpression, Individual, OwlLiteral,
};

use crate::data_range::check_axiom_operands;
use crate::individuals::check_direct_assertion_individuals;
use crate::literal::find_annotation;
use crate::ontology_document::{OntologyDocument, ScopedAnonymous};

/// The precise source position of a forbidden anonymous individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnonymousOperandPosition<'a, L = OwlLiteral, B = BlankNodeId> {
    Assertion(&'a Individual<B>),
    ClassExpression {
        expression: &'a ClassExpression<L, B>,
        operand: &'a Individual<B>,
    },
    AxiomAnnotation(&'a Annotation<L, B>),
}

/// An OWL 2 DL §11.2 anonymous individual in a prohibited source position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnonymousOperandViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub individual: ScopedAnonymous<'a, B>,
    pub position: AnonymousOperandPosition<'a, L, B>,
}

/// The scan exhausted its visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousOperandWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnonymousOperandWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "anonymous operand check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for AnonymousOperandWorkLimit {}

/// Check the OWL 2 Structural Specification §11.2 restrictions on anonymous
/// individuals in SameIndividual, DifferentIndividuals, negative property
/// assertions, ObjectOneOf and ObjectHasValue. The axiom-wide prohibition
/// includes nested annotations on the four listed axiom forms.
/// Supply one [`OntologyDocument`] per ontology of the closure; the reported
/// individual is scoped to its document (§5.6.2). The budget charges each input axiom,
/// visited class expression, inspected individual operand and inspected
/// annotation. The anonymous-individual graph has a separate check.
pub fn check_dl_anonymous_operands<'a, L, B>(
    documents: &[OntologyDocument<'a, L, B>],
    max_visits: usize,
) -> Result<Option<AnonymousOperandViolation<'a, L, B>>, AnonymousOperandWorkLimit> {
    let limit = AnonymousOperandWorkLimit { limit: max_visits };
    let remaining = Cell::new(max_visits);
    let visit = || {
        let next = remaining.get().checked_sub(1).ok_or(limit)?;
        remaining.set(next);
        Ok(())
    };

    for (document, axiom) in OntologyDocument::scoped(documents) {
        visit()?;
        let check = |operand: &'a Individual<B>, position| {
            if let Err(error) = visit() {
                return Some(Err(error));
            }
            match operand {
                Individual::Anonymous(individual) => Some(Ok(AnonymousOperandViolation {
                    axiom,
                    individual: ScopedAnonymous::new(document, individual),
                    position,
                })),
                Individual::Named(_) => None,
            }
        };
        if matches!(
            axiom,
            Axiom::SameIndividual { .. }
                | Axiom::DifferentIndividuals { .. }
                | Axiom::NegativeObjectPropertyAssertion { .. }
                | Axiom::NegativeDataPropertyAssertion { .. }
        ) {
            let result = check_direct_assertion_individuals(axiom, |operand| {
                check(operand, AnonymousOperandPosition::Assertion(operand))
            })
            .or_else(|| {
                find_annotation(axiom.annotations().as_slice(), |annotation| {
                    if let Err(error) = visit() {
                        return Some(Err(error));
                    }
                    let AnnotationValue::AnonymousIndividual(individual) = annotation.value()
                    else {
                        return None;
                    };
                    Some(Ok(AnonymousOperandViolation {
                        axiom,
                        individual: ScopedAnonymous::new(document, individual),
                        position: AnonymousOperandPosition::AxiomAnnotation(annotation),
                    }))
                })
            });
            if let Some(result) = result {
                return result.map(Some);
            }
        } else if let Some(result) = check_axiom_operands(
            axiom,
            |_| None,
            |_| None,
            |expression| {
                if let Err(error) = visit() {
                    return Some(Err(error));
                }
                let check_operand = |operand| {
                    check(
                        operand,
                        AnonymousOperandPosition::ClassExpression {
                            expression,
                            operand,
                        },
                    )
                };
                match expression {
                    ClassExpression::ObjectOneOf(individuals) => {
                        individuals.iter().find_map(check_operand)
                    }
                    ClassExpression::ObjectHasValue { individual, .. } => check_operand(individual),
                    _ => None,
                }
            },
        ) {
            return result.map(Some);
        }
    }
    Ok(None)
}
