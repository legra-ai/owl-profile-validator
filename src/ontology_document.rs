//! Ontology documents of an imports closure and the document scope of
//! anonymous individuals, OWL 2 Structural Specification §5.6.2.

use owl_structural_model::{Axiom, BlankNodeId, OwlLiteral};

/// The position of an ontology document in a caller-supplied imports closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(usize);

impl DocumentId {
    /// The zero-based position of the document in the supplied closure.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

/// The axioms of one ontology document in an imports closure.
///
/// Anonymous individuals are local to the ontology that uses them (§5.6.2),
/// so equal node IDs from two documents denote distinct individuals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OntologyDocument<'a, L = OwlLiteral, B = BlankNodeId> {
    axioms: &'a [Axiom<L, B>],
}

impl<'a, L, B> OntologyDocument<'a, L, B> {
    /// Wrap the axioms of one ontology document.
    #[must_use]
    pub fn new(axioms: &'a [Axiom<L, B>]) -> Self {
        Self { axioms }
    }

    /// The axioms of this document.
    #[must_use]
    pub fn axioms(&self) -> &'a [Axiom<L, B>] {
        self.axioms
    }

    /// Every axiom of the closure with the document that contains it.
    pub(crate) fn scoped(
        documents: &[Self],
    ) -> impl Iterator<Item = (DocumentId, &'a Axiom<L, B>)> + '_ {
        documents.iter().enumerate().flat_map(|(index, document)| {
            document
                .axioms
                .iter()
                .map(move |axiom| (DocumentId(index), axiom))
        })
    }
}

/// An anonymous individual identified by its node ID within one document.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct ScopedAnonymous<'a, B = BlankNodeId> {
    pub document: DocumentId,
    pub node: &'a B,
}

impl<B> Clone for ScopedAnonymous<'_, B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<B> Copy for ScopedAnonymous<'_, B> {}

impl<'a, B> ScopedAnonymous<'a, B> {
    pub(crate) fn new(document: DocumentId, node: &'a B) -> Self {
        Self { document, node }
    }
}
