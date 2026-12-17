use owl_structural_model::{
    Axiom, BuiltInEntity, ObjectPropertyExpression, SubObjectPropertyExpression,
};

use crate::{
    property_hierarchy::{PropertyHierarchy, PropertyHierarchyWorkLimit, PropertyNode, WorkBudget},
    scan::{AxiomPosition, ClosureCheck},
};

/// Why a property chain axiom admits no regular order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegularityCondition {
    /// A chain of three or more members starts and ends with its
    /// superproperty, which no case of §11.1 admits.
    SuperPropertyAtBothEnds,
    /// The member must precede the superproperty, but a cycle of required
    /// order edges and dependency edges, where `A → B` implies `A ≤ B`,
    /// leads from the superproperty back to the member.
    OrderCycle,
}

/// A property chain axiom that violates the OWL 2 DL regularity restriction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrregularPropertyChain {
    pub position: AxiomPosition,
    pub member: ObjectPropertyExpression,
    pub condition: RegularityCondition,
}

/// Checks the OWL 2 DL restriction on the object property hierarchy of
/// Structural Specification §11.1.
///
/// Scan the complete axiom closure, including imports. Each chain axiom
/// `SubObjectPropertyOf(ObjectPropertyChain(P1 ... Pn) P)` determines which
/// members must precede `P` in the strict order `<`: none when `P` is
/// `owl:topObjectProperty` or the chain is `P P`, which also covers
/// transitivity; the members after `P1 = P`, the members before `Pn = P`, or
/// otherwise all members. `P1 < P` also requires `INV(P1) < P`. The smallest
/// such order must be irreflexive and must not order `P1 < P2` while
/// `P2 →* P1` holds. Read as the regular order of Horrocks, Kutz and Sattler
/// (KR 2006), where a sub-property is no greater than its superproperty, a
/// violation is any cycle of order and dependency edges that contains an
/// order edge, however the two kinds alternate. Without this reading
/// `X A ⊑ B`, `B ⊑ C`, `C Y ⊑ D`, `D ⊑ A` would yield the context-free
/// `X A Y ⊑ A`. OWLAPI's `OWLObjectPropertyManager` likewise closes chain
/// members and sub-properties into one ordering. The diagnostic names the
/// position of the chain axiom and the member of the first order edge inside
/// such a cycle; a chain that starts and ends with its superproperty stops
/// the scan at once.
///
/// One work unit covers an axiom visit, a chain member, or a graph edge
/// traversal. Exhaustion returns an error. Auxiliary state is indexed by the
/// property vocabulary, never by the axiom count.
pub struct PropertyHierarchyRegularity {
    budget: WorkBudget,
    graph: OrderGraph,
    found: Option<IrregularPropertyChain>,
}

impl PropertyHierarchyRegularity {
    /// Allow at most `max_work` work units.
    #[must_use]
    pub fn new(max_work: usize) -> Self {
        Self {
            budget: WorkBudget::new(max_work),
            graph: OrderGraph::default(),
            found: None,
        }
    }
}

impl<L: Send + Sync, B: Send + Sync> ClosureCheck<Axiom<L, B>> for PropertyHierarchyRegularity {
    type Violation = IrregularPropertyChain;
    type Error = PropertyHierarchyWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
    ) -> Result<(), Self::Error> {
        self.budget.step()?;
        self.graph.hierarchy.record(axiom, &mut self.budget)?;
        self.found = self.graph.require(position, axiom, &mut self.budget)?;
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.found.is_some()
    }

    async fn finish(mut self) -> Result<Option<Self::Violation>, Self::Error> {
        match self.found {
            Some(found) => Ok(Some(found)),
            None => self.graph.find_cycle(&mut self.budget),
        }
    }
}

struct OrderEdge {
    target: PropertyNode,
    position: AxiomPosition,
    member: ObjectPropertyExpression,
}

#[derive(Default)]
struct OrderGraph {
    hierarchy: PropertyHierarchy,
    // bounded: one adjacency list per property node holding at most one edge
    // per distinct target, so at most (2V)^2 entries for V property IRIs;
    // each edge keeps one property expression, not its axiom.
    required: Vec<Vec<OrderEdge>>,
}

