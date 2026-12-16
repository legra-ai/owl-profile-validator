//! The OWL 2 DL object property dependency relation of Structural
//! Specification §11.1, indexed over the property vocabulary.

use std::collections::{HashMap, hash_map::Entry};

use owl_structural_model::{Axiom, ObjectPropertyExpression, SubObjectPropertyExpression};

/// The check exhausted its caller-supplied work budget without a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropertyHierarchyWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for PropertyHierarchyWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "object property hierarchy check exceeded {} work units",
            self.limit
        )
    }
}

impl std::error::Error for PropertyHierarchyWorkLimit {}

/// Caller-supplied work allowance shared by the property hierarchy checks.
pub(crate) struct WorkBudget {
    remaining: usize,
    limit: usize,
}

impl WorkBudget {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            remaining: limit,
            limit,
        }
    }

    pub(crate) fn step(&mut self) -> Result<(), PropertyHierarchyWorkLimit> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or(PropertyHierarchyWorkLimit { limit: self.limit })?;
        Ok(())
    }
}

/// A dense index of an object property expression: a named property and its
/// polarity. `INV(INV(P))` normalises to `P` by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PropertyNode(usize);

impl PropertyNode {
    fn new(property: usize, inverse: bool) -> Self {
        Self(property * 2 + usize::from(inverse))
    }

    pub(crate) fn inverse(self) -> Self {
        Self(self.0 ^ 1)
    }

    pub(crate) fn from_index(index: usize) -> Self {
        Self(index)
    }

    pub(crate) fn index(self) -> usize {
        self.0
    }
}

/// Interns the named object properties of the axiom closure.
#[derive(Default)]
pub(crate) struct PropertyVocabulary<'a> {
    // bounded: one entry per distinct object property IRI in the closure.
    properties: HashMap<&'a str, usize>,
}

impl<'a> PropertyVocabulary<'a> {
    pub(crate) fn intern(&mut self, expression: &'a ObjectPropertyExpression) -> PropertyNode {
        let (iri, inverse) = Self::parts(expression);
        let next = self.properties.len();
        let property = match self.properties.entry(iri) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => *entry.insert(next),
        };
        PropertyNode::new(property, inverse)
    }

    pub(crate) fn lookup(&self, expression: &ObjectPropertyExpression) -> Option<PropertyNode> {
        let (iri, inverse) = Self::parts(expression);
        let property = *self.properties.get(iri)?;
        Some(PropertyNode::new(property, inverse))
    }

    /// The named property `iri`, if it occurs in the closure.
    pub(crate) fn lookup_iri(&self, iri: &str) -> Option<PropertyNode> {
        let property = *self.properties.get(iri)?;
        Some(PropertyNode::new(property, false))
    }

    pub(crate) fn node_count(&self) -> usize {
        self.properties.len() * 2
    }

    fn parts(expression: &ObjectPropertyExpression) -> (&str, bool) {
        match expression {
            ObjectPropertyExpression::Named(iri) => (iri.as_str(), false),
            ObjectPropertyExpression::InverseOf(iri) => (iri.as_str(), true),
        }
    }
}

/// The relation `→` of §11.1: `A → B` when `B` depends on `A` through
/// subproperty, equivalence, inverse or symmetry axioms, closed under
/// `INV(A) → INV(B)`.
#[derive(Default)]
pub(crate) struct PropertyHierarchy<'a> {
    pub(crate) vocabulary: PropertyVocabulary<'a>,
    // bounded: one adjacency list per property node holding distinct edges,
    // so at most (2V)^2 entries for V property IRIs, independent of how many
    // axioms repeat them; class and assertion axioms contribute nothing.
    successors: Vec<Vec<PropertyNode>>,
}

impl<'a> PropertyHierarchy<'a> {
    /// Record the dependency edges contributed by one axiom, if any.
    pub(crate) fn record<L, B>(
        &mut self,
        axiom: &'a Axiom<L, B>,
        budget: &mut WorkBudget,
    ) -> Result<(), PropertyHierarchyWorkLimit> {
        match axiom {
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Property(sub),
                super_property,
                ..
            } => self.depend(sub, super_property, budget),
            Axiom::EquivalentObjectProperties { properties, .. } => {
                for pair in properties.as_slice().windows(2) {
                    self.depend(&pair[0], &pair[1], budget)?;
                    self.depend(&pair[1], &pair[0], budget)?;
                }
                Ok(())
            }
            Axiom::InverseObjectProperties { properties, .. } => {
                let [first, second] = properties.as_slice() else {
                    unreachable!("an unordered pair has two operands")
                };
                let first = self.vocabulary.intern(first);
                let second = self.vocabulary.intern(second).inverse();
                self.link(first, second, budget)?;
                self.link(second, first, budget)
            }
            Axiom::SymmetricObjectProperty { property, .. } => {
                let node = self.vocabulary.intern(property);
                self.link(node, node.inverse(), budget)
            }
            _ => Ok(()),
        }
    }

    /// The properties that directly depend on `node`.
    pub(crate) fn successors(&self, node: PropertyNode) -> &[PropertyNode] {
        self.successors.get(node.index()).map_or(&[], Vec::as_slice)
    }

    fn depend(
        &mut self,
        sub: &'a ObjectPropertyExpression,
        sup: &'a ObjectPropertyExpression,
        budget: &mut WorkBudget,
    ) -> Result<(), PropertyHierarchyWorkLimit> {
        let sub = self.vocabulary.intern(sub);
        let sup = self.vocabulary.intern(sup);
        self.link(sub, sup, budget)
    }

    fn link(
        &mut self,
        from: PropertyNode,
        to: PropertyNode,
        budget: &mut WorkBudget,
    ) -> Result<(), PropertyHierarchyWorkLimit> {
        let count = self.vocabulary.node_count();
        if self.successors.len() < count {
            self.successors.resize_with(count, Vec::new);
        }
        for (from, to) in [(from, to), (from.inverse(), to.inverse())] {
            budget.step()?;
            let successors = &mut self.successors[from.index()];
            if !successors.contains(&to) {
                successors.push(to);
            }
        }
        Ok(())
    }
}
