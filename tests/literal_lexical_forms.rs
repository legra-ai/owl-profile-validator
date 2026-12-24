//! OWL 2 Structural Specification §5.7: the lexical form of each literal in
//! an OWL 2 DL ontology must belong to the lexical space of its datatype.

use iri_rfc3987::Iri;
use owl_profile_validator::{
    LexicalSpace, check_axiom_literal_lexical_forms,
    check_ontology_annotation_literal_lexical_forms,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, DataRange, Individual,
    OwlLiteral,
};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const OWL: &str = "http://www.w3.org/2002/07/owl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn typed(lexical: &str, datatype: &str) -> OwlLiteral {
    OwlLiteral::typed(lexical, iri(datatype)).unwrap()
}

fn assertion(value: OwlLiteral) -> Axiom<OwlLiteral, u32> {
    Axiom::DataPropertyAssertion {
        property: iri("urn:p"),
        source: Individual::Named(iri("urn:i")),
        value,
        annotations: AxiomAnnotations::empty(),
    }
}

async fn ill_typed(lexical: &str, datatype: &str) -> Option<LexicalSpace> {
    let axiom = assertion(typed(lexical, datatype));
    check_axiom_literal_lexical_forms(&axiom)
        .await
        .unwrap()
        .map(|violation| violation.datatype)
}

#[tokio::test]
async fn accepts_well_typed_literals_of_the_datatype_map() {
    for (lexical, datatype) in [
        ("12", "integer"),
        ("-0", "nonPositiveInteger"),
        ("255", "unsignedByte"),
        ("1.5", "decimal"),
        ("INF", "double"),
        ("true", "boolean"),
        ("0A1f", "hexBinary"),
        ("AQID", "base64Binary"),
        ("en-GB", "language"),
        ("2026-12-16T10:00:00Z", "dateTimeStamp"),
        ("relative/path", "anyURI"),
    ] {
        assert_eq!(
            ill_typed(lexical, &format!("{XSD}{datatype}")).await,
            None,
            "{lexical}"
        );
    }
    assert_eq!(ill_typed("-3/4", &format!("{OWL}rational")).await, None);
    assert_eq!(
        ill_typed("text@en", &format!("{RDF}PlainLiteral")).await,
        None
    );
    assert_eq!(
        ill_typed("text@", &format!("{RDF}PlainLiteral")).await,
        None
    );
    assert_eq!(
        ill_typed("<a xmlns=\"urn:x\">b</a>", &format!("{RDF}XMLLiteral")).await,
        None
    );
}

#[tokio::test]
async fn reports_literals_outside_the_lexical_space() {
    for (lexical, datatype) in [
        ("twelve", "integer"),
        ("300", "byte"),
        ("1", "negativeInteger"),
        ("yes", "boolean"),
        ("0A1", "hexBinary"),
        ("2026-12-16T10:00:00", "dateTimeStamp"),
        ("a b", "NCName"),
    ] {
        assert!(
            ill_typed(lexical, &format!("{XSD}{datatype}"))
                .await
                .is_some(),
            "{lexical}"
        );
    }
    assert_eq!(
        ill_typed("1", &format!("{OWL}real")).await,
        Some(LexicalSpace::Real)
    );
    for lexical in ["1/0", "1/+2", "1 / 2", "1.5/2", "/2"] {
        assert_eq!(
            ill_typed(lexical, &format!("{OWL}rational")).await,
            Some(LexicalSpace::Rational),
            "{lexical}"
        );
    }
    for lexical in ["no tag", "text@not a tag"] {
        assert_eq!(
            ill_typed(lexical, &format!("{RDF}PlainLiteral")).await,
            Some(LexicalSpace::PlainLiteral)
        );
    }
    assert_eq!(
        ill_typed("<a>", &format!("{RDF}XMLLiteral")).await,
        Some(LexicalSpace::XmlLiteral)
    );
}

#[tokio::test]
async fn abstains_outside_the_predefined_datatypes() {
    assert_eq!(ill_typed("not a date", &format!("{XSD}date")).await, None);
    assert_eq!(ill_typed("anything", "urn:custom").await, None);
}

#[tokio::test]
async fn finds_nested_range_class_and_annotation_literals() {
    let bad = typed("x", &format!("{XSD}integer"));
    let range = Axiom::<OwlLiteral, u32>::DataPropertyRange {
        property: iri("urn:p"),
        range: owl_structural_model::UnaryDataRange::try_new(
            DataRange::data_one_of(vec![OwlLiteral::string("ok"), bad.clone()]).unwrap(),
        )
        .unwrap(),
        annotations: AxiomAnnotations::empty(),
    };
    let violation = check_axiom_literal_lexical_forms(&range)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.literal, &bad);
    assert!(std::ptr::eq(violation.axiom, &range));

    let class = Axiom::<OwlLiteral, u32>::class_assertion(
        ClassExpression::DataHasValue {
            property: iri("urn:d"),
            value: bad.clone(),
        },
        Individual::Named(iri("urn:i")),
    );
    assert!(
        check_axiom_literal_lexical_forms(&class)
            .await
            .unwrap()
            .is_some()
    );

    let nested = Annotation::new(iri("urn:l"), AnnotationValue::Literal(bad.clone()));
    let outer = Annotation::new(iri("urn:l"), AnnotationValue::Iri(iri("urn:i")))
        .with_annotations(AxiomAnnotations::new(vec![nested]));
    let annotated = assertion(OwlLiteral::string("ok"))
        .with_annotations(AxiomAnnotations::new(vec![outer.clone()]));
    assert!(
        check_axiom_literal_lexical_forms(&annotated)
            .await
            .unwrap()
            .is_some()
    );
    let violation = check_ontology_annotation_literal_lexical_forms(std::slice::from_ref(&outer))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.literal, &bad);
}

/// Only the characters decide whether a whole number is written correctly, so
/// its length does not matter.
#[test]
fn a_whole_number_of_any_length_is_decided() {
    const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
    let digits = "7".repeat(2 << 20);
    for name in ["integer", "decimal"] {
        let space = LexicalSpace::of(&format!("{XSD}{name}")).expect("predefined");
        for (lexical, expected) in [
            (digits.clone(), true),
            (format!("-{digits}"), true),
            ("+5".to_owned(), true),
            ("+-5".to_owned(), false),
            ("-".to_owned(), false),
            (String::new(), false),
            ("5a".to_owned(), false),
        ] {
            assert_eq!(space.admits(&lexical), Ok(expected), "{name}");
        }
    }
}
