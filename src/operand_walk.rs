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

/// The operand to visit next, ahead of every pending cursor. Most operands are
/// the only one of their parent, and need no cursor of their own.
enum Operand<'a, L, B> {
    Class(&'a ClassExpression<L, B>),
    Range(&'a DataRange<L>),
    Literal(&'a L),
}

/// A depth-first walk that yields once per [`Cooperation::UNITS_PER_YIELD`]
/// operands.
pub(crate) struct OperandWalk<'a, 'v, L, B, V> {
    visitor: &'v mut V,
    next: Option<Operand<'a, L, B>>,
    /// The superclass of a `SubClassOf`, visited after all of its subclass.
    last: Option<&'a ClassExpression<L, B>>,
    cursors: CursorStack<Cursor<'a, L, B>>,
    cooperation: Cooperation,
}

impl<'a, 'v, L: 'a, B: 'a, V: OperandVisitor<'a, L, B>> OperandWalk<'a, 'v, L, B, V> {
    pub(crate) fn new(visitor: &'v mut V) -> Self {
        Self {
            visitor,
            next: None,
            last: None,
            cursors: CursorStack::new(),
            cooperation: Cooperation::new(),
        }
    }

    /// Visit the class expressions, data ranges and literals of `axiom`.
    pub(crate) async fn axiom(mut self, axiom: &'a Axiom<L, B>) -> Option<V::Found> {
        use Axiom::*;
        self.next = match axiom {
            DataPropertyRange { range, .. } => Some(Operand::Range(range.as_data_range())),
            DatatypeDefinition { range, .. } => Some(Operand::Range(range)),
            SubClassOf {
                sub_class,
                super_class,
                ..
            } => {
                self.last = Some(super_class);
                Some(Operand::Class(sub_class))
            }
            EquivalentClasses { classes, .. }
            | DisjointClasses { classes, .. }
            | DisjointUnion { classes, .. } => {
                self.cursors.push(Cursor::Classes(classes.iter()));
                None
            }
            ObjectPropertyDomain { domain: class, .. }
            | ObjectPropertyRange { range: class, .. }
            | DataPropertyDomain { domain: class, .. }
            | HasKey { class, .. }
            | ClassAssertion { class, .. } => Some(Operand::Class(class)),
            DataPropertyAssertion { value, .. }
            | NegativeDataPropertyAssertion { value, .. }
            | AnnotationAssertion {
                value: AnnotationValue::Literal(value),
                ..
            } => Some(Operand::Literal(value)),
            _ => return None,
        };
        self.run().await
    }

    /// Visit `root` and the ranges and literals nested within it.
    pub(crate) async fn range(mut self, root: &'a DataRange<L>) -> Option<V::Found> {
        self.next = Some(Operand::Range(root));
        self.run().await
    }

    async fn run(&mut self) -> Option<V::Found> {
        loop {
            if let Some(operand) = self.next.take() {
                let found = match operand {
                    Operand::Class(class) => self.class(class),
                    Operand::Range(range) => self.data_range(range),
                    Operand::Literal(literal) => self.visitor.literal(literal),
                };
                if found.is_some() {
                    return found;
                }
                self.cooperation.tick().await;
                continue;
            }
            let Some(cursor) = self.cursors.last_mut() else {
                self.next = Some(Operand::Class(self.last.take()?));
                continue;
            };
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
    }

    fn class(&mut self, expression: &'a ClassExpression<L, B>) -> Option<V::Found> {
        use ClassExpression::*;
        if let Some(found) = self.visitor.class(expression) {
            return Some(found);
        }
        let (property, next) = match expression {
            Named(_) => return None,
            ObjectIntersectionOf(operands) | ObjectUnionOf(operands) => {
                self.cursors.push(Cursor::Classes(operands.iter()));
                return None;
            }
            ObjectOneOf(members) => {
                self.cursors.push(Cursor::Members(members.iter()));
                return None;
            }
            DataSomeValuesFrom { properties, range } | DataAllValuesFrom { properties, range } => {
                if let [property] = properties.as_slice() {
                    self.next = Some(Operand::Range(range));
                    return self
                        .visitor
                        .class_property(EntityKind::DataProperty, property.as_str());
                }
                self.cursors
                    .push(Cursor::Ranges(std::slice::from_ref(range).iter()));
                self.cursors.push(Cursor::DataProperties(properties.iter()));
                return None;
            }
            ObjectComplementOf(filler) => {
                self.next = Some(Operand::Class(filler));
                return None;
            }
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
                (EntityKind::ObjectProperty, object_iri(property)),
                Some(Operand::Class(filler.as_ref())),
            ),
            ObjectHasValue { property, .. } | ObjectHasSelf { property } => {
                ((EntityKind::ObjectProperty, object_iri(property)), None)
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
                (EntityKind::DataProperty, property.as_str()),
                Some(Operand::Range(range.as_data_range())),
            ),
            DataHasValue { property, value } => (
                (EntityKind::DataProperty, property.as_str()),
                Some(Operand::Literal(value)),
            ),
        };
        self.next = next;
        let (kind, iri) = property;
        self.visitor.class_property(kind, iri)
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
                self.next = Some(Operand::Range(operand.as_ref()));
                return None;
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
