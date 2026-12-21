//! Reverse each document's RDF graph into OWL items with `owl-rdf-mapping`.
//!
//! `DocumentReader` selects every main triple of a document itself and yields
//! the ontology header, imports, ontology annotations and axioms one entry at a
//! time; declarations made in other documents of the closure come from the
//! closure's declaration index through the mapper's `DeclarationLookup`.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use owl_rdf_mapping::{
    CancellationToken, DocumentItem, HeaderItem, Limits, MappingError,
    index::{
        GraphDocumentReader, GraphScope, IndexedGraph, MemoryQuadIndex, MemoryQuadIndexWriter,
    },
};
use rdf_structural_model::{GraphName, Quad};

use owl_profile_validator::{ClosureInputError, ClosureItem};

use crate::{
    closure::ImportsClosure, document::OntologyFile, membership::AllTargetsScan, summary::summarize,
};

/// One kind of refused main triple and its first occurrence.
#[derive(Debug, Clone)]
pub struct Refusal {
    pub count: u64,
    pub first: String,
}

/// What reversing the closure produced.
#[derive(Debug, Default)]
pub struct DecodeReport {
    pub axioms: u64,
    pub ontologies: u64,
    pub imports: u64,
    pub ontology_annotations: u64,
    pub refusals: BTreeMap<String, Refusal>,
    /// Entities named by typing refusals, keyed by expected kind and IRI.
    pub untyped: BTreeMap<String, u64>,
    /// Documents whose reading ended on a backend failure.
    pub access_failures: u64,
    pub largest_document_triples: usize,
    pub parse_failures: u64,
    pub elapsed: Duration,
}

impl DecodeReport {
    /// The number of refused main triples.
    #[must_use]
    pub fn refused(&self) -> u64 {
        self.refusals.values().map(|refusal| refusal.count).sum()
    }

    fn refuse(&mut self, error: &MappingError, example: impl FnOnce() -> String) {
        let kind = match error {
            MappingError::PropertyTyping { property, .. } => self.untyped("property", property),
            MappingError::ClassTyping(iri) => self.untyped("class", iri),
            MappingError::DatatypeTyping(iri) => self.untyped("datatype", iri),
            MappingError::Ambiguous(_) => "ambiguous RDF mapping".to_owned(),
            other => other.to_string(),
        };
        self.refusals
            .entry(kind)
            .and_modify(|refusal| refusal.count += 1)
            .or_insert_with(|| Refusal {
                count: 1,
                first: example(),
            });
    }

    fn untyped(&mut self, expected: &str, iri: &str) -> String {
        *self.untyped.entry(format!("{expected} {iri}")).or_default() += 1;
        format!("{expected} declaration required or conflicting")
    }

    /// The most refused untyped entities, most frequent first.
    #[must_use]
    pub fn top_untyped(&self, count: usize) -> Vec<(&str, u64)> {
        // bounded: one entry per entity IRI of the closure's vocabulary.
        let mut ranked: Vec<_> = self
            .untyped
            .iter()
            .map(|(entity, refusals)| (entity.as_str(), *refusals))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        ranked.truncate(count);
        ranked
    }

    /// Reverse every document in closure order and await each item — the
    /// ontology header, each ontology annotation and each axiom — through
    /// the scan of every target.
    ///
    /// Only one document graph is held at a time.
    ///
    /// # Errors
    ///
    /// Returns the protocol error of the scan when a document's items do
    /// not start with its ontology header: the scan cannot judge such a
    /// closure, so the run has no verdict to report.
    pub async fn decode(
        closure: &ImportsClosure,
        scan: &mut AllTargetsScan,
    ) -> Result<Self, ClosureInputError> {
        let start = Instant::now();
        let mut report = Self::default();
        let limits = Limits::default();
        let cancellation = CancellationToken::default();
        for file in closure.documents() {
            let Some(index) = report.load(file).await else {
                continue;
            };
            let graph = IndexedGraph::new(&index, GraphName::Default);
            let mut reader =
                GraphDocumentReader::new(&graph, closure.declarations(), &limits, &cancellation);
            loop {
                let entry = match reader.next().await {
                    Ok(Some(entry)) => entry,
                    Ok(None) => break,
                    Err(error) => {
                        report.access_failures += 1;
                        report
                            .refusals
                            .entry(format!("document read failed: {error}"))
                            .or_insert_with(|| Refusal {
                                count: 0,
                                first: file.path().display().to_string(),
                            })
                            .count += 1;
                        break;
                    }
                };
                let (_, entry) = entry.into_parts();
                let (root, outcome) = entry.into_parts();
                match outcome {
                    Ok(DocumentItem::Axiom(axiom)) => {
                        report.axioms += 1;
                        let item = ClosureItem::axiom(file.id(), *axiom);
                        scan.observe(&item).await?;
                    }
                    Ok(DocumentItem::Ontology(id)) => {
                        report.ontologies += 1;
                        scan.observe(&ClosureItem::ontology(file.id(), id)).await?;
                    }
                    Ok(DocumentItem::Header(HeaderItem::Import(_))) => report.imports += 1,
                    Ok(DocumentItem::Header(HeaderItem::Annotation(annotation))) => {
                        report.ontology_annotations += 1;
                        let item = ClosureItem::ontology_annotation(file.id(), annotation);
                        scan.observe(&item).await?;
                    }
                    Err(error) => report.refuse(&error, || {
                        format!(
                            "{}: {error} at {}",
                            file.path().display(),
                            summarize(&root.to_triple())
                        )
                    }),
                }
            }
        }
        report.elapsed = start.elapsed();
        Ok(report)
    }

    /// Parse one document straight into an in-memory quad index.
    async fn load(&mut self, file: &OntologyFile) -> Option<MemoryQuadIndex> {
        let mut writer = MemoryQuadIndexWriter::new(GraphScope::Union);
        let mut triples = 0usize;
        let mut codec = None;
        let read = file
            .read(|triple| {
                triples += 1;
                if codec.is_none()
                    && let Err(error) = writer.push(Quad::new(triple, GraphName::Default))
                {
                    codec = Some(error);
                }
            })
            .await;
        if read.is_err() {
            self.parse_failures += 1;
        }
        self.largest_document_triples = self.largest_document_triples.max(triples);
        match codec.map_or_else(|| writer.finish(), Err) {
            Ok(index) => Some(index),
            Err(error) => {
                self.refusals
                    .entry(format!("document index failed: {error}"))
                    .or_insert_with(|| Refusal {
                        count: 0,
                        first: file.path().display().to_string(),
                    })
                    .count += 1;
                None
            }
        }
    }
}
