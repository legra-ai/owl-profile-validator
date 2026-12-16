//! OWL 2 Structural Specification §5.6.2: anonymous individuals are local to
//! the ontology that uses them, so equal node IDs in two documents of one
//! imports closure denote distinct individuals.

mod common;

use common::{documents, scan};
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousForestCondition, AnonymousGraphViolation, AnonymousIndividualForest,
    AnonymousIndividualGraph, AnonymousOperands, AxiomPosition, DocumentId, DocumentScanError,
    ReopenedDocument, ScopedAxiom,
};
use owl_structural_model::{Axiom, Individual, ObjectPropertyExpression};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

fn edge(property: &str, left: u32, right: u32) -> Axiom<(), u32> {
    Axiom::object_property_assertion(
        ObjectPropertyExpression::named(iri(property)),
        Individual::Anonymous(left),
        Individual::Anonymous(right),
    )
}

fn attach(property: &str, node: u32, named: &str) -> Axiom<(), u32> {
    Axiom::object_property_assertion(
        ObjectPropertyExpression::named(iri(property)),
        Individual::Anonymous(node),
        Individual::Named(iri(named)),
    )
}

#[tokio::test]
async fn equal_node_ids_in_two_documents_do_not_close_a_cycle() {
    let first = [edge("urn:p", 1, 2), edge("urn:p", 2, 3)];
    let second = [edge("urn:p", 3, 1)];
    let closure = documents(&[&first[..], &second[..]]);
    assert_eq!(
        scan(AnonymousIndividualForest::new(64), &closure)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        scan(AnonymousIndividualGraph::new(64), &closure)
            .await
            .unwrap(),
        None
    );

    let merged = [
        edge("urn:p", 1, 2),
        edge("urn:p", 2, 3),
        edge("urn:p", 3, 1),
    ];
    let violation = scan(AnonymousIndividualForest::new(64), &documents(&[&merged]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.condition, AnonymousForestCondition::Cycle);
    assert_eq!(violation.document.index(), 0);
}

#[tokio::test]
async fn a_cycle_inside_the_second_document_names_that_document() {
    let first = [edge("urn:p", 1, 2)];
    let second = [
        edge("urn:p", 1, 2),
        edge("urn:p", 2, 3),
        edge("urn:p", 3, 1),
    ];
    let closure = documents(&[&first[..], &second[..]]);
    let violation = scan(AnonymousIndividualForest::new(64), &closure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.document.index(), 1);
    // Positions count the whole stream: the third axiom of the second
    // document follows the one axiom of the first.
    assert_eq!(violation.position, AxiomPosition::new(3));
}

#[tokio::test]
async fn a_document_that_reappears_after_another_is_rejected() {
    let interleaved = [
        ScopedAxiom::new(DocumentId::new(0), edge("urn:p", 1, 2)),
        ScopedAxiom::new(DocumentId::new(1), edge("urn:p", 1, 2)),
        ScopedAxiom::new(DocumentId::new(0), edge("urn:p", 2, 3)),
    ];
    let reopened = ReopenedDocument {
        document: DocumentId::new(0),
    };
    assert_eq!(
        scan(AnonymousIndividualForest::new(64), &interleaved).await,
        Err(DocumentScanError::Reopened(reopened))
    );
    assert_eq!(
        scan(AnonymousIndividualGraph::new(64), &interleaved).await,
        Err(DocumentScanError::Reopened(reopened))
    );
}

#[tokio::test]
async fn parallel_assertions_and_attachments_are_counted_per_document() {
    let first = [edge("urn:p", 1, 2), attach("urn:p", 1, "urn:a")];
    let second = [edge("urn:q", 1, 2), attach("urn:q", 1, "urn:b")];
    let closure = documents(&[&first[..], &second[..]]);
    assert_eq!(
        scan(AnonymousIndividualGraph::new(64), &closure)
            .await
            .unwrap(),
        None
    );

    let merged = [
        edge("urn:p", 1, 2),
        attach("urn:p", 1, "urn:a"),
        edge("urn:q", 1, 2),
    ];
    assert!(matches!(
        scan(AnonymousIndividualGraph::new(64), &documents(&[&merged]))
            .await
            .unwrap(),
        Some(AnonymousGraphViolation::ParallelAssertions { .. })
    ));
}

#[tokio::test]
async fn prohibited_operands_report_their_document() {
    let first = [edge("urn:p", 1, 2)];
    let second = [Axiom::SameIndividual {
        individuals: owl_structural_model::OperandSet::try_new(vec![
            Individual::Anonymous(1),
            Individual::Named(iri("urn:a")),
        ])
        .unwrap(),
        annotations: Default::default(),
    }];
    let closure = documents(&[&first[..], &second[..]]);
    let violation = scan(AnonymousOperands::new(64), &closure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.individual.document.index(), 1);
    assert_eq!(violation.individual.node, 1);
}
