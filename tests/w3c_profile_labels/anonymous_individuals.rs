//! Five approved W3C OWL 2 test cases that W3C's archive of the approved
//! cases (<https://www.w3.org/2009/11/owl-test/approved/all.rdf>) labels
//! OWL 2 EL or OWL 2 QL, although an assertion in one of their ontologies
//! is about an anonymous individual. The owl2-conformance
//! harness found them by running that archive.
//!
//! OWL 2 Profiles §2.2.1: "OWL 2 EL does not support anonymous individuals",
//! with `Individual := NamedIndividual`; §3.2.1 says the same for OWL 2 QL.
//! A profile label covers every ontology of its case (OWL 2 Conformance
//! §3.1.1.1), so one such assertion in the premise or in the conclusion
//! makes the label wrong. §6.3 keeps `Individual := NamedIndividual |
//! AnonymousIndividual` for OWL 2 RL.
//!
//! Those tests are not bugs to fix: change them only together with a
//! citation of the normative text that says otherwise.

use owl_profile_validator::{Profile, check_assertion_individuals};
use owl_structural_model::{ClassExpression, Individual, ObjectPropertyExpression};

use super::{TestAxiom, el_admits, iri, ql_admits};

const OWL: &str = "http://www.w3.org/2002/07/owl#";

fn property(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri(value))
}

fn named(value: &str) -> Individual<u32> {
    Individual::Named(iri(value))
}

fn thing() -> ClassExpression<(), u32> {
    ClassExpression::Named(iri(&format!("{OWL}Thing")))
}

/// `axiom` is outside each of `profiles` because of the anonymous
/// individual `member`, and inside OWL 2 RL as far as individuals go.
async fn assert_anonymous_operand(axiom: &TestAxiom, member: u32, profiles: &[Profile]) {
    for &profile in profiles {
        let violation = check_assertion_individuals(profile, axiom)
            .await
            .unwrap_or_else(|| panic!("{profile:?} admits an anonymous individual"));
        assert_eq!(violation.profile, profile);
        assert!(std::ptr::eq(violation.axiom, axiom));
        assert_eq!(violation.individual, &Individual::Anonymous(member));
    }
    assert!(
        check_assertion_individuals(Profile::Rl, axiom)
            .await
            .is_none()
    );
}

/// `bnode2somevaluesfrom`, labelled EL: the label is wrong.
///
/// The premise is `ObjectPropertyAssertion( :p :a _:x )`. The conclusion,
/// `ClassAssertion( ObjectSomeValuesFrom( :p owl:Thing ) :a )`, is in EL.
#[tokio::test]
async fn bnode2somevaluesfrom_is_not_el() {
    let premise = TestAxiom::object_property_assertion(
        property("http://example.org/p"),
        named("http://example.org/a"),
        Individual::Anonymous(0),
    );
    let conclusion = TestAxiom::class_assertion(
        ClassExpression::object_some_values_from(property("http://example.org/p"), thing()),
        named("http://example.org/a"),
    );
    assert_anonymous_operand(&premise, 0, &[Profile::El]).await;
    assert!(el_admits(&conclusion).await);
}

/// `somevaluesfrom2bnode`, labelled EL: the label is wrong.
///
/// The case is `bnode2somevaluesfrom` reversed: the premise is in EL and
/// the conclusion is `ObjectPropertyAssertion( :p :a _:x )`.
#[tokio::test]
async fn somevaluesfrom2bnode_is_not_el() {
    let premise = TestAxiom::class_assertion(
        ClassExpression::object_some_values_from(property("http://example.org/p"), thing()),
        named("http://example.org/a"),
    );
    let conclusion = TestAxiom::object_property_assertion(
        property("http://example.org/p"),
        named("http://example.org/a"),
        Individual::Anonymous(0),
    );
    assert!(el_admits(&premise).await);
    assert_anonymous_operand(&conclusion, 0, &[Profile::El]).await;
}

/// `WebOnt-someValuesFrom-003`, labelled EL: the label is wrong.
///
/// The conclusion says `:fred` has a `:parent` that has a `:parent`, both
/// blank nodes typed `owl:Thing`: two property assertions and two class
/// assertions about anonymous individuals.
#[tokio::test]
async fn webont_some_values_from_003_is_not_el() {
    let parent = "http://www.w3.org/2002/03owlt/someValuesFrom/premises003#parent";
    let fred = "http://www.w3.org/2002/03owlt/someValuesFrom/premises003#fred";
    let first = TestAxiom::object_property_assertion(
        property(parent),
        named(fred),
        Individual::Anonymous(0),
    );
    let typed = TestAxiom::class_assertion(thing(), Individual::Anonymous(0));
    let second = TestAxiom::object_property_assertion(
        property(parent),
        Individual::Anonymous(0),
        Individual::Anonymous(1),
    );
    for axiom in [&first, &typed, &second] {
        assert_anonymous_operand(axiom, 0, &[Profile::El]).await;
    }
    assert!(el_admits(&TestAxiom::class_assertion(thing(), named(fred))).await);
}

/// `WebOnt-Nothing-001`, labelled EL, QL and RL: the EL and QL labels are
/// wrong.
///
/// The premise is `_:x rdf:type owl:Nothing`, that is
/// `ClassAssertion( owl:Nothing _:x )`. The RL label is right: §4.2.5 takes
/// a `superClassExpression` in `ClassAssertion`, and `owl:Nothing` is one.
#[tokio::test]
async fn webont_nothing_001_is_not_el_or_ql() {
    let nothing = ClassExpression::Named(iri(&format!("{OWL}Nothing")));
    let premise = TestAxiom::class_assertion(nothing.clone(), Individual::Anonymous(0));
    assert_anonymous_operand(&premise, 0, &[Profile::El, Profile::Ql]).await;
    // The same assertion about a named individual is in both profiles.
    let named_member = TestAxiom::class_assertion(nothing, named("http://example.org/a"));
    assert!(el_admits(&named_member).await);
    assert!(ql_admits(&named_member).await);
}

/// `WebOnt-description-logic-104`, labelled QL and RL: the QL label is
/// wrong.
///
/// The premise ends in `<rdf:Description><rdf:type rdf:resource="…#Unsatisfiable"/>
/// </rdf:Description>`, that is `ClassAssertion( :Unsatisfiable _:x )`: a
/// class assertion about an anonymous individual. OWL 2 Profiles §3.2.1:
/// "OWL 2 QL does not support anonymous individuals"; the complete QL
/// grammar of §6.2 has `Individual := NamedIndividual` and no
/// `AnonymousIndividual` production. The RL label is not contradicted by
/// this assertion: §6.3 keeps `Individual := NamedIndividual |
/// AnonymousIndividual`.
#[tokio::test]
async fn webont_description_logic_104_is_not_ql() {
    let unsatisfiable =
        ClassExpression::Named(iri("http://oiled.man.example.net/test#Unsatisfiable"));
    let premise = TestAxiom::class_assertion(unsatisfiable.clone(), Individual::Anonymous(0));
    assert_anonymous_operand(&premise, 0, &[Profile::Ql]).await;
    // The same assertion about a named individual is in QL.
    let named_member = TestAxiom::class_assertion(unsatisfiable, named("http://example.org/a"));
    assert!(ql_admits(&named_member).await);
}
