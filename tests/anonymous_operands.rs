use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousOperandPosition, AnonymousOperandWorkLimit, OntologyDocument,
    check_dl_anonymous_operands,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, Individual,
    ObjectPropertyExpression, OperandSet,
};

type TestAxiom = Axiom<(), u32>;
type TestClass = ClassExpression<(), u32>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn named() -> Individual<u32> {
    Individual::Named(iri("urn:named"))
}

fn role() -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri("urn:role"))
}

#[test]
fn checks_four_axiom_forms_and_preserves_other_assertions() {
    let anonymous = Individual::Anonymous(7);
    let operands = || OperandSet::try_new(vec![named(), anonymous.clone()]).unwrap();
    for axiom in [
        TestAxiom::SameIndividual {
            individuals: operands(),
            annotations: Default::default(),
        },
        TestAxiom::DifferentIndividuals {
            individuals: operands(),
            annotations: Default::default(),
        },
        TestAxiom::negative_object_property_assertion(role(), named(), anonymous.clone()),
        TestAxiom::NegativeDataPropertyAssertion {
            property: iri("urn:data"),
            source: anonymous.clone(),
            value: (),
            annotations: Default::default(),
        },
    ] {
        let rows = [axiom];
        let violation = check_dl_anonymous_operands(&[OntologyDocument::new(&rows)], 3)
            .unwrap()
            .unwrap();
        assert!(std::ptr::eq(violation.axiom, &rows[0]));
        assert_eq!(violation.individual.node, &7);
        assert!(
            matches!(violation.position, AnonymousOperandPosition::Assertion(operand) if operand == &anonymous)
        );
    }
    let allowed = [
        TestAxiom::object_property_assertion(role(), anonymous.clone(), named()),
        TestAxiom::class_assertion(TestClass::thing(), anonymous.clone()),
        TestAxiom::DataPropertyAssertion {
            property: iri("urn:data"),
            source: anonymous,
            value: (),
            annotations: Default::default(),
        },
    ];
    assert_eq!(
        check_dl_anonymous_operands(&[OntologyDocument::new(&allowed)], 4).unwrap(),
        None
    );
}

#[test]
fn examines_one_of_and_has_value_in_nested_class_positions_with_exact_budget() {
    let one_of = TestClass::object_one_of(vec![named(), Individual::Anonymous(17)]).unwrap();
    let rows = [TestAxiom::sub_class_of(
        TestClass::thing(),
        TestClass::object_some_values_from(role(), one_of),
    )];
    assert_eq!(
        check_dl_anonymous_operands(&[OntologyDocument::new(&rows)], 5),
        Err(AnonymousOperandWorkLimit { limit: 5 })
    );
    let failure = check_dl_anonymous_operands(&[OntologyDocument::new(&rows)], 6)
        .unwrap()
        .unwrap();
    assert_eq!(failure.individual.node, &17);
    let TestAxiom::SubClassOf {
        super_class: TestClass::ObjectSomeValuesFrom { filler, .. },
        ..
    } = &rows[0]
    else {
        unreachable!()
    };
    assert!(matches!(
        failure.position,
        AnonymousOperandPosition::ClassExpression { expression, operand }
            if std::ptr::eq(expression, filler.as_ref()) && operand == &Individual::Anonymous(17)
    ));

    let rows = [TestAxiom::class_assertion(
        TestClass::object_has_value(role(), Individual::Anonymous(18)),
        named(),
    )];
    let failure = check_dl_anonymous_operands(&[OntologyDocument::new(&rows)], 3)
        .unwrap()
        .unwrap();
    assert_eq!(failure.individual.node, &18);
}

#[test]
fn reports_anonymous_values_inside_annotations_of_forbidden_axiom_forms() {
    let child = Annotation::new(iri("urn:child"), AnnotationValue::AnonymousIndividual(31));
    let parent = Annotation::new(iri("urn:parent"), AnnotationValue::Iri(iri("urn:value")))
        .with_annotations(AxiomAnnotations::new(vec![child]));
    let annotations = AxiomAnnotations::new(vec![parent]);
    let prohibited = [
        TestAxiom::negative_object_property_assertion(role(), named(), named())
            .with_annotations(annotations.clone()),
    ];
    assert_eq!(
        check_dl_anonymous_operands(&[OntologyDocument::new(&prohibited)], 4),
        Err(AnonymousOperandWorkLimit { limit: 4 })
    );
    let failure = check_dl_anonymous_operands(&[OntologyDocument::new(&prohibited)], 5)
        .unwrap()
        .unwrap();
    assert_eq!(failure.individual.node, &31);
    assert!(matches!(
        failure.position,
        AnonymousOperandPosition::AxiomAnnotation(annotation)
            if std::ptr::eq(annotation, &prohibited[0].annotations().as_slice()[0].annotations().as_slice()[0])
    ));
    let allowed = [
        TestAxiom::object_property_assertion(role(), named(), named())
            .with_annotations(annotations),
    ];
    assert_eq!(
        check_dl_anonymous_operands(&[OntologyDocument::new(&allowed)], 1).unwrap(),
        None
    );
}
