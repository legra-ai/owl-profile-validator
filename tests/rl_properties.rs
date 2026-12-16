use iri_rfc3987::Iri;
use owl_profile_validator::check_rl_predefined_properties;
use owl_structural_model::{
    Axiom, ClassExpression, EntityKind, Individual, ObjectPropertyExpression,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

#[tokio::test]
async fn diagnoses_an_inverse_of_a_prohibited_object_property() {
    let name = "http://www.w3.org/2002/07/owl#topObjectProperty";
    let axiom = Axiom::<(), u32>::object_property_assertion(
        ObjectPropertyExpression::inverse_of(iri(name)),
        Individual::Named(iri("urn:a")),
        Individual::Named(iri("urn:b")),
    );
    let violation = check_rl_predefined_properties(&axiom).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &axiom));
    assert_eq!(violation.property, name);
    assert_eq!(violation.kind, EntityKind::ObjectProperty);
}

#[tokio::test]
async fn diagnoses_a_prohibited_data_property_in_a_nested_restriction() {
    let name = "http://www.w3.org/2002/07/owl#bottomDataProperty";
    let axiom = Axiom::<(), u32>::class_assertion(
        ClassExpression::ObjectComplementOf(Box::new(ClassExpression::DataHasValue {
            property: iri(name),
            value: (),
        })),
        Individual::Named(iri("urn:a")),
    );
    let violation = check_rl_predefined_properties(&axiom).await.unwrap();
    assert_eq!(violation.kind, EntityKind::DataProperty);
    assert_eq!(violation.property, name);
    let unrelated = Axiom::<(), u32>::class_assertion(
        ClassExpression::Named(iri(name)),
        Individual::Named(iri("urn:i")),
    );
    assert!(check_rl_predefined_properties(&unrelated).await.is_none());
}
