use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, BlankNodeId, DataRange, OwlLiteral,
};

use crate::Profile;
use crate::data_range::{admits_datatype, check_axiom_operands};

/// An unsupported literal datatype, with the original literal and axiom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralDatatypeViolation<'a, B = BlankNodeId> {
    pub profile: Profile,
    pub axiom: &'a Axiom<OwlLiteral, B>,
    pub literal: &'a OwlLiteral,
}

/// Check literal datatype usage throughout an axiom, including nested annotations.
///
/// Uses the profile's predefined datatype list. The shared RDF model represents
/// ordinary OWL language-tagged strings as RDF langString; OWL 2 assigns those
/// literals rdf:PlainLiteral. Directional strings retain their distinct
/// datatype. This check concerns datatype admission, independently of lexical
/// validity, axiom grammar, and ontology-level annotations.
pub async fn check_axiom_literal_datatypes<B>(
    profile: Profile,
    axiom: &Axiom<OwlLiteral, B>,
) -> Option<LiteralDatatypeViolation<'_, B>> {
    let check = |literal| {
        (!admits_literal(profile, literal)).then_some(LiteralDatatypeViolation {
            profile,
            axiom,
            literal,
        })
    };
    if let Some(violation) = check_axiom_operands(
        axiom,
        |range| check_range_operands(range, &|_| None, &check),
        check,
        |_| None,
    ) {
        return Some(violation);
    }
    check_ontology_annotation_literal_datatypes(profile, axiom.annotations().as_slice())
        .await
        .map(|violation| LiteralDatatypeViolation {
            profile,
            axiom,
            literal: violation.literal,
        })
}

/// An unsupported datatype in the exact annotation holding the literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationLiteralDatatypeViolation<'a, B = BlankNodeId> {
    pub profile: Profile,
    pub annotation: &'a Annotation<OwlLiteral, B>,
    pub literal: &'a OwlLiteral,
}

/// Check the profile datatype list for ontology annotations, including nested
/// annotations, in source order. Callers may pass one annotation at a time
/// as documents stream in. Lexical validity is checked separately.
pub async fn check_ontology_annotation_literal_datatypes<B>(
    profile: Profile,
    annotations: &[Annotation<OwlLiteral, B>],
) -> Option<AnnotationLiteralDatatypeViolation<'_, B>> {
    check_annotation_literals(annotations, |annotation, literal| {
        (!admits_literal(profile, literal)).then_some(AnnotationLiteralDatatypeViolation {
            profile,
            annotation,
            literal,
        })
    })
}

pub(crate) fn check_annotation_literals<'a, B, V>(
    annotations: &'a [Annotation<OwlLiteral, B>],
    check: impl Fn(&'a Annotation<OwlLiteral, B>, &'a OwlLiteral) -> Option<V>,
) -> Option<V> {
    find_annotation(annotations, |annotation| match annotation.value() {
        AnnotationValue::Literal(literal) => check(annotation, literal),
        _ => None,
    })
}

pub(crate) fn find_annotation<'a, L, B, V>(
    annotations: &'a [Annotation<L, B>],
    mut check: impl FnMut(&'a Annotation<L, B>) -> Option<V>,
) -> Option<V> {
    let mut cursors = vec![annotations.iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(annotation) = cursor.next() else {
            cursors.pop();
            continue;
        };
        if let Some(violation) = check(annotation) {
            return Some(violation);
        }
        if !annotation.annotations().is_empty() {
            cursors.push(annotation.annotations().as_slice().iter());
        }
    }
    None
}

fn admits_literal(profile: Profile, literal: &OwlLiteral) -> bool {
    admits_datatype(profile, owl_literal_datatype(literal))
}

pub(crate) fn owl_literal_datatype(literal: &OwlLiteral) -> &str {
    let datatype = literal.metadata().datatype().as_str();
    if datatype == "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString" {
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral"
    } else {
        datatype
    }
}

pub(crate) fn check_range_operands<'a, L, V>(
    root: &'a DataRange<L>,
    check_range: &impl Fn(&'a DataRange<L>) -> Option<V>,
    check: &impl Fn(&'a L) -> Option<V>,
) -> Option<V> {
    let mut cursors = vec![std::slice::from_ref(root).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        if let Some(violation) = check_range(range) {
            return Some(violation);
        }
        let violation = match range {
            DataRange::Datatype(_) => None,
            DataRange::DataIntersectionOf(operands) | DataRange::DataUnionOf(operands) => {
                cursors.push(operands.iter());
                None
            }
            DataRange::DataComplementOf(operand) => {
                cursors.push(std::slice::from_ref(operand.as_ref()).iter());
                None
            }
            DataRange::DataOneOf(values) => values.iter().find_map(check),
            DataRange::DatatypeRestriction { restrictions, .. } => {
                restrictions.iter().find_map(|facet| check(facet.value()))
            }
        };
        if violation.is_some() {
            return violation;
        }
    }
    None
}