impl OrderGraph {
    fn require<L, B>(
        &mut self,
        position: AxiomPosition,
        axiom: &Axiom<L, B>,
        budget: &mut WorkBudget,
    ) -> Result<Option<IrregularPropertyChain>, PropertyHierarchyWorkLimit> {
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
                    position,
                    member: first.clone(),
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
                self.add(source, target, position, member);
            }
        }
        Ok(None)
    }

    fn add(
        &mut self,
        source: PropertyNode,
        target: PropertyNode,
        position: AxiomPosition,
        member: &ObjectPropertyExpression,
    ) {
        let count = self.hierarchy.vocabulary.node_count();
        if self.required.len() < count {
            self.required.resize_with(count, Vec::new);
        }
        let edges = &mut self.required[source.index()];
        if edges.iter().all(|edge| edge.target != target) {
            edges.push(OrderEdge {
                target,
                position,
                member: member.clone(),
            });
        }
    }

    /// Order edges `u < v` and dependency edges `u → v`, which imply
    /// `u ≤ v`, of one node, in that order.
    fn edge_target(&self, node: PropertyNode, cursor: usize) -> Option<PropertyNode> {
        let required = self
            .required
            .get(node.index())
            .map_or(&[][..], Vec::as_slice);
        match required.get(cursor) {
            Some(edge) => Some(edge.target),
            None => self
                .hierarchy
                .successors(node)
                .get(cursor - required.len())
                .copied(),
        }
    }

    /// Partition the property nodes into strongly connected components of
    /// the order and dependency edges, then report the first order edge
    /// whose endpoints share a component: such a cycle forces `u < u`.
    fn find_cycle(
        &self,
        budget: &mut WorkBudget,
    ) -> Result<Option<IrregularPropertyChain>, PropertyHierarchyWorkLimit> {
        let components = Components::of(self, budget)?;
        for (source, edges) in self.required.iter().enumerate() {
            for edge in edges {
                budget.step()?;
                if components.same(source, edge.target.index()) {
                    return Ok(Some(IrregularPropertyChain {
                        position: edge.position,
                        member: edge.member.clone(),
                        condition: RegularityCondition::OrderCycle,
                    }));
                }
            }
        }
        Ok(None)
    }
}

/// Strongly connected components of the combined order and dependency
/// graph, computed with an iterative Tarjan search.
struct Components {
    // bounded: one component number per property node.
    component: Vec<usize>,
}

impl Components {
    const UNVISITED: usize = usize::MAX;

    fn of(graph: &OrderGraph, budget: &mut WorkBudget) -> Result<Self, PropertyHierarchyWorkLimit> {
        let count = graph.hierarchy.vocabulary.node_count();
        // bounded: Tarjan state is a fixed number of slots per property node.
        let mut index = vec![Self::UNVISITED; count];
        let mut low = vec![0; count];
        let mut on_stack = vec![false; count];
        let mut component = vec![Self::UNVISITED; count];
        let mut stack = Vec::new();
        let mut frames: Vec<(PropertyNode, usize)> = Vec::new();
        let mut next_index = 0;
        let mut next_component = 0;
        for root in 0..count {
            if index[root] != Self::UNVISITED {
                continue;
            }
            frames.push((PropertyNode::from_index(root), 0));
            index[root] = next_index;
            low[root] = next_index;
            next_index += 1;
            stack.push(root);
            on_stack[root] = true;
            while let Some(frame) = frames.last_mut() {
                let (node, cursor) = *frame;
                frame.1 += 1;
                budget.step()?;
                if let Some(next) = graph.edge_target(node, cursor) {
                    let next = next.index();
                    if index[next] == Self::UNVISITED {
                        index[next] = next_index;
                        low[next] = next_index;
                        next_index += 1;
                        stack.push(next);
                        on_stack[next] = true;
                        frames.push((PropertyNode::from_index(next), 0));
                    } else if on_stack[next] {
                        low[node.index()] = low[node.index()].min(index[next]);
                    }
                    continue;
                }
                frames.pop();
                let node = node.index();
                if let Some(&(parent, _)) = frames.last() {
                    low[parent.index()] = low[parent.index()].min(low[node]);
                }
                if low[node] == index[node] {
                    while let Some(member) = stack.pop() {
                        on_stack[member] = false;
                        component[member] = next_component;
                        if member == node {
                            break;
                        }
                    }
                    next_component += 1;
                }
            }
        }
        Ok(Self { component })
    }

    fn same(&self, first: usize, second: usize) -> bool {
        self.component[first] == self.component[second]
    }
}
