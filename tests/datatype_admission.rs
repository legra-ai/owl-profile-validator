//! OWL 2 Structural Specification §11.2, restriction on datatypes: each
//! datatype occurring in the closure is rdfs:Literal, a member of the OWL 2
//! datatype map, or defined by a datatype definition axiom.

mod common;

use common::scan;

use iri_rfc3987::Iri;
use owl_profile_validator::{DatatypeAdmission, DatatypeAdmissionWorkLimit};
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
        range: owl_structural_model::UnaryDataRange::try_new(DataRange::Datatype(iri(datatype)))
            .unwrap(),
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

async fn undefined(axioms: &[Axiom<OwlLiteral, u32>]) -> Option<String> {
    scan(DatatypeAdmission::new(1_000), axioms)
        .await
        .unwrap()
        .map(|violation| violation.datatype.as_str().to_owned())
}

#[tokio::test]
async fn map_members_rdfs_literal_and_defined_datatypes_are_admitted() {
    let axioms = [
        range("http://www.w3.org/2001/XMLSchema#integer"),
        range("http://www.w3.org/2002/07/owl#rational"),
        range("http://www.w3.org/2000/01/rdf-schema#Literal"),
        range("urn:SSN"),
        define("urn:SSN"),
    ];
    assert_eq!(undefined(&axioms).await, None);
}

#[tokio::test]
async fn reports_datatypes_outside_the_map_without_a_definition() {
    assert_eq!(
        undefined(&[range("urn:SSN")]).await,
        Some("urn:SSN".to_owned())
    );
    let date = "http://www.w3.org/2001/XMLSchema#date";
    assert_eq!(undefined(&[range(date)]).await, Some(date.to_owned()));
    let declared = Axiom::Declaration {
        entity: Entity::datatype(iri("urn:T")),
        annotations: AxiomAnnotations::empty(),
    };
    assert_eq!(undefined(&[declared]).await, Some("urn:T".to_owned()));
}

#[tokio::test]
async fn reports_literal_datatypes_in_classes_and_annotations() {
    let literal = OwlLiteral::typed("x", iri("urn:T")).unwrap();
    let class = Axiom::class_assertion(
        ClassExpression::DataHasValue {
            property: iri("urn:d"),
            value: literal.clone(),
        },
        Individual::Named(iri("urn:i")),
    );
    assert_eq!(
        undefined(std::slice::from_ref(&class)).await,
        Some("urn:T".to_owned())
    );
    assert_eq!(undefined(&[class, define("urn:T")]).await, None);
    let annotated = range("http://www.w3.org/2001/XMLSchema#string").with_annotations(
        AxiomAnnotations::new(vec![Annotation::new(
            iri("urn:note"),
            AnnotationValue::Literal(literal),
        )]),
    );
    assert_eq!(undefined(&[annotated]).await, Some("urn:T".to_owned()));
    let tagged = Axiom::<OwlLiteral, u32>::DataPropertyAssertion {
        property: iri("urn:d"),
        source: Individual::Named(iri("urn:i")),
        value: OwlLiteral::language_tagged(
            "x",
            rdf_structural_model::LanguageTag::try_new("en".to_owned()).unwrap(),
        ),
        annotations: AxiomAnnotations::empty(),
    };
    assert_eq!(undefined(&[tagged]).await, None);
}

#[tokio::test]
async fn reports_work_exhaustion() {
    let axioms = [range("urn:SSN"), define("urn:SSN")];
    assert_eq!(
        scan(DatatypeAdmission::new(2), &axioms).await,
        Err(DatatypeAdmissionWorkLimit { limit: 2 })
    );
}
