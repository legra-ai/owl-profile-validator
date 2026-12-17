use std::collections::{HashMap, HashSet};

use owl_structural_model::{
    Axiom, BlankNodeId, ClassExpression, ObjectPropertyExpression, OwlLiteral,
    SubObjectPropertyExpression,
};

use crate::scan::{AxiomPosition, ClosureCheck};

/// A chain whose final member lacks a range imposed on the superproperty:
/// the positions of the chain axiom and of the range axiom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElChainRangeViolation {
    pub chain_axiom: AxiomPosition,
    pub range_axiom: AxiomPosition,
}

/// The check exhausted its caller-supplied work budget without a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElChainRangeWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for ElChainRangeWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "EL chain range check exceeded {} work units",
            self.limit
        )
    }
}

impl std::error::Error for ElChainRangeWorkLimit {}

/// Checks the additional EL chain range restriction in OWL 2 Profiles §2.2.6.
///
/// Scan the complete axiom closure, including axioms from imports.
/// A range on a chain superproperty or any of its ancestors under explicit
/// simple subproperty axioms must also be imposed on the final chain member.
/// The same structural class expression must occur on a reachable property.
/// Imports resolution and OWL 2 DL global restrictions stay with the caller.
///
/// State is indexed by property expressions: the explicit superproperty
/// edges, one (final member, superproperty) pair per distinct chain shape,
/// and one entry per distinct (property, range class expression). Range
/// expressions are compared structurally, so each distinct one is kept once
/// with the position of its first axiom; no axiom is retained.
///
/// One work unit covers an axiom visit, a reachability edge, or a range
/// candidate inspection. This bounds the auxiliary index and search counts,
/// excluding the cost of hashing individual properties or comparing the
/// class expressions. Exhaustion returns an error.
pub struct ElChainRanges<L = OwlLiteral, B = BlankNodeId> {
    budget: Budget,
    // bounded: distinct superproperty edges between property expressions.
    supers: HashMap<ObjectPropertyExpression, Vec<ObjectPropertyExpression>>,
    // bounded: one entry per distinct (property, range class expression).
    ranges: Vec<(
        AxiomPosition,
        ObjectPropertyExpression,
        ClassExpression<L, B>,
    )>,
    // bounded: one entry per distinct (final member, superproperty) pair.
    chains: Vec<(
        AxiomPosition,
        ObjectPropertyExpression,
        ObjectPropertyExpression,
    )>,
}

impl<L, B> ElChainRanges<L, B> {
    /// Allow at most `max_work` work units.
    #[must_use]
    pub fn new(max_work: usize) -> Self {
        Self {
            budget: Budget {
                remaining: max_work,
                limit: max_work,
            },
            supers: HashMap::new(),
            ranges: Vec::new(),
            chains: Vec::new(),
        }
    }
}

impl<L: Clone + Eq + Send + Sync, B: Clone + Eq + Send + Sync> ClosureCheck<Axiom<L, B>>
    for ElChainRanges<L, B>
{
    type Violation = ElChainRangeViolation;
    type Error = ElChainRangeWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        self.budget.step()?;
        match axiom {
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Property(sub),
                super_property,
                ..
            } => {
                let edges = self.supers.entry(sub.clone()).or_default();
                if !edges.contains(super_property) {
                    edges.push(super_property.clone());
                }
            }
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Chain(chain),
                super_property,
                ..
            } => {
                let tail = chain.as_slice().last().expect("nonempty chain");
                if !self
                    .chains
                    .iter()
                    .any(|(_, known, sup)| known == tail && sup == super_property)
                {
                    self.chains
                        .push((position, tail.clone(), super_property.clone()));
                }
            }
            Axiom::ObjectPropertyRange {
                property, range, ..
            } if !self
                .ranges
                .iter()
                .any(|(_, known, known_range)| known == property && known_range == range) =>
            {
                self.ranges
                    .push((position, property.clone(), range.clone()));
            }
            _ => {}
        }
        Ok(())
    }

    async fn finish(mut self) -> Result<Option<Self::Violation>, Self::Error> {
        let budget = &mut self.budget;
        for (chain_axiom, tail, super_property) in &self.chains {
            if self.ranges.is_empty() {
                break;
            }
            let required_properties = reachable(super_property, &self.supers, budget)?;
            let tail_properties = reachable(tail, &self.supers, budget)?;
            for (range_axiom, property, range) in &self.ranges {
                budget.step()?;
                if !required_properties.contains(property) {
                    continue;
                }
                let mut imposed = false;
                for (_, tail_property, tail_range) in &self.ranges {
                    budget.step()?;
                    if tail_properties.contains(tail_property) && tail_range == range {
                        imposed = true;
                        break;
                    }
                }
                if !imposed {
                    return Ok(Some(ElChainRangeViolation {
                        chain_axiom: *chain_axiom,
                        range_axiom: *range_axiom,
                    }));
                }
            }
        }
        Ok(None)
    }
}

fn reachable<'a>(
    root: &'a ObjectPropertyExpression,
    supers: &'a HashMap<ObjectPropertyExpression, Vec<ObjectPropertyExpression>>,
    budget: &mut Budget,
) -> Result<HashSet<&'a ObjectPropertyExpression>, ElChainRangeWorkLimit> {
    // bounded: property expressions of the closure vocabulary.
    let mut visited = HashSet::from([root]);
    let mut pending = vec![root];
    while let Some(property) = pending.pop() {
        if let Some(edges) = supers.get(property) {
            for next in edges {
                budget.step()?;
                if visited.insert(next) {
                    pending.push(next);
                }
            }
        }
    }
    Ok(visited)
}

struct Budget {
    remaining: usize,
    limit: usize,
}

impl Budget {
    fn step(&mut self) -> Result<(), ElChainRangeWorkLimit> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or(ElChainRangeWorkLimit { limit: self.limit })?;
        Ok(())
    }
}
