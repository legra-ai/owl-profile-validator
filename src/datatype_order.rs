use std::collections::{HashMap, HashSet, hash_map::Entry};

use owl_structural_model::{Axiom, BlankNodeId, DataRange, OwlLiteral};

use crate::literal::owl_literal_datatype;

/// An edge back to an active datatype in the definition dependency path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatatypeDefinitionCycle<'a, B = BlankNodeId> {
    pub definition: &'a Axiom<OwlLiteral, B>,
    pub dependency: &'a str,
}

/// The caller's work budget was exhausted before a result was available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatatypeOrderWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for DatatypeOrderWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "datatype order check exceeded {} work units",
            self.limit
        )
    }
}

impl std::error::Error for DatatypeOrderWorkLimit {}

/// Check whether the datatype definitions admit the strict order required by
/// OWL 2 Structural Specification §11.2.
///
/// Supply the complete axiom closure, including imports. Dependencies include
/// named ranges, restricted base datatypes, and datatypes of literals inside
/// ranges. Duplicate definitions contribute all of their dependency edges.
/// Existence, uniqueness, and eligibility of datatype definitions are
/// separate constraints. The diagnostic borrows a definition and its
/// dependency on an ancestor in the depth-first search path.
///
/// The budget counts visits to axioms, range nodes and datatype occurrences,
/// and the roots and edges of the dependency graph. The auxiliary structures
/// borrow input and are bounded by this count.
pub fn check_datatype_definition_order<B>(
    axioms: &[Axiom<OwlLiteral, B>],
    max_work: usize,
) -> Result<Option<DatatypeDefinitionCycle<'_, B>>, DatatypeOrderWorkLimit> {
    let mut budget = Budget {
        remaining: max_work,
        limit: max_work,
    };
    let mut dependencies = HashMap::new();
    let mut roots = Vec::new();
    for axiom in axioms {
        budget.step()?;
        let Axiom::DatatypeDefinition {
            datatype, range, ..
        } = axiom
        else {
            continue;
        };
        let datatype = datatype.as_str();
        let outgoing = match dependencies.entry(datatype) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                roots.push(datatype);
                entry.insert(Vec::new())
            }
        };
        check_dependencies(range, &mut budget, |dependency| {
            outgoing.push((axiom, dependency))
        })?;
    }

    let mut completed = HashSet::new();
    let mut active = HashSet::new();
    let mut pending = Vec::new();
    for root in roots {
        budget.step()?;
        if completed.contains(root) {
            continue;
        }
        active.insert(root);
        pending.push((root, dependencies[root].iter()));
        while let Some((datatype, edges)) = pending.last_mut() {
            let Some(&(definition, dependency)) = edges.next() else {
                active.remove(*datatype);
                completed.insert(*datatype);
                pending.pop();
                continue;
            };
            budget.step()?;
            if active.contains(dependency) {
                return Ok(Some(DatatypeDefinitionCycle {
                    definition,
                    dependency,
                }));
            }
            if !completed.contains(dependency)
                && let Some(edges) = dependencies.get(dependency)
            {
                active.insert(dependency);
                pending.push((dependency, edges.iter()));
            }
        }
    }
    Ok(None)
}

fn check_dependencies<'a>(
    range: &'a DataRange,
    budget: &mut Budget,
    mut add: impl FnMut(&'a str),
) -> Result<(), DatatypeOrderWorkLimit> {
    let mut cursors = vec![std::slice::from_ref(range).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        budget.step()?;
        match range {
            DataRange::Datatype(datatype) => add(datatype.as_str()),
            DataRange::DataIntersectionOf(operands) | DataRange::DataUnionOf(operands) => {
                cursors.push(operands.iter());
            }
            DataRange::DataComplementOf(operand) => {
                cursors.push(std::slice::from_ref(operand.as_ref()).iter());
            }
            DataRange::DataOneOf(values) => {
                for value in values.iter() {
                    budget.step()?;
                    add(owl_literal_datatype(value));
                }
            }
            DataRange::DatatypeRestriction {
                datatype,
                restrictions,
            } => {
                add(datatype.as_str());
                for restriction in restrictions.iter() {
                    budget.step()?;
                    add(owl_literal_datatype(restriction.value()));
                }
            }
        }
    }
    Ok(())
}

struct Budget {
    remaining: usize,
    limit: usize,
}

impl Budget {
    fn step(&mut self) -> Result<(), DatatypeOrderWorkLimit> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or(DatatypeOrderWorkLimit { limit: self.limit })?;
        Ok(())
    }
}
