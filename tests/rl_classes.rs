use iri_rfc3987::Iri;
use owl_profile_validator::{RlClassCondition, RlClassPosition, check_rl_class_positions};
use owl_structural_model::{
    Axiom, Cardinality, ClassExpression, ClassExpressionKind, ObjectPropertyExpression, OperandSet,
};

type Expr = ClassExpression<(), u32>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn class(name: &str) -> Expr {
    ClassExpression::Named(iri(name))
}

fn thing() -> Expr {
    class("http://www.w3.org/2002/07/owl#Thing")
}

fn role() -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri("urn:p"))
}

fn subclass(lhs: Expr, rhs: Expr) -> Axiom<(), u32> {
    Axiom::SubClassOf {
        sub_class: lhs,
        super_class: rhs,
        annotations: Default::default(),
    }
}

#[tokio::test]
async fn owl_thing_is_an_exception_only_in_specific_filler_positions() {
    let some = ClassExpression::ObjectSomeValuesFrom {
        property: role(),
        filler: Box::new(thing()),
    };
    let max = ClassExpression::ObjectMaxCardinality {
        property: role(),
        cardinality: 1.into(),
        filler: Box::new(thing()),
    };
    assert!(
        check_rl_class_positions(&subclass(some, max))
            .await
            .is_none()
    );
    let root_thing = subclass(thing(), class("urn:C"));
    let violation = check_rl_class_positions(&root_thing).await.unwrap();
    assert_eq!(violation.position, RlClassPosition::SubClass);
    assert_eq!(violation.condition, RlClassCondition::OwlThing);
    let all = ClassExpression::ObjectAllValuesFrom {
        property: role(),
        filler: Box::new(thing()),
    };
    let axiom = subclass(class("urn:C"), all);
    let violation = check_rl_class_positions(&axiom).await.unwrap();
    assert_eq!(violation.position, RlClassPosition::SuperClass);
    assert_eq!(violation.condition, RlClassCondition::OwlThing);
}

#[tokio::test]
async fn a_superclass_complement_admits_unions_in_its_subclass_operand() {
    let union = ClassExpression::ObjectUnionOf(
        OperandSet::try_new(vec![class("urn:C"), class("urn:D")]).unwrap(),
    );
    let complement = ClassExpression::ObjectComplementOf(Box::new(union.clone()));
    assert!(
        check_rl_class_positions(&subclass(class("urn:C"), complement))
            .await
            .is_none()
    );
    let axiom = Axiom::EquivalentClasses {
        classes: OperandSet::try_new(vec![class("urn:C"), union]).unwrap(),
        annotations: Default::default(),
    };
    let violation = check_rl_class_positions(&axiom).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &axiom));
    assert_eq!(violation.position, RlClassPosition::Equivalent);
    assert_eq!(
        violation.condition,
        RlClassCondition::DisallowedKind(ClassExpressionKind::ObjectUnionOf)
    );
}

#[tokio::test]
async fn maximum_cardinality_checks_arbitrarily_large_normalized_integers() {
    let max = |value| ClassExpression::ObjectMaxCardinality {
        cardinality: Cardinality::try_new(value).unwrap(),
        property: role(),
        filler: Box::new(class("urn:Filler")),
    };
    for allowed in ["0", "1", "0001"] {
        assert!(
            check_rl_class_positions(&subclass(class("urn:C"), max(allowed)))
                .await
                .is_none()
        );
    }
    let invalid = subclass(class("urn:C"), max("999999999999999999999999999999999999"));
    let violation = check_rl_class_positions(&invalid).await.unwrap();
    assert_eq!(violation.condition, RlClassCondition::MaximumCardinality);
    assert_eq!(
        violation.expression.kind(),
        ClassExpressionKind::ObjectMaxCardinality
    );
}

#[tokio::test]
async fn data_maximum_checks_the_cardinality_in_class_assertions() {
    let assertion = |maximum| Axiom::ClassAssertion {
        individual: owl_structural_model::Individual::Anonymous(9_u32),
        class: ClassExpression::DataMaxCardinality {
            property: iri("urn:data"),
            cardinality: Cardinality::from(maximum),
            range: owl_structural_model::UnaryDataRange::try_new(
                owl_structural_model::DataRange::<()>::Datatype(iri(
                    "http://www.w3.org/2001/XMLSchema#string",
                )),
            )
            .unwrap(),
        },
        annotations: Default::default(),
    };
    assert!(check_rl_class_positions(&assertion(0)).await.is_none());
    let invalid = assertion(2);
    let violation = check_rl_class_positions(&invalid).await.unwrap();
    assert_eq!(violation.position, RlClassPosition::SuperClass);
    assert_eq!(violation.condition, RlClassCondition::MaximumCardinality);
}
