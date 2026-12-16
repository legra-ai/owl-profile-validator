//! Reverse each document's RDF graph into OWL axioms with `owl-rdf-mapping`.
//!
//! `read_axiom` reverses one axiom from its main triple; the W3C ontology
//! loading phases that select main triples are not part of the mapper. The
//! harness therefore offers each triple with a named subject, and each
//! blank-node `rdf:type` triple of an n-ary axiom form, as a candidate main
//! triple, and records every refusal by kind.

use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};

use owl_rdf_mapping::{CancellationToken, Limits, MappingError, ReadError, read_axiom};
use rdf_structural_model::{Subject, Term, Triple};

use crate::{
    closure::ImportsClosure,
    context::TypedDocument,
    document::OntologyFile,
    graph::DocumentGraph,
    item::ClosureAxiom,
    probe::summarize,
    vocabulary::{BLANK_ROOT_TYPES, OWL_ONTOLOGY, RDF_TYPE},
};

/// One kind of refused candidate and its first occurrence.
#[derive(Debug, Clone)]
pub struct Refusal {
    pub count: u64,
    pub first: String,
}

/// What reversing the closure produced.
#[derive(Debug, Default)]
pub struct DecodeReport {
    pub candidates: u64,
    pub axioms: u64,
    /// Triples about an ontology IRI: header and ontology annotations, which
    /// the mapper has no reverse operation for.
    pub header_triples: u64,
    /// Blank-subject triples that are parts of a larger structure.
    pub structural_triples: u64,
    pub refusals: BTreeMap<String, Refusal>,
    /// Properties named by typing refusals, with their refusal counts.
    pub untyped_properties: BTreeMap<String, u64>,
    pub largest_document_triples: usize,
    pub parse_failures: u64,
    pub elapsed: Duration,
}

impl DecodeReport {
    fn refuse(&mut self, kind: String, example: impl FnOnce() -> String) {
        self.refusals
            .entry(kind)
            .and_modify(|refusal| refusal.count += 1)
            .or_insert_with(|| Refusal {
                count: 1,
                first: example(),
            });
    }

    fn note_untyped(&mut self, error: &ReadError<crate::graph::OversizedTerm>) {
        if let ReadError::Mapping(MappingError::PropertyTyping(property)) = error {
            *self.untyped_properties.entry(property.clone()).or_default() += 1;
        }
    }

    /// The most refused untyped properties, most frequent first.
    #[must_use]
    pub fn top_untyped(&self, count: usize) -> Vec<(&str, u64)> {
        // bounded: one entry per property IRI of the closure's vocabulary.
        let mut ranked: Vec<_> = self
            .untyped_properties
            .iter()
            .map(|(iri, refusals)| (iri.as_str(), *refusals))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        ranked.truncate(count);
        ranked
    }

    fn refusal_kind(error: &ReadError<crate::graph::OversizedTerm>) -> String {
        match error {
            ReadError::Mapping(MappingError::PropertyTyping(_)) => {
                "object property declaration required or conflicting".to_owned()
            }
            ReadError::Mapping(other) => other.to_string(),
            ReadError::Access(oversized) => format!("RDF access failed: {oversized:?}"),
        }
    }

    /// Reverse every document in closure order and hand each axiom to `sink`.
    ///
    /// Only one document graph is held at a time.
    pub async fn decode(closure: &ImportsClosure, sink: &mut impl FnMut(ClosureAxiom)) -> Self {
        let start = Instant::now();
        let mut report = Self::default();
        let limits = Limits::default();
        let cancellation = CancellationToken::default();
        for file in closure.documents() {
            let graph = report.load(file).await;
            let ontologies = Self::ontology_subjects(&graph);
            let typed = TypedDocument::new(&graph, closure.typing());
            for triple in graph.triples() {
                if ontologies.contains(triple.subject()) {
                    report.header_triples += 1;
                    continue;
                }
                if !Self::is_candidate(triple) {
                    report.structural_triples += 1;
                    continue;
                }
                report.candidates += 1;
                match read_axiom(triple, &typed, &limits, &cancellation).await {
                    Ok(axiom) => {
                        report.axioms += 1;
                        sink(ClosureAxiom::new(file.id(), axiom));
                    }
                    Err(error) => {
                        report.note_untyped(&error);
                        report.refuse(Self::refusal_kind(&error), || {
                            format!(
                                "{}: {error} at {}",
                                file.path().display(),
                                summarize(triple)
                            )
                        });
                    }
                }
            }
        }
        report.elapsed = start.elapsed();
        report
    }

    async fn load(&mut self, file: &OntologyFile) -> DocumentGraph {
        let mut graph = DocumentGraph::default();
        if file.read(|triple| graph.insert(triple)).await.is_err() {
            self.parse_failures += 1;
        }
        self.largest_document_triples = self.largest_document_triples.max(graph.len());
        graph
    }

    fn ontology_subjects(graph: &DocumentGraph) -> HashSet<Subject> {
        // bounded: the ontology headers of one document.
        graph
            .triples()
            .filter(|triple| {
                triple.predicate().as_str() == RDF_TYPE
                    && matches!(triple.object(), Term::Iri(kind) if kind.as_str() == OWL_ONTOLOGY)
            })
            .map(|triple| triple.subject().clone())
            .collect()
    }

    fn is_candidate(triple: &Triple) -> bool {
        match triple.subject() {
            Subject::Iri(_) => true,
            Subject::BlankNode(_) => {
                triple.predicate().as_str() == RDF_TYPE
                    && matches!(triple.object(), Term::Iri(kind)
                        if BLANK_ROOT_TYPES.contains(&kind.as_str()))
            }
            Subject::Extension(never) => match *never {},
        }
    }
}
