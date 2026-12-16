use iri_rfc3987::Iri;
use owl_profile_validator::{ElChainRangeWorkLimit, check_el_chain_ranges};
use owl_structural_model::{
    Axiom, ClassExpression, ObjectPropertyChain, ObjectPropertyExpression,
    SubObjectPropertyExpression,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn role(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri(value))
}

fn simple(sub: &str, sup: &str) -> Axiom {
    Axiom::sub_object_property_of(SubObjectPropertyExpression::Property(role(sub)), role(sup))
}

fn chain(first: &str, last: &str, sup: &str) -> Axiom {
    Axiom::sub_object_property_of(
        SubObjectPropertyExpression::Chain(
            ObjectPropertyChain::try_new(vec![role(first), role(last)]).unwrap(),
        ),
        role(sup),
    )
}

fn range(property: &str, class: &str) -> Axiom {
    Axiom::ObjectPropertyRange {
        property: role(property),
        range: ClassExpression::Named(iri(class)),
        annotations: Default::default(),
    }
}

#[test]
fn example_qualified_chain_requires_the_same_range_on_its_last_property() {
    let mut axioms = vec![
        chain("urn:first", "urn:last", "urn:chain"),
        simple("urn:chain", "urn:bridge"),
        simple("urn:bridge", "urn:super"),
        simple("urn:bridge", "urn:chain"),
        range("urn:super", "urn:Required"),
        range("urn:first", "urn:Required"),
        range("urn:last", "urn:Other"),
    ];
    let violation = check_el_chain_ranges(&axioms, 1000).unwrap().unwrap();
    assert!(std::ptr::eq(violation.chain_axiom, &axioms[0]));
    assert!(std::ptr::eq(violation.range_axiom, &axioms[4]));
    axioms.extend([
        simple("urn:last", "urn:tail-super"),
        range("urn:tail-super", "urn:Required"),
    ]);
    assert!(check_el_chain_ranges(&axioms, 1000).unwrap().is_none());
}

#[test]
fn property_chain_cannot_replace_a_simple_inclusion_in_the_range_path() {
    let axioms = [
        chain("urn:first", "urn:last", "urn:chain"),
        chain("urn:chain", "urn:other", "urn:super"),
        range("urn:super", "urn:Required"),
        range("urn:other", "urn:Required"),
    ];
    assert!(check_el_chain_ranges(&axioms, 1000).unwrap().is_none());
}

#[test]
fn incomplete_work_cannot_yield_a_pass() {
    let axioms = [
        chain("urn:first", "urn:last", "urn:chain"),
        range("urn:chain", "urn:Required"),
    ];
    assert_eq!(
        check_el_chain_ranges(&axioms, 2),
        Err(ElChainRangeWorkLimit { limit: 2 })
    );
    assert!(check_el_chain_ranges(&axioms, 100).unwrap().is_some());
}
