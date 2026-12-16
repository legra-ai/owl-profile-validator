use iri_rfc3987::Iri;
use owl_profile_validator::{
    PropertyHierarchyWorkLimit, SimplePropertyPosition, check_simple_object_properties,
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

#[test]
fn transitive_property_rejected_in_every_restricted_axiom_position() {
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
        let violation = check_simple_object_properties(&axioms, 100)
            .unwrap()
            .unwrap();
        assert!(std::ptr::eq(violation.axiom, &axioms[1]));
        assert_eq!(violation.property, &role("urn:r"));
        assert_eq!(violation.position, position);
    }
}

#[test]
fn nested_cardinality_and_self_restrictions_need_simple_properties() {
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
        let violation = check_simple_object_properties(&axioms, 100)
            .unwrap()
            .unwrap();
        assert!(std::ptr::eq(violation.axiom, &axioms[1]));
        assert_eq!(violation.position, position);
    }
}

#[test]
fn composite_subproperty_makes_its_ancestors_and_their_inverses_non_simple() {
    let axioms = [
        Axiom::transitive_object_property(inverse("urn:t")),
        sub(role("urn:t"), role("urn:mid")),
        sub(role("urn:mid"), role("urn:top")),
        Axiom::functional_object_property(inverse("urn:top")),
    ];
    let violation = check_simple_object_properties(&axioms, 100)
        .unwrap()
        .unwrap();
    assert!(std::ptr::eq(violation.axiom, &axioms[3]));
    assert_eq!(violation.property, &inverse("urn:top"));
}

#[test]
fn equivalence_inverse_and_symmetry_propagate_compositeness() {
    let equivalent = [
        chain(&["urn:a", "urn:b"], role("urn:p")),
        Axiom::EquivalentObjectProperties {
            properties: OperandSet::try_new(vec![role("urn:q"), role("urn:p")]).unwrap(),
            annotations: Default::default(),
        },
        Axiom::asymmetric_object_property(role("urn:q")),
    ];
    assert!(
        check_simple_object_properties(&equivalent, 100)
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
    let violation = check_simple_object_properties(&inverses, 100)
        .unwrap()
        .unwrap();
    assert_eq!(violation.property, &role("urn:q"));
}

#[test]
fn subproperties_of_composite_properties_stay_simple() {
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
    assert_eq!(check_simple_object_properties(&axioms, 100), Ok(None));
    assert_eq!(
        check_simple_object_properties(&axioms, 2),
        Err(PropertyHierarchyWorkLimit { limit: 2 })
    );
}
