//! OWL 2 Structural Specification §11.2, restriction on datatypes: each
//! datatype occurring in the closure is rdfs:Literal, a member of the OWL 2
//! datatype map, or defined by a datatype definition axiom.

use iri_rfc3987::Iri;
use owl_profile_validator::{DatatypeAdmissionWorkLimit, check_datatype_admission};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, DataRange, Entity,
    Individual, OwlLiteral,
};

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn range(datatype: &str) -> Axiom<OwlLiteral, u32> {
    Axiom::DataPropertyRange {
        property: iri("urn:p"),
        range: DataRange::Datatype(iri(datatype)),
        annotations: AxiomAnnotations::empty(),
    }
}

fn define(datatype: &str) -> Axiom<OwlLiteral, u32> {
    Axiom::DatatypeDefinition {
        datatype: iri(datatype),
        range: DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#string")),
        annotations: AxiomAnnotations::empty(),
    }
}

fn undefined(axioms: &[Axiom<OwlLiteral, u32>]) -> Option<&str> {
    check_datatype_admission(axioms, 1_000)
        .unwrap()
        .map(|violation| violation.datatype)
}

#[test]
fn map_members_rdfs_literal_and_defined_datatypes_are_admitted() {
    let axioms = [
        range("http://www.w3.org/2001/XMLSchema#integer"),
        range("http://www.w3.org/2002/07/owl#rational"),
        range("http://www.w3.org/2000/01/rdf-schema#Literal"),
        range("urn:SSN"),
        define("urn:SSN"),
    ];
    assert_eq!(undefined(&axioms), None);
}

#[test]
fn reports_datatypes_outside_the_map_without_a_definition() {
    assert_eq!(undefined(&[range("urn:SSN")]), Some("urn:SSN"));
    let date = "http://www.w3.org/2001/XMLSchema#date";
    assert_eq!(undefined(&[range(date)]), Some(date));
    let declared = Axiom::Declaration {
        entity: Entity::datatype(iri("urn:T")),
        annotations: AxiomAnnotations::empty(),
    };
    assert_eq!(undefined(&[declared]), Some("urn:T"));
}

#[test]
fn reports_literal_datatypes_in_classes_and_annotations() {
    let literal = OwlLiteral::typed("x", iri("urn:T")).unwrap();
    let class = Axiom::class_assertion(
        ClassExpression::DataHasValue {
            property: iri("urn:d"),
            value: literal.clone(),
        },
        Individual::Named(iri("urn:i")),
    );
    assert_eq!(undefined(std::slice::from_ref(&class)), Some("urn:T"));
    assert_eq!(undefined(&[class, define("urn:T")]), None);
    let annotated = range("http://www.w3.org/2001/XMLSchema#string").with_annotations(
        AxiomAnnotations::new(vec![Annotation::new(
            iri("urn:note"),
            AnnotationValue::Literal(literal),
        )]),
    );
    assert_eq!(undefined(&[annotated]), Some("urn:T"));
    let tagged = Axiom::<OwlLiteral, u32>::DataPropertyAssertion {
        property: iri("urn:d"),
        source: Individual::Named(iri("urn:i")),
        value: OwlLiteral::language_tagged(
            "x",
            rdf_structural_model::LanguageTag::try_new("en".to_owned()).unwrap(),
        ),
        annotations: AxiomAnnotations::empty(),
    };
    assert_eq!(undefined(&[tagged]), None);
}

#[test]
fn reports_work_exhaustion() {
    let axioms = [range("urn:SSN"), define("urn:SSN")];
    assert_eq!(
        check_datatype_admission(&axioms, 2),
        Err(DatatypeAdmissionWorkLimit { limit: 2 })
    );
}
