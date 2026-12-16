use std::collections::HashSet;

use owl_structural_model::{
    Annotation, Axiom, BlankNodeId, EntityKind, OwlLiteral, ReservedAnnotationProperty,
    VocabularyTerm,
};

use crate::literal::find_annotation;

/// A missing annotation-property declaration and the exact occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAnnotationPropertyDeclaration<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub property: &'a str,
    /// The nested annotation when the property occurs in an axiom annotation.
    pub annotation: Option<&'a Annotation<L, B>>,
}

/// The check exhausted its caller-owned axiom and annotation visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationDeclarationWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnnotationDeclarationWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "annotation declaration check exceeded {} axiom and annotation visits",
            self.limit
        )
    }
}

impl std::error::Error for AnnotationDeclarationWorkLimit {}

/// Check typing of annotation-property occurrences under OWL 2 Structural
/// Specification §5.8.1. Supply the complete axiom closure, including imports.
/// The budget charges one visit per axiom in each of two passes and one visit
/// per nested annotation in the use pass. The first pass indexes borrowed
/// declarations. The second checks direct property positions before axiom
/// annotations and keeps one cursor per open annotation. Table 5 built-ins
/// require no input declaration.
/// Ontology-level annotations and other entity roles require separate checks.
pub fn check_annotation_property_declarations<L, B>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
) -> Result<Option<MissingAnnotationPropertyDeclaration<'_, L, B>>, AnnotationDeclarationWorkLimit>
{
    let limit = AnnotationDeclarationWorkLimit { limit: max_visits };
    let mut remaining = max_visits.checked_sub(axioms.len()).ok_or(limit)?;
    let mut declarations = HashSet::new();
    for axiom in axioms {
        if let Axiom::Declaration { entity, .. } = axiom
            && entity.kind() == EntityKind::AnnotationProperty
        {
            declarations.insert(entity.iri().as_str());
        }
    }
    let missing = |property: &str| {
        !declarations.contains(property)
            && !ReservedAnnotationProperty::catalog()
                .iter()
                .any(|builtin| builtin.as_str() == property)
    };
    for axiom in axioms {
        remaining = remaining.checked_sub(1).ok_or(limit)?;
        let direct = match axiom {
            Axiom::AnnotationAssertion { property, .. }
            | Axiom::AnnotationPropertyDomain { property, .. }
            | Axiom::AnnotationPropertyRange { property, .. } => {
                Some(property.as_str()).filter(|property| missing(property))
            }
            Axiom::SubAnnotationPropertyOf {
                sub_property,
                super_property,
                ..
            } => [sub_property.as_str(), super_property.as_str()]
                .into_iter()
                .find(|property| missing(property)),
            _ => None,
        };
        if let Some(property) = direct {
            return Ok(Some(MissingAnnotationPropertyDeclaration {
                axiom,
                property,
                annotation: None,
            }));
        }
        if let Some(result) = find_annotation(axiom.annotations().as_slice(), |annotation| {
            let Some(next) = remaining.checked_sub(1) else {
                return Some(Err(limit));
            };
            remaining = next;
            let property = annotation.property().as_str();
            missing(property).then_some(Ok(MissingAnnotationPropertyDeclaration {
                axiom,
                property,
                annotation: Some(annotation),
            }))
        }) {
            return result.map(Some);
        }
    }
    Ok(None)
}
