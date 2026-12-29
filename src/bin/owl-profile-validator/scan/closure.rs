//! The documents one run checks: the inputs and everything they import.

use std::collections::{HashMap, HashSet};

use owl_ontology_pool::{DocumentDigest, SessionRegistry};
use owl_structural_model::{
    ImportIri, OntologyHandle, OntologyId, OntologyRegistry, PassedOver, RegistryDiagnostic,
    RegistryError,
};

use crate::{
    failure::Failure,
    imports::{ImportLoader, MissingImport},
    input::InputFile,
    place::FileName,
};

/// The registry of a run.
pub type Registry = SessionRegistry<ImportLoader>;
/// One document of the closure.
pub type Handle = OntologyHandle<DocumentDigest>;

/// The documents to scan, each once, imported ones before their importers.
///
/// Inputs given together form one closure, as if one ontology imported them
/// all.
#[derive(Debug)]
pub struct Closure {
    // bounded: one handle per ontology document.
    documents: Vec<Handle>,
    // bounded: one entry per missing import.
    missing: Vec<MissingImport>,
    // bounded: one entry per ontology IRI declared by several documents.
    rivals: Vec<Rivals>,
    // bounded: one entry per ontology document.
    unread: Vec<Unread>,
}

/// A document that was not read completely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub file: FileName,
    pub passed_over: PassedOver,
}

/// Two documents that declare the same ontology and differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rivals {
    pub ontology: OntologyId,
    pub files: [FileName; 2],
}

impl Closure {
    /// Load the header and declarations of `inputs` and of all they import.
    pub async fn resolve(registry: &Registry, inputs: &[InputFile]) -> Result<Self, Failure> {
        let mut documents: Vec<Handle> = Vec::new();
        // bounded: one entry per ontology document.
        let mut seen = HashSet::new();
        let mut unread = Vec::new();
        for input in inputs {
            let root = ImportIri::new(input.source.location().iri().clone());
            let resolution = registry.resolve(&root).await.map_err(Failure::Closure)?;
            for diagnostic in resolution.diagnostics() {
                if let RegistryDiagnostic::PassedOver {
                    ontology,
                    passed_over,
                } = diagnostic
                {
                    let one = Unread {
                        file: FileName::at(ontology.source().location()),
                        passed_over: *passed_over,
                    };
                    // Several inputs may import it.
                    if !unread.contains(&one) {
                        unread.push(one);
                    }
                }
            }
            for component in resolution.graph().components_in_dependency_order() {
                for handle in component.members() {
                    let stand_in = ImportLoader::is_stand_in(handle.source());
                    if !stand_in && seen.insert((handle.id().clone(), *handle.content())) {
                        documents.push(handle.clone());
                    }
                }
            }
        }
        if documents.is_empty() {
            // Only possible when no input was given, which clap refuses.
            return Err(Failure::Closure(RegistryError::pool(
                std::io::Error::other("no document to check"),
            )));
        }
        Ok(Self {
            rivals: Self::rivals_of(&documents),
            documents,
            missing: registry.loader().missing(),
            unread,
        })
    }

    pub fn documents(&self) -> &[Handle] {
        &self.documents
    }

    pub fn missing(&self) -> &[MissingImport] {
        &self.missing
    }

    pub fn rivals(&self) -> &[Rivals] {
        &self.rivals
    }

    /// The documents that were not read completely.
    pub fn unread(&self) -> &[Unread] {
        &self.unread
    }

    fn rivals_of(documents: &[Handle]) -> Vec<Rivals> {
        // bounded: one entry per ontology document.
        let mut first: HashMap<&OntologyId, &Handle> = HashMap::new();
        let mut rivals = Vec::new();
        for handle in documents
            .iter()
            .filter(|handle| !handle.id().is_anonymous())
        {
            if let Some(other) = first.insert(handle.id(), handle) {
                rivals.push(Rivals {
                    ontology: handle.id().clone(),
                    files: [other, handle].map(|one| FileName::at(one.source().location())),
                });
            }
        }
        rivals
    }
}
