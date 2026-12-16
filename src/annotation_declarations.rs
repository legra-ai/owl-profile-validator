use std::{cell::Cell, collections::HashSet};

use owl_structural_model::{
    Annotation, Axiom, BlankNodeId, ClassExpression, EntityKind, OwlLiteral,
};

use crate::data_range::check_axiom_operands;
use crate::declaration_disjointness::builtin_kind;
use crate::el::check_direct_object_properties;
use crate::literal::find_annotation;
use crate::property_usage::{check_class_properties, check_direct_data_properties, object_iri};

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
    check_declarations(axioms, max_visits, false)
        .map(|result| {
            result.map(|missing| MissingAnnotationPropertyDeclaration {
                axiom: missing.axiom,
                property: missing.iri,
                annotation: missing.annotation,
            })
        })
        .map_err(|limit| AnnotationDeclarationWorkLimit { limit: limit.limit })
}

/// The missing declaration kind, exact name, and its occurrence in the closure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingEntityDeclaration<'a, L = OwlLiteral, B = BlankNodeId> {
    pub kind: EntityKind,
    pub iri: &'a str,
    pub axiom: &'a Axiom<L, B>,
    /// The nested annotation when its property is the missing entity.
    pub annotation: Option<&'a Annotation<L, B>>,
}

/// The closure scan exhausted its visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityDeclarationWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for EntityDeclarationWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "entity declaration check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for EntityDeclarationWorkLimit {}

/// Check OWL 2 DL §5.8.1 declaration coverage of classes and object, data,
/// and annotation properties throughout the caller-supplied axiom closure.
/// An index pass borrows the declarations, including those from imports.
/// A use pass visits direct operands first, then class expressions and axiom
/// annotations. Work counts each axiom visit in both passes, each class
/// expression (including named classes), each object/data property operand,
/// each DisjointUnion head, and each annotation. Direct annotation property
/// positions are covered by the axiom visit because there are at most two.
/// Datatype declarations and ontology-level annotations are separate.
pub fn check_entity_declarations<L, B>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
) -> Result<Option<MissingEntityDeclaration<'_, L, B>>, EntityDeclarationWorkLimit> {
    check_declarations(axioms, max_visits, true)
}

fn check_declarations<L, B>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
    logical_uses: bool,
) -> Result<Option<MissingEntityDeclaration<'_, L, B>>, EntityDeclarationWorkLimit> {
    let limit = EntityDeclarationWorkLimit { limit: max_visits };
    let remaining = Cell::new(max_visits.checked_sub(axioms.len()).ok_or(limit)?);
    let visit = || {
        let next = remaining.get().checked_sub(1).ok_or(limit)?;
        remaining.set(next);
        Ok(())
    };
    let mut declarations = HashSet::new();
    for axiom in axioms {
        if let Axiom::Declaration { entity, .. } = axiom {
            declarations.insert((entity.kind(), entity.iri().as_str()));
        }
    }
    let missing =
        |kind, iri| !declarations.contains(&(kind, iri)) && builtin_kind(iri) != Some(kind);
    for axiom in axioms {
        visit()?;
        let direct = match axiom {
            Axiom::AnnotationAssertion { property, .. }
            | Axiom::AnnotationPropertyDomain { property, .. }
            | Axiom::AnnotationPropertyRange { property, .. } => Some(property.as_str())
                .filter(|property| missing(EntityKind::AnnotationProperty, property)),
            Axiom::SubAnnotationPropertyOf {
                sub_property,
                super_property,
                ..
            } => [sub_property.as_str(), super_property.as_str()]
                .into_iter()
                .find(|property| missing(EntityKind::AnnotationProperty, property)),
            _ => None,
        };
        if let Some(property) = direct {
            return Ok(Some(MissingEntityDeclaration {
                axiom,
                kind: EntityKind::AnnotationProperty,
                iri: property,
                annotation: None,
            }));
        }
        if logical_uses {
            let unresolved = |kind, iri| {
                missing(kind, iri).then_some(Ok(MissingEntityDeclaration {
                    axiom,
                    kind,
                    iri,
                    annotation: None,
                }))
            };
            let check_operand = |kind, iri| {
                if let Err(error) = visit() {
                    return Some(Err(error));
                }
                unresolved(kind, iri)
            };
            let head = if let Axiom::DisjointUnion { class, .. } = axiom {
                check_operand(EntityKind::Class, class.as_str())
            } else {
                None
            };
            if let Some(result) = head
                .or_else(|| {
                    check_direct_object_properties(axiom, |property| {
                        check_operand(EntityKind::ObjectProperty, object_iri(property))
                    })
                })
                .or_else(|| {
                    check_direct_data_properties(axiom, true, |iri| {
                        check_operand(EntityKind::DataProperty, iri)
                    })
                })
                .or_else(|| {
                    check_axiom_operands(
                        axiom,
                        |_| None,
                        |_| None,
                        |class| {
                            if let Err(error) = visit() {
                                return Some(Err(error));
                            }
                            match class {
                                ClassExpression::Named(iri) => {
                                    unresolved(EntityKind::Class, iri.as_str())
                                }
                                _ => check_class_properties(class, check_operand),
                            }
                        },
                    )
                })
            {
                return result.map(Some);
            }
        }
        if let Some(result) = find_annotation(axiom.annotations().as_slice(), |annotation| {
            if let Err(error) = visit() {
                return Some(Err(error));
            }
            let iri = annotation.property().as_str();
            missing(EntityKind::AnnotationProperty, iri).then_some(Ok(MissingEntityDeclaration {
                axiom,
                kind: EntityKind::AnnotationProperty,
                iri,
                annotation: Some(annotation),
            }))
        }) {
            return result.map(Some);
        }
    }
    Ok(None)
}
