use std::{
    collections::{HashMap, hash_map::Entry},
    hash::Hash,
};

use owl_structural_model::{
    Axiom, AxiomAnnotations, Individual, ObjectPropertyExpression, OwlLiteral,
};

use crate::{
    annotation_identity::equal_annotation_sets,
    anonymous_forest::{
        AnonymousForestCondition, AnonymousForestViolation, Forest, Work, ordered_pair,
    },
    ontology_document::{
        DocumentId, DocumentScanError, DocumentSequence, DocumentStep, ScopedAnonymous, ScopedAxiom,
    },
    scan::{AxiomPosition, ClosureCheck},
};

/// A failing OWL 2 DL §11.2 anonymous-individual graph condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnonymousGraphViolation<B> {
    Forest(AnonymousForestViolation),
    ParallelAssertions {
        document: DocumentId,
        first: AxiomPosition,
        second: AxiomPosition,
    },
    /// Every member of one tree has two distinct named attachments.
    NamedAttachments {
        /// The witness of the tree's first member, in order of appearance.
        witness: NamedAttachmentWitness<B>,
        /// How many anonymous individuals the tree has.
        members: usize,
    },
}

/// The first two distinct named attachments for one anonymous individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAttachmentWitness<B> {
    pub individual: ScopedAnonymous<B>,
    pub first: AxiomPosition,
    pub second: AxiomPosition,
}

/// The anonymous graph check exhausted the caller's visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousGraphWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnonymousGraphWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "anonymous graph check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for AnonymousGraphWorkLimit {}

/// Checks the forest, parallel assertion and named attachment clauses of OWL
/// 2 Structural Specification §11.2 in one scan of the complete axiom closure.
///
/// Scan the closure as [`ScopedAxiom`]s with each document's axioms
/// contiguous; a document that reappears later is an error. Node IDs are
/// scoped per document (§5.6.2), so equal IDs in two documents never share a
/// vertex, edge or attachment, and each document is judged — including its
/// named attachments — when the stream moves on to the next one. The axiom
/// closure is a structural set, so repeating the same assertion does not add
/// an edge or attachment. Distinct annotation sets distinguish assertions.
/// Individual and literal identity follow the supplied model's equality.
///
/// Anonymous individuals scale with the data, not the vocabulary. To
/// recognise repeated and parallel assertions the check keeps, for the
/// current document only, the first assertion of each forest edge and the
/// first named attachment of each anonymous individual until its second
/// arrives. The budget counts each input axiom, disjoint-set parent read,
/// annotation visited during structural comparison, and final vertex visit.
/// Isolated vertices without attachments satisfy the named attachment rule.
/// The separate anonymous-operand prohibitions do not belong to this check.
pub struct AnonymousIndividualGraph<L = OwlLiteral, B = owl_structural_model::BlankNodeId> {
    work: Work<AnonymousGraphWorkLimit>,
    documents: DocumentSequence,
    graph: DocumentGraph<L, B>,
    found: Option<AnonymousGraphViolation<B>>,
}

impl<L, B> AnonymousIndividualGraph<L, B> {
    /// Allow at most `max_visits` visits.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self {
            work: Work::new(max_visits, AnonymousGraphWorkLimit { limit: max_visits }),
            documents: DocumentSequence::default(),
            graph: DocumentGraph::new(),
            found: None,
        }
    }
}

type GraphError = DocumentScanError<AnonymousGraphWorkLimit>;

impl<L: Clone + Eq + Hash + Send + Sync, B: Clone + Eq + Hash + Send + Sync>
    ClosureCheck<ScopedAxiom<L, B>> for AnonymousIndividualGraph<L, B>
{
    type Violation = AnonymousGraphViolation<B>;
    type Error = GraphError;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        scoped: &ScopedAxiom<L, B>,
    ) -> Result<(), Self::Error> {
        if let DocumentStep::Next {
            closed: Some(closed),
        } = self.documents.enter(scoped.document())?
        {
            let graph = std::mem::replace(&mut self.graph, DocumentGraph::new());
            self.found = graph.named_attachments(closed, &mut self.work)?;
            if self.found.is_some() {
                return Ok(());
            }
        }
        self.work.visit().map_err(DocumentScanError::WorkLimit)?;
        self.found =
            self.graph
                .observe(scoped.document(), position, scoped.axiom(), &mut self.work)?;
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.found.is_some()
    }

    async fn finish(mut self) -> Result<Option<Self::Violation>, Self::Error> {
        if self.found.is_some() {
            return Ok(self.found);
        }
        match self.documents.current() {
            Some(document) => self.graph.named_attachments(document, &mut self.work),
            None => Ok(None),
        }
    }
}

/// The anonymous-individual graph of one document.
struct DocumentGraph<L, B> {
    forest: Forest<B>,
    // bounded: one first assertion per forest edge of the current document,
    // fewer than its anonymous individuals.
    edges: HashMap<(usize, usize), Assertion<L, B>>,
    // bounded: one entry per attached anonymous individual of the document.
    attachments: HashMap<usize, Attachments<L, B>>,
}

