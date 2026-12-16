//! OWL 2 Structural Specification §5.6.2: anonymous individuals are local to
//! the ontology that uses them, so equal node IDs in two documents of one
//! imports closure denote distinct individuals.

use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousForestCondition, AnonymousGraphViolation, OntologyDocument,
    check_anonymous_individual_forest, check_anonymous_individual_graph,
    check_dl_anonymous_operands,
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

#[test]
fn equal_node_ids_in_two_documents_do_not_close_a_cycle() {
    let first = [edge("urn:p", 1, 2), edge("urn:p", 2, 3)];
    let second = [edge("urn:p", 3, 1)];
    let closure = [
        OntologyDocument::new(&first),
        OntologyDocument::new(&second),
    ];
    assert_eq!(
        check_anonymous_individual_forest(&closure, 64).unwrap(),
        None
    );
    assert_eq!(
        check_anonymous_individual_graph(&closure, 64).unwrap(),
        None
    );

    let merged = [
        edge("urn:p", 1, 2),
        edge("urn:p", 2, 3),
        edge("urn:p", 3, 1),
    ];
    let violation = check_anonymous_individual_forest(&[OntologyDocument::new(&merged)], 64)
        .unwrap()
        .unwrap();
    assert_eq!(violation.condition, AnonymousForestCondition::Cycle);
    assert_eq!(violation.document.index(), 0);
}

#[test]
fn a_cycle_inside_the_second_document_names_that_document() {
    let first = [edge("urn:p", 1, 2)];
    let second = [
        edge("urn:p", 1, 2),
        edge("urn:p", 2, 3),
        edge("urn:p", 3, 1),
    ];
    let closure = [
        OntologyDocument::new(&first),
        OntologyDocument::new(&second),
    ];
    let violation = check_anonymous_individual_forest(&closure, 64)
        .unwrap()
        .unwrap();
    assert_eq!(violation.document.index(), 1);
    assert!(std::ptr::eq(violation.axiom, &second[2]));
}

#[test]
fn parallel_assertions_and_attachments_are_counted_per_document() {
    let first = [edge("urn:p", 1, 2), attach("urn:p", 1, "urn:a")];
    let second = [edge("urn:q", 1, 2), attach("urn:q", 1, "urn:b")];
    let closure = [
        OntologyDocument::new(&first),
        OntologyDocument::new(&second),
    ];
    assert_eq!(
        check_anonymous_individual_graph(&closure, 64).unwrap(),
        None
    );

    let merged = [
        edge("urn:p", 1, 2),
        attach("urn:p", 1, "urn:a"),
        edge("urn:q", 1, 2),
    ];
    assert!(matches!(
        check_anonymous_individual_graph(&[OntologyDocument::new(&merged)], 64).unwrap(),
        Some(AnonymousGraphViolation::ParallelAssertions { .. })
    ));
}

#[test]
fn prohibited_operands_report_their_document() {
    let first = [edge("urn:p", 1, 2)];
    let second = [Axiom::SameIndividual {
        individuals: owl_structural_model::OperandSet::try_new(vec![
            Individual::Anonymous(1),
            Individual::Named(iri("urn:a")),
        ])
        .unwrap(),
        annotations: Default::default(),
    }];
    let closure = [
        OntologyDocument::new(&first),
        OntologyDocument::new(&second),
    ];
    let violation = check_dl_anonymous_operands(&closure, 64).unwrap().unwrap();
    assert_eq!(violation.individual.document.index(), 1);
    assert_eq!(violation.individual.node, &1);
}
