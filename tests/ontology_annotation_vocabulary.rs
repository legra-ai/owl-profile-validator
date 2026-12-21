//! What OWL 2 DL requires of the names inside an ontology annotation: its
//! annotation properties and the datatypes of its literals. Each test names
//! the sentence of the Structural Specification that settles it, so the
//! question does not have to be asked again.
//!
//! An ontology annotation is not an axiom. §3: "Apart from axioms,
//! ontologies can also contain ontology annotations". The rules that the
//! specification states for the axiom closure — the typing constraints of
//! §5.8.1 and the restriction on datatypes of §11.2 — therefore do not
//! reach it. The rules it states for "an OWL 2 DL ontology" as a whole do.

mod common;

use common::closure::{Ax, Item, class, closure, declare_class, iri, scan, verdict};
use owl_profile_validator::{
    CheckKind, ClosureItem, DocumentId, Profile, Site, Target, Verdict,
    check_ontology_annotation_datatype_admission, check_ontology_annotation_reserved_properties,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, DataRange, Entity, OwlLiteral,
};

const OWL: &str = "http://www.w3.org/2002/07/owl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

type Note = Annotation<OwlLiteral, u32>;

fn text(property: &str) -> Note {
    Annotation::new(
        iri(property),
        AnnotationValue::Literal(OwlLiteral::string("x")),
    )
}

fn typed(datatype: &str) -> Note {
    let literal = OwlLiteral::typed("1", iri(datatype)).unwrap();
    Annotation::new(iri("urn:note"), AnnotationValue::Literal(literal))
}

fn nested(inner: Note) -> Note {
    text("urn:outer").with_annotations(AxiomAnnotations::new(vec![inner]))
}

fn taxonomy() -> Vec<Ax> {
    vec![
        declare_class("urn:A"),
        Axiom::sub_class_of(class("urn:A"), class("urn:A")),
    ]
}

/// One document: the taxonomy and `extra`, with `annotations` on the
/// ontology.
fn annotated(extra: &[Ax], annotations: &[Note]) -> Vec<Item> {
    let mut axioms = taxonomy();
    axioms.extend_from_slice(extra);
    let mut items = closure(&[&axioms]);
    let document = DocumentId::new(0);
    items.extend(
        annotations
            .iter()
            .cloned()
            .map(|annotation| ClosureItem::ontology_annotation(document, annotation)),
    );
    items
}

fn violated(verdict: &Verdict) -> Vec<CheckKind> {
    verdict
        .report()
        .violated()
        .map(|(check, _)| check)
        .collect()
}

/// §5.8.1: "If an annotation property with an IRI I occurs in some axiom in
/// Ax, then I is declared in Ax as an annotation property", and "The axiom
/// closure Ax of each OWL 2 DL ontology O MUST satisfy the typing
/// constraints". An ontology annotation is not an axiom of Ax, so its
/// annotation property needs no declaration. §5.8.1 ends: "All other
/// declarations are optional."
#[tokio::test]
async fn an_annotation_property_of_an_ontology_annotation_needs_no_declaration() {
    let annotations = [text("urn:undeclared"), nested(text("urn:alsoUndeclared"))];
    for target in Target::ALL {
        let on_ontology = verdict(target, annotated(&[], &annotations)).await;
        assert!(on_ontology.is_member(), "{target}: {on_ontology:?}");
    }
    // The same property on an axiom is an occurrence "in some axiom in Ax".
    let on_axiom = Axiom::sub_class_of(class("urn:B"), class("urn:A"))
        .with_annotations(AxiomAnnotations::new(vec![text("urn:undeclared")]));
    let on_axiom = verdict(
        Target::OwlDl,
        annotated(&[declare_class("urn:B"), on_axiom], &[]),
    )
    .await;
    assert!(violated(&on_axiom).contains(&CheckKind::EntityDeclarationCoverage));
}

