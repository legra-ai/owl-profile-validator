mod common;

use common::{documents, scan};
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousGraphViolation, AnonymousGraphWorkLimit, AnonymousIndividualGraph, AxiomPosition,
    DocumentScanError,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, BlankNodeId, Individual,
    ObjectPropertyExpression,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn anonymous(scope: &str) -> Individual {
    Individual::Anonymous(BlankNodeId::try_new(iri(scope), "same".into()).unwrap())
}

fn property_assertion(source: Individual, property: &str, target: Individual) -> Axiom {
    Axiom::object_property_assertion(
        ObjectPropertyExpression::named(iri(property)),
        source,
        target,
    )
}

fn note(value: &str) -> Annotation {
    Annotation::new(iri("urn:note"), AnnotationValue::Iri(iri(value)))
}

#[tokio::test]
async fn differentiates_parallel_axioms_from_structurally_equal_rows() {
    let a = anonymous("urn:scope:a");
    let b = anonymous("urn:scope:b");
    let base = property_assertion(a.clone(), "urn:p", b.clone());
    let inner = note("urn:inner");
    let rest = note("urn:rest");
    let ordered = note("urn:outer")
        .with_annotations(AxiomAnnotations::new(vec![inner.clone(), rest.clone()]));
    let rearranged =
        note("urn:outer").with_annotations(AxiomAnnotations::new(vec![rest, inner.clone(), inner]));
    let first = base
        .clone()
        .with_annotations(AxiomAnnotations::new(vec![ordered]));
    let same = base.with_annotations(AxiomAnnotations::new(vec![rearranged]));
    assert_eq!(first, same);
    assert_eq!(
        scan(
            AnonymousIndividualGraph::new(32),
            &documents(&[&[first.clone(), same.clone()]])
        )
        .await
        .unwrap(),
        None
    );
    let distinct = first.clone().with_annotations(AxiomAnnotations::new(vec![
        note("urn:outer").with_annotations(AxiomAnnotations::new(vec![
            note("urn:inner"),
            note("urn:different"),
        ])),
    ]));
    for other in [distinct, property_assertion(b.clone(), "urn:p", a.clone())] {
        let rows = [first.clone(), same.clone(), other];
        let Some(AnonymousGraphViolation::ParallelAssertions { first, second, .. }) =
            scan(AnonymousIndividualGraph::new(40), &documents(&[&rows]))
                .await
                .unwrap()
        else {
            panic!("different assertion for the same pair was missed");
        };
        assert_eq!(first, AxiomPosition::new(0));
        assert_eq!(second, AxiomPosition::new(2));
    }
    assert_eq!(
        scan(
            AnonymousIndividualGraph::new(4),
            &documents(&[&[first, same]])
        )
        .await,
        Err(DocumentScanError::WorkLimit(AnonymousGraphWorkLimit {
            limit: 4
        })),
    );
}

#[tokio::test]
async fn requires_one_low_attachment_vertex_per_component_and_reports_its_first_witness() {
    let a = anonymous("urn:scope:a");
    let b = anonymous("urn:scope:b");
    let named = |value| Individual::Named(iri(value));
    let left = property_assertion(a.clone(), "urn:p", named("urn:person"));
    let left_distinct = left
        .clone()
        .with_annotations(AxiomAnnotations::new(vec![note("urn:other")]));
    let right = property_assertion(named("urn:person"), "urn:p", b.clone());
    let right_distinct = property_assertion(b.clone(), "urn:p", named("urn:person"));
    let rows = [
        left.clone(),
        left.clone(),
        property_assertion(a.clone(), "urn:tree-edge", b.clone()),
        left_distinct,
        right,
        right_distinct,
    ];
    assert_eq!(
        scan(AnonymousIndividualGraph::new(40), &documents(&[&rows[..5]]))
            .await
            .unwrap(),
        None
    );
    let Some(AnonymousGraphViolation::NamedAttachments { witness, members }) =
        scan(AnonymousIndividualGraph::new(40), &documents(&[&rows]))
            .await
            .unwrap()
    else {
        panic!("missing attachment failure");
    };
    assert_eq!(members, 2);
    let Individual::Anonymous(a_id) = a else {
        unreachable!()
    };
    assert_eq!(witness.individual.node, a_id);
    assert_eq!(witness.first, AxiomPosition::new(0));
    assert_eq!(witness.second, AxiomPosition::new(3));
    assert_eq!(
        scan(
            AnonymousIndividualGraph::new(20),
            &documents(&[&[left.clone(), left]])
        )
        .await
        .unwrap(),
        None
    );
    let singleton = [rows[4].clone(), rows[5].clone()];
    assert!(matches!(
        scan(AnonymousIndividualGraph::new(20), &documents(&[&singleton]))
            .await
            .unwrap(),
        Some(AnonymousGraphViolation::NamedAttachments { members: 1, .. })
    ));
}

#[tokio::test]
async fn unified_check_preserves_forest_failures_and_meters_finalization() {
    let a = anonymous("urn:scope:a");
    let b = anonymous("urn:scope:b");
    let c = anonymous("urn:scope:c");
    let edges = [
        property_assertion(a.clone(), "urn:p", b.clone()),
        property_assertion(a, "urn:p", c.clone()),
        property_assertion(c, "urn:p", b),
    ];
    let Some(AnonymousGraphViolation::Forest(failure)) =
        scan(AnonymousIndividualGraph::new(24), &documents(&[&edges]))
            .await
            .unwrap()
    else {
        panic!("missing undirected cycle");
    };
    assert_eq!(failure.position, AxiomPosition::new(2));
    assert_eq!(
        scan(AnonymousIndividualGraph::new(7), &documents(&[&edges[..1]])).await,
        Err(DocumentScanError::WorkLimit(AnonymousGraphWorkLimit {
            limit: 7
        }))
    );
    assert_eq!(
        scan(AnonymousIndividualGraph::new(8), &documents(&[&edges[..1]]))
            .await
            .unwrap(),
        None
    );
}
