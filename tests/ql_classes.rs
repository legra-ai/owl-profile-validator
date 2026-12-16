use iri_rfc3987::Iri;
use owl_profile_validator::{QlClassCondition, QlClassPosition, check_ql_class_positions};
use owl_structural_model::{
    Axiom, ClassExpression, ClassExpressionKind, Individual, ObjectPropertyExpression, OperandSet,
};

fn iri(iri: &str) -> Iri<String> {
    Iri::parse_owned(iri.to_owned()).unwrap()
}

fn some(filler: ClassExpression) -> ClassExpression {
    ClassExpression::ObjectSomeValuesFrom {
        property: ObjectPropertyExpression::named(iri("urn:p")),
        filler: Box::new(filler),
    }
}

#[tokio::test]
async fn an_object_existential_in_subclass_position_requires_owl_thing() {
    let allowed = ClassExpression::Named(iri("http://www.w3.org/2002/07/owl#Thing"));
    let named = ClassExpression::Named(iri("urn:C"));
    let mut axiom = Axiom::SubClassOf {
        sub_class: some(allowed),
        super_class: some(named.clone()),
        annotations: Default::default(),
    };
    assert!(check_ql_class_positions(&axiom).await.is_none());
    let Axiom::SubClassOf { sub_class, .. } = &mut axiom else {
        unreachable!()
    };
    *sub_class = some(named);
    let violation = check_ql_class_positions(&axiom).await.unwrap();
    assert_eq!(violation.position, QlClassPosition::SubClass);
    assert_eq!(
        violation.condition,
        QlClassCondition::ExpectedOwlThingFiller
    );
    assert!(std::ptr::eq(violation.axiom, &axiom));
}

#[tokio::test]
async fn a_superclass_complement_switches_its_operand_to_subclass_grammar() {
    let named = ClassExpression::Named(iri("urn:C"));
    let union = ClassExpression::ObjectUnionOf(
        OperandSet::try_new(vec![named.clone(), ClassExpression::Named(iri("urn:D"))]).unwrap(),
    );
    let complement = ClassExpression::ObjectComplementOf(Box::new(union));
    let axiom: Axiom = Axiom::ObjectPropertyRange {
        property: ObjectPropertyExpression::named(iri("urn:p")),
        range: ClassExpression::ObjectIntersectionOf(
            OperandSet::try_new(vec![named, complement]).unwrap(),
        ),
        annotations: Default::default(),
    };
    let violation = check_ql_class_positions(&axiom).await.unwrap();
    assert_eq!(violation.position, QlClassPosition::SubClass);
    assert_eq!(
        violation.condition,
        QlClassCondition::DisallowedKind(ClassExpressionKind::ObjectUnionOf),
    );
    assert_eq!(
        violation.expression.kind(),
        ClassExpressionKind::ObjectUnionOf
    );
}

#[tokio::test]
async fn class_assertions_are_named_even_when_an_expression_fits_subclass_grammar() {
    let class = some(ClassExpression::Named(iri(
        "http://www.w3.org/2002/07/owl#Thing",
    )));
    let axiom = Axiom::ClassAssertion {
        class,
        individual: Individual::Named(iri("urn:individual")),
        annotations: Default::default(),
    };
    let violation = check_ql_class_positions(&axiom).await.unwrap();
    assert_eq!(violation.position, QlClassPosition::Assertion);
    assert_eq!(
        violation.condition,
        QlClassCondition::DisallowedKind(ClassExpressionKind::ObjectSomeValuesFrom),
    );
}

#[tokio::test]
async fn an_object_existential_in_superclass_position_requires_a_named_filler() {
    let named = ClassExpression::Named(iri("urn:C"));
    let compound = ClassExpression::ObjectComplementOf(Box::new(named.clone()));
    let axiom = Axiom::DataPropertyDomain {
        property: iri("urn:p"),
        domain: some(compound),
        annotations: Default::default(),
    };
    let violation = check_ql_class_positions(&axiom).await.unwrap();
    assert_eq!(violation.position, QlClassPosition::SuperClass);
    assert_eq!(violation.condition, QlClassCondition::ExpectedNamedFiller);
    assert_eq!(
        violation.expression.kind(),
        ClassExpressionKind::ObjectComplementOf
    );
}
