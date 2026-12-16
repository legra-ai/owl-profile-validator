mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomPosition, ElChainRangeWorkLimit, ElChainRanges};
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

#[tokio::test]
async fn example_qualified_chain_requires_the_same_range_on_its_last_property() {
    let mut axioms = vec![
        chain("urn:first", "urn:last", "urn:chain"),
        simple("urn:chain", "urn:bridge"),
        simple("urn:bridge", "urn:super"),
        simple("urn:bridge", "urn:chain"),
        range("urn:super", "urn:Required"),
        range("urn:first", "urn:Required"),
        range("urn:last", "urn:Other"),
    ];
    let violation = scan(ElChainRanges::new(1000), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.chain_axiom, AxiomPosition::new(0));
    assert_eq!(violation.range_axiom, AxiomPosition::new(4));
    axioms.extend([
        simple("urn:last", "urn:tail-super"),
        range("urn:tail-super", "urn:Required"),
    ]);
    assert!(
        scan(ElChainRanges::new(1000), &axioms)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn property_chain_cannot_replace_a_simple_inclusion_in_the_range_path() {
    let axioms = [
        chain("urn:first", "urn:last", "urn:chain"),
        chain("urn:chain", "urn:other", "urn:super"),
        range("urn:super", "urn:Required"),
        range("urn:other", "urn:Required"),
    ];
    assert!(
        scan(ElChainRanges::new(1000), &axioms)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn incomplete_work_cannot_yield_a_pass() {
    let axioms = [
        chain("urn:first", "urn:last", "urn:chain"),
        range("urn:chain", "urn:Required"),
    ];
    assert_eq!(
        scan(ElChainRanges::new(2), &axioms).await,
        Err(ElChainRangeWorkLimit { limit: 2 })
    );
    assert!(
        scan(ElChainRanges::new(100), &axioms)
            .await
            .unwrap()
            .is_some()
    );
}
