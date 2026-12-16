use iri_rfc3987::Iri;
use owl_profile_validator::{
    PropertyHierarchyWorkLimit, RegularityCondition, check_property_hierarchy_regularity,
};
use owl_structural_model::{
    Axiom, ObjectPropertyChain, ObjectPropertyExpression, OperandSet, SubObjectPropertyExpression,
    UnorderedPair,
};

const TOP: &str = "http://www.w3.org/2002/07/owl#topObjectProperty";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn role(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri(value))
}

fn inverse(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::InverseOf(iri(value))
}

fn sub(sub: &str, sup: &str) -> Axiom {
    Axiom::sub_object_property_of(SubObjectPropertyExpression::Property(role(sub)), role(sup))
}

fn chain(members: Vec<ObjectPropertyExpression>, sup: ObjectPropertyExpression) -> Axiom {
    Axiom::sub_object_property_of(
        SubObjectPropertyExpression::Chain(ObjectPropertyChain::try_new(members).unwrap()),
        sup,
    )
}

fn check(axioms: &[Axiom]) -> Option<(usize, RegularityCondition)> {
    check_property_hierarchy_regularity(axioms, 1_000)
        .unwrap()
        .map(|violation| {
            let index = axioms
                .iter()
                .position(|axiom| std::ptr::eq(axiom, violation.axiom))
                .unwrap();
            (index, violation.condition)
        })
}

#[test]
fn accepts_every_admissible_chain_shape() {
    let axioms = [
        chain(vec![role("urn:r"), role("urn:r")], role("urn:r")),
        chain(vec![role("urn:a"), role("urn:b")], role("urn:c")),
        chain(
            vec![role("urn:c"), role("urn:a"), role("urn:b")],
            role("urn:c"),
        ),
        chain(
            vec![role("urn:a"), role("urn:b"), role("urn:d")],
            role("urn:d"),
        ),
        chain(vec![role("urn:d"), role("urn:c")], role(TOP)),
        Axiom::transitive_object_property(role("urn:r")),
        sub("urn:a", "urn:c"),
        Axiom::EquivalentObjectProperties {
            properties: OperandSet::try_new(vec![role("urn:e"), role("urn:c")]).unwrap(),
            annotations: Default::default(),
        },
    ];
    assert_eq!(check(&axioms), None);
}

#[test]
fn rejects_mutually_dependent_chains() {
    let axioms = [
        chain(vec![role("urn:r"), role("urn:s")], role("urn:t")),
        chain(vec![role("urn:t"), role("urn:u")], role("urn:r")),
    ];
    let (index, condition) = check(&axioms).unwrap();
    assert!(index < 2);
    assert_eq!(condition, RegularityCondition::OrderCycle);
}

#[test]
fn rejects_a_chain_member_that_the_superproperty_reaches_by_subproperty() {
    let axioms = [
        chain(vec![role("urn:r"), role("urn:s")], role("urn:t")),
        sub("urn:t", "urn:mid"),
        sub("urn:mid", "urn:s"),
    ];
    assert_eq!(check(&axioms), Some((0, RegularityCondition::OrderCycle)));
}

#[test]
fn an_inverse_member_ranks_with_its_named_property() {
    let axioms = [chain(vec![inverse("urn:r"), role("urn:s")], role("urn:r"))];
    assert_eq!(check(&axioms), Some((0, RegularityCondition::OrderCycle)));
}

#[test]
fn rejects_a_superproperty_inside_or_at_both_ends_of_a_long_chain() {
    let inner = [chain(
        vec![role("urn:a"), role("urn:r"), role("urn:b")],
        role("urn:r"),
    )];
    assert_eq!(check(&inner), Some((0, RegularityCondition::OrderCycle)));

    let ends = [chain(
        vec![role("urn:r"), role("urn:a"), role("urn:r")],
        role("urn:r"),
    )];
    assert_eq!(
        check(&ends),
        Some((0, RegularityCondition::SuperPropertyAtBothEnds))
    );
}

#[test]
fn reports_work_exhaustion() {
    let axioms = [
        chain(vec![role("urn:r"), role("urn:s")], role("urn:t")),
        sub("urn:t", "urn:s"),
    ];
    assert_eq!(
        check_property_hierarchy_regularity(&axioms, 3),
        Err(PropertyHierarchyWorkLimit { limit: 3 })
    );
}

/// `X A ⊑ B`, `B ⊑ C`, `C Y ⊑ D`, `D ⊑ A` entails `X A Y ⊑ A`, a
/// context-free hierarchy. Sub-property implies `≤`, so the cycle
/// `A < B ≤ C < D ≤ A` has no strict order (Horrocks, Kutz and Sattler, KR
/// 2006, Definition 1; OWLAPI `OWLObjectPropertyManager` orders chain
/// members and sub-properties in one closure).
#[test]
fn rejects_a_cycle_alternating_twice_between_order_and_subproperty_edges() {
    let axioms = [
        chain(vec![role("urn:x"), role("urn:a")], role("urn:b")),
        sub("urn:b", "urn:c"),
        chain(vec![role("urn:c"), role("urn:y")], role("urn:d")),
        sub("urn:d", "urn:a"),
    ];
    let (index, condition) = check(&axioms).unwrap();
    assert!(index == 0 || index == 2);
    assert_eq!(condition, RegularityCondition::OrderCycle);
}

#[test]
fn rejects_an_alternating_cycle_closed_through_inverses() {
    let axioms = [
        chain(vec![role("urn:x"), role("urn:a")], role("urn:b")),
        Axiom::InverseObjectProperties {
            properties: UnorderedPair::new(role("urn:b"), role("urn:c")),
            annotations: Default::default(),
        },
        chain(vec![inverse("urn:c"), role("urn:y")], role("urn:d")),
        sub("urn:d", "urn:a"),
    ];
    assert_eq!(
        check(&axioms).map(|(_, c)| c),
        Some(RegularityCondition::OrderCycle)
    );
}

#[test]
fn accepts_a_subproperty_cycle_without_a_strict_edge_beside_a_chain() {
    let axioms = [
        sub("urn:a", "urn:b"),
        sub("urn:b", "urn:a"),
        chain(vec![role("urn:a"), role("urn:x")], role("urn:c")),
        sub("urn:c", "urn:d"),
    ];
    assert_eq!(check(&axioms), None);
}
