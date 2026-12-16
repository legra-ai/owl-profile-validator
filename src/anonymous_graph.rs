use std::{
    collections::{HashMap, hash_map::Entry},
    hash::Hash,
};

use owl_structural_model::{
    Annotation, Axiom, BlankNodeId, Individual, ObjectPropertyExpression, OwlLiteral,
};

use crate::annotation_identity::equal_annotation_sets;
use crate::anonymous_forest::{
    AnonymousForestCondition, AnonymousForestViolation, Forest, Work, ordered_pair,
};
use crate::ontology_document::{DocumentId, OntologyDocument, ScopedAnonymous};

/// A failing OWL 2 DL §11.2 anonymous-individual graph condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnonymousGraphViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    Forest(AnonymousForestViolation<'a, L, B>),
    ParallelAssertions {
        first: &'a Axiom<L, B>,
        second: &'a Axiom<L, B>,
    },
    NamedAttachments {
        /// Two distinct assertions per member of the failing tree.
        component: Vec<NamedAttachmentWitness<'a, L, B>>,
    },
}

/// The first two distinct named attachments for one anonymous individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedAttachmentWitness<'a, L = OwlLiteral, B = BlankNodeId> {
    pub individual: ScopedAnonymous<'a, B>,
    pub first: &'a Axiom<L, B>,
    pub second: &'a Axiom<L, B>,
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

/// Check the forest, parallel assertion and named attachment clauses of OWL
/// 2 Structural Specification §11.2 in one scan of the complete axiom closure.
/// Supply one [`OntologyDocument`] per ontology; node IDs are scoped per
/// document (§5.6.2), so equal IDs in two documents never share a vertex,
/// edge or attachment. The axiom
/// closure is a structural set, so repeating the same assertion does not add
/// an edge or attachment. Distinct annotation sets distinguish assertions.
/// Individual and literal identity follow the supplied model's equality.
///
/// The budget counts each input axiom, disjoint-set parent read, annotation
/// visited during structural comparison, and final vertex visit. Named
/// attachment counts saturate at two per anonymous vertex. Isolated vertices
/// without attachments satisfy the named attachment rule. The separate
/// anonymous-operand prohibitions do not belong to this graph check.
pub fn check_anonymous_individual_graph<'a, L: Eq + Hash, B: Eq + Hash>(
    documents: &[OntologyDocument<'a, L, B>],
    max_visits: usize,
) -> Result<Option<AnonymousGraphViolation<'a, L, B>>, AnonymousGraphWorkLimit> {
    let mut work = Work::new(max_visits, AnonymousGraphWorkLimit { limit: max_visits });
    let mut forest = Forest::new();
    let mut edges = HashMap::<_, Assertion<'_, L, B>>::new();
    let mut attachments = HashMap::<_, Attachments<'_, L, B>>::new();
    for (document, axiom) in OntologyDocument::scoped(documents) {
        work.visit()?;
        let Axiom::ObjectPropertyAssertion {
            property,
            source,
            target,
            annotations,
        } = axiom
        else {
            continue;
        };
        let assertion = Assertion {
            axiom,
            property,
            source,
            target,
            annotations: annotations.as_slice(),
        };
        match (source, target) {
            (Individual::Anonymous(left), Individual::Anonymous(right)) => {
                if left == right {
                    return Ok(Some(forest_violation(
                        document,
                        axiom,
                        AnonymousForestCondition::SelfLoop,
                    )));
                }
                let left = forest.vertex(ScopedAnonymous::new(document, left));
                let right = forest.vertex(ScopedAnonymous::new(document, right));
                match edges.entry(ordered_pair(left, right)) {
                    Entry::Occupied(edge) => {
                        let first = edge.get();
                        if !first.same(&assertion, &mut work)? {
                            return Ok(Some(AnonymousGraphViolation::ParallelAssertions {
                                first: first.axiom,
                                second: axiom,
                            }));
                        }
                    }
                    Entry::Vacant(edge) => {
                        if !forest.link(left, right, &mut work)? {
                            return Ok(Some(forest_violation(
                                document,
                                axiom,
                                AnonymousForestCondition::Cycle,
                            )));
                        }
                        edge.insert(assertion);
                    }
                }
            }
            (Individual::Anonymous(individual), Individual::Named(_))
            | (Individual::Named(_), Individual::Anonymous(individual)) => {
                match attachments.entry(forest.vertex(ScopedAnonymous::new(document, individual))) {
                    Entry::Vacant(slot) => {
                        slot.insert(Attachments {
                            first: assertion,
                            second: None,
                        });
                    }
                    Entry::Occupied(mut slot) => {
                        let count = slot.get_mut();
                        if count.second.is_none() && !count.first.same(&assertion, &mut work)? {
                            count.second = Some(axiom);
                        }
                    }
                }
            }
            (Individual::Named(_), Individual::Named(_)) => {}
        }
    }
    let mut components: Vec<_> = (0..forest.individuals().len())
        .map(|_| Some(Vec::new()))
        .collect();
    for (index, individual) in forest.individuals().enumerate() {
        work.visit()?;
        let root = forest.root(index, &mut work)?;
        if let Some(count) = attachments.get(&index)
            && let Some(second) = count.second
        {
            if let Some(component) = &mut components[root] {
                component.push(NamedAttachmentWitness {
                    individual,
                    first: count.first.axiom,
                    second,
                });
            }
        } else {
            components[root] = None;
        }
    }
    Ok(components
        .into_iter()
        .flatten()
        .find(|component| !component.is_empty())
        .map(|component| AnonymousGraphViolation::NamedAttachments { component }))
}

fn forest_violation<L, B>(
    document: DocumentId,
    axiom: &Axiom<L, B>,
    condition: AnonymousForestCondition,
) -> AnonymousGraphViolation<'_, L, B> {
    AnonymousGraphViolation::Forest(AnonymousForestViolation {
        document,
        axiom,
        condition,
    })
}

struct Attachments<'a, L, B> {
    first: Assertion<'a, L, B>,
    second: Option<&'a Axiom<L, B>>,
}

struct Assertion<'a, L, B> {
    axiom: &'a Axiom<L, B>,
    property: &'a ObjectPropertyExpression,
    source: &'a Individual<B>,
    target: &'a Individual<B>,
    annotations: &'a [Annotation<L, B>],
}

impl<L: Eq + Hash, B: Eq + Hash> Assertion<'_, L, B> {
    fn same(
        &self,
        other: &Self,
        work: &mut Work<AnonymousGraphWorkLimit>,
    ) -> Result<bool, AnonymousGraphWorkLimit> {
        if self.property != other.property
            || self.source != other.source
            || self.target != other.target
        {
            return Ok(false);
        }
        equal_annotation_sets(self.annotations, other.annotations, work)
    }
}
