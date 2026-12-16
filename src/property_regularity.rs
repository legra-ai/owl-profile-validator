use owl_structural_model::{
    Axiom, BlankNodeId, BuiltInEntity, ObjectPropertyExpression, OwlLiteral,
    SubObjectPropertyExpression,
};

use crate::property_hierarchy::{
    PropertyHierarchy, PropertyHierarchyWorkLimit, PropertyNode, WorkBudget,
};

/// Why a property chain axiom admits no regular order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegularityCondition {
    /// A chain of three or more members starts and ends with its
    /// superproperty, which no case of §11.1 admits.
    SuperPropertyAtBothEnds,
    /// The member must precede the superproperty, but the required order,
    /// closed under transitivity and inverses, either loops back to the
    /// member or orders it after a property that reaches it through `→*`.
    OrderCycle,
}

/// A property chain axiom that violates the OWL 2 DL regularity restriction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrregularPropertyChain<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub member: &'a ObjectPropertyExpression,
    pub condition: RegularityCondition,
}

/// Check the OWL 2 DL restriction on the object property hierarchy of
/// Structural Specification §11.1.
///
/// Supply the complete axiom closure, including imports. Each chain axiom
/// `SubObjectPropertyOf(ObjectPropertyChain(P1 ... Pn) P)` determines which
/// members must precede `P` in the strict order `<`: none when `P` is
/// `owl:topObjectProperty` or the chain is `P P`, which also covers
/// transitivity; the members after `P1 = P`, the members before `Pn = P`, or
/// otherwise all members. `P1 < P` also requires `INV(P1) < P`. The smallest
/// such order is valid when it is irreflexive and no `P1 < P2` holds while
/// `P2 →* P1` holds, so a violation is a path of one or more required order
/// edges from a property back to itself, optionally closed by dependency
/// edges. The diagnostic borrows the chain axiom and the member that starts
/// the offending path.
///
/// One work unit covers an axiom visit, a chain member, or a graph edge
/// traversal. Exhaustion returns an error. Auxiliary state is indexed by the
/// property vocabulary, never by the axiom count.
pub fn check_property_hierarchy_regularity<L, B>(
    axioms: &[Axiom<L, B>],
    max_work: usize,
) -> Result<Option<IrregularPropertyChain<'_, L, B>>, PropertyHierarchyWorkLimit> {
    let mut budget = WorkBudget::new(max_work);
    let mut graph = OrderGraph::default();
    for axiom in axioms {
        budget.step()?;
        graph.hierarchy.record(axiom, &mut budget)?;
        if let Some(violation) = graph.require(axiom, &mut budget)? {
            return Ok(Some(violation));
        }
    }
    graph.find_cycle(&mut budget)
}

struct OrderEdge<'a, L, B> {
    target: PropertyNode,
    axiom: &'a Axiom<L, B>,
    member: &'a ObjectPropertyExpression,
}

struct OrderGraph<'a, L, B> {
    hierarchy: PropertyHierarchy<'a>,
    // bounded: one adjacency list per property node holding at most one edge
    // per distinct target, so at most (2V)^2 entries for V property IRIs.
    required: Vec<Vec<OrderEdge<'a, L, B>>>,
}

impl<L, B> Default for OrderGraph<'_, L, B> {
    fn default() -> Self {
        Self {
            hierarchy: PropertyHierarchy::default(),
            required: Vec::new(),
        }
    }
}

impl<'a, L, B> OrderGraph<'a, L, B> {
    fn require(
        &mut self,
        axiom: &'a Axiom<L, B>,
        budget: &mut WorkBudget,
    ) -> Result<Option<IrregularPropertyChain<'a, L, B>>, PropertyHierarchyWorkLimit> {
        let Axiom::SubObjectPropertyOf {
            sub_property: SubObjectPropertyExpression::Chain(chain),
            super_property,
            ..
        } = axiom
        else {
            return Ok(None);
        };
        let members = chain.as_slice();
        let (first, last) = (&members[0], &members[members.len() - 1]);
        let top = BuiltInEntity::TopObjectProperty.as_str();
        if matches!(super_property, ObjectPropertyExpression::Named(iri) if iri.as_str() == top)
            || members.len() == 2 && first == super_property && last == super_property
        {
            return Ok(None);
        }
        let preceding = match (first == super_property, last == super_property) {
            (true, true) => {
                return Ok(Some(IrregularPropertyChain {
                    axiom,
                    member: first,
                    condition: RegularityCondition::SuperPropertyAtBothEnds,
                }));
            }
            (true, false) => &members[1..],
            (false, true) => &members[..members.len() - 1],
            (false, false) => members,
        };
        let target = self.hierarchy.vocabulary.intern(super_property);
        for member in preceding {
            budget.step()?;
            let source = self.hierarchy.vocabulary.intern(member);
            for source in [source, source.inverse()] {
                self.add(source, target, axiom, member);
            }
        }
        Ok(None)
    }

    fn add(
        &mut self,
        source: PropertyNode,
        target: PropertyNode,
        axiom: &'a Axiom<L, B>,
        member: &'a ObjectPropertyExpression,
    ) {
        let count = self.hierarchy.vocabulary.node_count();
        if self.required.len() < count {
            self.required.resize_with(count, Vec::new);
        }
        let edges = &mut self.required[source.index()];
        if edges.iter().all(|edge| edge.target != target) {
            edges.push(OrderEdge {
                target,
                axiom,
                member,
            });
        }
    }

    /// Search, from each property with required successors, for a path of
    /// order edges optionally followed by dependency edges back to it.
    fn find_cycle(
        &self,
        budget: &mut WorkBudget,
    ) -> Result<Option<IrregularPropertyChain<'a, L, B>>, PropertyHierarchyWorkLimit> {
        // bounded: one search stamp per property node and phase.
        let mut visited = vec![usize::MAX; self.hierarchy.vocabulary.node_count() * 2];
        for (start, edges) in self.required.iter().enumerate() {
            budget.step()?;
            // bounded: at most one pending entry per edge traversal of a
            // single search, which visits each node and phase once.
            let mut pending: Vec<_> = edges
                .iter()
                .map(|edge| (edge.target, Phase::Order, edge))
                .collect();
            while let Some((node, phase, origin)) = pending.pop() {
                budget.step()?;
                if node.index() == start {
                    return Ok(Some(IrregularPropertyChain {
                        axiom: origin.axiom,
                        member: origin.member,
                        condition: RegularityCondition::OrderCycle,
                    }));
                }
                let stamp = &mut visited[phase.slot(node)];
                if *stamp == start {
                    continue;
                }
                *stamp = start;
                match phase {
                    Phase::Order => {
                        pending.push((node, Phase::Dependency, origin));
                        let next = self
                            .required
                            .get(node.index())
                            .map_or(&[][..], Vec::as_slice);
                        pending.extend(next.iter().map(|edge| (edge.target, Phase::Order, origin)));
                    }
                    Phase::Dependency => {
                        let next = self.hierarchy.successors(node).iter();
                        pending.extend(next.map(|&next| (next, Phase::Dependency, origin)));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// Whether a search path is still following required order edges or has
/// switched to the closing dependency path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Order,
    Dependency,
}

impl Phase {
    fn slot(self, node: PropertyNode) -> usize {
        node.index() * 2 + usize::from(self == Phase::Dependency)
    }
}
