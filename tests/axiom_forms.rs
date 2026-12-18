use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomFormCondition, Profile, check_axiom_form};
use owl_structural_model::{
    Axiom, AxiomKind, ClassExpression, ObjectPropertyChain, ObjectPropertyExpression, OperandSet,
    SubObjectPropertyExpression,
};

fn iri(local: &str) -> Iri<String> {
    Iri::parse_owned(format!("https://example.org/owl#{local}")).unwrap()
}

#[tokio::test]
async fn detects_disjoint_union_in_all_three_profiles() {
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
        let violation = check_axiom_form(profile, &axiom).await.unwrap();
        assert_eq!(violation.profile, profile);
        assert_eq!(
            violation.condition,
            AxiomFormCondition::ExcludedKind(AxiomKind::DisjointUnion)
        );
        assert!(std::ptr::eq(violation.axiom, &axiom));
    }
}

#[tokio::test]
async fn reflexive_and_functional_axioms_are_screened_by_the_selected_profile() {
    let reflexive: Axiom = Axiom::ReflexiveObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    assert!(check_axiom_form(Profile::El, &reflexive).await.is_none());
    assert!(check_axiom_form(Profile::Ql, &reflexive).await.is_none());
    assert_eq!(
        check_axiom_form(Profile::Rl, &reflexive)
            .await
            .unwrap()
            .condition,
        AxiomFormCondition::ExcludedKind(AxiomKind::ReflexiveObjectProperty),
    );

    let functional: Axiom = Axiom::FunctionalObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    assert!(check_axiom_form(Profile::Rl, &functional).await.is_none());
    for profile in [Profile::El, Profile::Ql] {
        assert_eq!(
            check_axiom_form(profile, &functional)
                .await
                .unwrap()
                .condition,
            AxiomFormCondition::ExcludedKind(AxiomKind::FunctionalObjectProperty)
        );
    }
}

#[tokio::test]
async fn ql_distinguishes_a_chain_from_a_single_subproperty_operand() {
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
    let violation = check_axiom_form(Profile::Ql, &chain).await.unwrap();
    assert!(std::ptr::eq(violation.axiom, &chain));
    assert_eq!(violation.condition, AxiomFormCondition::ObjectPropertyChain);
    assert!(check_axiom_form(Profile::Ql, &single).await.is_none());
    assert!(check_axiom_form(Profile::El, &chain).await.is_none());
    assert!(check_axiom_form(Profile::Rl, &chain).await.is_none());
}

#[tokio::test]
async fn ql_follows_its_grammar_and_excludes_irreflexivity() {
    // Profiles §3.1 lists irreflexive properties as supported in QL; the
    // `ObjectPropertyAxiom` production of §3.2.5 (and §6.2) omits them.
    // The grammar defines the profile.
    let axiom: Axiom = Axiom::IrreflexiveObjectProperty {
        property: ObjectPropertyExpression::named(iri("p")),
        annotations: Default::default(),
    };
    for profile in [Profile::El, Profile::Ql] {
        assert_eq!(
            check_axiom_form(profile, &axiom).await.unwrap().condition,
            AxiomFormCondition::ExcludedKind(AxiomKind::IrreflexiveObjectProperty),
        );
    }
    assert!(check_axiom_form(Profile::Rl, &axiom).await.is_none());
}
