mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AxiomPosition, PropertyHierarchyWorkLimit, SimpleObjectProperties, SimplePropertyPosition,
};
use owl_structural_model::{
    Axiom, Cardinality, ClassExpression, ObjectPropertyChain, ObjectPropertyExpression, OperandSet,
    SubObjectPropertyExpression, UnorderedPair,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn role(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri(value))
}

fn inverse(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::InverseOf(iri(value))
}

fn sub(sub: ObjectPropertyExpression, sup: ObjectPropertyExpression) -> Axiom {
    Axiom::sub_object_property_of(SubObjectPropertyExpression::Property(sub), sup)
}

fn chain(members: &[&str], sup: ObjectPropertyExpression) -> Axiom {
    Axiom::sub_object_property_of(
        SubObjectPropertyExpression::Chain(
            ObjectPropertyChain::try_new(members.iter().map(|member| role(member)).collect())
                .unwrap(),
        ),
        sup,
    )
}

fn thing() -> ClassExpression {
    ClassExpression::Named(iri("http://www.w3.org/2002/07/owl#Thing"))
}

fn subclass(super_class: ClassExpression) -> Axiom {
    Axiom::sub_class_of(ClassExpression::Named(iri("urn:c")), super_class)
}

fn one() -> Cardinality {
    Cardinality::try_new("1").unwrap()
}

#[tokio::test]
async fn transitive_property_rejected_in_every_restricted_axiom_position() {
    let restricted: [(Axiom, SimplePropertyPosition); 5] = [
        (
            Axiom::functional_object_property(role("urn:r")),
            SimplePropertyPosition::FunctionalObjectProperty,
        ),
        (
            Axiom::inverse_functional_object_property(role("urn:r")),
            SimplePropertyPosition::InverseFunctionalObjectProperty,
        ),
        (
            Axiom::irreflexive_object_property(role("urn:r")),
            SimplePropertyPosition::IrreflexiveObjectProperty,
        ),
        (
            Axiom::asymmetric_object_property(role("urn:r")),
            SimplePropertyPosition::AsymmetricObjectProperty,
        ),
        (
            Axiom::DisjointObjectProperties {
                properties: OperandSet::try_new(vec![role("urn:s"), role("urn:r")]).unwrap(),
                annotations: Default::default(),
            },
            SimplePropertyPosition::DisjointObjectProperties,
        ),
    ];
    for (axiom, position) in restricted {
        let axioms = [Axiom::transitive_object_property(role("urn:r")), axiom];
        let violation = scan(SimpleObjectProperties::new(100), &axioms)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(violation.position, AxiomPosition::new(1));
        assert_eq!(violation.property, role("urn:r"));
        assert_eq!(violation.restriction, position);
    }
}

#[tokio::test]
async fn nested_cardinality_and_self_restrictions_need_simple_properties() {
    let restricted: [(ClassExpression, SimplePropertyPosition); 4] = [
        (
            ClassExpression::object_min_cardinality(one(), role("urn:r"), None),
            SimplePropertyPosition::ObjectMinCardinality,
        ),
        (
            ClassExpression::object_max_cardinality(one(), role("urn:r"), None),
            SimplePropertyPosition::ObjectMaxCardinality,
        ),
        (
            ClassExpression::object_exact_cardinality(one(), role("urn:r"), None),
            SimplePropertyPosition::ObjectExactCardinality,
        ),
        (
            ClassExpression::object_has_self(role("urn:r")),
            SimplePropertyPosition::ObjectHasSelf,
        ),
    ];
    for (restriction, position) in restricted {
        let nested = ClassExpression::object_some_values_from(role("urn:s"), restriction);
        let axioms = [chain(&["urn:a", "urn:b"], role("urn:r")), subclass(nested)];
        let violation = scan(SimpleObjectProperties::new(100), &axioms)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(violation.position, AxiomPosition::new(1));
        assert_eq!(violation.restriction, position);
    }
}

