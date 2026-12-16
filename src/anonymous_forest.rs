use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

use owl_structural_model::{Axiom, BlankNodeId, Individual, OwlLiteral};

use crate::ontology_document::{DocumentId, OntologyDocument, ScopedAnonymous};

/// Why the undirected anonymous-individual graph is not a forest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnonymousForestCondition {
    SelfLoop,
    Cycle,
}

/// The first positive object property assertion that closes a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnonymousForestViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub document: DocumentId,
    pub axiom: &'a Axiom<L, B>,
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

/// Check the anonymous-individual forest clause of OWL 2 Structural
/// Specification §11.2 on a complete axiom closure, including imports.
/// Supply one [`OntologyDocument`] per ontology in the closure. Node IDs are
/// scoped per document (§5.6.2), so equal IDs in two documents are distinct
/// vertices. Only
/// positive object property assertions between two anonymous individuals
/// contribute edges. Each unordered pair is one edge, independently of
/// property identity, direction, and repetitions of input axioms.
/// Each axiom and each disjoint-set parent read consumes a visit. The check
/// retains borrowed vertices, visited pairs, and component state proportional to
/// the visited source. Parallel assertion counts and the constraint on
/// connections to named individuals require separate checks.
pub fn check_anonymous_individual_forest<'a, L, B: Eq + Hash>(
    documents: &[OntologyDocument<'a, L, B>],
    max_visits: usize,
) -> Result<Option<AnonymousForestViolation<'a, L, B>>, AnonymousForestWorkLimit> {
    let mut work = Work::new(max_visits, AnonymousForestWorkLimit { limit: max_visits });
    let mut forest = Forest::new();
    let mut pairs = HashSet::new();
    for (document, axiom) in OntologyDocument::scoped(documents) {
        work.visit()?;
        let Axiom::ObjectPropertyAssertion {
            source: Individual::Anonymous(source),
            target: Individual::Anonymous(target),
            ..
        } = axiom
        else {
            continue;
        };
        if source == target {
            return Ok(Some(AnonymousForestViolation {
                document,
                axiom,
                condition: AnonymousForestCondition::SelfLoop,
            }));
        }
        let first = forest.vertex(ScopedAnonymous::new(document, source));
        let second = forest.vertex(ScopedAnonymous::new(document, target));
        if pairs.insert(ordered_pair(first, second)) && !forest.link(first, second, &mut work)? {
            return Ok(Some(AnonymousForestViolation {
                document,
                axiom,
                condition: AnonymousForestCondition::Cycle,
            }));
        }
    }
    Ok(None)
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

/// Disjoint sets over document-scoped anonymous individuals.
pub(crate) struct Forest<'a, B> {
    // bounded: one entry per distinct anonymous individual of the closure.
    ids: HashMap<ScopedAnonymous<'a, B>, usize>,
    vertices: Vec<Vertex<'a, B>>,
}

struct Vertex<'a, B> {
    individual: ScopedAnonymous<'a, B>,
    parent: usize,
    size: usize,
}

impl<'a, B: Eq + Hash> Forest<'a, B> {
    pub(crate) fn new() -> Self {
        Self {
            ids: HashMap::new(),
            vertices: Vec::new(),
        }
    }

    pub(crate) fn vertex(&mut self, individual: ScopedAnonymous<'a, B>) -> usize {
        *self.ids.entry(individual).or_insert_with(|| {
            let index = self.vertices.len();
            self.vertices.push(Vertex {
                individual,
                parent: index,
                size: 1,
            });
            index
        })
    }

    pub(crate) fn individuals(&self) -> impl ExactSizeIterator<Item = ScopedAnonymous<'a, B>> + '_ {
        self.vertices.iter().map(|vertex| vertex.individual)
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
