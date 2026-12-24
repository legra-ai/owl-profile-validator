//! The OWL 2 DL requirement of Structural Specification §5.7 that each
//! literal's lexical form belongs to its datatype's lexical space.

use owl_structural_model::{Annotation, Axiom, BlankNodeId, DataRange, OwlLiteral};

use crate::lexical_space::{LexicalSpace, Undecided};
use crate::literal::{check_annotation_literals, owl_literal_datatype};
use crate::operand_walk::{OperandVisitor, OperandWalk, RangeVisit};

/// A literal whose lexical form is outside its datatype's lexical space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllTypedLiteral<'a, B = BlankNodeId> {
    pub axiom: &'a Axiom<OwlLiteral, B>,
    pub literal: &'a OwlLiteral,
    pub datatype: LexicalSpace,
}

/// An ill-typed literal in the exact ontology annotation holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllTypedAnnotationLiteral<'a, B = BlankNodeId> {
    pub annotation: &'a Annotation<OwlLiteral, B>,
    pub literal: &'a OwlLiteral,
    pub datatype: LexicalSpace,
}

/// A literal whose membership exceeded a representation or resource limit
/// of the lexical validator. It is neither accepted nor reported ill-typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndecidedLiteral<'a> {
    pub literal: &'a OwlLiteral,
    pub datatype: LexicalSpace,
}

impl std::fmt::Display for UndecidedLiteral<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "lexical form of a {:?} literal exceeds the validator's limits",
            self.datatype
        )
    }
}

impl std::error::Error for UndecidedLiteral<'_> {}

/// Decide one literal: `Ok(Some(space))` when ill-typed.
fn ill_typed(literal: &OwlLiteral) -> Result<Option<LexicalSpace>, UndecidedLiteral<'_>> {
    let Some(datatype) = LexicalSpace::of(owl_literal_datatype(literal)) else {
        return Ok(None);
    };
    // The shared model validates language tags of ordinary language-tagged
    // strings, whose OWL lexical form `text@tag` is therefore well formed.
    if literal.metadata().datatype().as_str() != owl_literal_datatype(literal) {
        return Ok(None);
    }
    match datatype.admits(literal.lexical()) {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(datatype)),
        Err(Undecided) => Err(UndecidedLiteral { literal, datatype }),
    }
}

/// Finds the first ill-typed or undecided literal.
///
/// The visitor carries no borrow: a visitor type that names the walk's
/// lifetime makes the walk's future fail the `Send` check with
/// "implementation is not general enough".
struct LexicalForms;

impl<'a, B: 'a> OperandVisitor<'a, OwlLiteral, B> for LexicalForms {
    type Found = Result<(&'a OwlLiteral, LexicalSpace), UndecidedLiteral<'a>>;

    fn range(&mut self, _range: &'a DataRange<OwlLiteral>) -> RangeVisit<Self::Found> {
        RangeVisit::Descend
    }

    fn literal(&mut self, literal: &'a OwlLiteral) -> Option<Self::Found> {
        match ill_typed(literal) {
            Ok(None) => None,
            Ok(Some(datatype)) => Some(Ok((literal, datatype))),
            Err(undecided) => Some(Err(undecided)),
        }
    }
}

/// Check every literal of an axiom, including nested class expressions,
/// data ranges and annotations, against the lexical space of its datatype
/// when that datatype is predefined. No text is valid for `rdfs:Literal`,
/// which has no lexical space. Datatypes that are not predefined are outside
/// this check: the datatype restriction of §11.2 governs them.
///
/// # Errors
/// Returns [`UndecidedLiteral`] when a literal exceeds a validator limit
/// before the first ill-typed literal is found.
pub async fn check_axiom_literal_lexical_forms<B>(
    axiom: &Axiom<OwlLiteral, B>,
) -> Result<Option<IllTypedLiteral<'_, B>>, UndecidedLiteral<'_>> {
    let mut operands = LexicalForms;
    let found = OperandWalk::new(&mut operands).axiom(axiom).await;
    if let Some(result) = found {
        return result.map(|(literal, datatype)| {
            Some(IllTypedLiteral {
                axiom,
                literal,
                datatype,
            })
        });
    }
    check_ontology_annotation_literal_lexical_forms(axiom.annotations().as_slice())
        .await
        .map(|found| {
            found.map(|violation| IllTypedLiteral {
                axiom,
                literal: violation.literal,
                datatype: violation.datatype,
            })
        })
}

/// Check ontology annotations, including nested annotations, in source
/// order. Callers may pass one annotation at a time as documents stream in.
///
/// # Errors
/// Returns [`UndecidedLiteral`] when a literal exceeds a validator limit.
pub async fn check_ontology_annotation_literal_lexical_forms<B>(
    annotations: &[Annotation<OwlLiteral, B>],
) -> Result<Option<IllTypedAnnotationLiteral<'_, B>>, UndecidedLiteral<'_>> {
    check_annotation_literals(annotations, |annotation, literal| {
        match ill_typed(literal) {
            Ok(None) => None,
            Ok(Some(datatype)) => Some(Ok(IllTypedAnnotationLiteral {
                annotation,
                literal,
                datatype,
            })),
            Err(undecided) => Some(Err(undecided)),
        }
    })
    .await
    .transpose()
}
