use owl_structural_model::{Axiom, Entity, OntologyId};

use crate::declaration_disjointness::{DeclarationLimit, builtin_kind};

/// The first ontology identity field that uses a reserved IRI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OntologyIriPosition {
    Ontology,
    Version,
}

fn is_reserved(iri: &str) -> bool {
    [
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
        "http://www.w3.org/2000/01/rdf-schema#",
        "http://www.w3.org/2001/XMLSchema#",
        "http://www.w3.org/2002/07/owl#",
    ]
    .iter()
    .any(|namespace| iri.starts_with(namespace))
}

/// Check the ontology and then version IRI under OWL 2 Structural
/// Specification §§2.4 and 3.1. Neither position has built-in exceptions.
pub fn check_reserved_ontology_iri(id: &OntologyId) -> Option<OntologyIriPosition> {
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
pub fn check_reserved_entity(entity: &Entity) -> Option<&Entity> {
    (is_reserved(entity.iri().as_str())
        && builtin_kind(entity.iri().as_str()) != Some(entity.kind()))
    .then_some(entity)
}

/// Return the first axiom declaring an entity with a reserved IRI in the
/// wrong role. Supply the axiom closure, including imports. Every visited axiom
/// consumes budget. This scan allocates no storage and checks declaration
/// operands. Other entity operands can be checked with `check_reserved_entity`.
pub fn check_reserved_declarations<L, B>(
    axioms: &[Axiom<L, B>],
    max_axioms: usize,
) -> Result<Option<&Axiom<L, B>>, DeclarationLimit> {
    for (index, axiom) in axioms.iter().enumerate() {
        if index == max_axioms {
            return Err(DeclarationLimit { limit: max_axioms });
        }
        if let Axiom::Declaration { entity, .. } = axiom
            && check_reserved_entity(entity).is_some()
        {
            return Ok(Some(axiom));
        }
    }
    Ok(None)
}
