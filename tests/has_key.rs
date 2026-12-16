//! OWL 2 HasKey restrictions. Structural Specification §11.2 places no
//! global restriction on keys: they are absent from the simple-property list
//! and from every other §11.2 clause. The only structural condition, §9.5
//! (required by §3 for every ontology), is that a key names at least one
//! property, which the shared model enforces when keys are constructed or
//! deserialized. Profile rules: QL excludes HasKey, EL admits named
//! properties only, RL restricts the class to subClassExpression.

mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    Profile, PropertyHierarchyWorkLimit, SimpleObjectProperties, check_axiom_form,
    check_rl_class_positions,
};
use owl_structural_model::{
    Axiom, AxiomAnnotations, ClassExpression, KeyProperties, ObjectPropertyExpression, OperandSet,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn role(value: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::Named(iri(value))
}

#[test]
fn a_key_with_no_property_cannot_be_constructed() {
    assert!(KeyProperties::try_new(Vec::new(), Vec::new()).is_err());
    assert!(KeyProperties::try_new(vec![role("urn:p")], Vec::new()).is_ok());
    assert!(KeyProperties::try_new(Vec::new(), vec![iri("urn:d")]).is_ok());
}

#[tokio::test]
async fn keys_may_use_non_simple_properties_in_owl_2_dl() -> Result<(), PropertyHierarchyWorkLimit>
{
    let axioms: [Axiom<(), u32>; 2] = [
        Axiom::transitive_object_property(role("urn:p")),
        Axiom::HasKey {
            class: ClassExpression::Named(iri("urn:C")),
            properties: KeyProperties::try_new(vec![role("urn:p")], Vec::new()).unwrap(),
            annotations: AxiomAnnotations::empty(),
        },
    ];
    assert_eq!(scan(SimpleObjectProperties::new(100), &axioms).await?, None);
    Ok(())
}

#[tokio::test]
async fn profile_key_rules() {
    let key = |class| Axiom::<(), u32>::HasKey {
        class,
        properties: KeyProperties::try_new(vec![role("urn:p")], Vec::new()).unwrap(),
        annotations: AxiomAnnotations::empty(),
    };
    let named = key(ClassExpression::Named(iri("urn:C")));
    assert!(check_axiom_form(Profile::Ql, &named).await.is_some());
    assert!(check_axiom_form(Profile::El, &named).await.is_none());
    assert!(check_axiom_form(Profile::Rl, &named).await.is_none());
    let complement = key(ClassExpression::ObjectComplementOf(Box::new(
        ClassExpression::Named(iri("urn:C")),
    )));
    assert!(check_rl_class_positions(&complement).await.is_some());
    let union = key(ClassExpression::ObjectUnionOf(
        OperandSet::try_new(vec![
            ClassExpression::Named(iri("urn:A")),
            ClassExpression::Named(iri("urn:B")),
        ])
        .unwrap(),
    ));
    assert!(check_rl_class_positions(&union).await.is_none());
}