#[tokio::test]
async fn composite_subproperty_makes_its_ancestors_and_their_inverses_non_simple() {
    let axioms = [
        Axiom::transitive_object_property(inverse("urn:t")),
        sub(role("urn:t"), role("urn:mid")),
        sub(role("urn:mid"), role("urn:top")),
        Axiom::functional_object_property(inverse("urn:top")),
    ];
    let violation = scan(SimpleObjectProperties::new(100), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.position, AxiomPosition::new(3));
    assert_eq!(violation.property, inverse("urn:top"));
}

#[tokio::test]
async fn equivalence_inverse_and_symmetry_propagate_compositeness() {
    let equivalent = [
        chain(&["urn:a", "urn:b"], role("urn:p")),
        Axiom::EquivalentObjectProperties {
            properties: OperandSet::try_new(vec![role("urn:q"), role("urn:p")]).unwrap(),
            annotations: Default::default(),
        },
        Axiom::asymmetric_object_property(role("urn:q")),
    ];
    assert!(
        scan(SimpleObjectProperties::new(100), &equivalent)
            .await
            .unwrap()
            .is_some()
    );

    let inverses: [Axiom; 3] = [
        Axiom::transitive_object_property(role("urn:p")),
        Axiom::InverseObjectProperties {
            properties: UnorderedPair::new(role("urn:p"), role("urn:q")),
            annotations: Default::default(),
        },
        Axiom::irreflexive_object_property(role("urn:q")),
    ];
    let violation = scan(SimpleObjectProperties::new(100), &inverses)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.property, role("urn:q"));
}

#[tokio::test]
async fn subproperties_of_composite_properties_stay_simple() {
    let axioms = [
        Axiom::transitive_object_property(role("urn:t")),
        sub(role("urn:s"), role("urn:t")),
        Axiom::functional_object_property(role("urn:s")),
        Axiom::functional_object_property(inverse("urn:s")),
        subclass(ClassExpression::object_max_cardinality(
            one(),
            role("urn:s"),
            Some(thing()),
        )),
        Axiom::transitive_object_property(role("urn:other")),
    ];
    assert_eq!(
        scan(SimpleObjectProperties::new(100), &axioms).await,
        Ok(None)
    );
    assert_eq!(
        scan(SimpleObjectProperties::new(2), &axioms).await,
        Err(PropertyHierarchyWorkLimit { limit: 2 })
    );
}

const TOP: &str = "http://www.w3.org/2002/07/owl#topObjectProperty";
const BOTTOM: &str = "http://www.w3.org/2002/07/owl#bottomObjectProperty";

/// §11.1: `owl:topObjectProperty` and `owl:bottomObjectProperty` are
/// composite, so they and every property they reach through `→` are
/// non-simple.
#[tokio::test]
async fn top_and_bottom_object_properties_are_composite() {
    for builtin in [TOP, BOTTOM] {
        let direct: [Axiom; 1] = [Axiom::FunctionalObjectProperty {
            property: role(builtin),
            annotations: Default::default(),
        }];
        let violation = scan(SimpleObjectProperties::new(100), &direct)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            violation.restriction,
            SimplePropertyPosition::FunctionalObjectProperty
        );

        let nested = [subclass(ClassExpression::ObjectHasSelf {
            property: inverse(builtin),
        })];
        assert!(
            scan(SimpleObjectProperties::new(100), &nested)
                .await
                .unwrap()
                .is_some()
        );
    }
    let reached = [
        sub(role(BOTTOM), role("urn:p")),
        Axiom::IrreflexiveObjectProperty {
            property: role("urn:p"),
            annotations: Default::default(),
        },
    ];
    let violation = scan(SimpleObjectProperties::new(100), &reached)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.property, role("urn:p"));
    let unrelated = [
        sub(role("urn:p"), role(TOP)),
        Axiom::IrreflexiveObjectProperty {
            property: role("urn:p"),
            annotations: Default::default(),
        },
    ];
    assert_eq!(
        scan(SimpleObjectProperties::new(100), &unrelated)
            .await
            .unwrap(),
        None
    );
}
