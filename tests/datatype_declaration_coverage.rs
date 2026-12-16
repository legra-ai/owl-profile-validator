use iri_rfc3987::Iri;
use owl_profile_validator::check_entity_declarations;
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, DataRange, Entity, EntityKind,
    FacetRestriction, OwlLiteral,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn datatype(name: &str) -> Axiom {
    Axiom::declaration(Entity::datatype(iri(name)))
}

#[test]
fn definitions_require_separate_declarations_and_check_their_nested_ranges() {
    let define: Axiom = Axiom::DatatypeDefinition {
        datatype: iri("urn:defined"),
        range: DataRange::data_complement_of(DataRange::Datatype(iri("urn:operand"))),
        annotations: Default::default(),
    };
    let axioms = [define.clone(), datatype("urn:operand")];
    let violation = check_entity_declarations(&axioms, 16).unwrap().unwrap();
    assert_eq!(
        (violation.kind, violation.iri),
        (EntityKind::Datatype, "urn:defined")
    );
    assert!(std::ptr::eq(violation.axiom, &axioms[0]));

    let axioms = [define.clone(), datatype("urn:defined")];
    let violation = check_entity_declarations(&axioms, 16).unwrap().unwrap();
    assert_eq!(violation.iri, "urn:operand");
    assert_eq!(
        check_entity_declarations(
            &[define, datatype("urn:defined"), datatype("urn:operand")],
            16
        )
        .unwrap(),
        None
    );
}

#[test]
fn checks_restriction_datatype_and_facet_literal_separately() {
    let axiom: Axiom = Axiom::DataPropertyRange {
        property: iri("http://www.w3.org/2002/07/owl#bottomDataProperty"),
        range: DataRange::datatype_restriction(
            iri("urn:base"),
            vec![FacetRestriction::new(
                iri("http://www.w3.org/2001/XMLSchema#pattern"),
                OwlLiteral::typed("x", iri("urn:facet-datatype")).unwrap(),
            )],
        )
        .unwrap(),
        annotations: Default::default(),
    };
    let axioms = [axiom.clone()];
    assert_eq!(
        check_entity_declarations(&axioms, 4).unwrap().unwrap().iri,
        "urn:base"
    );
    let axioms = [axiom.clone(), datatype("urn:base")];
    assert_eq!(
        check_entity_declarations(&axioms, 7).unwrap().unwrap().iri,
        "urn:facet-datatype"
    );
    assert_eq!(
        check_entity_declarations(
            &[axiom, datatype("urn:base"), datatype("urn:facet-datatype")],
            10
        )
        .unwrap(),
        None
    );
}

#[test]
fn reveals_missing_type_on_nested_annotation_literal() {
    let label = iri("http://www.w3.org/2000/01/rdf-schema#label");
    let note: Annotation = Annotation::new(label.clone(), AnnotationValue::Iri(iri("urn:value")))
        .with_annotations(AxiomAnnotations::new(vec![Annotation::new(
            label,
            AnnotationValue::Literal(OwlLiteral::typed("x", iri("urn:annotation-type")).unwrap()),
        )]));
    let axioms = [Axiom::declaration(Entity::class(iri("urn:example")))
        .with_annotations(AxiomAnnotations::new(vec![note]))];
    let failure = check_entity_declarations(&axioms, 5).unwrap().unwrap();
    assert_eq!(failure.kind, EntityKind::Datatype);
    assert_eq!(failure.iri, "urn:annotation-type");
    assert!(std::ptr::eq(
        failure.annotation.unwrap(),
        &axioms[0].annotations().as_slice()[0]
            .annotations()
            .as_slice()[0]
    ));
}

#[test]
fn uses_implicit_owl_datatypes_and_retains_directional_identity() {
    use rdf_structural_model::{BaseDirection, LanguageTag};
    let assertion = |value| -> Axiom {
        Axiom::AnnotationAssertion {
            property: iri("http://www.w3.org/2000/01/rdf-schema#label"),
            subject: owl_structural_model::AnnotationSubject::Iri(iri("urn:subject")),
            value: AnnotationValue::Literal(value),
            annotations: Default::default(),
        }
    };
    let lang = LanguageTag::try_new("en".to_owned()).unwrap();
    let ordinary = [assertion(OwlLiteral::language_tagged(
        "ordinary",
        lang.clone(),
    ))];
    assert_eq!(
        check_entity_declarations(&ordinary, 2),
        Err(owl_profile_validator::EntityDeclarationWorkLimit { limit: 2 })
    );
    assert_eq!(check_entity_declarations(&ordinary, 3).unwrap(), None);
    let directional = [assertion(OwlLiteral::directional(
        "directional",
        lang,
        BaseDirection::Ltr,
    ))];
    assert_eq!(
        check_entity_declarations(&directional, 3)
            .unwrap()
            .unwrap()
            .iri,
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString"
    );
}

#[test]
fn custom_literal_adapter_participates_in_the_same_coverage_check() {
    let axiom: Axiom<String, u32> = Axiom::AnnotationAssertion {
        property: iri("http://www.w3.org/2000/01/rdf-schema#label"),
        subject: owl_structural_model::AnnotationSubject::Iri(iri("urn:subject")),
        value: AnnotationValue::Literal("urn:custom-type".to_owned()),
        annotations: Default::default(),
    };
    let axioms = [axiom];
    let failure = owl_profile_validator::check_entity_declarations_with_literal_datatype(
        &axioms,
        3,
        String::as_str,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (failure.kind, failure.iri),
        (EntityKind::Datatype, "urn:custom-type")
    );
}
