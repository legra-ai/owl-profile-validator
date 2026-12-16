//! Discover the imports closure of a root document through the catalog.

use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use owl_profile_validator::DocumentId;
use rdf_structural_model::{Subject, Term, Triple};

use crate::{
    catalog::Catalog,
    document::{OntologyFile, ParseFailure},
    graph::DocumentGraph,
    vocabulary::{OWL, OWL_IMPORTS, RDF_TYPE, RDFS_DATATYPE},
};

/// The documents of a closure in discovery order, with what the discovery
/// pass learned about them.
#[derive(Debug)]
pub struct ImportsClosure {
    // bounded: one entry per ontology document.
    documents: Vec<OntologyFile>,
    unresolved: BTreeMap<String, u64>,
    failures: Vec<ParseFailure>,
    typing: DocumentGraph,
    distinct_iris: usize,
    expanded_dtds: usize,
    triples: u64,
    elapsed: Duration,
}

impl ImportsClosure {
    /// Parse `root` and every document it imports, transitively.
    ///
    /// Each document is streamed once: its `owl:imports` targets are
    /// resolved through the catalog, and `rdf:type` triples of named
    /// entities are kept as the closure's typing context.
    pub async fn discover(root: &Path, catalog: &Catalog) -> Self {
        let start = Instant::now();
        let mut queue = VecDeque::from([root.to_path_buf()]);
        // bounded: one path per ontology document.
        let mut seen: HashSet<PathBuf> = HashSet::from([root.to_path_buf()]);
        // bounded: the closure's vocabulary, not its axioms.
        let mut iris: HashSet<String> = HashSet::new();
        let mut closure = Self {
            documents: Vec::new(),
            unresolved: BTreeMap::new(),
            failures: Vec::new(),
            typing: DocumentGraph::default(),
            distinct_iris: 0,
            expanded_dtds: 0,
            triples: 0,
            elapsed: Duration::ZERO,
        };
        while let Some(path) = queue.pop_front() {
            let file = OntologyFile::new(DocumentId::new(closure.documents.len()), path);
            // bounded: the direct imports of one document.
            let mut imports = Vec::new();
            let read = file
                .read(|triple| {
                    closure.triples += 1;
                    Self::note_iris(&triple, &mut iris);
                    if let Some(import) = Self::import_target(&triple) {
                        imports.push(import);
                    }
                    if Self::is_entity_typing(&triple) {
                        closure.typing.insert(triple);
                    }
                })
                .await;
            match read {
                Ok(parsed) if parsed.entities > 0 => closure.expanded_dtds += 1,
                Ok(_) => {}
                Err(failure) => closure.failures.push(failure),
            }
            for import in imports {
                match catalog.resolve(&import) {
                    Some(target) => {
                        if seen.insert(target.to_path_buf()) {
                            queue.push_back(target.to_path_buf());
                        }
                    }
                    None => *closure.unresolved.entry(import).or_default() += 1,
                }
            }
            closure.documents.push(file);
        }
        closure.distinct_iris = iris.len();
        closure.elapsed = start.elapsed();
        closure
    }

    fn import_target(triple: &Triple) -> Option<String> {
        match triple.object() {
            Term::Iri(target) if triple.predicate().as_str() == OWL_IMPORTS => {
                Some(target.as_str().to_owned())
            }
            _ => None,
        }
    }

    fn is_entity_typing(triple: &Triple) -> bool {
        matches!(
            (triple.subject(), triple.object()),
            (Subject::Iri(_), Term::Iri(kind))
                if triple.predicate().as_str() == RDF_TYPE
                    && (kind.as_str().starts_with(OWL) || kind.as_str() == RDFS_DATATYPE)
        )
    }

    fn note_iris(triple: &Triple, iris: &mut HashSet<String>) {
        if let Subject::Iri(iri) = triple.subject() {
            iris.insert(iri.as_str().to_owned());
        }
        iris.insert(triple.predicate().as_str().to_owned());
        match triple.object() {
            Term::Iri(iri) => {
                iris.insert(iri.as_str().to_owned());
            }
            Term::Literal(literal) => {
                iris.insert(literal.metadata().datatype().as_str().to_owned());
            }
            _ => {}
        }
    }

    #[must_use]
    pub fn documents(&self) -> &[OntologyFile] {
        &self.documents
    }

    /// Import IRIs the catalog does not resolve, with how often each occurs.
    #[must_use]
    pub fn unresolved(&self) -> &BTreeMap<String, u64> {
        &self.unresolved
    }

    #[must_use]
    pub fn failures(&self) -> &[ParseFailure] {
        &self.failures
    }

    /// Closure-wide `rdf:type` triples of named entities.
    #[must_use]
    pub fn typing(&self) -> &DocumentGraph {
        &self.typing
    }

    #[must_use]
    pub fn distinct_iris(&self) -> usize {
        self.distinct_iris
    }

    /// Documents whose internal DTD the harness had to expand.
    #[must_use]
    pub fn expanded_dtds(&self) -> usize {
        self.expanded_dtds
    }

    #[must_use]
    pub fn triples(&self) -> u64 {
        self.triples
    }

    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }
}
