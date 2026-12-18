use iri_rfc3987::Iri;
use owl_profile_validator::{DataRangeCondition, Profile, check_axiom_data_ranges};
use owl_structural_model::{
    Axiom, ClassExpression, DataRange, ObjectPropertyExpression, OperandSet,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn boolean() -> DataRange<()> {
    DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#boolean"))
}

#[tokio::test]
async fn reports_range_in_nested_cardinality_inside_a_class_axiom() {
    let axiom = Axiom::<(), u32>::EquivalentClasses {
        classes: OperandSet::try_new(vec![
            ClassExpression::Named(iri("urn:A")),
            ClassExpression::ObjectMaxCardinality {
                cardinality: 1.into(),
                property: ObjectPropertyExpression::Named(iri("urn:p")),
                filler: Box::new(ClassExpression::DataMaxCardinality {
                    cardinality: 1.into(),
                    property: iri("urn:d"),
                    range: owl_structural_model::UnaryDataRange::try_new(boolean()).unwrap(),
                }),
            },
        ])
        .unwrap(),
        annotations: Default::default(),
    };
    let violation = check_axiom_data_ranges(Profile::El, &axiom).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &axiom));
    assert_eq!(violation.violation.range, &boolean());
    assert_eq!(
        violation.violation.condition,
        DataRangeCondition::UnsupportedDatatype
    );
    assert!(check_axiom_data_ranges(Profile::Rl, &axiom).await.is_none());
}

#[tokio::test]
async fn checks_direct_ranges_in_property_and_datatype_definition_axioms() {
    let range = Axiom::<(), u32>::DataPropertyRange {
        property: iri("urn:d"),
        range: owl_structural_model::UnaryDataRange::try_new(boolean()).unwrap(),
        annotations: Default::default(),
    };
    let definition = Axiom::<(), u32>::DatatypeDefinition {
        datatype: iri("urn:T"),
        range: boolean(),
        annotations: Default::default(),
    };
    for axiom in [&range, &definition] {
        let violation = check_axiom_data_ranges(Profile::Ql, axiom).await.unwrap();
        assert!(std::ptr::eq(violation.axiom, axiom));
        assert_eq!(violation.violation.range, &boolean());
    }
}
