use owl_structural_model::{Axiom, BlankNodeId, Individual, OwlLiteral};

use crate::{Profile, cooperative::Cooperation};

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
pub async fn check_assertion_individuals<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AssertionIndividualViolation<'_, L, B>> {
    if profile == Profile::Rl {
        return None;
    }
    let individual = check_direct_assertion_individuals(axiom, |individual| {
        matches!(individual, Individual::Anonymous(_)).then_some(individual)
    })
    .await?;
    Some(AssertionIndividualViolation {
        profile,
        axiom,
        individual,
    })
}

/// Visit the direct individual operands of an assertion in source order,
/// yielding cooperatively.
pub(crate) async fn check_direct_assertion_individuals<'a, L, B, V>(
    axiom: &'a Axiom<L, B>,
    check: impl FnMut(&'a Individual<B>) -> Option<V>,
) -> Option<V> {
    use Axiom::*;
    let operands: &[&Individual<B>] = match axiom {
        ClassAssertion { individual, .. } => &[individual],
        ObjectPropertyAssertion { source, target, .. }
        | NegativeObjectPropertyAssertion { source, target, .. } => &[source, target],
        DataPropertyAssertion { source, .. } | NegativeDataPropertyAssertion { source, .. } => {
            &[source]
        }
        SameIndividual { individuals, .. } | DifferentIndividuals { individuals, .. } => {
            return Cooperation::find_map(individuals.iter(), check).await;
        }
        _ => return None,
    };
    Cooperation::find_map(operands.iter().copied(), check).await
}
