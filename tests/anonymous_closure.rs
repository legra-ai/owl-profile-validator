use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousGraphViolation, AnonymousGraphWorkLimit, OntologyDocument,
    check_anonymous_individual_graph,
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

#[test]
fn differentiates_parallel_axioms_from_structurally_equal_rows() {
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
        check_anonymous_individual_graph(
            &[OntologyDocument::new(&[first.clone(), same.clone()])],
            32
        )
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
        let Some(AnonymousGraphViolation::ParallelAssertions { first, second }) =
            check_anonymous_individual_graph(&[OntologyDocument::new(&rows)], 40).unwrap()
        else {
            panic!("different assertion for the same pair was missed");
        };
        assert!(std::ptr::eq(first, &rows[0]));
        assert!(std::ptr::eq(second, &rows[2]));
    }
    assert_eq!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&[first, same])], 4),
        Err(AnonymousGraphWorkLimit { limit: 4 }),
    );
}

#[test]
fn requires_one_low_attachment_vertex_per_component_and_reports_all_witnesses() {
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
        check_anonymous_individual_graph(&[OntologyDocument::new(&rows[..5])], 40).unwrap(),
        None
    );
    let Some(AnonymousGraphViolation::NamedAttachments { component }) =
        check_anonymous_individual_graph(&[OntologyDocument::new(&rows)], 40).unwrap()
    else {
        panic!("missing attachment failure");
    };
    assert_eq!(component.len(), 2);
    let Individual::Anonymous(a_id) = a else {
        unreachable!()
    };
    let Individual::Anonymous(b_id) = b else {
        unreachable!()
    };
    assert_eq!(component[0].individual.node, &a_id);
    assert_eq!(component[1].individual.node, &b_id);
    assert!(std::ptr::eq(component[0].first, &rows[0]));
    assert!(std::ptr::eq(component[0].second, &rows[3]));
    assert!(std::ptr::eq(component[1].first, &rows[4]));
    assert!(std::ptr::eq(component[1].second, &rows[5]));
    assert_eq!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&[left.clone(), left])], 20)
            .unwrap(),
        None
    );
    let singleton = [rows[4].clone(), rows[5].clone()];
    assert!(matches!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&singleton)], 20).unwrap(),
        Some(AnonymousGraphViolation::NamedAttachments { component }) if component.len() == 1
    ));
}

#[test]
fn unified_check_preserves_forest_failures_and_meters_finalization() {
    let a = anonymous("urn:scope:a");
    let b = anonymous("urn:scope:b");
    let c = anonymous("urn:scope:c");
    let edges = [
        property_assertion(a.clone(), "urn:p", b.clone()),
        property_assertion(a, "urn:p", c.clone()),
        property_assertion(c, "urn:p", b),
    ];
    let Some(AnonymousGraphViolation::Forest(failure)) =
        check_anonymous_individual_graph(&[OntologyDocument::new(&edges)], 24).unwrap()
    else {
        panic!("missing undirected cycle");
    };
    assert!(std::ptr::eq(failure.axiom, &edges[2]));
    assert_eq!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&edges[..1])], 7),
        Err(AnonymousGraphWorkLimit { limit: 7 })
    );
    assert_eq!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&edges[..1])], 8).unwrap(),
        None
    );
}
