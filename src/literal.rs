use owl_structural_model::{AnnotationValue, Axiom, BlankNodeId, DataRange, OwlLiteral};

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
pub fn check_axiom_literal_datatypes<B>(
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
    check_axiom_operands(axiom, |range| check_range_literals(range, &check), check).or_else(|| {
        let mut cursors = vec![axiom.annotations().as_slice().iter()];
        while let Some(cursor) = cursors.last_mut() {
            let Some(annotation) = cursor.next() else {
                cursors.pop();
                continue;
            };
            if let AnnotationValue::Literal(literal) = annotation.value()
                && let Some(violation) = check(literal)
            {
                return Some(violation);
            }
            if !annotation.annotations().is_empty() {
                cursors.push(annotation.annotations().as_slice().iter());
            }
        }
        None
    })
}

fn admits_literal(profile: Profile, literal: &OwlLiteral) -> bool {
    let datatype = literal.metadata().datatype().as_str();
    datatype == "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString"
        || admits_datatype(profile, datatype)
}

fn check_range_literals<'a, V>(
    root: &'a DataRange,
    check: &impl Fn(&'a OwlLiteral) -> Option<V>,
) -> Option<V> {
    let mut cursors = vec![std::slice::from_ref(root).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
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
