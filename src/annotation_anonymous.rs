//! The EL and QL exclusion of anonymous individuals from annotations.

use owl_structural_model::{
    Annotation, AnnotationSubject, AnnotationValue, Axiom, BlankNodeId, OwlLiteral,
};

use crate::Profile;
use crate::literal::find_annotation;

/// The annotation operand holding the anonymous individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationAnonymousPosition<'a, L = OwlLiteral, B = BlankNodeId> {
    AssertionSubject,
    AssertionValue,
    Annotation(&'a Annotation<L, B>),
}

/// An anonymous individual in an annotation of an EL or QL axiom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationAnonymousViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub profile: Profile,
    pub axiom: &'a Axiom<L, B>,
    pub individual: &'a B,
    pub position: AnnotationAnonymousPosition<'a, L, B>,
}

/// An anonymous individual in an ontology annotation, with its exact annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OntologyAnnotationAnonymousViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub profile: Profile,
    pub annotation: &'a Annotation<L, B>,
    pub individual: &'a B,
}

impl Profile {
    /// OWL 2 Profiles §2.2.1 and §3.2.1: "does not support anonymous
    /// individuals". The complete grammars of §6.1 and §6.2 keep
    /// `AnnotationSubject` and `AnnotationValue` from Structural
    /// Specification §13.1 but have no `AnonymousIndividual := nodeID`
    /// production, so the exclusion reaches annotations. RL (§6.3) has the
    /// production and admits them.
    const fn excludes_anonymous_individuals(self) -> bool {
        matches!(self, Self::El | Self::Ql)
    }
}

/// Check annotation assertion subjects and values and all nested axiom
/// annotations of one axiom against the EL and QL exclusion of anonymous
/// individuals (OWL 2 Profiles §2.2.1, §3.2.1). The Individual production
/// in logical operands is covered by `check_assertion_individuals` and the
/// class-expression checks. RL never reports.
pub async fn check_annotation_anonymous_individuals<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AnnotationAnonymousViolation<'_, L, B>> {
    if !profile.excludes_anonymous_individuals() {
        return None;
    }
    let violation = |individual, position| AnnotationAnonymousViolation {
        profile,
        axiom,
        individual,
        position,
    };
    if let Axiom::AnnotationAssertion { subject, value, .. } = axiom {
        if let AnnotationSubject::AnonymousIndividual(individual) = subject {
            return Some(violation(
                individual,
                AnnotationAnonymousPosition::AssertionSubject,
            ));
        }
        if let AnnotationValue::AnonymousIndividual(individual) = value {
            return Some(violation(
                individual,
                AnnotationAnonymousPosition::AssertionValue,
            ));
        }
    }
    find_anonymous_annotation(axiom.annotations().as_slice())
        .await
        .map(|(annotation, individual)| {
            violation(
                individual,
                AnnotationAnonymousPosition::Annotation(annotation),
            )
        })
}

/// Check ontology annotations, including nested annotations, in source order.
/// Callers may pass annotations one document at a time.
pub async fn check_ontology_annotation_anonymous_individuals<L, B>(
    profile: Profile,
    annotations: &[Annotation<L, B>],
) -> Option<OntologyAnnotationAnonymousViolation<'_, L, B>> {
    if !profile.excludes_anonymous_individuals() {
        return None;
    }
    find_anonymous_annotation(annotations)
        .await
        .map(
            |(annotation, individual)| OntologyAnnotationAnonymousViolation {
                profile,
                annotation,
                individual,
            },
        )
}

async fn find_anonymous_annotation<L, B>(
    annotations: &[Annotation<L, B>],
) -> Option<(&Annotation<L, B>, &B)> {
    find_annotation(annotations, |annotation| match annotation.value() {
        AnnotationValue::AnonymousIndividual(individual) => Some((annotation, individual)),
        _ => None,
    })
    .await
}
