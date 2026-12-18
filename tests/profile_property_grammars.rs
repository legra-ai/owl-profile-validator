//! The property-expression and property-axiom productions of OWL 2 Profiles
//! §2.2.2/§2.2.5 (EL), §3.2.2/§3.2.5 (QL) and §4.2.5 (RL), including
//! inverse operands and the domain and range class positions.
//!
//! QL and RL use the structural specification's property expressions, so
//! inverses are admitted wherever an object property expression occurs; EL
//! admits named object properties only. Data property expressions are IRIs
//! in every profile; their restricted positions are the data ranges and the
//! domain class expressions.

use iri_rfc3987::Iri;
use owl_profile_validator::{
    Profile, check_axiom_form, check_el_axiom_object_properties, check_el_class_expressions,
    check_ql_class_positions, check_rl_class_positions,
};
use owl_structural_model::{
    Axiom, AxiomAnnotations, ClassExpression, DataRange, Individual, KeyProperties,
    ObjectPropertyChain, ObjectPropertyExpression, OperandSet, SubObjectPropertyExpression,
    UnorderedPair,
};

type A = Axiom<(), u32>;
const THING: &str = "http://www.w3.org/2002/07/owl#Thing";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn p() -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri("urn:p"))
}

fn q() -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri("urn:q"))
}

fn inv() -> ObjectPropertyExpression {
    ObjectPropertyExpression::InverseOf(iri("urn:p"))
}

fn class(name: &str) -> ClassExpression<(), u32> {
    ClassExpression::Named(iri(name))
}

fn some(property: ObjectPropertyExpression, filler: &str) -> ClassExpression<(), u32> {
    ClassExpression::ObjectSomeValuesFrom {
        property,
        filler: Box::new(class(filler)),
    }
}

fn none() -> AxiomAnnotations<(), u32> {
    AxiomAnnotations::empty()
}

fn named(value: &str) -> Individual<u32> {
    Individual::Named(iri(value))
}

/// Every local production check that applies to the axiom in the profile.
async fn admits(profile: Profile, axiom: &A) -> bool {
    if check_axiom_form(profile, axiom).await.is_some() {
        return false;
    }
    match profile {
        Profile::El => {
            check_el_axiom_object_properties(axiom).await.is_none()
                && check_el_class_expressions(axiom).await.is_none()
        }
        Profile::Ql => check_ql_class_positions(axiom).await.is_none(),
        Profile::Rl => check_rl_class_positions(axiom).await.is_none(),
    }
}

async fn expect(axiom: A, el: bool, ql: bool, rl: bool) {
    for (profile, expected) in [(Profile::El, el), (Profile::Ql, ql), (Profile::Rl, rl)] {
        assert_eq!(
            admits(profile, &axiom).await,
            expected,
            "{profile:?} {axiom:?}"
        );
    }
}

