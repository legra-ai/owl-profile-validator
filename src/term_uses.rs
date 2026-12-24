//! What a declaration scan remembers about one name of the closure.

use owl_structural_model::EntityKind;

use crate::{declaration_index::AnnotationOrdinal, scan::AxiomPosition};

/// The first occurrence of an undeclared term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UseSite {
    pub(crate) position: AxiomPosition,
    /// The visit order of the use within its axiom.
    pub(crate) order: u32,
    pub(crate) annotation: Option<AnnotationOrdinal>,
}

impl UseSite {
    pub(crate) fn key(&self) -> (AxiomPosition, u32) {
        (self.position, self.order)
    }
}

const fn kind_slot(kind: EntityKind) -> usize {
    match kind {
        EntityKind::Class => 0,
        EntityKind::ObjectProperty => 1,
        EntityKind::DataProperty => 2,
        EntityKind::AnnotationProperty => 3,
        EntityKind::NamedIndividual => 4,
        EntityKind::Datatype => 5,
    }
}

/// What the closure has said so far about one name. An index holds one per
/// name, so it is two words, and the uses are on the heap only while there
/// are any.
#[derive(Default)]
pub(crate) struct Term {
    /// The entity kinds a declaration covers: one bit per [`kind_slot`].
    covered: u8,
    undeclared: Option<Box<Undeclared>>,
}

/// The first use of a name in a kind that no declaration covers yet.
pub(crate) struct Undeclared {
    pub(crate) kind: EntityKind,
    pub(crate) site: UseSite,
    // bounded: at most one entry per entity kind.
    next: Option<Box<Undeclared>>,
}

impl Term {
    pub(crate) const fn is_covered(&self, kind: EntityKind) -> bool {
        self.covered & (1 << kind_slot(kind)) != 0
    }

    /// A declaration of `kind` covers the uses before and after it.
    pub(crate) fn cover(&mut self, kind: EntityKind) {
        self.covered |= 1 << kind_slot(kind);
        let mut slot = &mut self.undeclared;
        while slot.as_ref().is_some_and(|used| used.kind != kind) {
            slot = &mut slot.as_mut().expect("checked above").next;
        }
        if let Some(used) = slot.take() {
            *slot = used.next;
        }
    }

    /// Keep the first use of `kind` until a declaration covers it.
    pub(crate) fn note(&mut self, kind: EntityKind, site: UseSite) {
        if self.undeclared().all(|used| used.kind != kind) {
            let next = self.undeclared.take();
            self.undeclared = Some(Box::new(Undeclared { kind, site, next }));
        }
    }

    pub(crate) fn undeclared(&self) -> impl Iterator<Item = &Undeclared> {
        std::iter::successors(self.undeclared.as_deref(), |used| used.next.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(ordinal: u64) -> UseSite {
        UseSite {
            position: AxiomPosition::new(ordinal),
            order: 0,
            annotation: None,
        }
    }

    #[test]
    fn a_name_keeps_the_first_use_of_each_kind_until_it_is_declared() {
        let kinds = [
            EntityKind::Class,
            EntityKind::ObjectProperty,
            EntityKind::Datatype,
        ];
        for declared in kinds {
            let mut term = Term::default();
            for (ordinal, kind) in (0..).zip(kinds) {
                term.note(kind, site(ordinal));
                term.note(kind, site(100));
            }
            term.cover(declared);
            assert!(term.is_covered(declared));
            let mut left: Vec<_> = term
                .undeclared()
                .map(|used| (used.site.position.ordinal(), used.kind))
                .collect();
            left.sort_by_key(|(ordinal, _)| *ordinal);
            let expected: Vec<_> = (0..)
                .zip(kinds)
                .filter(|(_, kind)| *kind != declared)
                .collect();
            assert_eq!(left, expected);
        }
    }
}
