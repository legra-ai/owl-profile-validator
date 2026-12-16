use iri_rfc3987::Iri;
use owl_profile_validator::{
    DatatypeDefinitionLimit, DatatypeDefinitionViolation, check_datatype_definitions,
};
use owl_structural_model::{Axiom, DataRange};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn definition(datatype: &str, range: &str) -> Axiom {
    Axiom::DatatypeDefinition {
        datatype: iri(datatype),
        range: DataRange::Datatype(iri(range)),
        annotations: Default::default(),
    }
}

#[test]
fn separates_repeated_closure_rows_from_multiple_distinct_definitions() {
    let mut axioms = vec![
        definition("urn:defined", "urn:first-range"),
        definition("urn:defined", "urn:first-range"),
        definition("urn:other", "urn:first-range"),
    ];
    assert!(check_datatype_definitions(&axioms, 3).unwrap().is_none());
    axioms.push(definition("urn:defined", "urn:second-range"));
    let DatatypeDefinitionViolation::MultipleDefinitions { first, second } =
        check_datatype_definitions(&axioms, 4).unwrap().unwrap()
    else {
        panic!("expected two distinct datatype definitions");
    };
    assert!(std::ptr::eq(first, &axioms[0]));
    assert!(std::ptr::eq(second, &axioms[3]));
    assert_eq!(
        check_datatype_definitions(&axioms, 3),
        Err(DatatypeDefinitionLimit { limit: 3 })
    );
}

#[test]
fn diagnoses_redefinitions_of_builtin_datatypes() {
    for predefined in [
        "http://www.w3.org/2001/XMLSchema#string",
        "http://www.w3.org/2000/01/rdf-schema#Literal",
        "http://www.w3.org/2002/07/owl#real",
    ] {
        let axioms = [definition(predefined, "urn:range")];
        let DatatypeDefinitionViolation::PredefinedDatatype { definition } =
            check_datatype_definitions(&axioms, 1).unwrap().unwrap()
        else {
            panic!("expected a predefined datatype definition");
        };
        assert!(std::ptr::eq(definition, &axioms[0]));
    }
}

#[test]
fn annotations_distinguish_definitions_even_when_the_ranges_agree() {
    use owl_structural_model::{Annotation, AnnotationValue, AxiomAnnotations, OwlLiteral};

    let bare = definition("urn:defined", "urn:range");
    let annotated = bare
        .clone()
        .with_annotations(AxiomAnnotations::new(vec![Annotation::new(
            iri("urn:comment"),
            AnnotationValue::Literal(OwlLiteral::string("different axiom")),
        )]));
    assert!(matches!(
        check_datatype_definitions(&[bare, annotated], 2).unwrap(),
        Some(DatatypeDefinitionViolation::MultipleDefinitions { .. })
    ));
}
