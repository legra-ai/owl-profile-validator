use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomFormCondition, Profile, check_axiom_form};
use owl_structural_model::{
    Axiom, AxiomKind, ClassExpression, ObjectPropertyChain, ObjectPropertyExpression, OperandSet,
    SubObjectPropertyExpression,
};

fn iri(local: &str) -> Iri<String> {
    Iri::parse_owned(format!("https://example.org/owl#{local}")).unwrap()
}

#[test]
fn detects_disjoint_union_in_all_three_profiles() {
    let axiom: Axiom = Axiom::DisjointUnion {
        class: iri("A"),
        classes: OperandSet::try_new(vec![
            ClassExpression::Named(iri("B")),
            ClassExpression::Named(iri("C")),
        ])
        .unwrap(),
        annotations: Default::default(),
    };
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        let violation = check_axiom_form(profile, &axiom).unwrap();
        assert_eq!(violation.profile, profile);
        assert_eq!(
            violation.condition,
            AxiomFormCondition::ExcludedKind(AxiomKind::DisjointUnion)
        );
        assert!(std::ptr::eq(violation.axiom, &axiom));
    }
}

#[test]
fn reflexive_and_functional_axioms_are_screened_by_the_selected_profile() {
    let reflexive: Axiom = Axiom::ReflexiveObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    assert!(check_axiom_form(Profile::El, &reflexive).is_none());
    assert!(check_axiom_form(Profile::Ql, &reflexive).is_none());
    assert_eq!(
        check_axiom_form(Profile::Rl, &reflexive).unwrap().condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::ReflexiveObjectProperty),
    );

    let functional: Axiom = Axiom::FunctionalObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    assert!(check_axiom_form(Profile::Rl, &functional).is_none());
    for profile in [Profile::El, Profile::Ql] {
        assert_eq!(
            check_axiom_form(profile, &functional).unwrap().condition,
            AxiomFormCondition::ExcludedKind(AxiomKind::FunctionalObjectProperty)
        );
    }
}

#[test]
fn ql_distinguishes_a_chain_from_a_single_subproperty_operand() {
    let p = ObjectPropertyExpression::named(iri("p"));
    let q = ObjectPropertyExpression::named(iri("q"));
    let chain: Axiom = Axiom::SubObjectPropertyOf {
        sub_property: SubObjectPropertyExpression::Chain(
            ObjectPropertyChain::try_new(vec![p.clone(), q.clone()]).unwrap(),
        ),
        super_property: q.clone(),
        annotations: Default::default(),
    };
    let single: Axiom = Axiom::SubObjectPropertyOf {
        sub_property: SubObjectPropertyExpression::Property(p),
        super_property: q,
        annotations: Default::default(),
    };
    let violation = check_axiom_form(Profile::Ql, &chain).unwrap();
    assert!(std::ptr::eq(violation.axiom, &chain));
    assert_eq!(violation.condition, AxiomFormCondition::ObjectPropertyChain);
    assert!(check_axiom_form(Profile::Ql, &single).is_none());
    assert!(check_axiom_form(Profile::El, &chain).is_none());
    assert!(check_axiom_form(Profile::Rl, &chain).is_none());
}

#[test]
fn ql_does_not_diagnose_irreflexivity_from_the_conflicting_productions() {
    let axiom: Axiom = Axiom::IrreflexiveObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    assert!(check_axiom_form(Profile::Ql, &axiom).is_none());
    assert_eq!(
        check_axiom_form(Profile::El, &axiom).unwrap().condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::IrreflexiveObjectProperty),
    );
}