/// §5.5: "IRIs from the reserved vocabulary other than the ones listed
/// above MUST NOT be used to identify annotation properties in an OWL 2 DL
/// ontology." That speaks of the ontology, not of its axiom closure, and §3
/// requires it of "Each entity in O". No declaration is involved.
#[tokio::test]
async fn a_reserved_iri_is_not_an_annotation_property_of_an_ontology_annotation() {
    let reserved = [
        format!("{RDF}value"),
        format!("{OWL}Thing"),
        format!("{OWL}imports"),
        format!("{XSD}string"),
    ];
    for property in &reserved {
        for annotation in [text(property), nested(text(property))] {
            for target in Target::ALL {
                let (verdict, sink) =
                    scan(target, annotated(&[], std::slice::from_ref(&annotation))).await;
                assert_eq!(
                    violated(&verdict),
                    [CheckKind::OntologyAnnotationReservedProperties],
                    "{property}, {target}"
                );
                let [(_, Site::OntologyAnnotation { annotation, .. })] = sink.seen[..] else {
                    panic!("{:?}", sink.seen);
                };
                assert_eq!(annotation.ordinal(), 0);
            }
        }
    }
}

/// The built-in annotation properties of §5.5 are the exception it names.
#[tokio::test]
async fn the_built_in_annotation_properties_are_allowed_on_an_ontology() {
    let built_in = [
        format!("{RDFS}label"),
        format!("{RDFS}comment"),
        format!("{RDFS}seeAlso"),
        format!("{RDFS}isDefinedBy"),
        format!("{OWL}deprecated"),
        format!("{OWL}versionInfo"),
        format!("{OWL}priorVersion"),
        format!("{OWL}backwardCompatibleWith"),
        format!("{OWL}incompatibleWith"),
    ];
    let annotations: Vec<Note> = built_in.iter().map(|property| text(property)).collect();
    assert!(
        check_ontology_annotation_reserved_properties(&annotations)
            .await
            .is_none()
    );
    let built_ins = verdict(Target::OwlDl, annotated(&[], &annotations)).await;
    assert!(built_ins.is_member(), "{built_ins:?}");
}

/// §3.5: an annotation value "can be a literal, an IRI, or an anonymous
/// individual" (§10.1: `AnnotationValue := AnonymousIndividual | IRI |
/// Literal`). An IRI value names no entity, so neither the typing
/// constraints (§5.8.1) nor the reserved-vocabulary rules, which are about
/// IRIs "used to identify" classes, datatypes, properties and individuals
/// (§§5.1–5.6), apply to it. §3.4 only says the import closure "SHOULD NOT"
/// contain an ontology named by `owl:incompatibleWith`.
#[tokio::test]
async fn an_iri_value_of_an_ontology_annotation_is_not_constrained() {
    let values = [
        "urn:never:declared".to_owned(),
        "urn:ontology:0".to_owned(),
        format!("{OWL}Thing"),
        format!("{RDF}type"),
        format!("{XSD}date"),
    ];
    let mut annotations: Vec<Note> = values
        .iter()
        .map(|value| Annotation::new(iri("urn:note"), AnnotationValue::Iri(iri(value))))
        .collect();
    annotations.push(Annotation::new(
        iri(&format!("{OWL}incompatibleWith")),
        AnnotationValue::Iri(iri("urn:ontology:0")),
    ));
    for target in Target::ALL {
        let with_iris = verdict(target, annotated(&[], &annotations)).await;
        assert!(with_iris.is_member(), "{target}: {with_iris:?}");
    }
}

/// §5.2: "An IRI used to identify a datatype in an OWL 2 DL ontology MUST be
/// rdfs:Literal, or identify a datatype in the OWL 2 datatype map (see
/// Section 4), or not be in the reserved vocabulary of OWL 2". `xsd:date`
/// is reserved and not in the map.
#[tokio::test]
async fn a_reserved_datatype_outside_the_map_is_not_allowed_in_an_ontology_annotation() {
    for datatype in [format!("{XSD}date"), format!("{OWL}unknown")] {
        for annotation in [typed(&datatype), nested(typed(&datatype))] {
            let (verdict, sink) = scan(Target::OwlDl, annotated(&[], &[annotation])).await;
            assert_eq!(
                violated(&verdict),
                [CheckKind::OntologyAnnotationDatatypeAdmission],
                "{datatype}"
            );
            assert_eq!(sink.seen.len(), 1);
        }
    }
}

