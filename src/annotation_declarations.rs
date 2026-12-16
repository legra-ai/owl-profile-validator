use std::{cell::Cell, collections::HashSet};

use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, BlankNodeId, ClassExpression, DataRange, EntityKind,
    OwlLiteral,
};

use crate::data_range::check_axiom_operands;
use crate::declaration_disjointness::builtin_kind;
use crate::el::check_direct_object_properties;
use crate::literal::{check_range_operands, find_annotation, owl_literal_datatype};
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
    check_declarations(axioms, max_visits, None::<fn(&L) -> &str>)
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
    /// The nested annotation containing the missing property or literal datatype.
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

/// Check OWL 2 DL §5.8.1 declaration coverage of classes, datatypes, and
/// property entities throughout the caller-supplied axiom closure.
/// The shared model's ordinary language-tagged literals have the OWL 2
/// datatype rdf:PlainLiteral. Other literals use their stored datatype IRI.
pub fn check_entity_declarations<B>(
    axioms: &[Axiom<OwlLiteral, B>],
    max_visits: usize,
) -> Result<Option<MissingEntityDeclaration<'_, OwlLiteral, B>>, EntityDeclarationWorkLimit> {
    check_entity_declarations_with_literal_datatype(axioms, max_visits, owl_literal_datatype)
}

/// Check declaration coverage with a caller-provided datatype accessor for
/// a custom literal representation. Supply the datatype IRI as used by OWL 2.
/// Supply the complete axiom closure, including imports. The budget counts
/// axiom visits in both passes, visits to each class expression, data range,
/// literal and axiom annotation, each object/data property operand, and named
/// class or datatype axiom heads. Direct annotation property positions are
/// covered by the axiom visit because there are at most two. The declaration
/// index only borrows names. Ontology-level annotations, literal validity,
/// and the global rules for datatype definitions require separate checks.
pub fn check_entity_declarations_with_literal_datatype<L, B>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
    literal_datatype: impl Fn(&L) -> &str,
) -> Result<Option<MissingEntityDeclaration<'_, L, B>>, EntityDeclarationWorkLimit> {
    check_declarations(axioms, max_visits, Some(literal_datatype))
}

fn check_declarations<L, B>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
    literal_datatype: Option<impl Fn(&L) -> &str>,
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
        if let Some(literal_datatype) = &literal_datatype {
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
            let check_literal =
                |literal| check_operand(EntityKind::Datatype, literal_datatype(literal));
            let check_range = |range| {
                check_range_operands(
                    range,
                    &|range| {
                        if let Err(error) = visit() {
                            return Some(Err(error));
                        }
                        match range {
                            DataRange::Datatype(iri)
                            | DataRange::DatatypeRestriction { datatype: iri, .. } => {
                                unresolved(EntityKind::Datatype, iri.as_str())
                            }
                            _ => None,
                        }
                    },
                    &check_literal,
                )
            };
            let head = match axiom {
                Axiom::DisjointUnion { class, .. } => {
                    check_operand(EntityKind::Class, class.as_str())
                }
                Axiom::DatatypeDefinition { datatype, .. } => {
                    check_operand(EntityKind::Datatype, datatype.as_str())
                }
                _ => None,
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
                    check_axiom_operands(axiom, check_range, check_literal, |class| {
                        if let Err(error) = visit() {
                            return Some(Err(error));
                        }
                        match class {
                            ClassExpression::Named(iri) => {
                                unresolved(EntityKind::Class, iri.as_str())
                            }
                            _ => check_class_properties(class, check_operand),
                        }
                    })
                })
            {
                return result.map(Some);
            }
        }
        if let Some(result) = find_annotation(axiom.annotations().as_slice(), |annotation| {
            if let Err(error) = visit() {
                return Some(Err(error));
            }
            let property = annotation.property().as_str();
            let finding = |kind, iri| {
                missing(kind, iri).then_some(Ok(MissingEntityDeclaration {
                    axiom,
                    kind,
                    iri,
                    annotation: Some(annotation),
                }))
            };
            finding(EntityKind::AnnotationProperty, property).or_else(|| {
                let literal_datatype = literal_datatype.as_ref()?;
                let AnnotationValue::Literal(literal) = annotation.value() else {
                    return None;
                };
                if let Err(error) = visit() {
                    return Some(Err(error));
                }
                finding(EntityKind::Datatype, literal_datatype(literal))
            })
        }) {
            return result.map(Some);
        }
    }
    Ok(None)
}
