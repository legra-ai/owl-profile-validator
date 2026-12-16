mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomPosition, DatatypeDefinitionOrder, DatatypeOrderWorkLimit};
use owl_structural_model::{Axiom, DataRange, FacetRestriction, OwlLiteral};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn definition(datatype: &str, range: DataRange) -> Axiom {
    Axiom::DatatypeDefinition {
        datatype: iri(datatype),
        range,
        annotations: Default::default(),
    }
}

#[tokio::test]
async fn rejects_cycles_through_nested_ranges_and_literal_datatypes() {
    let axioms = [
        definition(
            "urn:a",
            DataRange::data_complement_of(DataRange::Datatype(iri("urn:b"))),
        ),
        definition(
            "urn:b",
            DataRange::data_one_of(vec![OwlLiteral::typed("value", iri("urn:a")).unwrap()])
                .unwrap(),
        ),
    ];
    let cycle = scan(DatatypeDefinitionOrder::new(100), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cycle.definition, AxiomPosition::new(1));
    assert_eq!(cycle.datatype, "urn:b");
    assert_eq!(cycle.dependency, "urn:a");
}

#[tokio::test]
async fn finds_self_dependency_in_a_facet_value_and_accepts_a_diamond() {
    let xsd_string = "http://www.w3.org/2001/XMLSchema#string";
    let cyclic = [definition(
        "urn:a",
        DataRange::datatype_restriction(
            iri(xsd_string),
            vec![FacetRestriction::new(
                iri("http://www.w3.org/2001/XMLSchema#pattern"),
                OwlLiteral::typed("value", iri("urn:a")).unwrap(),
            )],
        )
        .unwrap(),
    )];
    assert!(
        scan(DatatypeDefinitionOrder::new(100), &cyclic)
            .await
            .unwrap()
            .is_some()
    );

    let acyclic = [
        definition(
            "urn:a",
            DataRange::data_intersection_of(vec![
                DataRange::Datatype(iri("urn:b")),
                DataRange::Datatype(iri("urn:c")),
            ])
            .unwrap(),
        ),
        definition("urn:b", DataRange::Datatype(iri("urn:d"))),
        definition("urn:c", DataRange::Datatype(iri("urn:d"))),
        definition("urn:d", DataRange::Datatype(iri(xsd_string))),
    ];
    assert!(
        scan(DatatypeDefinitionOrder::new(100), &acyclic)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        scan(DatatypeDefinitionOrder::new(1), &acyclic).await,
        Err(DatatypeOrderWorkLimit { limit: 1 })
    );
}
