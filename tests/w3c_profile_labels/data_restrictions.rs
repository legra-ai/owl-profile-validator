//! Four approved W3C OWL 2 test cases by Birte Glimm whose profile labels
//! contradict the OWL 2 Profiles grammar. Each test rebuilds the premise
//! ontology of one case, the only ontology the case has, and pins the
//! verdict of the whole membership scan for EL, QL and RL.
//!
//! All four labels are wrong where they are pinned below. Those tests are
//! not bugs to fix: change them only together with a citation of the
//! normative text that says otherwise.

use owl_profile_validator::{CheckKind, CheckOutcome, Profile, Target, Verdict};
use owl_structural_model::{Axiom, ClassExpression, DataRange, Entity, Individual, OwlLiteral};

use crate::common::closure::{Ax, closure, iri, verdict};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

fn example(name: &str) -> iri_rfc3987::Iri<String> {
    iri(&format!("http://example.org/{name}"))
}

fn typed(lexical: &str, datatype: &str) -> OwlLiteral {
    OwlLiteral::typed(lexical, iri(&format!("{XSD}{datatype}"))).unwrap()
}

fn individual(name: &str) -> Individual<u32> {
    Individual::named(example(name))
}

fn has_value(property: &str, lexical: &str) -> ClassExpression<OwlLiteral, u32> {
    ClassExpression::data_has_value(example(property), typed(lexical, "integer"))
}

/// The verdict of the one-document closure `premise` for `profile`.
async fn scan(profile: Profile, premise: &[Ax]) -> Verdict {
    verdict(Target::Profile(profile), closure(&[premise])).await
}

/// `premise` is outside `profile`, and `check` is among the checks that say
/// so.
async fn assert_excluded_by(profile: Profile, premise: &[Ax], check: CheckKind) {
    let verdict = scan(profile, premise).await;
    assert!(matches!(verdict, Verdict::NonMember(_)), "{profile:?}");
    assert!(
        matches!(verdict.report().outcome(check), CheckOutcome::Violated(_)),
        "{profile:?}: {check:?} did not report"
    );
}

/// `Consistent-integer-filler`, labelled not EL, not QL, not RL: the RL label
/// is wrong.
///
/// The premise is `SubClassOf( :A DataHasValue( :dp "18"^^xsd:integer ) )`,
/// `ClassAssertion( :A :a )` and
/// `ClassAssertion( DataAllValuesFrom( :dp xsd:integer ) :a )`. OWL 2
/// Profiles §4.2.5 and §6.3: `ClassAssertion := 'ClassAssertion' '('
/// axiomAnnotations superClassExpression Individual ')'`; §4.2.3 lists both
/// `DataAllValuesFrom` and `DataHasValue` in `superClassExpression`; §4.2.1
/// lists `xsd:integer` among the RL datatypes. Every axiom is derivable, so
/// the ontology is in RL. The other two labels are right: EL has no
/// `DataAllValuesFrom` (§2.2.3) and QL has no `DataHasValue` (§3.2.3).
#[tokio::test]
async fn consistent_integer_filler_is_rl() {
    let premise = [
        Axiom::declaration(Entity::named_individual(example("a"))),
        Axiom::declaration(Entity::data_property(example("dp"))),
        Axiom::declaration(Entity::class(example("A"))),
        Axiom::sub_class_of(ClassExpression::named(example("A")), has_value("dp", "18")),
        Axiom::class_assertion(ClassExpression::named(example("A")), individual("a")),
        Axiom::class_assertion(
            ClassExpression::data_all_values_from(
                vec![example("dp")],
                DataRange::datatype(iri(&format!("{XSD}integer"))),
            )
            .unwrap(),
            individual("a"),
        ),
    ];
    assert!(scan(Profile::Rl, &premise).await.is_member());
    assert_excluded_by(Profile::El, &premise, CheckKind::ElClassExpressions).await;
    assert_excluded_by(Profile::Ql, &premise, CheckKind::QlClassPositions).await;
}

