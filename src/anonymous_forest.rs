use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

use owl_structural_model::{Axiom, Individual};

use crate::{
    ontology_document::{
        DocumentId, DocumentScanError, DocumentSequence, DocumentStep, ScopedAxiom,
    },
    scan::{AxiomPosition, ClosureCheck},
};

/// Why the undirected anonymous-individual graph is not a forest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnonymousForestCondition {
    SelfLoop,
    Cycle,
}

/// The first positive object property assertion that closes a cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousForestViolation {
    pub document: DocumentId,
    pub position: AxiomPosition,
    pub condition: AnonymousForestCondition,
}

/// The check could not complete within the axiom and parent-visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousForestWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnonymousForestWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "anonymous forest check exceeded {} axiom and parent visits",
            self.limit
        )
    }
}

impl std::error::Error for AnonymousForestWorkLimit {}

/// Checks the anonymous-individual forest clause of OWL 2 Structural
/// Specification §11.2 on a complete axiom closure, including imports.
///
/// Scan the closure as [`ScopedAxiom`]s with each document's axioms
/// contiguous. Node IDs are scoped per document (§5.6.2), so equal IDs in
/// two documents are distinct vertices, and the check drops a document's
/// state when the stream moves on to the next document. A document that
/// reappears later is an error. Only positive object property assertions
/// between two anonymous individuals contribute edges. Each unordered pair
/// is one edge, independently of property identity, direction, and
/// repetitions of input axioms. Each axiom and each disjoint-set parent read
/// consumes a visit.
///
/// Anonymous individuals scale with the data, not the vocabulary: the
/// disjoint sets hold one vertex per anonymous individual of the current
/// document and one pair per accepted edge, which a forest keeps below the
/// vertex count. Parallel assertion counts and the constraint on connections
/// to named individuals require separate checks.
pub struct AnonymousIndividualForest<B> {
    work: Work<AnonymousForestWorkLimit>,
    documents: DocumentSequence,
    forest: Forest<B>,
    // bounded: one pair per accepted forest edge of the current document,
    // fewer than its anonymous individuals.
    pairs: HashSet<(usize, usize)>,
    found: Option<AnonymousForestViolation>,
}

impl<B> AnonymousIndividualForest<B> {
    /// Allow at most `max_visits` axiom and parent visits.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self {
            work: Work::new(max_visits, AnonymousForestWorkLimit { limit: max_visits }),
            documents: DocumentSequence::default(),
            forest: Forest::new(),
            pairs: HashSet::new(),
            found: None,
        }
    }
}

impl<L: Send + Sync, B: Clone + Eq + Hash + Send + Sync> ClosureCheck<ScopedAxiom<L, B>>
    for AnonymousIndividualForest<B>
{
    type Violation = AnonymousForestViolation;
    type Error = DocumentScanError<AnonymousForestWorkLimit>;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        scoped: &ScopedAxiom<L, B>,
    ) -> Result<(), Self::Error> {
        if let DocumentStep::Next { .. } = self.documents.enter(scoped.document())? {
            self.forest = Forest::new();
            self.pairs.clear();
        }
        self.work.visit().map_err(DocumentScanError::WorkLimit)?;
        let Axiom::ObjectPropertyAssertion {
            source: Individual::Anonymous(source),
            target: Individual::Anonymous(target),
            ..
        } = scoped.axiom()
        else {
            return Ok(());
        };
        let violation = |condition| AnonymousForestViolation {
            document: scoped.document(),
            position,
            condition,
        };
        if source == target {
            self.found = Some(violation(AnonymousForestCondition::SelfLoop));
            return Ok(());
        }
        let first = self.forest.vertex(source);
        let second = self.forest.vertex(target);
        if self.pairs.insert(ordered_pair(first, second))
            && !self
                .forest
                .link(first, second, &mut self.work)
                .map_err(DocumentScanError::WorkLimit)?
        {
            self.found = Some(violation(AnonymousForestCondition::Cycle));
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

pub(crate) fn ordered_pair(first: usize, second: usize) -> (usize, usize) {
    (first.min(second), first.max(second))
}

pub(crate) struct Work<E> {
    remaining: usize,
    limit: E,
}

impl<E: Copy> Work<E> {
    pub(crate) fn new(remaining: usize, limit: E) -> Self {
        Self { remaining, limit }
    }

    pub(crate) fn visit(&mut self) -> Result<(), E> {
        self.remaining = self.remaining.checked_sub(1).ok_or(self.limit)?;
        Ok(())
    }
}

/// Disjoint sets over the anonymous individuals of one document.
pub(crate) struct Forest<B> {
    // bounded: one entry per distinct anonymous individual of the current
    // document; scales with the data, not the vocabulary.
    ids: HashMap<B, usize>,
    vertices: Vec<Vertex<B>>,
}

struct Vertex<B> {
    individual: B,
    parent: usize,
    size: usize,
}

impl<B> Forest<B> {
    pub(crate) fn new() -> Self {
        Self {
            ids: HashMap::new(),
            vertices: Vec::new(),
        }
    }
}

impl<B: Clone + Eq + Hash> Forest<B> {
    pub(crate) fn vertex(&mut self, individual: &B) -> usize {
        if let Some(&index) = self.ids.get(individual) {
            return index;
        }
        let index = self.vertices.len();
        self.ids.insert(individual.clone(), index);
        self.vertices.push(Vertex {
            individual: individual.clone(),
            parent: index,
            size: 1,
        });
        index
    }

    pub(crate) fn individuals(&self) -> impl ExactSizeIterator<Item = &B> + '_ {
        self.vertices.iter().map(|vertex| &vertex.individual)
    }

    /// Link two components if distinct. False means the edge closes a cycle.
    pub(crate) fn link<E: Copy>(
        &mut self,
        first: usize,
        second: usize,
        work: &mut Work<E>,
    ) -> Result<bool, E> {
        let mut left = self.root(first, work)?;
        let mut right = self.root(second, work)?;
        if left == right {
            return Ok(false);
        }
        if self.vertices[left].size < self.vertices[right].size {
            std::mem::swap(&mut left, &mut right);
        }
        self.vertices[right].parent = left;
        self.vertices[left].size += self.vertices[right].size;
        Ok(true)
    }

    pub(crate) fn root<E: Copy>(&self, mut index: usize, work: &mut Work<E>) -> Result<usize, E> {
        loop {
            work.visit()?;
            let parent = self.vertices[index].parent;
            if parent == index {
                return Ok(index);
            }
            index = parent;
        }
    }
}