#[tokio::test]
async fn object_property_axiom_forms_per_profile() {
    let property =
        |make: fn(ObjectPropertyExpression, AxiomAnnotations<(), u32>) -> A| make(p(), none());
    expect(
        property(|property, annotations| A::FunctionalObjectProperty {
            property,
            annotations,
        }),
        false,
        false,
        true,
    )
    .await;
    expect(
        property(|property, annotations| A::InverseFunctionalObjectProperty {
            property,
            annotations,
        }),
        false,
        false,
        true,
    )
    .await;
    expect(
        property(|property, annotations| A::ReflexiveObjectProperty {
            property,
            annotations,
        }),
        true,
        true,
        false,
    )
    .await;
    expect(
        property(|property, annotations| A::SymmetricObjectProperty {
            property,
            annotations,
        }),
        false,
        true,
        true,
    )
    .await;
    expect(
        property(|property, annotations| A::AsymmetricObjectProperty {
            property,
            annotations,
        }),
        false,
        true,
        true,
    )
    .await;
    expect(
        property(|property, annotations| A::TransitiveObjectProperty {
            property,
            annotations,
        }),
        true,
        false,
        true,
    )
    .await;
    // Profiles §3.1 lists irreflexivity for QL; the §3.2.5 grammar omits it.
    expect(
        property(|property, annotations| A::IrreflexiveObjectProperty {
            property,
            annotations,
        }),
        false,
        false,
        true,
    )
    .await;
    expect(
        A::DisjointObjectProperties {
            properties: OperandSet::try_new(vec![p(), q()]).unwrap(),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::InverseObjectProperties {
            properties: UnorderedPair::new(p(), q()),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    let chain = ObjectPropertyChain::try_new(vec![p(), q()]).unwrap();
    expect(
        A::sub_object_property_of(SubObjectPropertyExpression::Chain(chain), q()),
        true,
        false,
        true,
    )
    .await;
}

#[tokio::test]
async fn inverse_operands_are_admitted_by_ql_and_rl_only() {
    expect(
        A::sub_object_property_of(SubObjectPropertyExpression::Property(inv()), q()),
        false,
        true,
        true,
    )
    .await;
    expect(
        A::sub_object_property_of(SubObjectPropertyExpression::Property(p()), q()),
        true,
        true,
        true,
    )
    .await;
    expect(
        A::EquivalentObjectProperties {
            properties: OperandSet::try_new(vec![inv(), q()]).unwrap(),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::ObjectPropertyDomain {
            property: inv(),
            domain: class("urn:C"),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::ObjectPropertyRange {
            property: inv(),
            range: class("urn:C"),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::object_property_assertion(inv(), named("urn:a"), named("urn:b")),
        false,
        true,
        true,
    )
    .await;
    expect(
        A::HasKey {
            class: class("urn:C"),
            properties: KeyProperties::try_new(vec![inv()], vec![]).unwrap(),
            annotations: none(),
        },
        false,
        false,
        true,
    )
    .await;
    expect(
        A::SubClassOf {
            sub_class: some(inv(), THING),
            super_class: class("urn:C"),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::SubClassOf {
            sub_class: class("urn:C"),
            super_class: some(inv(), "urn:D"),
            annotations: none(),
        },
        false,
        true,
        false,
    )
    .await;
}

#[tokio::test]
async fn domain_and_range_take_superclass_expressions() {
    expect(
        A::ObjectPropertyDomain {
            property: p(),
            domain: ClassExpression::ObjectUnionOf(
                OperandSet::try_new(vec![class("urn:A"), class("urn:B")]).unwrap(),
            ),
            annotations: none(),
        },
        false,
        false,
        false,
    )
    .await;
    expect(
        A::ObjectPropertyRange {
            property: p(),
            range: some(q(), "urn:A"),
            annotations: none(),
        },
        true,
        true,
        false,
    )
    .await;
    expect(
        A::ObjectPropertyRange {
            property: p(),
            range: some(q(), THING),
            annotations: none(),
        },
        true,
        true,
        false,
    )
    .await;
    expect(
        A::DataPropertyDomain {
            property: iri("urn:d"),
            domain: ClassExpression::ObjectAllValuesFrom {
                property: p(),
                filler: Box::new(class("urn:A")),
            },
            annotations: none(),
        },
        false,
        false,
        true,
    )
    .await;
    expect(
        A::DataPropertyDomain {
            property: iri("urn:d"),
            domain: ClassExpression::ObjectComplementOf(Box::new(class("urn:A"))),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
}

#[tokio::test]
async fn data_property_axiom_forms_per_profile() {
    let d = || iri("urn:d");
    let e = || iri("urn:e");
    expect(
        A::SubDataPropertyOf {
            sub_property: d(),
            super_property: e(),
            annotations: none(),
        },
        true,
        true,
        true,
    )
    .await;
    expect(
        A::EquivalentDataProperties {
            properties: OperandSet::try_new(vec![d(), e()]).unwrap(),
            annotations: none(),
        },
        true,
        true,
        true,
    )
    .await;
    expect(
        A::DisjointDataProperties {
            properties: OperandSet::try_new(vec![d(), e()]).unwrap(),
            annotations: none(),
        },
        false,
        true,
        true,
    )
    .await;
    expect(
        A::DataPropertyRange {
            property: d(),
            range: owl_structural_model::UnaryDataRange::try_new(DataRange::Datatype(iri(
                "http://www.w3.org/2001/XMLSchema#string",
            )))
            .unwrap(),
            annotations: none(),
        },
        true,
        true,
        true,
    )
    .await;
    expect(
        A::FunctionalDataProperty {
            property: d(),
            annotations: none(),
        },
        true,
        false,
        true,
    )
    .await;
    expect(
        A::HasKey {
            class: class("urn:C"),
            properties: KeyProperties::try_new(vec![p()], vec![d()]).unwrap(),
            annotations: none(),
        },
        true,
        false,
        true,
    )
    .await;
}

#[tokio::test]
async fn assertion_forms_per_profile() {
    expect(
        A::SameIndividual {
            individuals: OperandSet::try_new(vec![named("urn:a"), named("urn:b")]).unwrap(),
            annotations: none(),
        },
        true,
        false,
        true,
    )
    .await;
    expect(
        A::DifferentIndividuals {
            individuals: OperandSet::try_new(vec![named("urn:a"), named("urn:b")]).unwrap(),
            annotations: none(),
        },
        true,
        true,
        true,
    )
    .await;
    expect(
        A::NegativeObjectPropertyAssertion {
            property: p(),
            source: named("urn:a"),
            target: named("urn:b"),
            annotations: none(),
        },
        true,
        false,
        true,
    )
    .await;
}
