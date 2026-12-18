use std::collections::{HashMap, HashSet};

use owl_structural_model::{Axiom, DataRange, OwlLiteral};

use crate::{
    literal::owl_literal_datatype,
    scan::{AxiomPosition, ClosureCheck},
    vocabulary_iri::VocabularyIri,
};

/// An edge back to an active datatype in the definition dependency path:
/// the definition of `datatype` at `definition` depends on `dependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatatypeDefinitionCycle {
    pub definition: AxiomPosition,
    pub datatype: VocabularyIri,
    pub dependency: VocabularyIri,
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

/// Checks whether the datatype definitions admit the strict order required
/// by OWL 2 Structural Specification §11.2.
///
/// Scan the complete axiom closure, including imports. Dependencies include
/// named ranges, restricted base datatypes, and datatypes of literals inside
/// ranges. Duplicate definitions contribute all of their dependency edges.
/// Existence, uniqueness, and eligibility of datatype definitions are
/// separate constraints. The diagnostic names a definition and its
/// dependency on an ancestor in the depth-first search path.
///
/// State is the dependency graph over the datatype vocabulary: one edge per
/// distinct (defined datatype, dependency) pair, with the position of the
/// first definition contributing it. The budget counts visits to axioms,
/// range nodes and datatype occurrences, and the roots and edges of the
/// dependency graph.
pub struct DatatypeDefinitionOrder {
    budget: Budget,
    // bounded: one adjacency list per defined datatype IRI, holding at most
    // one edge per distinct dependency IRI.
    dependencies: HashMap<VocabularyIri, Vec<(AxiomPosition, VocabularyIri)>>,
    // bounded: one root per defined datatype IRI, in first-definition order.
    roots: Vec<VocabularyIri>,
}

impl DatatypeDefinitionOrder {
    /// Allow at most `max_work` work units.
    #[must_use]
    pub fn new(max_work: usize) -> Self {
        Self {
            budget: Budget {
                remaining: max_work,
                limit: max_work,
            },
            dependencies: HashMap::new(),
            roots: Vec::new(),
        }
    }
}

impl<B: Send + Sync> ClosureCheck<Axiom<OwlLiteral, B>> for DatatypeDefinitionOrder {
    type Violation = DatatypeDefinitionCycle;
    type Error = DatatypeOrderWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<OwlLiteral, B>,
    ) -> Result<(), Self::Error> {
        self.budget.step()?;
        let Axiom::DatatypeDefinition {
            datatype, range, ..
        } = axiom
        else {
            return Ok(());
        };
        let datatype = datatype.as_str();
        if !self.dependencies.contains_key(datatype) {
            self.roots.push(VocabularyIri::copied(datatype));
            self.dependencies
                .insert(VocabularyIri::copied(datatype), Vec::new());
        }
        let outgoing = self.dependencies.get_mut(datatype).expect("indexed above");
        check_dependencies(range, &mut self.budget, |dependency| {
            if outgoing
                .iter()
                .all(|(_, known)| known.as_str() != dependency)
            {
                outgoing.push((position, VocabularyIri::copied(dependency)));
            }
        })
    }

    async fn finish(mut self) -> Result<Option<Self::Violation>, Self::Error> {
        let budget = &mut self.budget;
        let dependencies = &self.dependencies;
        // bounded: depth-first search state holds datatype IRIs only.
        let mut completed = HashSet::new();
        let mut active = HashSet::new();
        let mut pending = Vec::new();
        for root in &self.roots {
            budget.step()?;
            if completed.contains(root) {
                continue;
            }
            active.insert(root);
            pending.push((root, dependencies[root].iter()));
            while let Some((datatype, edges)) = pending.last_mut() {
                let Some((definition, dependency)) = edges.next() else {
                    active.remove(*datatype);
                    completed.insert(*datatype);
                    pending.pop();
                    continue;
                };
                budget.step()?;
                if active.contains(dependency) {
                    return Ok(Some(DatatypeDefinitionCycle {
                        definition: *definition,
                        datatype: (*datatype).clone(),
                        dependency: dependency.clone(),
                    }));
                }
                if !completed.contains(dependency)
                    && let Some((key, edges)) = dependencies.get_key_value(dependency)
                {
                    active.insert(key);
                    pending.push((key, edges.iter()));
                }
            }
        }
        Ok(None)
    }
}

fn check_dependencies(
    range: &DataRange,
    budget: &mut Budget,
    mut add: impl FnMut(&str),
) -> Result<(), DatatypeOrderWorkLimit> {
    let mut cursors = vec![std::slice::from_ref(range).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        budget.step()?;
        match range {
            DataRange::Datatype(datatype) | DataRange::NaryDatatype { datatype, .. } => {
                add(datatype.as_str());
            }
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
