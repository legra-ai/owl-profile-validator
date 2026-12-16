use iri_rfc3987::Iri;
use owl_profile_validator::{Profile, check_assertion_individuals};
use owl_structural_model::{
    Axiom, ClassExpression, Individual, ObjectPropertyExpression, OperandSet,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

#[tokio::test]
async fn el_and_ql_report_exact_anonymous_assertion_operand() {
    let named = Individual::Named(iri("urn:i"));
    let anon = Individual::Anonymous(42_u32);
    let axioms = [
        Axiom::<(), u32>::class_assertion(ClassExpression::Named(iri("urn:C")), anon.clone()),
        Axiom::object_property_assertion(
            ObjectPropertyExpression::Named(iri("urn:p")),
            named.clone(),
            anon.clone(),
        ),
        Axiom::negative_object_property_assertion(
            ObjectPropertyExpression::Named(iri("urn:p")),
            anon.clone(),
            named.clone(),
        ),
        Axiom::DataPropertyAssertion {
            property: iri("urn:p"),
            source: anon.clone(),
            value: (),
            annotations: Default::default(),
        },
        Axiom::NegativeDataPropertyAssertion {
            property: iri("urn:p"),
            source: anon.clone(),
            value: (),
            annotations: Default::default(),
        },
        Axiom::SameIndividual {
            individuals: OperandSet::try_new(vec![named.clone(), anon.clone()]).unwrap(),
            annotations: Default::default(),
        },
        Axiom::DifferentIndividuals {
            individuals: OperandSet::try_new(vec![named.clone(), anon.clone()]).unwrap(),
            annotations: Default::default(),
        },
    ];
    for axiom in &axioms {
        for profile in [Profile::El, Profile::Ql] {
            let violation = check_assertion_individuals(profile, axiom).await.unwrap();
            assert_eq!(violation.profile, profile);
            assert!(std::ptr::eq(violation.axiom, axiom));
            assert_eq!(violation.individual, &anon);
        }
        assert!(
            check_assertion_individuals(Profile::Rl, axiom)
                .await
                .is_none()
        );
    }
    let named_assertion =
        Axiom::<(), u32>::class_assertion(ClassExpression::Named(iri("urn:C")), named);
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert!(
            check_assertion_individuals(profile, &named_assertion)
                .await
                .is_none()
        );
    }
}
