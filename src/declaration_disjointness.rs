use std::collections::{HashMap, hash_map::Entry};

use owl_structural_model::{
    Axiom, BlankNodeId, BuiltInEntity, EntityKind, OwlDatatype, OwlLiteral,
    ReservedAnnotationProperty, VocabularyTerm,
};

/// The declarations witnessing an OWL 2 DL typing conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationConflict<'a, L = OwlLiteral, B = BlankNodeId> {
    Explicit {
        first: &'a Axiom<L, B>,
        second: &'a Axiom<L, B>,
    },
    Implicit {
        declaration: &'a Axiom<L, B>,
        builtin_kind: EntityKind,
    },
}

/// The check could not complete within the caller's axiom-visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeclarationLimit {
    pub limit: usize,
}

impl std::fmt::Display for DeclarationLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "declaration check exceeded {} axiom visits",
            self.limit
        )
    }
}

impl std::error::Error for DeclarationLimit {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TypingFamily {
    ClassOrDatatype,
    Property,
}

fn family(kind: EntityKind) -> Option<TypingFamily> {
    match kind {
        EntityKind::Class | EntityKind::Datatype => Some(TypingFamily::ClassOrDatatype),
        EntityKind::ObjectProperty | EntityKind::DataProperty | EntityKind::AnnotationProperty => {
            Some(TypingFamily::Property)
        }
        EntityKind::NamedIndividual => None,
    }
}

pub(crate) fn builtin_kind(iri: &str) -> Option<EntityKind> {
    fn find<T: VocabularyTerm>(iri: &str) -> Option<T> {
        T::catalog()
            .iter()
            .copied()
            .find(|term| term.as_str() == iri)
    }

    if let Some(builtin) = find::<BuiltInEntity>(iri) {
        Some(builtin.entity_kind())
    } else if find::<OwlDatatype>(iri).is_some() {
        Some(EntityKind::Datatype)
    } else {
        find::<ReservedAnnotationProperty>(iri).map(|_| EntityKind::AnnotationProperty)
    }
}

/// Check closure-wide declaration disjointness under OWL 2 Structural
/// Specification §5.8.1. Supply the complete axiom closure, including imports.
/// Table 5 built-in declarations participate without input rows.
/// Stores at most one borrowed witness per IRI and typing family. Every
/// visited axiom consumes budget, including duplicate and non-declaration axioms.
/// Declaration coverage of entity uses and reserved vocabulary need separate checks.
pub fn check_declaration_disjointness<L, B>(
    axioms: &[Axiom<L, B>],
    max_axioms: usize,
) -> Result<Option<DeclarationConflict<'_, L, B>>, DeclarationLimit> {
    let mut declarations = HashMap::new();
    for (index, axiom) in axioms.iter().enumerate() {
        if index == max_axioms {
            return Err(DeclarationLimit { limit: max_axioms });
        }
        let Axiom::Declaration { entity, .. } = axiom else {
            continue;
        };
        let kind = entity.kind();
        let Some(typing_family) = family(kind) else {
            continue;
        };
        if let Some(builtin_kind) = builtin_kind(entity.iri().as_str())
            && builtin_kind != kind
            && family(builtin_kind) == Some(typing_family)
        {
            return Ok(Some(DeclarationConflict::Implicit {
                declaration: axiom,
                builtin_kind,
            }));
        }
        match declarations.entry((typing_family, entity.iri())) {
            Entry::Vacant(entry) => {
                entry.insert((kind, axiom));
            }
            Entry::Occupied(entry) if entry.get().0 != kind => {
                return Ok(Some(DeclarationConflict::Explicit {
                    first: entry.get().1,
                    second: axiom,
                }));
            }
            Entry::Occupied(_) => {}
        }
    }
    Ok(None)
}
