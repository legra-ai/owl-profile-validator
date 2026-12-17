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
    let individual = Cooperation::find_map(direct_assertion_individuals(axiom), |individual| {
        matches!(individual, Individual::Anonymous(_)).then_some(individual)
    })
    .await?;
    Some(AssertionIndividualViolation {
        profile,
        axiom,
        individual,
    })
}

/// The direct individual operands of an assertion in source order.
///
/// A caller walks them with [`Cooperation::find_map`] so a wide axiom yields
/// to the executor.
pub(crate) fn direct_assertion_individuals<L, B>(
    axiom: &Axiom<L, B>,
) -> impl Iterator<Item = &Individual<B>> {
    use Axiom::*;
    let (many, single): (&[Individual<B>], [Option<&Individual<B>>; 2]) = match axiom {
        ClassAssertion { individual, .. } => (&[], [Some(individual), None]),
        ObjectPropertyAssertion { source, target, .. }
        | NegativeObjectPropertyAssertion { source, target, .. } => {
            (&[], [Some(source), Some(target)])
        }
        DataPropertyAssertion { source, .. } | NegativeDataPropertyAssertion { source, .. } => {
            (&[], [Some(source), None])
        }
        SameIndividual { individuals, .. } | DifferentIndividuals { individuals, .. } => {
            (individuals.as_slice(), [None, None])
        }
        _ => (&[], [None, None]),
    };
    many.iter().chain(single.into_iter().flatten())
}
