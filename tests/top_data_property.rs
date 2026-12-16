use iri_rfc3987::Iri;
use owl_profile_validator::{check_rl_predefined_properties, check_top_data_property_usage};
use owl_structural_model::{
    AnnotationSubject, AnnotationValue, Axiom, ClassExpression, Entity, Individual,
    ObjectPropertyExpression,
};

const TOP: &str = "http://www.w3.org/2002/07/owl#topDataProperty";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn inclusion(sub: &str, sup: &str) -> Axiom<(), u32> {
    Axiom::SubDataPropertyOf {
        sub_property: iri(sub),
        super_property: iri(sup),
        annotations: Default::default(),
    }
}

#[tokio::test]
async fn only_the_superproperty_operand_is_permitted() {
    let allowed = inclusion("urn:d", TOP);
    assert!(check_top_data_property_usage(&allowed).await.is_none());
    assert!(check_rl_predefined_properties(&allowed).await.is_some());
    for axiom in [inclusion(TOP, "urn:d"), inclusion(TOP, TOP)] {
        let violation = check_top_data_property_usage(&axiom).await.unwrap();
        assert!(std::ptr::eq(violation.axiom, &axiom));
        assert_eq!(violation.property, TOP);
    }
}

#[tokio::test]
async fn rejects_nested_restrictions_and_typed_declarations() {
    let nested = Axiom::<(), u32>::class_assertion(
        ClassExpression::ObjectSomeValuesFrom {
            property: ObjectPropertyExpression::Named(iri("urn:p")),
            filler: Box::new(ClassExpression::DataHasValue {
                property: iri(TOP),
                value: (),
            }),
        },
        Individual::Named(iri("urn:i")),
    );
    let declaration = Axiom::<(), u32>::declaration(Entity::data_property(iri(TOP)));
    for axiom in [nested, declaration] {
        assert!(check_top_data_property_usage(&axiom).await.is_some());
    }
}

#[tokio::test]
async fn annotation_iri_mentions_are_not_data_property_operands() {
    let axiom = Axiom::<(), u32>::AnnotationAssertion {
        property: iri("urn:annotation"),
        subject: AnnotationSubject::Iri(iri(TOP)),
        value: AnnotationValue::Iri(iri(TOP)),
        annotations: Default::default(),
    };
    assert!(check_top_data_property_usage(&axiom).await.is_none());
}
