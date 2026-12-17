//! The first occurrence of each vocabulary term in a scanned closure.

use std::collections::HashMap;

use crate::{scan::AxiomPosition, shared_cell::SharedCell, vocabulary_iri::VocabularyIri};

/// An occurrence in stream order: the axiom position, then the traversal
/// order of operands within the axiom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Occurrence {
    pub(crate) position: AxiomPosition,
    order: u32,
}

/// Numbers the occurrences inside one axiom in traversal order.
pub(crate) struct OccurrenceCounter {
    position: AxiomPosition,
    next: SharedCell<u32>,
}

impl OccurrenceCounter {
    pub(crate) fn new(position: AxiomPosition) -> Self {
        Self {
            position,
            next: SharedCell::new(0),
        }
    }

    pub(crate) fn next(&self) -> Occurrence {
        let order = self.next.get();
        self.next.set(order.saturating_add(1));
        Occurrence {
            position: self.position,
            order,
        }
    }
}

/// The first occurrence of each term, with what was observed there.
pub(crate) struct FirstOccurrences<T> {
    // bounded: one entry per distinct term IRI of the closure vocabulary.
    first: HashMap<VocabularyIri, (Occurrence, T)>,
}

impl<T> Default for FirstOccurrences<T> {
    fn default() -> Self {
        Self {
            first: HashMap::new(),
        }
    }
}

impl<T> FirstOccurrences<T> {
    /// Keep `value` unless `iri` already occurred.
    pub(crate) fn record(&mut self, iri: &str, occurrence: Occurrence, value: T) {
        if !self.first.contains_key(iri) {
            self.first
                .insert(VocabularyIri::copied(iri), (occurrence, value));
        }
    }

    pub(crate) fn get(&self, iri: &str) -> Option<&(Occurrence, T)> {
        self.first.get(iri)
    }

    pub(crate) fn contains(&self, iri: &str) -> bool {
        self.first.contains_key(iri)
    }

    /// The earliest recorded term accepted by `keep`.
    pub(crate) fn earliest(
        &self,
        keep: impl Fn(&VocabularyIri) -> bool,
    ) -> Option<(&VocabularyIri, Occurrence, &T)> {
        self.first
            .iter()
            .filter(|(iri, _)| keep(iri))
            .min_by_key(|(_, (occurrence, _))| *occurrence)
            .map(|(iri, (occurrence, value))| (iri, *occurrence, value))
    }
}
