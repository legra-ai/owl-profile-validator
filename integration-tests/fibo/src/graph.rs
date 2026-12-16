//! An indexed in-memory RDF graph of one ontology document.
//!
//! `owl_rdf_mapping::read_axiom` reverses an axiom by pattern queries rooted
//! at its main triple, so each document must be randomly accessible while it
//! is decoded. Only one document is held at a time; the closure is never
//! materialized.

use std::collections::HashMap;

use owl_rdf_mapping::{Pattern, RdfRead, TripleCursor};
use rdf_structural_model::{Subject, Term, Triple};

/// A term exceeded the mapper's `max_term_bytes` bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OversizedTerm {
    pub bytes: usize,
    pub limit: usize,
}

/// The triples of one document with subject, object and predicate indexes.
#[derive(Debug, Default)]
pub struct DocumentGraph {
    // bounded: one ontology document, never the closure.
    triples: Vec<Triple>,
    by_subject: HashMap<Subject, Vec<usize>>,
    by_object: HashMap<Term, Vec<usize>>,
    by_predicate: HashMap<String, Vec<usize>>,
}

impl DocumentGraph {
    /// Add a triple; duplicates are kept out so cursors yield distinct rows.
    pub fn insert(&mut self, triple: Triple) {
        if self.contains(&triple) {
            return;
        }
        let index = self.triples.len();
        self.by_subject
            .entry(triple.subject().clone())
            .or_default()
            .push(index);
        self.by_object
            .entry(triple.object().clone())
            .or_default()
            .push(index);
        self.by_predicate
            .entry(triple.predicate().as_str().to_owned())
            .or_default()
            .push(index);
        self.triples.push(triple);
    }

    /// True when the exact triple is in the graph.
    #[must_use]
    pub fn contains(&self, triple: &Triple) -> bool {
        self.by_subject
            .get(triple.subject())
            .is_some_and(|rows| rows.iter().any(|&row| &self.triples[row] == triple))
    }

    /// The number of distinct triples.
    #[must_use]
    pub fn len(&self) -> usize {
        self.triples.len()
    }

    /// True when the graph has no triples.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.triples.is_empty()
    }

    /// Every triple in insertion order.
    pub fn triples(&self) -> impl Iterator<Item = &Triple> {
        self.triples.iter()
    }

    /// The row indexes worth filtering for `pattern`, most selective first.
    fn candidates(&self, pattern: &Pattern) -> Candidates<'_> {
        if let Some(subject) = &pattern.subject {
            return Candidates::Rows(self.by_subject.get(subject).map_or(&[], Vec::as_slice));
        }
        if let Some(object) = &pattern.object {
            return Candidates::Rows(self.by_object.get(object).map_or(&[], Vec::as_slice));
        }
        if let Some(predicate) = &pattern.predicate {
            return Candidates::Rows(
                self.by_predicate
                    .get(predicate.as_str())
                    .map_or(&[], Vec::as_slice),
            );
        }
        Candidates::All(self.triples.len())
    }

    /// A lazy cursor over the rows matching `pattern`.
    #[must_use]
    pub fn matching(&self, pattern: Pattern, max_term_bytes: usize) -> GraphCursor<'_> {
        GraphCursor {
            graph: self,
            candidates: self.candidates(&pattern),
            pattern,
            next: 0,
            max_term_bytes,
        }
    }
}

enum Candidates<'a> {
    Rows(&'a [usize]),
    All(usize),
}

impl Candidates<'_> {
    fn get(&self, position: usize) -> Option<usize> {
        match self {
            Self::Rows(rows) => rows.get(position).copied(),
            Self::All(count) => (position < *count).then_some(position),
        }
    }
}

/// Pulls matching rows one at a time without collecting them.
pub struct GraphCursor<'a> {
    graph: &'a DocumentGraph,
    candidates: Candidates<'a>,
    pattern: Pattern,
    next: usize,
    max_term_bytes: usize,
}

impl GraphCursor<'_> {
    fn pull(&mut self) -> Result<Option<Triple>, OversizedTerm> {
        while let Some(row) = self.candidates.get(self.next) {
            self.next += 1;
            let triple = &self.graph.triples[row];
            if self.pattern.matches(triple) {
                TermBytes::of(triple).within(self.max_term_bytes)?;
                return Ok(Some(triple.clone()));
            }
        }
        Ok(None)
    }
}

impl TripleCursor for GraphCursor<'_> {
    type Error = OversizedTerm;

    async fn next(&mut self) -> Result<Option<Triple>, Self::Error> {
        self.pull()
    }
}

impl RdfRead for DocumentGraph {
    type Error = OversizedTerm;
    type Cursor<'a> = GraphCursor<'a>;

    async fn query(
        &self,
        pattern: Pattern,
        max_term_bytes: usize,
    ) -> Result<Self::Cursor<'_>, Self::Error> {
        Ok(self.matching(pattern, max_term_bytes))
    }
}

/// The largest content size of a triple's terms, in UTF-8 bytes.
struct TermBytes(usize);

impl TermBytes {
    fn of(triple: &Triple) -> Self {
        let subject = match triple.subject() {
            Subject::Iri(iri) => iri.as_str().len(),
            Subject::BlankNode(blank) => blank.label().len(),
            Subject::Extension(never) => match *never {},
        };
        let object = match triple.object() {
            Term::Iri(iri) => iri.as_str().len(),
            Term::BlankNode(blank) => blank.label().len(),
            Term::Literal(literal) => {
                literal.lexical().len() + literal.metadata().datatype().as_str().len()
            }
            Term::Triple(_) => usize::MAX,
            Term::Extension(never) => match *never {},
        };
        Self(subject.max(object).max(triple.predicate().as_str().len()))
    }

    fn within(self, limit: usize) -> Result<(), OversizedTerm> {
        if self.0 > limit {
            return Err(OversizedTerm {
                bytes: self.0,
                limit,
            });
        }
        Ok(())
    }
}
