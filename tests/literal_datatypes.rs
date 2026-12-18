use iri_rfc3987::Iri;
use owl_profile_validator::{Profile, check_axiom_literal_datatypes};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, DataRange,
    FacetRestriction, Individual, ObjectPropertyExpression, OwlLiteral,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn boolean() -> OwlLiteral {
    OwlLiteral::typed("true", iri("http://www.w3.org/2001/XMLSchema#boolean")).unwrap()
}

async fn verify(axiom: &Axiom<OwlLiteral, u32>) {
    for profile in [Profile::El, Profile::Ql] {
        let violation = check_axiom_literal_datatypes(profile, axiom).await.unwrap();
        assert_eq!(violation.literal, &boolean());
        assert!(std::ptr::eq(violation.axiom, axiom));
    }
    assert!(
        check_axiom_literal_datatypes(Profile::Rl, axiom)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn checks_literals_in_assertions_and_nested_class_values() {
    let axiom = Axiom::NegativeDataPropertyAssertion {
        property: iri("urn:p"),
        source: Individual::<u32>::Named(iri("urn:i")),
        value: boolean(),
        annotations: AxiomAnnotations::empty(),
    };
    verify(&axiom).await;
    let axiom = Axiom::class_assertion(
        ClassExpression::ObjectSomeValuesFrom {
            property: ObjectPropertyExpression::Named(iri("urn:p")),
            filler: Box::new(ClassExpression::DataHasValue {
                property: iri("urn:d"),
                value: boolean(),
            }),
        },
        Individual::Named(iri("urn:i")),
    );
    verify(&axiom).await;
}

#[tokio::test]
async fn checks_enumerations_and_facet_values_inside_data_ranges() {
    let axiom = Axiom::DataPropertyRange {
        property: iri("urn:p"),
        range: owl_structural_model::UnaryDataRange::try_new(
            DataRange::data_intersection_of(vec![
                DataRange::data_one_of(vec![OwlLiteral::string("allowed")]).unwrap(),
                DataRange::data_complement_of(
                    DataRange::datatype_restriction(
                        iri("http://www.w3.org/2001/XMLSchema#string"),
                        vec![FacetRestriction::new(iri("urn:facet"), boolean())],
                    )
                    .unwrap(),
                ),
            ])
            .unwrap(),
        )
        .unwrap(),
        annotations: AxiomAnnotations::empty(),
    };
    verify(&axiom).await;
}

#[tokio::test]
async fn checks_nested_axiom_annotations() {
    let label = iri("urn:label");
    let nested = Annotation::new(label.clone(), AnnotationValue::Literal(boolean()));
    let outer = Annotation::new(label, AnnotationValue::Iri(iri("urn:i")))
        .with_annotations(AxiomAnnotations::new(vec![nested]));
    let axiom = Axiom::class_assertion(
        ClassExpression::Named(iri("urn:C")),
        Individual::Named(iri("urn:i")),
    )
    .with_annotations(AxiomAnnotations::new(vec![outer]));
    verify(&axiom).await;
}
