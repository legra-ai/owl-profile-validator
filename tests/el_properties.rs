use iri_rfc3987::Iri;
use owl_profile_validator::check_el_axiom_object_properties;
use owl_structural_model::{
    Axiom, ClassExpression, Individual, KeyProperties, ObjectPropertyChain,
    ObjectPropertyExpression, SubObjectPropertyExpression,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

#[tokio::test]
async fn reports_the_exact_inverse_in_an_ordered_chain() {
    let named = ObjectPropertyExpression::named(iri("urn:p"));
    let inverse = ObjectPropertyExpression::inverse_of(iri("urn:q"));
    let axiom = Axiom::<(), u32>::SubObjectPropertyOf {
        sub_property: SubObjectPropertyExpression::Chain(
            ObjectPropertyChain::try_new(vec![named.clone(), inverse.clone()]).unwrap(),
        ),
        super_property: named.clone(),
        annotations: Default::default(),
    };
    let violation = check_el_axiom_object_properties(&axiom).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &axiom));
    let Axiom::SubObjectPropertyOf {
        sub_property: SubObjectPropertyExpression::Chain(operands),
        ..
    } = &axiom
    else {
        panic!("chain expected");
    };
    assert!(std::ptr::eq(violation.property, &operands.as_slice()[1]));
    let axiom = Axiom::<(), u32>::SubObjectPropertyOf {
        sub_property: SubObjectPropertyExpression::Property(named),
        super_property: inverse.clone(),
        annotations: Default::default(),
    };
    assert_eq!(
        check_el_axiom_object_properties(&axiom)
            .await
            .unwrap()
            .property,
        &inverse
    );
}

#[tokio::test]
async fn checks_keys_and_direct_assertion_properties() {
    let inverse = ObjectPropertyExpression::inverse_of(iri("urn:p"));
    let axiom = Axiom::<(), u32>::HasKey {
        class: ClassExpression::Named(iri("urn:C")),
        properties: KeyProperties::try_new(vec![inverse.clone()], vec![]).unwrap(),
        annotations: Default::default(),
    };
    assert_eq!(
        check_el_axiom_object_properties(&axiom)
            .await
            .unwrap()
            .property,
        &inverse
    );
    for property in [inverse, ObjectPropertyExpression::named(iri("urn:p"))] {
        let expected_violation = matches!(property, ObjectPropertyExpression::InverseOf(_));
        let axiom = Axiom::<(), u32>::negative_object_property_assertion(
            property,
            Individual::Named(iri("urn:a")),
            Individual::Named(iri("urn:b")),
        );
        assert_eq!(
            check_el_axiom_object_properties(&axiom).await.is_some(),
            expected_violation
        );
    }
}
