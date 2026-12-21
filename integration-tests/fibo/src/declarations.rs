//! The closure's entity declarations, answered one IRI at a time.
//!
//! The reverse mapper types properties, classes and datatypes by their
//! declarations, and FIBO declares most entities in imported documents. The
//! mapper asks for declarations made outside the document being read through
//! its async `DeclarationLookup`. This harness answers from an index built in
//! the discovery pass: one small kind set per declared IRI, bounded by the
//! closure's vocabulary. A persistent ontology registry would answer the same
//! lookup from storage.

use std::{collections::HashMap, convert::Infallible};

use iri_rfc3987::Iri;
use owl_rdf_mapping::{DeclarationLookup, DeclaredKinds};
use owl_structural_model::EntityKind;
use rdf_structural_model::{Subject, Term, Triple};

use crate::vocabulary::{OWL, RDF_TYPE, RDFS_DATATYPE};

/// Declared entity kinds of every IRI declared somewhere in the closure.
#[derive(Debug, Default)]
pub struct ClosureDeclarations {
    // bounded: one entry per declared IRI of the closure's vocabulary.
    kinds: HashMap<Iri<String>, DeclaredKinds>,
}

impl ClosureDeclarations {
    /// Record `triple` when it declares a named entity.
    pub fn note(&mut self, triple: &Triple) {
        let (Subject::Iri(entity), Term::Iri(kind)) = (triple.subject(), triple.object()) else {
            return;
        };
        if triple.predicate().as_str() != RDF_TYPE {
            return;
        }
        let Some(kind) = Self::entity_kind(kind.as_str()) else {
            return;
        };
        let entry = self.kinds.entry(entity.clone()).or_default();
        *entry = entry.with(kind);
    }

    fn entity_kind(kind: &str) -> Option<EntityKind> {
        if kind == RDFS_DATATYPE {
            return Some(EntityKind::Datatype);
        }
        Some(match kind.strip_prefix(OWL)? {
            "Class" => EntityKind::Class,
            "ObjectProperty" => EntityKind::ObjectProperty,
            "DatatypeProperty" => EntityKind::DataProperty,
            "AnnotationProperty" => EntityKind::AnnotationProperty,
            "NamedIndividual" => EntityKind::NamedIndividual,
            _ => return None,
        })
    }

    /// The number of declared IRIs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    /// True when nothing is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
}

impl DeclarationLookup for ClosureDeclarations {
    type Error = Infallible;

    async fn declared_kinds(&self, entity: &Iri<String>) -> Result<DeclaredKinds, Infallible> {
        Ok(self.kinds.get(entity).copied().unwrap_or_default())
    }
}
