//! Every public `check_*` future is `Send`, so a caller can box it as a
//! `Send` future or spawn it on a multi-threaded executor.

use iri_rfc3987::Iri;
use owl_profile_validator::{
    Profile, check_annotation_anonymous_individuals, check_assertion_individuals,
    check_axiom_data_ranges, check_axiom_form, check_axiom_literal_datatypes,
    check_axiom_literal_lexical_forms, check_data_range, check_datatype_declaration,
    check_el_axiom_object_properties, check_el_class_expressions,
    check_ontology_annotation_anonymous_individuals, check_ontology_annotation_datatype_admission,
    check_ontology_annotation_literal_datatypes, check_ontology_annotation_literal_lexical_forms,
    check_ontology_annotation_reserved_properties, check_ql_class_positions, check_reserved_entity,
    check_reserved_ontology_iri, check_rl_class_positions, check_rl_predefined_properties,
    check_top_data_property_usage,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, DataRange, Entity,
    Individual, OntologyId, OwlLiteral,
};

fn assert_send<T: Send>(_: T) {}

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn literal() -> OwlLiteral {
    OwlLiteral::typed("1", iri("http://www.w3.org/2001/XMLSchema#integer")).unwrap()
}

fn axiom() -> Axiom<OwlLiteral, u32> {
    Axiom::DataPropertyAssertion {
        property: iri("urn:p"),
        source: Individual::Named(iri("urn:i")),
        value: literal(),
        annotations: AxiomAnnotations::empty(),
    }
}

fn subclass() -> Axiom<OwlLiteral, u32> {
    Axiom::SubClassOf {
        sub_class: ClassExpression::named(iri("urn:a")),
        super_class: ClassExpression::named(iri("urn:b")),
        annotations: AxiomAnnotations::empty(),
    }
}

fn annotations() -> Vec<Annotation<OwlLiteral, u32>> {
    vec![Annotation::new(
        iri("urn:ap"),
        AnnotationValue::Literal(literal()),
    )]
}

#[test]
fn every_public_check_future_is_send() {
    let axiom = axiom();
    let subclass = subclass();
    let annotations = annotations();
    let range: DataRange<OwlLiteral> =
        DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#integer"));
    let entity = Entity::class(iri("urn:c"));
    let id = OntologyId::named(iri("urn:o"));
    for profile in [Profile::El, Profile::Ql, Profile::Rl] {
        assert_send(check_axiom_form(profile, &axiom));
        assert_send(check_assertion_individuals(profile, &axiom));
        assert_send(check_axiom_data_ranges(profile, &axiom));
        assert_send(check_data_range(profile, &range));
        assert_send(check_datatype_declaration(profile, &axiom));
        assert_send(check_axiom_literal_datatypes(profile, &axiom));
        assert_send(check_ontology_annotation_literal_datatypes(
            profile,
            &annotations,
        ));
        assert_send(check_annotation_anonymous_individuals(profile, &axiom));
        assert_send(check_ontology_annotation_anonymous_individuals(
            profile,
            &annotations,
        ));
    }
    assert_send(check_axiom_literal_lexical_forms(&axiom));
    assert_send(check_ontology_annotation_literal_lexical_forms(
        &annotations,
    ));
    assert_send(check_ontology_annotation_datatype_admission(&annotations));
    assert_send(check_ontology_annotation_reserved_properties(&annotations));
    assert_send(check_rl_class_positions(&subclass));
    assert_send(check_el_class_expressions(&subclass));
    assert_send(check_el_axiom_object_properties(&subclass));
    assert_send(check_ql_class_positions(&subclass));
    assert_send(check_rl_predefined_properties(&axiom));
    assert_send(check_top_data_property_usage(&axiom));
    assert_send(check_reserved_entity(&entity));
    assert_send(check_reserved_ontology_iri(&id));
}
