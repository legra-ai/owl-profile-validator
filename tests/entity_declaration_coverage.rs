mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomPosition, EntityDeclarationCoverage, EntityDeclarationWorkLimit};
use owl_structural_model::{Axiom, ClassExpression, Entity, EntityKind, ObjectPropertyExpression};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

fn declaration(kind: EntityKind, text: &str) -> Axiom {
    Axiom::declaration(Entity::new(kind, iri(text)))
}

#[tokio::test]
async fn reports_nested_inverse_role_and_then_missing_filler() {
    let use_axiom: Axiom = Axiom::sub_class_of(
        ClassExpression::named(iri("http://www.w3.org/2002/07/owl#Thing")),
        ClassExpression::object_some_values_from(
            ObjectPropertyExpression::inverse_of(iri("urn:role")),
            ClassExpression::named(iri("urn:filler")),
        ),
    );
    let wrong = [
        use_axiom.clone(),
        declaration(EntityKind::DataProperty, "urn:role"),
    ];
    let first = scan(EntityDeclarationCoverage::new(6), &wrong)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (first.kind, first.iri.as_str()),
        (EntityKind::ObjectProperty, "urn:role")
    );
    assert_eq!(first.position, AxiomPosition::new(0));
    assert_eq!(
        scan(EntityDeclarationCoverage::new(5), &wrong).await,
        Err(EntityDeclarationWorkLimit { limit: 5 })
    );

    let right = [
        use_axiom.clone(),
        declaration(EntityKind::ObjectProperty, "urn:role"),
    ];
    let second = scan(EntityDeclarationCoverage::new(7), &right)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (second.kind, second.iri.as_str()),
        (EntityKind::Class, "urn:filler")
    );
    let complete = [
        use_axiom,
        declaration(EntityKind::ObjectProperty, "urn:role"),
        declaration(EntityKind::Class, "urn:filler"),
    ];
    assert_eq!(
        scan(EntityDeclarationCoverage::new(10), &complete)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn checks_direct_superproperty_and_disjoint_union_head() {
    let data: Axiom = Axiom::SubDataPropertyOf {
        sub_property: iri("http://www.w3.org/2002/07/owl#bottomDataProperty"),
        super_property: iri("urn:super"),
        annotations: Default::default(),
    };
    let closure = [data];
    let violation = scan(EntityDeclarationCoverage::new(4), &closure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (violation.kind, violation.iri.as_str()),
        (EntityKind::DataProperty, "urn:super")
    );

    let union: Axiom = Axiom::DisjointUnion {
        class: iri("urn:head"),
        classes: owl_structural_model::OperandSet::try_new(vec![
            ClassExpression::named(iri("http://www.w3.org/2002/07/owl#Thing")),
            ClassExpression::named(iri("http://www.w3.org/2002/07/owl#Nothing")),
        ])
        .unwrap(),
        annotations: Default::default(),
    };
    let closure = [union];
    let violation = scan(EntityDeclarationCoverage::new(4), &closure)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (violation.kind, violation.iri.as_str()),
        (EntityKind::Class, "urn:head")
    );
}

#[tokio::test]
async fn visits_ordered_chain_members_and_multi_property_data_restrictions() {
    let chain = owl_structural_model::ObjectPropertyChain::try_new(vec![
        ObjectPropertyExpression::named(iri("http://www.w3.org/2002/07/owl#topObjectProperty")),
        ObjectPropertyExpression::inverse_of(iri("urn:member")),
    ])
    .unwrap();
    let chain_axiom: Axiom = Axiom::sub_object_property_of(
        owl_structural_model::SubObjectPropertyExpression::Chain(chain),
        ObjectPropertyExpression::named(iri("http://www.w3.org/2002/07/owl#topObjectProperty")),
    );
    let restriction: Axiom = Axiom::sub_class_of(
        ClassExpression::thing(),
        ClassExpression::data_some_values_from(
            vec![
                iri("http://www.w3.org/2002/07/owl#topDataProperty"),
                iri("urn:column"),
            ],
            owl_structural_model::DataRange::nary_datatype(
                iri("http://www.w3.org/2001/XMLSchema#string"),
                owl_structural_model::DataArity::try_new(2).unwrap(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let initial = [chain_axiom.clone(), restriction.clone()];
    let missing = scan(EntityDeclarationCoverage::new(12), &initial)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (missing.kind, missing.iri.as_str()),
        (EntityKind::ObjectProperty, "urn:member")
    );
    let without_column = [
        chain_axiom.clone(),
        restriction.clone(),
        declaration(EntityKind::ObjectProperty, "urn:member"),
    ];
    let missing = scan(EntityDeclarationCoverage::new(12), &without_column)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (missing.kind, missing.iri.as_str()),
        (EntityKind::DataProperty, "urn:column")
    );
    let complete = [
        chain_axiom,
        restriction,
        declaration(EntityKind::ObjectProperty, "urn:member"),
        declaration(EntityKind::DataProperty, "urn:column"),
    ];
    assert_eq!(
        scan(EntityDeclarationCoverage::new(16), &complete)
            .await
            .unwrap(),
        None
    );
}