enum Attachments<L, B> {
    One(Box<Assertion<L, B>>),
    Two {
        first: AxiomPosition,
        second: AxiomPosition,
    },
}

/// The structural identity of a positive object property assertion.
struct Assertion<L, B> {
    position: AxiomPosition,
    property: ObjectPropertyExpression,
    source: Individual<B>,
    target: Individual<B>,
    annotations: AxiomAnnotations<L, B>,
}

impl<L, B> DocumentGraph<L, B> {
    fn new() -> Self {
        Self {
            forest: Forest::new(),
            edges: HashMap::new(),
            attachments: HashMap::new(),
        }
    }
}

impl<L: Clone + Eq + Hash, B: Clone + Eq + Hash> DocumentGraph<L, B> {
    fn observe(
        &mut self,
        document: DocumentId,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
        work: &mut Work<AnonymousGraphWorkLimit>,
    ) -> Result<Option<AnonymousGraphViolation<B>>, GraphError> {
        let Axiom::ObjectPropertyAssertion {
            property,
            source,
            target,
            annotations,
        } = axiom
        else {
            return Ok(None);
        };
        let assertion = || Assertion {
            position,
            property: property.clone(),
            source: source.clone(),
            target: target.clone(),
            annotations: annotations.clone(),
        };
        let forest = |condition| {
            Some(AnonymousGraphViolation::Forest(AnonymousForestViolation {
                document,
                position,
                condition,
            }))
        };
        let limit = DocumentScanError::WorkLimit;
        match (source, target) {
            (Individual::Anonymous(left), Individual::Anonymous(right)) => {
                if left == right {
                    return Ok(forest(AnonymousForestCondition::SelfLoop));
                }
                let left = self.forest.vertex(left);
                let right = self.forest.vertex(right);
                match self.edges.entry(ordered_pair(left, right)) {
                    Entry::Occupied(edge) => {
                        let first = edge.get();
                        if !first
                            .same(property, source, target, annotations, work)
                            .map_err(limit)?
                        {
                            return Ok(Some(AnonymousGraphViolation::ParallelAssertions {
                                document,
                                first: first.position,
                                second: position,
                            }));
                        }
                    }
                    Entry::Vacant(edge) => {
                        if !self.forest.link(left, right, work).map_err(limit)? {
                            return Ok(forest(AnonymousForestCondition::Cycle));
                        }
                        edge.insert(assertion());
                    }
                }
            }
            (Individual::Anonymous(individual), Individual::Named(_))
            | (Individual::Named(_), Individual::Anonymous(individual)) => {
                match self.attachments.entry(self.forest.vertex(individual)) {
                    Entry::Vacant(slot) => {
                        slot.insert(Attachments::One(Box::new(assertion())));
                    }
                    Entry::Occupied(mut slot) => {
                        if let Attachments::One(first) = slot.get()
                            && !first
                                .same(property, source, target, annotations, work)
                                .map_err(limit)?
                        {
                            let first = first.position;
                            slot.insert(Attachments::Two {
                                first,
                                second: position,
                            });
                        }
                    }
                }
            }
            (Individual::Named(_), Individual::Named(_)) => {}
        }
        Ok(None)
    }

    /// The first tree of this document whose every member has two distinct
    /// named attachments.
    fn named_attachments(
        &self,
        document: DocumentId,
        work: &mut Work<AnonymousGraphWorkLimit>,
    ) -> Result<Option<AnonymousGraphViolation<B>>, GraphError> {
        let limit = DocumentScanError::WorkLimit;
        // bounded: one slot per anonymous individual of this document.
        let mut components: Vec<Option<(Option<NamedAttachmentWitness<B>>, usize)>> =
            (0..self.forest.individuals().len())
                .map(|_| Some((None, 0)))
                .collect();
        for (index, individual) in self.forest.individuals().enumerate() {
            work.visit().map_err(limit)?;
            let root = self.forest.root(index, work).map_err(limit)?;
            if let Some(Attachments::Two { first, second }) = self.attachments.get(&index) {
                if let Some((witness, members)) = &mut components[root] {
                    *members += 1;
                    witness.get_or_insert_with(|| NamedAttachmentWitness {
                        individual: ScopedAnonymous {
                            document,
                            node: individual.clone(),
                        },
                        first: *first,
                        second: *second,
                    });
                }
            } else {
                components[root] = None;
            }
        }
        Ok(components
            .into_iter()
            .flatten()
            .find_map(|(witness, members)| {
                witness
                    .map(|witness| AnonymousGraphViolation::NamedAttachments { witness, members })
            }))
    }
}

impl<L: Eq + Hash, B: Eq + Hash> Assertion<L, B> {
    fn same(
        &self,
        property: &ObjectPropertyExpression,
        source: &Individual<B>,
        target: &Individual<B>,
        annotations: &AxiomAnnotations<L, B>,
        work: &mut Work<AnonymousGraphWorkLimit>,
    ) -> Result<bool, AnonymousGraphWorkLimit> {
        if &self.property != property || &self.source != source || &self.target != target {
            return Ok(false);
        }
        equal_annotation_sets(self.annotations.as_slice(), annotations.as_slice(), work)
    }
}
