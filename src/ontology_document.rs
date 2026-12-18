//! Ontology documents of an imports closure and the document scope of
//! anonymous individuals, OWL 2 Structural Specification §5.6.2.

use std::{collections::HashSet, fmt};

use owl_structural_model::{Axiom, BlankNodeId, OwlLiteral};

/// The caller-assigned identity of one ontology document in an imports
/// closure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(usize);

impl DocumentId {
    /// Name a document by its zero-based position in the closure.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// The zero-based position of the document in the closure.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "document #{}", self.0)
    }
}

/// One axiom of an imports closure with the ontology document containing it.
///
/// Anonymous individuals are local to the ontology that uses them (§5.6.2),
/// so equal node IDs from two documents denote distinct individuals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedAxiom<L = OwlLiteral, B = BlankNodeId> {
    document: DocumentId,
    axiom: Axiom<L, B>,
}

impl<L, B> ScopedAxiom<L, B> {
    /// Place `axiom` in `document`.
    #[must_use]
    pub fn new(document: DocumentId, axiom: Axiom<L, B>) -> Self {
        Self { document, axiom }
    }

    /// The document containing the axiom.
    #[must_use]
    pub fn document(&self) -> DocumentId {
        self.document
    }

    /// The axiom.
    #[must_use]
    pub fn axiom(&self) -> &Axiom<L, B> {
        &self.axiom
    }
}

/// An anonymous individual identified by its node ID within one document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScopedAnonymous<B = BlankNodeId> {
    pub document: DocumentId,
    pub node: B,
}

/// A document reappeared after the stream had moved on to another one.
/// Document-scoped checks require each document's axioms to be contiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReopenedDocument {
    pub document: DocumentId,
}

impl fmt::Display for ReopenedDocument {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} reappeared after the stream moved on; document axioms must be contiguous",
            self.document
        )
    }
}

impl std::error::Error for ReopenedDocument {}

/// Why a document-scoped closure check could not reach a verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentScanError<W> {
    /// The check exhausted its work budget.
    WorkLimit(W),
    /// The documents of the closure were interleaved.
    Reopened(ReopenedDocument),
}

impl<W> From<ReopenedDocument> for DocumentScanError<W> {
    fn from(reopened: ReopenedDocument) -> Self {
        Self::Reopened(reopened)
    }
}

impl<W: fmt::Display> fmt::Display for DocumentScanError<W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkLimit(limit) => limit.fmt(formatter),
            Self::Reopened(reopened) => reopened.fmt(formatter),
        }
    }
}

impl<W: fmt::Debug + fmt::Display> std::error::Error for DocumentScanError<W> {}

/// Tracks the current document of a stream whose documents are contiguous.
#[derive(Debug, Default)]
pub(crate) struct DocumentSequence {
    current: Option<DocumentId>,
    // bounded: one entry per document of the imports closure, never per axiom.
    closed: HashSet<DocumentId>,
}

/// What the next scoped axiom means for the document sequence.
pub(crate) enum DocumentStep {
    /// The axiom continues the current document.
    Same,
    /// The axiom starts a new document after closing `closed`, if any.
    Next { closed: Option<DocumentId> },
}

impl DocumentSequence {
    pub(crate) fn enter(&mut self, document: DocumentId) -> Result<DocumentStep, ReopenedDocument> {
        if self.current == Some(document) {
            return Ok(DocumentStep::Same);
        }
        if self.closed.contains(&document) {
            return Err(ReopenedDocument { document });
        }
        let closed = self.current.replace(document);
        if let Some(previous) = closed {
            self.closed.insert(previous);
        }
        Ok(DocumentStep::Next { closed })
    }

    pub(crate) fn current(&self) -> Option<DocumentId> {
        self.current
    }

    /// True once the stream has moved on from `document`.
    pub(crate) fn is_closed(&self, document: DocumentId) -> bool {
        self.closed.contains(&document)
    }
}
