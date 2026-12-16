use iri_rfc3987::Iri;
use owl_profile_validator::{DatatypeOrderWorkLimit, check_datatype_definition_order};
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

#[test]
fn rejects_cycles_through_nested_ranges_and_literal_datatypes() {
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
    let cycle = check_datatype_definition_order(&axioms, 100)
        .unwrap()
        .unwrap();
    assert!(std::ptr::eq(cycle.definition, &axioms[1]));
    assert_eq!(cycle.dependency, "urn:a");
}

#[test]
fn finds_self_dependency_in_a_facet_value_and_accepts_a_diamond() {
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
        check_datatype_definition_order(&cyclic, 100)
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
        check_datatype_definition_order(&acyclic, 100)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        check_datatype_definition_order(&acyclic, 1),
        Err(DatatypeOrderWorkLimit { limit: 1 })
    );
}
