//! Verdicts on approved W3C OWL 2 test cases whose profile labels were
//! disputed (issue #56). Each test rebuilds the axioms of one test case and
//! pins the verdict the OWL 2 Profiles grammar gives.
//!
//! All but one of the labels (`New-Feature-IrreflexiveProperty-001`)
//! contradict the grammar. Those tests are not
//! bugs to fix: change them only together with a citation of the normative
//! text that says otherwise.
//!
//! `w3c_profile_labels/data_restrictions.rs` pins four more cases, found by
//! the owl2-conformance harness, whose labels also contradict the grammar.
//! `w3c_profile_labels/anonymous_individuals.rs` pins five cases that W3C's
//! own archive of the approved cases labels EL or QL although they assert
//! anonymous individuals.

#[path = "w3c_profile_labels/anonymous_individuals.rs"]
mod anonymous_individuals;
mod common;
#[path = "w3c_profile_labels/data_restrictions.rs"]
mod data_restrictions;

use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnnotationAnonymousPosition, AxiomFormCondition, Profile,
    check_annotation_anonymous_individuals, check_assertion_individuals, check_axiom_form,
    check_el_axiom_object_properties, check_el_class_expressions, check_ql_class_positions,
};
use owl_structural_model::{
    AnnotationSubject, AnnotationValue, Axiom, AxiomKind, ClassExpression, Entity, Individual,
    ObjectPropertyExpression,
};

type TestAxiom = Axiom<(), u32>;

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

/// Whether the per-axiom EL checks used here all pass.
async fn el_admits(axiom: &TestAxiom) -> bool {
    check_axiom_form(Profile::El, axiom).await.is_none()
        && check_assertion_individuals(Profile::El, axiom)
            .await
            .is_none()
        && check_annotation_anonymous_individuals(Profile::El, axiom)
            .await
            .is_none()
        && check_el_class_expressions(axiom).await.is_none()
        && check_el_axiom_object_properties(axiom).await.is_none()
}

/// Whether the per-axiom QL checks used here all pass.
async fn ql_admits(axiom: &TestAxiom) -> bool {
    check_axiom_form(Profile::Ql, axiom).await.is_none()
        && check_assertion_individuals(Profile::Ql, axiom)
            .await
            .is_none()
        && check_annotation_anonymous_individuals(Profile::Ql, axiom)
            .await
            .is_none()
        && check_ql_class_positions(axiom).await.is_none()
}

/// `New-Feature-IrreflexiveProperty-001`, labelled not QL: the label is right.
///
/// The premise is `IrreflexiveObjectProperty( :marriedTo )` with one property
/// assertion. OWL 2 Profiles §3.1 (the feature overview) lists "irreflexive
/// properties (IrreflexiveObjectProperty)" as supported in QL, but the
/// `ObjectPropertyAxiom` production of §3.2.5, repeated in the complete
/// grammar of §6.2, does not contain it. The grammar defines the profile, so
/// the axiom is outside QL.
#[tokio::test]
async fn new_feature_irreflexive_property_001_is_not_ql() {
    let married_to = ObjectPropertyExpression::named(iri("http://example.org/marriedTo"));
    let peter = Individual::Named(iri("http://example.org/Peter"));
    let declaration =
        TestAxiom::declaration(Entity::object_property(iri("http://example.org/marriedTo")));
    let irreflexive = TestAxiom::irreflexive_object_property(married_to.clone());
    let assertion = TestAxiom::object_property_assertion(married_to, peter.clone(), peter);

    let violation = check_axiom_form(Profile::Ql, &irreflexive).await.unwrap();
    assert_eq!(violation.profile, Profile::Ql);
    assert!(std::ptr::eq(violation.axiom, &irreflexive));
    assert_eq!(
        violation.condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::IrreflexiveObjectProperty),
    );
    assert!(ql_admits(&declaration).await);
    assert!(ql_admits(&assertion).await);
    // The label also says not EL (§2.2.5) and RL (§4.2.5).
    assert!(!el_admits(&irreflexive).await);
    assert!(check_axiom_form(Profile::Rl, &irreflexive).await.is_none());
}

