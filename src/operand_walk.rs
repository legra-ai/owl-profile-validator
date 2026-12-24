//! The one iterative walk over the operands nested in an axiom.
//!
//! An axiom may hold millions of operands or nest arbitrarily deep, so the
//! walk keeps an explicit cursor stack and hands control back to the executor
//! through [`Cooperation`] for every operand it visits. A visitor decides about
//! one node at a time; the walk owns traversal order and yielding.

use std::slice::Iter;

use iri_rfc3987::Iri;
use owl_structural_model::{
    AnnotationValue, Axiom, ClassExpression, DataRange, EntityKind, FacetRestriction, Individual,
};

use crate::{cooperative::Cooperation, cursor_stack::CursorStack, property_usage::object_iri};

/// What a visitor decides about one data range node.
pub(crate) enum RangeVisit<V> {
    /// Leave the node's operands and literals unvisited.
    Skip,
    /// Visit the node's nested ranges, enumerated literals and facet values.
    Descend,
    /// Stop the walk with this finding.
    Reject(V),
}

/// Per-node decisions of an operand walk. Every method defaults to
/// accepting the node, so a visitor names only the nodes it inspects.
pub(crate) trait OperandVisitor<'a, L: 'a, B: 'a> {
    /// What the walk returns when a visitor stops it.
    type Found;

    /// A class expression, before its properties and operands.
    fn class(&mut self, _class: &'a ClassExpression<L, B>) -> Option<Self::Found> {
        None
    }

    /// A property of a class restriction, in source order.
    fn class_property(&mut self, _kind: EntityKind, _iri: &'a str) -> Option<Self::Found> {
        None
    }

    /// An individual of an `ObjectOneOf`.
    fn one_of_member(&mut self, _member: &'a Individual<B>) -> Option<Self::Found> {
        None
    }

    /// A data range, before its operands.
    fn range(&mut self, _range: &'a DataRange<L>) -> RangeVisit<Self::Found> {
        RangeVisit::Skip
    }

    /// A literal operand of an axiom, class expression or data range.
    fn literal(&mut self, _literal: &'a L) -> Option<Self::Found> {
        None
    }
}

