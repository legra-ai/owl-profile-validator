use std::{
    collections::{BTreeSet, HashMap},
    hash::Hash,
    slice::Iter,
};

use owl_structural_model::{Annotation, AnnotationValue};

use crate::anonymous_forest::Work;

/// Compare structural annotation sets without recursively hashing annotations
/// or comparing their children more than once. Intern equivalent children
/// using IDs shared by the two sides. The sorted child set encodes exactly the
/// order- and duplicate-insensitive equality of AxiomAnnotations.
pub(crate) fn equal_annotation_sets<L: Eq + Hash, B: Eq + Hash, E: Copy>(
    left: &[Annotation<L, B>],
    right: &[Annotation<L, B>],
    work: &mut Work<E>,
) -> Result<bool, E> {
    if left.is_empty() || right.is_empty() {
        return Ok(left.is_empty() && right.is_empty());
    }
    let mut nodes = HashMap::new();
    let left = intern_set(left, &mut nodes, work)?;
    let right = intern_set(right, &mut nodes, work)?;
    Ok(left == right)
}

#[derive(PartialEq, Eq, Hash)]
struct Node<'a, L, B> {
    property: &'a str,
    value: &'a AnnotationValue<L, B>,
    children: BTreeSet<usize>,
}

struct Frame<'a, L, B> {
    annotation: Option<&'a Annotation<L, B>>,
    pending: Iter<'a, Annotation<L, B>>,
    children: BTreeSet<usize>,
}

fn intern_set<'a, L: Eq + Hash, B: Eq + Hash, E: Copy>(
    annotations: &'a [Annotation<L, B>],
    nodes: &mut HashMap<Node<'a, L, B>, usize>,
    work: &mut Work<E>,
) -> Result<BTreeSet<usize>, E> {
    let mut stack = vec![Frame {
        annotation: None,
        pending: annotations.iter(),
        children: BTreeSet::new(),
    }];
    loop {
        let frame = stack.last_mut().expect("root set frame");
        if let Some(annotation) = frame.pending.next() {
            work.visit()?;
            stack.push(Frame {
                annotation: Some(annotation),
                pending: annotation.annotations().as_slice().iter(),
                children: BTreeSet::new(),
            });
            continue;
        }
        let Frame {
            annotation,
            children,
            ..
        } = stack.pop().expect("current frame");
        let Some(annotation) = annotation else {
            return Ok(children);
        };
        let next = nodes.len();
        let id = *nodes
            .entry(Node {
                property: annotation.property().as_str(),
                value: annotation.value(),
                children,
            })
            .or_insert(next);
        stack.last_mut().expect("parent frame").children.insert(id);
    }
}
