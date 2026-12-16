use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnnotationDeclarationWorkLimit, check_annotation_property_declarations,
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

#[test]
fn nested_use_requires_its_actual_kind_across_the_complete_closure() {
    let nested = annotation("urn:required");
    let outer = annotation("http://www.w3.org/2000/01/rdf-schema#comment")
        .with_annotations(AxiomAnnotations::new(vec![nested.clone()]));
    let annotated = Axiom::declaration(Entity::class(iri("urn:class")))
        .with_annotations(AxiomAnnotations::new(vec![outer]));
    let wrong_kind = Axiom::declaration(Entity::object_property(iri("urn:required")));
    let right_kind = Axiom::declaration(Entity::annotation_property(iri("urn:required")));

    let incomplete = [annotated.clone(), wrong_kind];
    assert_eq!(
        check_annotation_property_declarations(&incomplete, 4),
        Err(AnnotationDeclarationWorkLimit { limit: 4 })
    );
    let failure = check_annotation_property_declarations(&incomplete, 5)
        .unwrap()
        .unwrap();
    assert!(std::ptr::eq(failure.axiom, &incomplete[0]));
    assert_eq!(failure.property, "urn:required");
    let seen = failure.annotation.unwrap();
    assert!(std::ptr::eq(
        seen,
        &incomplete[0].annotations().as_slice()[0]
            .annotations()
            .as_slice()[0]
    ));

    let complete = [annotated, right_kind];
    assert_eq!(
        check_annotation_property_declarations(&complete, 6).unwrap(),
        None
    );
}

#[test]
fn checks_assertions_and_every_annotation_schema_operand() {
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
        let failure = check_annotation_property_declarations(&incomplete, 2)
            .unwrap()
            .unwrap();
        assert_eq!(failure.property, missing);
        assert!(failure.annotation.is_none());
        assert!(std::ptr::eq(failure.axiom, &incomplete[0]));
        let declared = [
            axiom,
            Axiom::declaration(Entity::annotation_property(iri(missing))),
        ];
        assert_eq!(
            check_annotation_property_declarations(&declared, 4).unwrap(),
            None
        );
    }
}
