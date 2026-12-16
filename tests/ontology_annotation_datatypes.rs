use iri_rfc3987::Iri;
use owl_profile_validator::{Profile, check_ontology_annotation_literal_datatypes};
use owl_structural_model::{Annotation, AnnotationValue, AxiomAnnotations, OwlLiteral};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

#[tokio::test]
async fn reports_the_exact_nested_ontology_annotation_and_literal() {
    let literal =
        OwlLiteral::typed("true", iri("http://www.w3.org/2001/XMLSchema#boolean")).unwrap();
    let leaf = Annotation::<OwlLiteral, u32>::new(iri("urn:p"), AnnotationValue::Literal(literal));
    let root = Annotation::new(
        iri("urn:q"),
        AnnotationValue::Literal(OwlLiteral::string("allowed")),
    )
    .with_annotations(AxiomAnnotations::new(vec![leaf]));
    let annotations = [root];
    let nested = &annotations[0].annotations().as_slice()[0];
    for profile in [Profile::El, Profile::Ql] {
        let violation = check_ontology_annotation_literal_datatypes(profile, &annotations)
            .await
            .unwrap();
        assert_eq!(violation.profile, profile);
        assert!(std::ptr::eq(violation.annotation, nested));
        let AnnotationValue::Literal(value) = nested.value() else {
            panic!("literal expected")
        };
        assert!(std::ptr::eq(violation.literal, value));
    }
    assert!(
        check_ontology_annotation_literal_datatypes(Profile::Rl, &annotations)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn checks_all_roots_and_ignores_iri_values() {
    let annotations = [
        Annotation::<OwlLiteral, u32>::new(iri("urn:p"), AnnotationValue::Iri(iri("urn:unknown"))),
        Annotation::new(
            iri("urn:q"),
            AnnotationValue::Literal(OwlLiteral::typed("data", iri("urn:unsupported")).unwrap()),
        ),
    ];
    assert!(
        check_ontology_annotation_literal_datatypes(Profile::Rl, &annotations[..1])
            .await
            .is_none()
    );
    let violation = check_ontology_annotation_literal_datatypes(Profile::Rl, &annotations)
        .await
        .unwrap();
    assert!(std::ptr::eq(violation.annotation, &annotations[1]));
}
