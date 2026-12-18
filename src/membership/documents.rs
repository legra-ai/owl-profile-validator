//! The document protocol of a closure stream and the document of each axiom.

use crate::{
    AxiomPosition, DocumentId,
    membership::item::{ClosureInputError, OntologyAnnotationPosition},
    ontology_document::{DocumentSequence, DocumentStep},
};

/// Tracks the documents of a closure stream.
#[derive(Debug, Default)]
pub(super) struct Documents {
    sequence: DocumentSequence,
    // bounded: one entry per ontology document of the closure, never per
    // axiom: the position of the first axiom that can belong to it.
    starts: Vec<(AxiomPosition, DocumentId)>,
    next_annotation: Option<OntologyAnnotationPosition>,
}

impl Documents {
    /// Start `document`, whose first axiom would be at `next_axiom`.
    pub(super) fn open(
        &mut self,
        document: DocumentId,
        next_axiom: AxiomPosition,
    ) -> Result<(), ClosureInputError> {
        match self
            .sequence
            .enter(document)
            .map_err(ClosureInputError::Reopened)?
        {
            DocumentStep::Same => Err(ClosureInputError::RepeatedOntologyHeader { document }),
            DocumentStep::Next { .. } => {
                self.starts.push((next_axiom, document));
                self.next_annotation = Some(OntologyAnnotationPosition::FIRST);
                Ok(())
            }
        }
    }

    /// Require `document` to be the open document.
    pub(super) fn within(&self, document: DocumentId) -> Result<(), ClosureInputError> {
        if self.sequence.current() == Some(document) {
            Ok(())
        } else if self.sequence.is_closed(document) {
            Err(ClosureInputError::Reopened(crate::ReopenedDocument {
                document,
            }))
        } else {
            Err(ClosureInputError::MissingOntologyHeader { document })
        }
    }

    /// The position of the next ontology annotation of the open document.
    pub(super) fn annotation(&mut self) -> OntologyAnnotationPosition {
        let position = self
            .next_annotation
            .unwrap_or(OntologyAnnotationPosition::FIRST);
        self.next_annotation = Some(position.next());
        position
    }

    /// The document containing the axiom at `position`.
    pub(super) fn document_of(&self, position: AxiomPosition) -> Option<DocumentId> {
        let after = self.starts.partition_point(|(start, _)| *start <= position);
        after
            .checked_sub(1)
            .and_then(|index| self.starts.get(index))
            .map(|(_, document)| *document)
    }

    /// How many documents have been opened.
    pub(super) fn count(&self) -> usize {
        self.starts.len()
    }
}
