use owl_structural_model::{Axiom, BlankNodeId, Individual, OwlLiteral};

use crate::Profile;

/// An anonymous individual in a direct assertion operand requiring a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssertionIndividualViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub profile: Profile,
    pub axiom: &'a Axiom<L, B>,
    pub individual: &'a Individual<B>,
}

/// Check the direct individual operands of assertion axioms.
///
/// OWL 2 Profiles (Second Edition) sections 2.2.1 and 3.2.1 restrict the
/// Individual production to named individuals in EL and QL. Expect a separate
/// axiom-form check, for instance for negative assertions in QL. Individuals
/// inside class expressions and annotation operands are outside this check.
pub fn check_assertion_individuals<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AssertionIndividualViolation<'_, L, B>> {
    if profile == Profile::Rl {
        return None;
    }
    use Axiom::*;
    let operands: &[&Individual<B>] = match axiom {
        ClassAssertion { individual, .. } => &[individual],
        ObjectPropertyAssertion { source, target, .. }
        | NegativeObjectPropertyAssertion { source, target, .. } => &[source, target],
        DataPropertyAssertion { source, .. } | NegativeDataPropertyAssertion { source, .. } => {
            &[source]
        }
        SameIndividual { individuals, .. } | DifferentIndividuals { individuals, .. } => {
            return violation(profile, axiom, individuals.iter());
        }
        _ => return None,
    };
    violation(profile, axiom, operands.iter().copied())
}

fn violation<'a, L, B>(
    profile: Profile,
    axiom: &'a Axiom<L, B>,
    mut operands: impl Iterator<Item = &'a Individual<B>>,
) -> Option<AssertionIndividualViolation<'a, L, B>> {
    let individual = operands.find(|individual| matches!(individual, Individual::Anonymous(_)))?;
    Some(AssertionIndividualViolation {
        profile,
        axiom,
        individual,
    })
}
