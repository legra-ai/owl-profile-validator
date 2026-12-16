mod common;

use common::scan;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AxiomPosition, DeclarationConflict, DeclarationDisjointness, DeclarationLimit,
    DeclarationWitness,
};
use owl_structural_model::{Axiom, Entity, EntityKind};

fn entity(kind: EntityKind, iri: &str) -> Entity {
    Entity::new(kind, Iri::parse_owned(iri.to_owned()).unwrap())
}

fn declaration(kind: EntityKind, iri: &str) -> Axiom {
    Axiom::declaration(entity(kind, iri))
}

fn witness(ordinal: u64, kind: EntityKind, iri: &str) -> DeclarationWitness {
    DeclarationWitness {
        position: AxiomPosition::new(ordinal),
        entity: entity(kind, iri),
    }
}

#[tokio::test]
async fn rejects_each_dl_typing_conflict_in_the_supplied_closure() {
    use EntityKind::*;
    for (first, second) in [
        (ObjectProperty, DataProperty),
        (ObjectProperty, AnnotationProperty),
        (DataProperty, AnnotationProperty),
        (Class, Datatype),
    ] {
        for (first, second) in [(first, second), (second, first)] {
            let closure = [
                declaration(first, "urn:entity"),
                declaration(first, "urn:entity"),
                declaration(second, "urn:entity"),
            ];
            assert_eq!(
                scan(DeclarationDisjointness::new(2), &closure).await,
                Err(DeclarationLimit { limit: 2 })
            );
            assert_eq!(
                scan(DeclarationDisjointness::new(3), &closure).await,
                Ok(Some(DeclarationConflict::Explicit {
                    first: witness(0, first, "urn:entity"),
                    second: witness(2, second, "urn:entity"),
                }))
            );
        }
    }
}

#[tokio::test]
async fn counts_implicit_declarations_and_allows_cross_family_punning() {
    use EntityKind::*;
    for (iri, implicit, explicit) in [
        ("http://www.w3.org/2002/07/owl#Nothing", Class, Datatype),
        (
            "http://www.w3.org/2000/01/rdf-schema#Literal",
            Datatype,
            Class,
        ),
        ("http://www.w3.org/2001/XMLSchema#int", Datatype, Class),
        (
            "http://www.w3.org/2002/07/owl#bottomObjectProperty",
            ObjectProperty,
            DataProperty,
        ),
        (
            "http://www.w3.org/2002/07/owl#topDataProperty",
            DataProperty,
            AnnotationProperty,
        ),
        (
            "http://www.w3.org/2000/01/rdf-schema#isDefinedBy",
            AnnotationProperty,
            ObjectProperty,
        ),
        (
            "http://www.w3.org/2002/07/owl#incompatibleWith",
            AnnotationProperty,
            DataProperty,
        ),
    ] {
        let closure = [declaration(explicit, iri)];
        assert_eq!(
            scan(DeclarationDisjointness::new(1), &closure).await,
            Ok(Some(DeclarationConflict::Implicit {
                declaration: witness(0, explicit, iri),
                builtin_kind: implicit
            }))
        );
    }
    let closure = [
        declaration(NamedIndividual, "urn:allowed"),
        declaration(Class, "urn:allowed"),
        declaration(ObjectProperty, "urn:allowed"),
        declaration(ObjectProperty, "urn:allowed"),
        declaration(Class, "http://www.w3.org/2002/07/owl#Thing"),
    ];
    assert_eq!(
        scan(DeclarationDisjointness::new(5), &closure).await,
        Ok(None)
    );
}