/// One pending sequence of sibling operands.
enum Cursor<'a, L, B> {
    Classes(Iter<'a, ClassExpression<L, B>>),
    DataProperties(Iter<'a, Iri<String>>),
    Members(Iter<'a, Individual<B>>),
    Ranges(Iter<'a, DataRange<L>>),
    Literals(Iter<'a, L>),
    Facets(Iter<'a, FacetRestriction<L>>),
}

/// A depth-first walk that yields once per [`Cooperation::UNITS_PER_YIELD`]
/// operands.
pub(crate) struct OperandWalk<'a, 'v, L, B, V> {
    visitor: &'v mut V,
    cursors: CursorStack<Cursor<'a, L, B>>,
    cooperation: Cooperation,
}

impl<'a, 'v, L: 'a, B: 'a, V: OperandVisitor<'a, L, B>> OperandWalk<'a, 'v, L, B, V> {
    pub(crate) fn new(visitor: &'v mut V) -> Self {
        Self {
            visitor,
            cursors: CursorStack::new(),
            cooperation: Cooperation::new(),
        }
    }

    /// Visit the class expressions, data ranges and literals of `axiom`.
    pub(crate) async fn axiom(mut self, axiom: &'a Axiom<L, B>) -> Option<V::Found> {
        use Axiom::*;
        let cursor = match axiom {
            DataPropertyRange { range, .. } => {
                Cursor::Ranges(std::slice::from_ref(range.as_data_range()).iter())
            }
            DatatypeDefinition { range, .. } => Cursor::Ranges(std::slice::from_ref(range).iter()),
            SubClassOf {
                sub_class,
                super_class,
                ..
            } => {
                self.cursors
                    .push(Cursor::Classes(std::slice::from_ref(super_class).iter()));
                Cursor::Classes(std::slice::from_ref(sub_class).iter())
            }
            EquivalentClasses { classes, .. }
            | DisjointClasses { classes, .. }
            | DisjointUnion { classes, .. } => Cursor::Classes(classes.iter()),
            ObjectPropertyDomain { domain: class, .. }
            | ObjectPropertyRange { range: class, .. }
            | DataPropertyDomain { domain: class, .. }
            | HasKey { class, .. }
            | ClassAssertion { class, .. } => Cursor::Classes(std::slice::from_ref(class).iter()),
            DataPropertyAssertion { value, .. }
            | NegativeDataPropertyAssertion { value, .. }
            | AnnotationAssertion {
                value: AnnotationValue::Literal(value),
                ..
            } => Cursor::Literals(std::slice::from_ref(value).iter()),
            _ => return None,
        };
        self.cursors.push(cursor);
        self.run().await
    }

    /// Visit `root` and the ranges and literals nested within it.
    pub(crate) async fn range(mut self, root: &'a DataRange<L>) -> Option<V::Found> {
        self.cursors
            .push(Cursor::Ranges(std::slice::from_ref(root).iter()));
        self.run().await
    }

    async fn run(&mut self) -> Option<V::Found> {
        while let Some(cursor) = self.cursors.last_mut() {
            let found = match cursor {
                Cursor::Classes(iter) => iter.next().map(|class| self.class(class)),
                Cursor::DataProperties(iter) => iter.next().map(|iri| {
                    self.visitor
                        .class_property(EntityKind::DataProperty, iri.as_str())
                }),
                Cursor::Members(iter) => {
                    iter.next().map(|member| self.visitor.one_of_member(member))
                }
                Cursor::Ranges(iter) => iter.next().map(|range| self.data_range(range)),
                Cursor::Literals(iter) => iter.next().map(|literal| self.visitor.literal(literal)),
                Cursor::Facets(iter) => {
                    iter.next().map(|facet| self.visitor.literal(facet.value()))
                }
            };
            match found {
                None => {
                    self.cursors.pop();
                }
                Some(Some(found)) => return Some(found),
                Some(None) => self.cooperation.tick().await,
            }
        }
        None
    }

    fn class(&mut self, expression: &'a ClassExpression<L, B>) -> Option<V::Found> {
        use ClassExpression::*;
        if let Some(found) = self.visitor.class(expression) {
            return Some(found);
        }
        let (property, cursor) = match expression {
            ObjectIntersectionOf(operands) | ObjectUnionOf(operands) => {
                (None, Cursor::Classes(operands.iter()))
            }
            ObjectComplementOf(filler) => (
                None,
                Cursor::Classes(std::slice::from_ref(filler.as_ref()).iter()),
            ),
            ObjectSomeValuesFrom { property, filler }
            | ObjectAllValuesFrom { property, filler }
            | ObjectMinCardinality {
                property, filler, ..
            }
            | ObjectMaxCardinality {
                property, filler, ..
            }
            | ObjectExactCardinality {
                property, filler, ..
            } => (
                Some((EntityKind::ObjectProperty, object_iri(property))),
                Cursor::Classes(std::slice::from_ref(filler.as_ref()).iter()),
            ),
            ObjectOneOf(members) => (None, Cursor::Members(members.iter())),
            ObjectHasValue { property, .. } | ObjectHasSelf { property } => {
                return self
                    .visitor
                    .class_property(EntityKind::ObjectProperty, object_iri(property));
            }
            DataSomeValuesFrom { properties, range } | DataAllValuesFrom { properties, range } => {
                self.cursors
                    .push(Cursor::Ranges(std::slice::from_ref(range).iter()));
                (None, Cursor::DataProperties(properties.iter()))
            }
            DataMinCardinality {
                property, range, ..
            }
            | DataMaxCardinality {
                property, range, ..
            }
            | DataExactCardinality {
                property, range, ..
            } => (
                Some((EntityKind::DataProperty, property.as_str())),
                Cursor::Ranges(std::slice::from_ref(range.as_data_range()).iter()),
            ),
            DataHasValue { property, value } => (
                Some((EntityKind::DataProperty, property.as_str())),
                Cursor::Literals(std::slice::from_ref(value).iter()),
            ),
            Named(_) => return None,
        };
        if let Some((kind, iri)) = property
            && let Some(found) = self.visitor.class_property(kind, iri)
        {
            return Some(found);
        }
        self.cursors.push(cursor);
        None
    }

    fn data_range(&mut self, range: &'a DataRange<L>) -> Option<V::Found> {
        match self.visitor.range(range) {
            RangeVisit::Skip => return None,
            RangeVisit::Reject(found) => return Some(found),
            RangeVisit::Descend => {}
        }
        let cursor = match range {
            DataRange::Datatype(_) | DataRange::NaryDatatype { .. } => return None,
            DataRange::DataIntersectionOf(operands) | DataRange::DataUnionOf(operands) => {
                Cursor::Ranges(operands.iter())
            }
            DataRange::DataComplementOf(operand) => {
                Cursor::Ranges(std::slice::from_ref(operand.as_ref()).iter())
            }
            DataRange::DataOneOf(values) => Cursor::Literals(values.iter()),
            DataRange::DatatypeRestriction { restrictions, .. } => {
                Cursor::Facets(restrictions.iter())
            }
        };
        self.cursors.push(cursor);
        None
    }
}
