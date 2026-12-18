//! The input of a membership scan: the imports closure as a sequence of
//! ontology documents, each a header, its ontology annotations and its
//! axioms.

use std::fmt;

use owl_structural_model::{Annotation, Axiom, BlankNodeId, OntologyId, OwlLiteral};

use crate::{AxiomPosition, DocumentId, ReopenedDocument, ScopedAxiom};

/// One item of an imports closure, tagged with its ontology document.
///
/// A closure is streamed one document after another. Each document starts
/// with its [`Ontology`](Self::Ontology) header, followed by its ontology
/// annotations and axioms in any order. Imports are not items: the caller
/// resolves them and streams the imported documents as part of the closure.
///
/// Anonymous individuals are local to their document (Structural
/// Specification §5.6.2), and ontology annotations and the ontology IRI have
/// rules of their own, so a flat stream of axioms cannot be validated.
// Axioms are almost every item of a closure; boxing them to shrink the two
// per-document variants would cost one allocation per axiom.
#[expect(clippy::large_enum_variant, reason = "axioms dominate the stream")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosureItem<L = OwlLiteral, B = BlankNodeId> {
    /// The start of an ontology document: its ontology and version IRI.
    Ontology {
        /// The caller-assigned identity of the document within the closure.
        document: DocumentId,
        /// The ontology's declared identity.
        id: OntologyId,
    },
    /// An annotation of the ontology itself.
    OntologyAnnotation {
        /// The document whose ontology carries the annotation.
        document: DocumentId,
        /// The annotation, with its nested annotations.
        annotation: Annotation<L, B>,
    },
    /// An axiom of the document.
    Axiom(ScopedAxiom<L, B>),
}

impl<L, B> ClosureItem<L, B> {
    /// Start `document` with the identity of its ontology.
    #[must_use]
    pub fn ontology(document: DocumentId, id: OntologyId) -> Self {
        Self::Ontology { document, id }
    }

    /// An annotation of the ontology of `document`.
    #[must_use]
    pub fn ontology_annotation(document: DocumentId, annotation: Annotation<L, B>) -> Self {
        Self::OntologyAnnotation {
            document,
            annotation,
        }
    }

    /// An axiom of `document`.
    #[must_use]
    pub fn axiom(document: DocumentId, axiom: Axiom<L, B>) -> Self {
        Self::Axiom(ScopedAxiom::new(document, axiom))
    }

    /// The document the item belongs to.
    #[must_use]
    pub fn document(&self) -> DocumentId {
        match self {
            Self::Ontology { document, .. } | Self::OntologyAnnotation { document, .. } => {
                *document
            }
            Self::Axiom(scoped) => scoped.document(),
        }
    }
}

/// The zero-based ordinal of an ontology annotation among the ontology
/// annotations of its document, in stream order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OntologyAnnotationPosition(u64);

impl OntologyAnnotationPosition {
    pub(super) const FIRST: Self = Self(0);

    /// The zero-based ordinal of the annotation within its document.
    #[must_use]
    pub const fn ordinal(self) -> u64 {
        self.0
    }

    pub(super) const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl fmt::Display for OntologyAnnotationPosition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ontology annotation #{}", self.0)
    }
}

/// Where in the closure a violation was found.
///
/// The scan drops every item after it has been checked, so a site names the
/// item by its place in the stream; the caller maps that back to a file and
/// line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Site {
    /// The ontology header of a document.
    Ontology(DocumentId),
    /// An ontology annotation of a document.
    OntologyAnnotation {
        /// The document.
        document: DocumentId,
        /// The annotation's place among the document's ontology annotations.
        annotation: OntologyAnnotationPosition,
    },
    /// An axiom.
    Axiom {
        /// The document containing the axiom.
        document: DocumentId,
        /// The zero-based ordinal of the axiom among all axioms of the
        /// stream, across documents.
        position: AxiomPosition,
    },
}

impl Site {
    /// The document containing the site.
    #[must_use]
    pub const fn document(self) -> DocumentId {
        match self {
            Self::Ontology(document)
            | Self::OntologyAnnotation { document, .. }
            | Self::Axiom { document, .. } => document,
        }
    }
}

impl fmt::Display for Site {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ontology(document) => write!(formatter, "ontology header of {document}"),
            Self::OntologyAnnotation {
                document,
                annotation,
            } => write!(formatter, "{annotation} of {document}"),
            Self::Axiom { document, position } => write!(formatter, "{position} in {document}"),
        }
    }
}

/// The closure stream did not follow the document protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureInputError {
    /// An ontology annotation or axiom arrived before the header of its
    /// document.
    MissingOntologyHeader {
        /// The document without a header.
        document: DocumentId,
    },
    /// A document's header arrived twice in a row.
    RepeatedOntologyHeader {
        /// The document.
        document: DocumentId,
    },
    /// A document reappeared after the stream had moved on to another one.
    Reopened(ReopenedDocument),
}

impl fmt::Display for ClosureInputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingOntologyHeader { document } => write!(
                formatter,
                "an item of {document} arrived before the document's ontology header"
            ),
            Self::RepeatedOntologyHeader { document } => {
                write!(formatter, "the ontology header of {document} arrived twice")
            }
            Self::Reopened(reopened) => reopened.fmt(formatter),
        }
    }
}

impl std::error::Error for ClosureInputError {}
