use iri_rfc3987::Iri;
use owl_profile_validator::{
    DeclarationConflict, DeclarationLimit, check_declaration_disjointness,
};
use owl_structural_model::{Axiom, Entity, EntityKind};

fn declaration(kind: EntityKind, iri: &str) -> Axiom {
    Axiom::declaration(Entity::new(kind, Iri::parse_owned(iri.to_owned()).unwrap()))
}

#[test]
fn rejects_each_dl_typing_conflict_in_the_supplied_closure() {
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
                check_declaration_disjointness(&closure, 2),
                Err(DeclarationLimit { limit: 2 })
            );
            let Some(DeclarationConflict::Explicit { first, second }) =
                check_declaration_disjointness(&closure, 3).unwrap()
            else {
                panic!("missing OWL 2 DL declaration conflict");
            };
            assert!(std::ptr::eq(first, &closure[0]));
            assert!(std::ptr::eq(second, &closure[2]));
        }
    }
}

#[test]
fn counts_implicit_declarations_and_allows_cross_family_punning() {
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
            check_declaration_disjointness(&closure, 1).unwrap(),
            Some(DeclarationConflict::Implicit {
                declaration: &closure[0],
                builtin_kind: implicit
            })
        );
    }
    let closure = [
        declaration(NamedIndividual, "urn:allowed"),
        declaration(Class, "urn:allowed"),
        declaration(ObjectProperty, "urn:allowed"),
        declaration(ObjectProperty, "urn:allowed"),
        declaration(Class, "http://www.w3.org/2002/07/owl#Thing"),
    ];
    assert_eq!(check_declaration_disjointness(&closure, 5).unwrap(), None);
}
