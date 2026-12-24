use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, BlankNodeId, DataRange, OwlLiteral,
};

use crate::cursor_stack::CursorStack;
use crate::{
    Profile,
    cooperative::Cooperation,
    data_range::admits_datatype,
    operand_walk::{OperandVisitor, OperandWalk, RangeVisit},
};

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
    let mut operands = DatatypeAdmission { profile };
    if let Some(literal) = OperandWalk::new(&mut operands).axiom(axiom).await {
        return Some(LiteralDatatypeViolation {
            profile,
            axiom,
            literal,
        });
    }
    check_ontology_annotation_literal_datatypes(profile, axiom.annotations().as_slice())
        .await
        .map(|violation| LiteralDatatypeViolation {
            profile,
            axiom,
            literal: violation.literal,
        })
}

/// Finds the first literal whose datatype the profile excludes.
///
/// The visitor carries no borrow: a visitor type that names the walk's
/// lifetime makes the walk's future fail the `Send` check with
/// "implementation is not general enough".
struct DatatypeAdmission {
    profile: Profile,
}

impl<'a, B: 'a> OperandVisitor<'a, OwlLiteral, B> for DatatypeAdmission {
    type Found = &'a OwlLiteral;

    fn range(&mut self, _range: &'a DataRange<OwlLiteral>) -> RangeVisit<Self::Found> {
        RangeVisit::Descend
    }

    fn literal(&mut self, literal: &'a OwlLiteral) -> Option<Self::Found> {
        (!admits_literal(self.profile, literal)).then_some(literal)
    }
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
    .await
}

pub(crate) async fn check_annotation_literals<'a, B, V>(
    annotations: &'a [Annotation<OwlLiteral, B>],
    mut check: impl FnMut(&'a Annotation<OwlLiteral, B>, &'a OwlLiteral) -> Option<V>,
) -> Option<V> {
    find_annotation(annotations, |annotation| match annotation.value() {
        AnnotationValue::Literal(literal) => check(annotation, literal),
        _ => None,
    })
    .await
}

/// Visit `annotations` and their nested annotations depth first, each
/// annotation before its own annotations, yielding cooperatively.
pub(crate) async fn find_annotation<'a, L, B, V>(
    annotations: &'a [Annotation<L, B>],
    mut check: impl FnMut(&'a Annotation<L, B>) -> Option<V>,
) -> Option<V> {
    if annotations.is_empty() {
        return None;
    }
    let mut cooperation = Cooperation::new();
    let mut cursors = CursorStack::of(annotations.iter());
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
        cooperation.tick().await;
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
