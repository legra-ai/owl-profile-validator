use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

use owl_structural_model::{Axiom, BlankNodeId, Individual, OwlLiteral};

/// Why the undirected anonymous-individual graph is not a forest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnonymousForestCondition {
    SelfLoop,
    Cycle,
}

/// The first positive object property assertion that closes a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnonymousForestViolation<'a, L = OwlLiteral, B = BlankNodeId> {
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
/// Supply anonymous identities standardized apart across ontologies. Only
/// positive object property assertions between two anonymous individuals
/// contribute edges. Each unordered pair is one edge, independently of
/// property identity, direction, and repetitions of input axioms.
/// Each axiom and each disjoint-set parent read consumes a visit. The check
/// retains borrowed vertices, visited pairs, and component state proportional to
/// the visited source. Parallel assertion counts and the constraint on
/// connections to named individuals require separate checks.
pub fn check_anonymous_individual_forest<L, B: Eq + Hash>(
    axioms: &[Axiom<L, B>],
    max_visits: usize,
) -> Result<Option<AnonymousForestViolation<'_, L, B>>, AnonymousForestWorkLimit> {
    let mut work = Work {
        remaining: max_visits,
        limit: AnonymousForestWorkLimit { limit: max_visits },
    };
    let mut vertices = HashMap::new();
    let mut pairs = HashSet::new();
    let mut components = Vec::<Component>::new();
    for axiom in axioms {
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
                axiom,
                condition: AnonymousForestCondition::SelfLoop,
            }));
        }
        let mut id = |individual| {
            *vertices.entry(individual).or_insert_with(|| {
                let index = components.len();
                components.push(Component {
                    parent: index,
                    size: 1,
                });
                index
            })
        };
        let first = id(source);
        let second = id(target);
        if !pairs.insert((first.min(second), first.max(second))) {
            continue;
        }
        let mut left = root(&components, first, &mut work)?;
        let mut right = root(&components, second, &mut work)?;
        if left == right {
            return Ok(Some(AnonymousForestViolation {
                axiom,
                condition: AnonymousForestCondition::Cycle,
            }));
        }
        if components[left].size < components[right].size {
            std::mem::swap(&mut left, &mut right);
        }
        components[right].parent = left;
        components[left].size += components[right].size;
    }
    Ok(None)
}

struct Work {
    remaining: usize,
    limit: AnonymousForestWorkLimit,
}

impl Work {
    fn visit(&mut self) -> Result<(), AnonymousForestWorkLimit> {
        self.remaining = self.remaining.checked_sub(1).ok_or(self.limit)?;
        Ok(())
    }
}

struct Component {
    parent: usize,
    size: usize,
}

fn root(
    components: &[Component],
    mut index: usize,
    work: &mut Work,
) -> Result<usize, AnonymousForestWorkLimit> {
    loop {
        work.visit()?;
        let parent = components[index].parent;
        if parent == index {
            return Ok(index);
        }
        index = parent;
    }
}
