use std::collections::{HashMap, HashSet};

use owl_structural_model::{
    Axiom, BlankNodeId, ObjectPropertyExpression, OwlLiteral, SubObjectPropertyExpression,
};

/// A chain whose final member lacks a range imposed on the superproperty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElChainRangeViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub chain_axiom: &'a Axiom<L, B>,
    pub range_axiom: &'a Axiom<L, B>,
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

/// Check the additional EL chain range restriction in OWL 2 Profiles §2.2.6.
///
/// Supply the complete, caller-owned axiom closure, including axioms from imports.
/// A range on a chain superproperty or any of its ancestors under explicit
/// simple subproperty axioms must also be imposed on the final chain member.
/// The same structural class expression must occur on a reachable property.
/// The check borrows its input; imports resolution and OWL 2 DL global
/// restrictions stay with the caller.
///
/// One work unit covers an axiom visit, a reachability edge, or a range
/// candidate inspection. This bounds the auxiliary index and search counts,
/// excluding the cost of hashing individual properties or comparing the
/// caller-owned class expressions. Exhaustion returns an error.
pub fn check_el_chain_ranges<L: Eq, B: Eq>(
    axioms: &[Axiom<L, B>],
    max_work: usize,
) -> Result<Option<ElChainRangeViolation<'_, L, B>>, ElChainRangeWorkLimit> {
    let mut budget = Budget {
        remaining: max_work,
        limit: max_work,
    };
    let mut supers = HashMap::new();
    let mut ranges = Vec::new();
    let mut chains = Vec::new();
    for axiom in axioms {
        budget.step()?;
        match axiom {
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Property(sub),
                super_property,
                ..
            } => supers
                .entry(sub)
                .or_insert_with(Vec::new)
                .push(super_property),
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Chain(chain),
                super_property,
                ..
            } => chains.push((
                axiom,
                chain.as_slice().last().expect("nonempty chain"),
                super_property,
            )),
            Axiom::ObjectPropertyRange {
                property, range, ..
            } => {
                ranges.push((axiom, property, range));
            }
            _ => {}
        }
    }

    for (chain_axiom, tail, super_property) in chains {
        if ranges.is_empty() {
            break;
        }
        let required_properties = reachable(super_property, &supers, &mut budget)?;
        let tail_properties = reachable(tail, &supers, &mut budget)?;
        for &(range_axiom, property, range) in &ranges {
            budget.step()?;
            if !required_properties.contains(property) {
                continue;
            }
            let mut imposed = false;
            for &(_, tail_property, tail_range) in &ranges {
                budget.step()?;
                if tail_properties.contains(tail_property) && tail_range == range {
                    imposed = true;
                    break;
                }
            }
            if !imposed {
                return Ok(Some(ElChainRangeViolation {
                    chain_axiom,
                    range_axiom,
                }));
            }
        }
    }
    Ok(None)
}

fn reachable<'a>(
    root: &'a ObjectPropertyExpression,
    supers: &HashMap<&'a ObjectPropertyExpression, Vec<&'a ObjectPropertyExpression>>,
    budget: &mut Budget,
) -> Result<HashSet<&'a ObjectPropertyExpression>, ElChainRangeWorkLimit> {
    let mut visited = HashSet::from([root]);
    let mut pending = vec![root];
    while let Some(property) = pending.pop() {
        if let Some(edges) = supers.get(property) {
            for &next in edges {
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
