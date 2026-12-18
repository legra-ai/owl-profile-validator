mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{AxiomPosition, EntityDeclarationCoverage};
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

#[tokio::test]
async fn definitions_require_separate_declarations_and_check_their_nested_ranges() {
    let define: Axiom = Axiom::DatatypeDefinition {
        datatype: iri("urn:defined"),
        range: DataRange::data_complement_of(DataRange::Datatype(iri("urn:operand"))),
        annotations: Default::default(),
    };
    let axioms = [define.clone(), datatype("urn:operand")];
    let violation = scan(EntityDeclarationCoverage::new(16), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (violation.kind, violation.iri.as_str()),
        (EntityKind::Datatype, "urn:defined")
    );
    assert_eq!(violation.position, AxiomPosition::new(0));

    let axioms = [define.clone(), datatype("urn:defined")];
    let violation = scan(EntityDeclarationCoverage::new(16), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.iri, "urn:operand");
    assert_eq!(
        scan(
            EntityDeclarationCoverage::new(16),
            &[define, datatype("urn:defined"), datatype("urn:operand")]
        )
        .await
        .unwrap(),
        None
    );
}

#[tokio::test]
async fn checks_restriction_datatype_and_facet_literal_separately() {
    let axiom: Axiom = Axiom::DataPropertyRange {
        property: iri("http://www.w3.org/2002/07/owl#bottomDataProperty"),
        range: owl_structural_model::UnaryDataRange::try_new(
            DataRange::datatype_restriction(
                iri("urn:base"),
                vec![FacetRestriction::new(
                    iri("http://www.w3.org/2001/XMLSchema#pattern"),
                    OwlLiteral::typed("x", iri("urn:facet-datatype")).unwrap(),
                )],
            )
            .unwrap(),
        )
        .unwrap(),
        annotations: Default::default(),
    };
    let axioms = [axiom.clone()];
    assert_eq!(
        scan(EntityDeclarationCoverage::new(4), &axioms)
            .await
            .unwrap()
            .unwrap()
            .iri,
        "urn:base"
    );
    let axioms = [axiom.clone(), datatype("urn:base")];
    assert_eq!(
        scan(EntityDeclarationCoverage::new(7), &axioms)
            .await
            .unwrap()
            .unwrap()
            .iri,
        "urn:facet-datatype"
    );
    assert_eq!(
        scan(
            EntityDeclarationCoverage::new(10),
            &[axiom, datatype("urn:base"), datatype("urn:facet-datatype")]
        )
        .await
        .unwrap(),
        None
    );
}

#[tokio::test]
async fn reveals_missing_type_on_nested_annotation_literal() {
    let label = iri("http://www.w3.org/2000/01/rdf-schema#label");
    let note: Annotation = Annotation::new(label.clone(), AnnotationValue::Iri(iri("urn:value")))
        .with_annotations(AxiomAnnotations::new(vec![Annotation::new(
            label,
            AnnotationValue::Literal(OwlLiteral::typed("x", iri("urn:annotation-type")).unwrap()),
        )]));
    let axioms = [Axiom::declaration(Entity::class(iri("urn:example")))
        .with_annotations(AxiomAnnotations::new(vec![note]))];
    let failure = scan(EntityDeclarationCoverage::new(5), &axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(failure.kind, EntityKind::Datatype);
    assert_eq!(failure.iri, "urn:annotation-type");
    assert_eq!(failure.annotation.map(|seen| seen.ordinal()), Some(1));
}

#[tokio::test]
async fn uses_implicit_owl_datatypes_and_retains_directional_identity() {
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
        scan(EntityDeclarationCoverage::new(1), &ordinary).await,
        Err(owl_profile_validator::EntityDeclarationWorkLimit { limit: 1 })
    );
    assert_eq!(
        scan(EntityDeclarationCoverage::new(2), &ordinary)
            .await
            .unwrap(),
        None
    );
    let directional = [assertion(OwlLiteral::directional(
        "directional",
        lang,
        BaseDirection::Ltr,
    ))];
    assert_eq!(
        scan(EntityDeclarationCoverage::new(3), &directional)
            .await
            .unwrap()
            .unwrap()
            .iri,
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString"
    );
}

#[tokio::test]
async fn custom_literal_adapter_participates_in_the_same_coverage_check() {
    let axiom: Axiom<String, u32> = Axiom::AnnotationAssertion {
        property: iri("http://www.w3.org/2000/01/rdf-schema#label"),
        subject: owl_structural_model::AnnotationSubject::Iri(iri("urn:subject")),
        value: AnnotationValue::Literal("urn:custom-type".to_owned()),
        annotations: Default::default(),
    };
    let axioms = [axiom];
    let failure = scan(
        EntityDeclarationCoverage::with_literal_datatype(3, String::as_str),
        &axioms,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        (failure.kind, failure.iri.as_str()),
        (EntityKind::Datatype, "urn:custom-type")
    );
}
