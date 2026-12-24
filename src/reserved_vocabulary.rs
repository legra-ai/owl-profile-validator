use owl_structural_model::{Axiom, Entity, EntityKind, OntologyId};

use crate::declaration_disjointness::{AxiomBudget, DeclarationLimit, builtin_kind};
use crate::scan::{AxiomPosition, ClosureCheck};

/// The first ontology identity field that uses a reserved IRI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OntologyIriPosition {
    Ontology,
    Version,
}

pub(crate) fn is_reserved(iri: &str) -> bool {
    // One comparison rules out almost every name of a closure.
    let Some(path) = iri.strip_prefix("http://www.w3.org/") else {
        return false;
    };
    [
        "1999/02/22-rdf-syntax-ns#",
        "2000/01/rdf-schema#",
        "2001/XMLSchema#",
        "2002/07/owl#",
    ]
    .iter()
    .any(|namespace| path.starts_with(namespace))
}

/// True when `iri` is reserved and OWL 2 does not itself use it for an
/// entity of `kind` (Structural Specification §§5.1–5.6).
pub(crate) fn misuses_reserved_iri(iri: &str, kind: EntityKind) -> bool {
    is_reserved(iri) && builtin_kind(iri) != Some(kind)
}

/// Check the ontology and then version IRI under OWL 2 Structural
/// Specification §§2.4 and 3.1. Neither position has built-in exceptions.
pub async fn check_reserved_ontology_iri(id: &OntologyId) -> Option<OntologyIriPosition> {
    if id
        .ontology_iri()
        .is_some_and(|iri| is_reserved(iri.as_str()))
    {
        Some(OntologyIriPosition::Ontology)
    } else if id
        .version_iri()
        .is_some_and(|iri| is_reserved(iri.as_str()))
    {
        Some(OntologyIriPosition::Version)
    } else {
        None
    }
}

/// Return the entity when its IRI violates the OWL 2 DL reserved vocabulary
/// rule for its role under OWL 2 Structural Specification §§5.1–5.6.
/// Pass actual entity operands, whose roles are known from structural syntax.
pub async fn check_reserved_entity(entity: &Entity) -> Option<&Entity> {
    misuses_reserved_iri(entity.iri().as_str(), entity.kind()).then_some(entity)
}

/// A declaration of an entity whose reserved IRI is used in the wrong role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservedDeclaration {
    pub position: AxiomPosition,
    pub entity: Entity,
}

/// Finds the first axiom declaring an entity with a reserved IRI in the
/// wrong role. Scan the axiom closure, including imports. Every observed
/// axiom consumes budget. The check retains no state besides the verdict and
/// stops pulling input once it is found. It checks declaration operands;
/// other entity operands can be checked with `check_reserved_entity`.
#[derive(Debug, Clone)]
pub struct ReservedDeclarations {
    budget: AxiomBudget,
    found: Option<ReservedDeclaration>,
}

impl ReservedDeclarations {
    /// Allow at most `max_axioms` observed axioms.
    #[must_use]
    pub fn new(max_axioms: usize) -> Self {
        Self {
            budget: AxiomBudget::new(max_axioms),
            found: None,
        }
    }
}

impl<L: Send + Sync, B: Send + Sync> ClosureCheck<Axiom<L, B>> for ReservedDeclarations {
    type Violation = ReservedDeclaration;
    type Error = DeclarationLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        self.budget.visit()?;
        if let Axiom::Declaration { entity, .. } = axiom
            && let Some(entity) = check_reserved_entity(entity).await
        {
            self.found = Some(ReservedDeclaration {
                position,
                entity: entity.clone(),
            });
        }
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.found.is_some()
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self.found)
    }
}