/// `Inconsistent-integer-filler`, labelled not EL, not QL, not RL: the RL
/// label is wrong.
///
/// The premise is `SubClassOf( DataHasValue( :hasAge "18"^^xsd:integer )
/// :Eighteen )`, `ClassAssertion( DataHasValue( :hasAge "18"^^xsd:integer )
/// :a )` and `ClassAssertion( ObjectComplementOf( :Eighteen ) :a )`. OWL 2
/// Profiles §4.2.3: `DataHasValue` is a `subClassExpression` and a
/// `superClassExpression`, and `superObjectComplementOf :=
/// 'ObjectComplementOf' '(' subClassExpression ')'` admits the complement of
/// a named class; §4.2.5 takes a `superClassExpression` in `ClassAssertion`.
/// Every axiom is derivable, so the ontology is in RL. The other two labels
/// are right: EL has no `ObjectComplementOf` (§2.2.3) and QL has no
/// `DataHasValue` (§3.2.3).
#[tokio::test]
async fn inconsistent_integer_filler_is_rl() {
    let eighteen = ClassExpression::named(example("Eighteen"));
    let premise = [
        Axiom::declaration(Entity::named_individual(example("a"))),
        Axiom::declaration(Entity::data_property(example("hasAge"))),
        Axiom::declaration(Entity::class(example("Eighteen"))),
        Axiom::sub_class_of(has_value("hasAge", "18"), eighteen.clone()),
        Axiom::class_assertion(has_value("hasAge", "18"), individual("a")),
        Axiom::class_assertion(
            ClassExpression::object_complement_of(eighteen),
            individual("a"),
        ),
    ];
    assert!(scan(Profile::Rl, &premise).await.is_member());
    assert_excluded_by(Profile::El, &premise, CheckKind::ElClassExpressions).await;
    assert_excluded_by(Profile::Ql, &premise, CheckKind::QlClassPositions).await;
}

/// `Functionality-clash`, labelled RL, not EL, not QL: the EL label is wrong.
///
/// The premise is `FunctionalDataProperty( :hasAge )` and two axioms
/// `ClassAssertion( DataHasValue( :hasAge "18"^^xsd:integer ) :a )`, the
/// second with `"19"`. OWL 2 Profiles §2.2.3 lists `DataHasValue` in the EL
/// `ClassExpression`; §2.2.5 lists `FunctionalDataProperty` in
/// `DataPropertyAxiom` and keeps the assertions of the structural
/// specification; §2.2.1 lists `xsd:integer` among the EL datatypes. Every
/// axiom is derivable (complete grammar §6.1), so the ontology is in EL. The
/// other two labels are right: it is in RL (§4.2.3, §4.2.5), and QL has
/// neither `FunctionalDataProperty` (§3.2.5) nor `DataHasValue` (§3.2.3).
#[tokio::test]
async fn functionality_clash_is_el() {
    let premise = [
        Axiom::declaration(Entity::named_individual(example("a"))),
        Axiom::declaration(Entity::data_property(example("hasAge"))),
        Axiom::functional_data_property(example("hasAge")),
        Axiom::class_assertion(has_value("hasAge", "18"), individual("a")),
        Axiom::class_assertion(has_value("hasAge", "19"), individual("a")),
    ];
    assert!(scan(Profile::El, &premise).await.is_member());
    assert!(scan(Profile::Rl, &premise).await.is_member());
    assert_excluded_by(Profile::Ql, &premise, CheckKind::AxiomForm).await;
}

/// `Plus-minus-0-plus-disjointness`, labelled EL, RL, not QL: the EL label is
/// wrong.
///
/// The premise is `FunctionalDataProperty( :numberOfChildren )` with
/// `DataPropertyAssertion( :numberOfChildren :Meg "+0.0"^^xsd:float )` and
/// the same with `"-0.0"`. OWL 2 Profiles §2.2.1: "the following datatypes
/// MUST NOT be used in OWL 2 EL: xsd:double, xsd:float, [...]". A literal of
/// `xsd:float` is therefore outside EL. The other two labels are right:
/// `xsd:float` is an RL datatype (§4.2.1), and QL has no
/// `FunctionalDataProperty` (§3.2.5) and no `xsd:float` (§3.2.1).
#[tokio::test]
async fn plus_minus_0_plus_disjointness_is_not_el() {
    let assertion = |lexical: &str| {
        Axiom::data_property_assertion(
            example("numberOfChildren"),
            individual("Meg"),
            typed(lexical, "float"),
        )
    };
    let premise = [
        Axiom::declaration(Entity::named_individual(example("Meg"))),
        Axiom::declaration(Entity::data_property(example("numberOfChildren"))),
        assertion("+0.0"),
        assertion("-0.0"),
        Axiom::functional_data_property(example("numberOfChildren")),
    ];
    assert_excluded_by(Profile::El, &premise, CheckKind::AxiomLiteralDatatypes).await;
    assert!(scan(Profile::Rl, &premise).await.is_member());
    assert_excluded_by(Profile::Ql, &premise, CheckKind::AxiomForm).await;
    assert_excluded_by(Profile::Ql, &premise, CheckKind::AxiomLiteralDatatypes).await;
}
