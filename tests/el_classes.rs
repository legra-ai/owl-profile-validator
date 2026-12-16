use iri_rfc3987::Iri;
use owl_profile_validator::{ElClassCondition, check_el_class_expressions};
use owl_structural_model::{
    Axiom, ClassExpression, ClassExpressionKind, Individual, ObjectPropertyExpression, OperandSet,
};

type Expression = ClassExpression<(), u32>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn named() -> Expression {
    ClassExpression::Named(iri("urn:Class"))
}

fn subclass(super_class: Expression) -> Axiom<(), u32> {
    Axiom::SubClassOf {
        sub_class: named(),
        super_class,
        annotations: Default::default(),
    }
}

#[tokio::test]
async fn recognizes_nested_disallowed_class_kind_and_borrows_its_exact_expression() {
    let existential = ClassExpression::ObjectSomeValuesFrom {
        property: ObjectPropertyExpression::named(iri("urn:p")),
        filler: Box::new(ClassExpression::ObjectComplementOf(Box::new(named()))),
    };
    let axiom = subclass(ClassExpression::ObjectIntersectionOf(
        OperandSet::try_new(vec![named(), existential]).unwrap(),
    ));
    let violation = check_el_class_expressions(&axiom).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &axiom));
    assert_eq!(
        violation.condition,
        ElClassCondition::DisallowedKind(ClassExpressionKind::ObjectComplementOf),
    );
    let Axiom::SubClassOf {
        super_class: ClassExpression::ObjectIntersectionOf(parts),
        ..
    } = &axiom
    else {
        panic!("expected intersection");
    };
    let ClassExpression::ObjectSomeValuesFrom { filler, .. } = &parts[1] else {
        panic!("expected existential");
    };
    assert!(std::ptr::eq(violation.expression, filler.as_ref()));
}

#[tokio::test]
async fn screens_inverse_roles_inside_object_restrictions() {
    let property = iri("urn:p");
    let named_role = subclass(ClassExpression::ObjectHasSelf {
        property: ObjectPropertyExpression::named(property.clone()),
    });
    assert!(check_el_class_expressions(&named_role).await.is_none());
    let inverse = subclass(ClassExpression::ObjectHasSelf {
        property: ObjectPropertyExpression::inverse_of(property),
    });
    assert_eq!(
        check_el_class_expressions(&inverse)
            .await
            .unwrap()
            .condition,
        ElClassCondition::InverseObjectProperty,
    );
}

#[tokio::test]
async fn nominal_has_exactly_one_named_source_occurrence() {
    let person = Individual::named(iri("urn:person"));
    for (individuals, expected) in [
        (vec![person.clone()], None),
        (
            vec![person.clone(), person],
            Some(ElClassCondition::NominalArity { actual: 2 }),
        ),
        (
            vec![Individual::anonymous(7)],
            Some(ElClassCondition::AnonymousIndividual),
        ),
    ] {
        let axiom = subclass(ClassExpression::ObjectOneOf(
            OperandSet::try_new(individuals).unwrap(),
        ));
        assert_eq!(
            check_el_class_expressions(&axiom)
                .await
                .map(|v| v.condition),
            expected
        );
    }
}