/// `New-Feature-ReflexiveProperty-001`, labelled EL, QL and RL: the RL
/// label is wrong.
///
/// The premise is `ReflexiveObjectProperty( :knows )`. The
/// `ObjectPropertyAxiom` production of OWL 2 Profiles §4.2.5, repeated in
/// the complete RL grammar of §6.3, is `SubObjectPropertyOf |
/// EquivalentObjectProperties | DisjointObjectProperties |
/// InverseObjectProperties | ObjectPropertyDomain | ObjectPropertyRange |
/// FunctionalObjectProperty | InverseFunctionalObjectProperty |
/// IrreflexiveObjectProperty | SymmetricObjectProperty |
/// AsymmetricObjectProperty TransitiveObjectProperty`: it does not contain
/// `ReflexiveObjectProperty`, so the axiom is outside RL. The EL and QL
/// labels are right: the productions of §2.2.5 (§6.1) and §3.2.5 (§6.2)
/// both list `ReflexiveObjectProperty`.
#[tokio::test]
async fn new_feature_reflexive_property_001_is_not_rl() {
    let knows = ObjectPropertyExpression::named(iri("http://example.org/knows"));
    let peter = Individual::Named(iri("http://example.org/Peter"));
    let reflexive = TestAxiom::reflexive_object_property(knows.clone());
    let conclusion = TestAxiom::object_property_assertion(knows, peter.clone(), peter);

    let violation = check_axiom_form(Profile::Rl, &reflexive).await.unwrap();
    assert_eq!(violation.profile, Profile::Rl);
    assert!(std::ptr::eq(violation.axiom, &reflexive));
    assert_eq!(
        violation.condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::ReflexiveObjectProperty),
    );
    assert!(check_axiom_form(Profile::Rl, &conclusion).await.is_none());
    assert!(el_admits(&reflexive).await);
    assert!(ql_admits(&reflexive).await);
}

/// `WebOnt-backwardCompatibleWith-002`, labelled EL and QL: the label is
/// wrong.
///
/// The premise is `AnnotationAssertion( owl:backwardCompatibleWith _:x
/// <http://www.example.org/> )`: its subject is an anonymous individual.
/// OWL 2 Profiles §2.2.1 and §3.2.1 say the profile "does not support
/// anonymous individuals". The complete grammars of §6.1 (EL) and §6.2 (QL)
/// keep `AnnotationSubject := IRI | AnonymousIndividual` from Structural
/// Specification §13.1 but, unlike §6.3 (RL), leave out the production
/// `AnonymousIndividual := nodeID`, so no anonymous individual can be
/// written anywhere in an EL or QL ontology, annotations included.
#[tokio::test]
async fn webont_backward_compatible_with_002_is_not_el_or_ql() {
    let premise = TestAxiom::annotation_assertion(
        iri("http://www.w3.org/2002/07/owl#backwardCompatibleWith"),
        AnnotationSubject::AnonymousIndividual(0),
        AnnotationValue::Iri(iri("http://www.example.org/")),
    );
    for profile in [Profile::El, Profile::Ql] {
        let violation = check_annotation_anonymous_individuals(profile, &premise)
            .await
            .unwrap();
        assert_eq!(violation.profile, profile);
        assert!(std::ptr::eq(violation.axiom, &premise));
        assert_eq!(violation.individual, &0);
        assert_eq!(
            violation.position,
            AnnotationAnonymousPosition::AssertionSubject
        );
    }
    // §6.3 has `AnonymousIndividual := nodeID`: the RL label is right.
    assert!(
        check_annotation_anonymous_individuals(Profile::Rl, &premise)
            .await
            .is_none()
    );
}

