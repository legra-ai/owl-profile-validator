use std::collections::HashMap;

use owl_structural_model::{
    Axiom, BuiltInEntity, Entity, EntityKind, OwlDatatype, ReservedAnnotationProperty,
    VocabularyTerm,
};

use crate::{
    reserved_vocabulary::is_reserved,
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

/// One declaration axiom of the closure: its position and declared entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclarationWitness {
    pub position: AxiomPosition,
    pub entity: Entity,
}

/// The declarations witnessing an OWL 2 DL typing conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationConflict {
    Explicit {
        first: DeclarationWitness,
        second: DeclarationWitness,
    },
    Implicit {
        declaration: DeclarationWitness,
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

/// Counts observed axioms against a caller-supplied limit.
#[derive(Debug, Clone)]
pub(crate) struct AxiomBudget {
    seen: usize,
    limit: usize,
}

impl AxiomBudget {
    pub(crate) fn new(limit: usize) -> Self {
        Self { seen: 0, limit }
    }

    pub(crate) fn visit(&mut self) -> Result<(), DeclarationLimit> {
        if self.seen == self.limit {
            return Err(DeclarationLimit { limit: self.limit });
        }
        self.seen += 1;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    // Every catalog entry is a reserved name; most names of a closure are not.
    if !is_reserved(iri) {
        return None;
    }
    if let Some(builtin) = find::<BuiltInEntity>(iri) {
        Some(builtin.entity_kind())
    } else if find::<OwlDatatype>(iri).is_some() {
        Some(EntityKind::Datatype)
    } else {
        find::<ReservedAnnotationProperty>(iri).map(|_| EntityKind::AnnotationProperty)
    }
}

/// The first declared kind and position of each IRI of one typing family.
type FirstDeclarations = HashMap<VocabularyIri, (EntityKind, AxiomPosition)>;

/// Checks closure-wide declaration disjointness under OWL 2 Structural
/// Specification §5.8.1. Scan the complete axiom closure, including imports.
/// Table 5 built-in declarations participate without input rows.
/// Retains the first declared kind and position per IRI and typing family,
/// so its state is bounded by the vocabulary. Every observed axiom consumes
/// budget, including duplicate and non-declaration axioms. Declaration
/// coverage of entity uses and reserved vocabulary need separate checks.
#[derive(Debug, Clone)]
pub struct DeclarationDisjointness {
    budget: AxiomBudget,
    // bounded: one entry per IRI declared as a class or datatype.
    classes_and_datatypes: FirstDeclarations,
    // bounded: one entry per IRI declared as a property.
    properties: FirstDeclarations,
    conflict: Option<DeclarationConflict>,
}

impl DeclarationDisjointness {
    /// Allow at most `max_axioms` observed axioms.
    #[must_use]
    pub fn new(max_axioms: usize) -> Self {
        Self {
            budget: AxiomBudget::new(max_axioms),
            classes_and_datatypes: HashMap::new(),
            properties: HashMap::new(),
            conflict: None,
        }
    }

    fn declare(&mut self, position: AxiomPosition, entity: &Entity) -> Option<DeclarationConflict> {
        let kind = entity.kind();
        let typing_family = family(kind)?;
        let iri = entity.iri().as_str();
        let witness = || DeclarationWitness {
            position,
            entity: entity.clone(),
        };
        if let Some(builtin_kind) = builtin_kind(iri)
            && builtin_kind != kind
            && family(builtin_kind) == Some(typing_family)
        {
            return Some(DeclarationConflict::Implicit {
                declaration: witness(),
                builtin_kind,
            });
        }
        let declarations = match typing_family {
            TypingFamily::ClassOrDatatype => &mut self.classes_and_datatypes,
            TypingFamily::Property => &mut self.properties,
        };
        match declarations.get(iri) {
            None => {
                declarations.insert(VocabularyIri::copied(iri), (kind, position));
                None
            }
            Some(&(first_kind, first_position)) if first_kind != kind => {
                Some(DeclarationConflict::Explicit {
                    first: DeclarationWitness {
                        position: first_position,
                        entity: Entity::new(first_kind, entity.iri().clone()),
                    },
                    second: witness(),
                })
            }
            Some(_) => None,
        }
    }
}

impl<L: Send + Sync, B: Send + Sync> ClosureCheck<Axiom<L, B>> for DeclarationDisjointness {
    type Violation = DeclarationConflict;
    type Error = DeclarationLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        self.budget.visit()?;
        if let Axiom::Declaration { entity, .. } = axiom {
            self.conflict = self.declare(position, entity);
        }
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.conflict.is_some()
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self.conflict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `builtin_kind` rejects a name outside the reserved namespaces before
    /// it searches the catalogs, so no catalog may hold such a name.
    #[test]
    fn every_builtin_name_is_in_a_reserved_namespace() {
        fn names<T: VocabularyTerm + Copy>() -> Vec<&'static str> {
            T::catalog().iter().map(|term| term.as_str()).collect()
        }
        let all = [
            names::<BuiltInEntity>(),
            names::<OwlDatatype>(),
            names::<ReservedAnnotationProperty>(),
        ]
        .concat();
        assert!(!all.is_empty());
        for name in all {
            assert!(is_reserved(name), "{name}");
            assert!(builtin_kind(name).is_some(), "{name}");
        }
    }
}
