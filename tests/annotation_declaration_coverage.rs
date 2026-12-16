mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnnotationDeclarationWorkLimit, AnnotationPropertyDeclarationCoverage, AxiomPosition,
};
use owl_structural_model::{Annotation, AnnotationValue, Axiom, AxiomAnnotations, Entity};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

fn annotation(property: &str) -> Annotation {
    Annotation::new(
        iri(property),
        AnnotationValue::Iri(iri("urn:annotation-value-needs-no-declaration")),
    )
}

#[tokio::test]
async fn nested_use_requires_its_actual_kind_across_the_complete_closure() {
    let nested = annotation("urn:required");
    let outer = annotation("http://www.w3.org/2000/01/rdf-schema#comment")
        .with_annotations(AxiomAnnotations::new(vec![nested.clone()]));
    let annotated = Axiom::declaration(Entity::class(iri("urn:class")))
        .with_annotations(AxiomAnnotations::new(vec![outer]));
    let wrong_kind = Axiom::declaration(Entity::object_property(iri("urn:required")));
    let right_kind = Axiom::declaration(Entity::annotation_property(iri("urn:required")));

    let incomplete = [annotated.clone(), wrong_kind];
    assert_eq!(
        scan(AnnotationPropertyDeclarationCoverage::new(3), &incomplete).await,
        Err(AnnotationDeclarationWorkLimit { limit: 3 })
    );
    let failure = scan(AnnotationPropertyDeclarationCoverage::new(4), &incomplete)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(failure.position, AxiomPosition::new(0));
    assert_eq!(failure.property, "urn:required");
    // The nested annotation is visited second, after its outer annotation.
    assert_eq!(failure.annotation.map(|seen| seen.ordinal()), Some(1));

    let complete = [annotated, right_kind];
    assert_eq!(
        scan(AnnotationPropertyDeclarationCoverage::new(6), &complete)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn checks_assertions_and_every_annotation_schema_operand() {
    let missing = "urn:missing";
    let builtin = "http://www.w3.org/2002/07/owl#versionInfo";
    let axioms: [Axiom; 5] = [
        Axiom::AnnotationAssertion {
            property: iri(missing),
            subject: owl_structural_model::AnnotationSubject::Iri(iri("urn:subject")),
            value: AnnotationValue::Iri(iri("urn:value")),
            annotations: Default::default(),
        },
        Axiom::SubAnnotationPropertyOf {
            sub_property: iri(builtin),
            super_property: iri(missing),
            annotations: Default::default(),
        },
        Axiom::SubAnnotationPropertyOf {
            sub_property: iri(missing),
            super_property: iri(builtin),
            annotations: Default::default(),
        },
        Axiom::AnnotationPropertyDomain {
            property: iri(missing),
            domain: iri("urn:domain-iri-is-not-a-class-occurrence"),
            annotations: Default::default(),
        },
        Axiom::AnnotationPropertyRange {
            property: iri(missing),
            range: iri("urn:range-iri-is-not-a-datatype-occurrence"),
            annotations: Default::default(),
        },
    ];
    for axiom in axioms {
        let incomplete = [axiom.clone()];
        let failure = scan(AnnotationPropertyDeclarationCoverage::new(2), &incomplete)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(failure.property, missing);
        assert!(failure.annotation.is_none());
        assert_eq!(failure.position, AxiomPosition::new(0));
        let declared = [
            axiom,
            Axiom::declaration(Entity::annotation_property(iri(missing))),
        ];
        assert_eq!(
            scan(AnnotationPropertyDeclarationCoverage::new(4), &declared)
                .await
                .unwrap(),
            None
        );
    }
}