/// §9.4: datatypes defined by datatype definitions "have empty lexical
/// spaces and therefore they MUST NOT occur in literals", and §5.7: "The
/// lexical form of each literal occurring in an OWL 2 DL ontology MUST
/// belong to the lexical space of the literal's datatype." Declaring and
/// defining the datatype does not help.
#[tokio::test]
async fn a_defined_datatype_is_not_allowed_in_an_ontology_annotation_literal() {
    let integer = DataRange::Datatype(iri(&format!("{XSD}integer")));
    let defined = [
        Axiom::declaration(Entity::datatype(iri("urn:Age"))),
        Axiom::datatype_definition(iri("urn:Age"), integer),
    ];
    let clean = verdict(Target::OwlDl, annotated(&defined, &[])).await;
    assert!(clean.is_member(), "{clean:?}");
    let in_literal = verdict(Target::OwlDl, annotated(&defined, &[typed("urn:Age")])).await;
    assert_eq!(
        violated(&in_literal),
        [CheckKind::OntologyAnnotationDatatypeAdmission]
    );
}

/// The one case the text leaves open: a datatype that is neither reserved
/// nor defined. §11.2 requires a definition only of "Each datatype
/// occurring in Ax", and an ontology annotation is not in Ax. But §5.2
/// concludes that the rules "require each datatype in an OWL 2 DL ontology
/// to be rdfs:Literal, one of the datatypes from Section 4, or a datatype
/// defined by means of a datatype definition", §4 says the OWL 2 datatype
/// map "lists the datatypes that can be used in OWL 2 ontologies", and
/// §5.7 cannot be met by a datatype without a lexical space. The library
/// follows those three and reports it.
#[tokio::test]
async fn an_unknown_datatype_is_not_allowed_in_an_ontology_annotation_literal() {
    let for_dl = verdict(Target::OwlDl, annotated(&[], &[typed("urn:Unknown")])).await;
    assert_eq!(
        violated(&for_dl),
        [CheckKind::OntologyAnnotationDatatypeAdmission]
    );
    // A profile's own datatype list excludes it as well.
    let el = Target::Profile(Profile::El);
    let for_el = verdict(el, annotated(&[], &[typed("urn:Unknown")])).await;
    assert_eq!(
        violated(&for_el),
        [
            CheckKind::OntologyAnnotationLiteralDatatypes,
            CheckKind::OntologyAnnotationDatatypeAdmission
        ]
    );
}

/// Datatypes of the map are declared by Table 5 of §5.8 and need nothing
/// more; a language-tagged string is an `rdf:PlainLiteral`.
#[tokio::test]
async fn datatypes_of_the_map_are_allowed_in_ontology_annotation_literals() {
    let tagged = Annotation::new(
        iri("urn:note"),
        AnnotationValue::Literal(OwlLiteral::language_tagged(
            "chat",
            rdf_structural_model::LanguageTag::try_new("fr".to_owned()).unwrap(),
        )),
    );
    let valid = |lexical: &str, datatype: String| {
        let literal = OwlLiteral::typed(lexical, iri(&datatype)).unwrap();
        Annotation::new(iri("urn:note"), AnnotationValue::Literal(literal))
    };
    let annotations = [
        valid("1", format!("{XSD}integer")),
        valid("1.5", format!("{XSD}double")),
        valid("1/2", format!("{OWL}rational")),
        nested(valid("2026-12-21T00:00:00Z", format!("{XSD}dateTime"))),
        tagged,
        text("urn:note"),
    ];
    assert!(
        check_ontology_annotation_datatype_admission(&annotations)
            .await
            .is_none()
    );
    let in_the_map = verdict(Target::OwlDl, annotated(&[], &annotations)).await;
    assert!(in_the_map.is_member(), "{in_the_map:?}");
}

#[tokio::test]
async fn the_checks_report_the_exact_nested_annotation() {
    let annotations = [text("urn:fine"), nested(typed("urn:Unknown"))];
    let inner = &annotations[1].annotations().as_slice()[0];
    let violation = check_ontology_annotation_datatype_admission(&annotations)
        .await
        .unwrap();
    assert!(std::ptr::eq(violation.annotation, inner));
    let AnnotationValue::Literal(literal) = inner.value() else {
        panic!("literal expected");
    };
    assert!(std::ptr::eq(violation.literal, literal));

    let annotations = [text("urn:fine"), nested(text(&format!("{RDF}value")))];
    let inner = &annotations[1].annotations().as_slice()[0];
    let violation = check_ontology_annotation_reserved_properties(&annotations)
        .await
        .unwrap();
    assert!(std::ptr::eq(violation.annotation, inner));
}
