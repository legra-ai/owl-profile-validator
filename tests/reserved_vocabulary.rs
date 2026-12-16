mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AxiomPosition, DeclarationLimit, OntologyIriPosition, ReservedDeclaration,
    ReservedDeclarations, check_reserved_entity, check_reserved_ontology_iri,
};
use owl_structural_model::{Axiom, Entity, EntityKind, OntologyId};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

#[tokio::test]
async fn checks_four_reserved_namespaces_and_role_specific_exceptions() {
    use EntityKind::*;
    for (kind, value) in [
        (Class, "http://www.w3.org/1999/02/22-rdf-syntax-ns#invented"),
        (Datatype, "http://www.w3.org/2001/XMLSchema#invented"),
        (
            ObjectProperty,
            "http://www.w3.org/2002/07/owl#topDataProperty",
        ),
        (DataProperty, "http://www.w3.org/2002/07/owl#Nothing"),
        (
            AnnotationProperty,
            "http://www.w3.org/2000/01/rdf-schema#invented",
        ),
        (NamedIndividual, "http://www.w3.org/2002/07/owl#Thing"),
    ] {
        let entity = Entity::new(kind, iri(value));
        assert!(std::ptr::eq(
            check_reserved_entity(&entity).await.unwrap(),
            &entity
        ));
    }
    for (kind, value) in [
        (Class, "http://www.w3.org/2002/07/owl#Thing"),
        (Datatype, "http://www.w3.org/2000/01/rdf-schema#Literal"),
        (
            Datatype,
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral",
        ),
        (Datatype, "http://www.w3.org/2001/XMLSchema#dateTimeStamp"),
        (Datatype, "urn:defined:datatype"),
        (
            ObjectProperty,
            "http://www.w3.org/2002/07/owl#bottomObjectProperty",
        ),
        (
            DataProperty,
            "http://www.w3.org/2002/07/owl#topDataProperty",
        ),
        (
            AnnotationProperty,
            "http://www.w3.org/2002/07/owl#priorVersion",
        ),
        (NamedIndividual, "http://www.w3.org/2002/07/owl/example"),
        (NamedIndividual, "https://www.w3.org/2002/07/owl#Thing"),
    ] {
        assert_eq!(
            check_reserved_entity(&Entity::new(kind, iri(value))).await,
            None
        );
    }
}

#[tokio::test]
async fn scans_declarations_in_order_and_charges_every_axiom() {
    let closure: [Axiom; 3] = [
        Axiom::sub_class_of(
            owl_structural_model::ClassExpression::named(iri("urn:a")),
            owl_structural_model::ClassExpression::named(iri("urn:b")),
        ),
        Axiom::declaration(Entity::class(iri("http://www.w3.org/2002/07/owl#Thing"))),
        Axiom::declaration(Entity::class(iri("http://www.w3.org/2002/07/owl#first"))),
    ];
    assert_eq!(
        scan(ReservedDeclarations::new(2), &closure).await,
        Err(DeclarationLimit { limit: 2 })
    );
    assert_eq!(
        scan(ReservedDeclarations::new(3), &closure).await,
        Ok(Some(ReservedDeclaration {
            position: AxiomPosition::new(2),
            entity: Entity::class(iri("http://www.w3.org/2002/07/owl#first")),
        }))
    );
}

#[tokio::test]
async fn ontology_and_version_names_have_no_built_in_exemptions() {
    let exact_builtin = "http://www.w3.org/2002/07/owl#Thing";
    for (id, result) in [
        (OntologyId::anonymous(), None),
        (
            OntologyId::versioned(iri("urn:ontology"), iri("urn:ontology")),
            None,
        ),
        (
            OntologyId::named(iri(exact_builtin)),
            Some(OntologyIriPosition::Ontology),
        ),
        (
            OntologyId::versioned(iri("urn:ontology"), iri(exact_builtin)),
            Some(OntologyIriPosition::Version),
        ),
        (
            OntologyId::versioned(iri(exact_builtin), iri(exact_builtin)),
            Some(OntologyIriPosition::Ontology),
        ),
    ] {
        assert_eq!(check_reserved_ontology_iri(&id).await, result);
    }
}