/// The axiom both `WebOnt-I5.26` cases share: `_:x rdf:type _:B`, where `_:B`
/// is the class expression built from the named class `B`.
fn anonymous_member_of(class: &str) -> (TestAxiom, Individual<u32>) {
    let member = Individual::Anonymous(0);
    let axiom = TestAxiom::class_assertion(ClassExpression::Named(iri(class)), member.clone());
    (axiom, member)
}

/// The label of a `WebOnt-I5.26` case says EL and QL; the grammar says
/// neither.
///
/// OWL 2 Profiles §2.2.1 and §3.2.1 redefine `Individual := NamedIndividual`,
/// and `ClassAssertion` takes an `Individual` (§6.1; §3.2.5
/// `ClassAssertion := 'ClassAssertion' '(' axiomAnnotations Class Individual
/// ')'`). A class assertion about a blank node is therefore outside EL and
/// QL, and inside RL (§6.3 `Individual := NamedIndividual |
/// AnonymousIndividual`).
async fn assert_anonymous_member_is_not_el_or_ql(class: &str) {
    let (premise, member) = anonymous_member_of(class);
    for profile in [Profile::El, Profile::Ql] {
        let violation = check_assertion_individuals(profile, &premise)
            .await
            .unwrap();
        assert_eq!(violation.profile, profile);
        assert!(std::ptr::eq(violation.axiom, &premise));
        assert_eq!(violation.individual, &member);
    }
    assert!(
        check_assertion_individuals(Profile::Rl, &premise)
            .await
            .is_none()
    );
}

/// `WebOnt-I5.26-001`, labelled EL and QL: the label is wrong. See
/// [`assert_anonymous_member_is_not_el_or_ql`].
#[tokio::test]
async fn webont_i5_26_001_is_not_el_or_ql() {
    assert_anonymous_member_is_not_el_or_ql("http://www.w3.org/2002/03owlt/I5.26/consistent001#B")
        .await;
}

/// `WebOnt-I5.26-002`, labelled EL and QL: the label is wrong. See
/// [`assert_anonymous_member_is_not_el_or_ql`].
#[tokio::test]
async fn webont_i5_26_002_is_not_el_or_ql() {
    assert_anonymous_member_is_not_el_or_ql("http://www.w3.org/2002/03owlt/I5.26/consistent002#B")
        .await;
}

/// `WebOnt-I4.6-004`, labelled not EL: the label is wrong.
///
/// A profile label covers every ontology of a test case (OWL 2 Conformance
/// §3.1.1.1), here the premise `EquivalentClasses( :C1 :C2 )` and the
/// non-conclusion `SameIndividual( :C1 :C2 )`, which uses the two class names
/// as individual names. OWL 2 Profiles §2.2.5: "The assertions in OWL 2 EL
/// [...] are the same as in the structural specification", and §6.1 lists
/// `SameIndividual`. Both ontologies are in EL. The label "not QL" is right:
/// the `Assertion` production of §3.2.5 has no `SameIndividual`.
#[tokio::test]
async fn webont_i4_6_004_is_el() {
    let c1 = iri("http://www.w3.org/2002/03owlt/I4.6/nonconclusions004#C1");
    let c2 = iri("http://www.w3.org/2002/03owlt/I4.6/nonconclusions004#C2");
    let declarations = [
        TestAxiom::declaration(Entity::class(c1.clone())),
        TestAxiom::declaration(Entity::class(c2.clone())),
    ];
    let premise = TestAxiom::equivalent_classes(vec![
        ClassExpression::Named(c1.clone()),
        ClassExpression::Named(c2.clone()),
    ])
    .unwrap();
    let non_conclusion =
        TestAxiom::same_individual(vec![Individual::Named(c1), Individual::Named(c2)]).unwrap();

    for axiom in declarations.iter().chain([&premise, &non_conclusion]) {
        assert!(el_admits(axiom).await);
    }
    assert!(ql_admits(&premise).await);
    assert_eq!(
        check_axiom_form(Profile::Ql, &non_conclusion)
            .await
            .unwrap()
            .condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::SameIndividual),
    );
}
