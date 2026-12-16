use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnnotationAnonymousPosition, Profile, check_annotation_anonymous_individuals,
    check_ontology_annotation_anonymous_individuals,
};
use owl_structural_model::{
    Annotation, AnnotationSubject, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression,
};

type TestAxiom = Axiom<(), u32>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn label(value: AnnotationValue<(), u32>) -> Annotation<(), u32> {
    Annotation::new(iri("urn:label"), value)
}

#[tokio::test]
async fn el_and_ql_reject_anonymous_annotation_assertion_operands() {
    let subject = TestAxiom::annotation_assertion(
        iri("urn:label"),
        AnnotationSubject::AnonymousIndividual(3),
        AnnotationValue::Literal(()),
    );
    let value = TestAxiom::annotation_assertion(
        iri("urn:label"),
        AnnotationSubject::Iri(iri("urn:s")),
        AnnotationValue::AnonymousIndividual(4),
    );
    for profile in [Profile::El, Profile::Ql] {
        let violation = check_annotation_anonymous_individuals(profile, &subject)
            .await
            .unwrap();
        assert_eq!(violation.profile, profile);
        assert!(std::ptr::eq(violation.axiom, &subject));
        assert_eq!(violation.individual, &3);
        assert_eq!(
            violation.position,
            AnnotationAnonymousPosition::AssertionSubject
        );
        let violation = check_annotation_anonymous_individuals(profile, &value)
            .await
            .unwrap();
        assert_eq!(violation.individual, &4);
        assert_eq!(
            violation.position,
            AnnotationAnonymousPosition::AssertionValue
        );
    }
    assert!(
        check_annotation_anonymous_individuals(Profile::Rl, &subject)
            .await
            .is_none()
    );
    assert!(
        check_annotation_anonymous_individuals(Profile::Rl, &value)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn reports_exact_nested_axiom_annotation() {
    let nested = label(AnnotationValue::AnonymousIndividual(9));
    let outer =
        label(AnnotationValue::Literal(())).with_annotations(AxiomAnnotations::new(vec![nested]));
    let axiom = TestAxiom::Declaration {
        entity: owl_structural_model::Entity::new(
            owl_structural_model::EntityKind::Class,
            iri("urn:C"),
        ),
        annotations: AxiomAnnotations::new(vec![outer]),
    };
    let violation = check_annotation_anonymous_individuals(Profile::El, &axiom)
        .await
        .unwrap();
    assert_eq!(violation.individual, &9);
    let AnnotationAnonymousPosition::Annotation(annotation) = violation.position else {
        panic!("expected annotation position");
    };
    assert!(std::ptr::eq(
        annotation,
        &axiom.annotations().as_slice()[0].annotations().as_slice()[0]
    ));
}

#[tokio::test]
async fn named_operands_and_logical_axioms_pass() {
    let axioms = [
        TestAxiom::annotation_assertion(
            iri("urn:label"),
            AnnotationSubject::Iri(iri("urn:s")),
            AnnotationValue::Iri(iri("urn:o")),
        ),
        TestAxiom::sub_class_of(
            ClassExpression::Named(iri("urn:A")),
            ClassExpression::Named(iri("urn:B")),
        ),
    ];
    for axiom in &axioms {
        for profile in [Profile::El, Profile::Ql, Profile::Rl] {
            assert!(
                check_annotation_anonymous_individuals(profile, axiom)
                    .await
                    .is_none()
            );
        }
    }
}

#[tokio::test]
async fn ontology_annotations_report_exact_annotation() {
    let annotations = [
        label(AnnotationValue::Literal(())),
        label(AnnotationValue::Literal(())).with_annotations(AxiomAnnotations::new(vec![label(
            AnnotationValue::AnonymousIndividual(5),
        )])),
    ];
    let violation = check_ontology_annotation_anonymous_individuals(Profile::Ql, &annotations)
        .await
        .unwrap();
    assert_eq!(violation.individual, &5);
    assert!(std::ptr::eq(
        violation.annotation,
        &annotations[1].annotations().as_slice()[0]
    ));
    assert!(
        check_ontology_annotation_anonymous_individuals(Profile::Rl, &annotations)
            .await
            .is_none()
    );
}
