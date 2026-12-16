mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AxiomPosition, DatatypeDefinitionLimit, DatatypeDefinitionViolation, DatatypeDefinitions,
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

#[tokio::test]
async fn separates_repeated_closure_rows_from_multiple_distinct_definitions() {
    let mut axioms = vec![
        definition("urn:defined", "urn:first-range"),
        definition("urn:defined", "urn:first-range"),
        definition("urn:other", "urn:first-range"),
    ];
    assert!(
        scan(DatatypeDefinitions::new(3), &axioms)
            .await
            .unwrap()
            .is_none()
    );
    axioms.push(definition("urn:defined", "urn:second-range"));
    let DatatypeDefinitionViolation::MultipleDefinitions {
        datatype,
        first,
        second,
    } = scan(DatatypeDefinitions::new(4), &axioms)
        .await
        .unwrap()
        .unwrap()
    else {
        panic!("expected two distinct datatype definitions");
    };
    assert_eq!(datatype, "urn:defined");
    assert_eq!(
        (first, second),
        (AxiomPosition::new(0), AxiomPosition::new(3))
    );
    assert_eq!(
        scan(DatatypeDefinitions::new(3), &axioms).await,
        Err(DatatypeDefinitionLimit { limit: 3 })
    );
}

#[tokio::test]
async fn diagnoses_redefinitions_of_builtin_datatypes() {
    for predefined in [
        "http://www.w3.org/2001/XMLSchema#string",
        "http://www.w3.org/2000/01/rdf-schema#Literal",
        "http://www.w3.org/2002/07/owl#real",
    ] {
        let axioms = [definition(predefined, "urn:range")];
        let DatatypeDefinitionViolation::PredefinedDatatype {
            definition,
            datatype,
        } = scan(DatatypeDefinitions::new(1), &axioms)
            .await
            .unwrap()
            .unwrap()
        else {
            panic!("expected a predefined datatype definition");
        };
        assert_eq!(definition, AxiomPosition::FIRST);
        assert_eq!(datatype, predefined);
    }
}

#[tokio::test]
async fn annotations_distinguish_definitions_even_when_the_ranges_agree() {
    use owl_structural_model::{Annotation, AnnotationValue, AxiomAnnotations, OwlLiteral};

    let bare = definition("urn:defined", "urn:range");
    let annotated = bare
        .clone()
        .with_annotations(AxiomAnnotations::new(vec![Annotation::new(
            iri("urn:comment"),
            AnnotationValue::Literal(OwlLiteral::string("different axiom")),
        )]));
    assert!(matches!(
        scan(DatatypeDefinitions::new(2), &[bare, annotated])
            .await
            .unwrap(),
        Some(DatatypeDefinitionViolation::MultipleDefinitions { .. })
    ));
}
