//! OWL 2 Structural Specification §5.7: "The lexical form of each literal
//! occurring in an OWL 2 DL ontology MUST belong to the lexical space of the
//! literal's datatype". `rdfs:Literal` has no lexical space: it is not one of
//! the datatypes of §4, and the Direct Semantics (§2.1) says that a datatype
//! map "does not contain the datatype rdfs:Literal". So it types no literal,
//! while it remains a data range and may be declared.

use futures_util::stream;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    CheckBudget, CheckKind, ClosureItem, DiscardViolations, DocumentId, LexicalSpace,
    MembershipScan, TargetSet, Verdict, check_axiom_literal_lexical_forms,
    check_ontology_annotation_literal_lexical_forms,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, DataRange, Entity, FacetRestriction,
    Individual, OntologyId, OwlLiteral, UnaryDataRange,
};

type TestAxiom = Axiom<OwlLiteral, u32>;

const RDFS_LITERAL: &str = "http://www.w3.org/2000/01/rdf-schema#Literal";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn untypable(lexical: &str) -> OwlLiteral {
    OwlLiteral::typed(lexical, iri(RDFS_LITERAL)).unwrap()
}

fn assertion(value: OwlLiteral) -> TestAxiom {
    Axiom::DataPropertyAssertion {
        property: iri("urn:p"),
        source: Individual::Named(iri("urn:i")),
        value,
        annotations: AxiomAnnotations::empty(),
    }
}

fn range(range: DataRange<OwlLiteral>) -> TestAxiom {
    Axiom::DataPropertyRange {
        property: iri("urn:p"),
        range: UnaryDataRange::try_new(range).unwrap(),
        annotations: AxiomAnnotations::empty(),
    }
}

fn comment(value: OwlLiteral) -> Annotation<OwlLiteral, u32> {
    Annotation::new(
        iri("http://www.w3.org/2000/01/rdf-schema#comment"),
        AnnotationValue::Literal(value),
    )
}

async fn assert_reported(axiom: &TestAxiom, literal: &OwlLiteral) {
    let violation = check_axiom_literal_lexical_forms(axiom)
        .await
        .unwrap()
        .expect("the literal is reported");
    assert_eq!(violation.literal, literal);
    assert_eq!(violation.datatype, LexicalSpace::RdfsLiteral);
}

#[tokio::test]
async fn an_axiom_literal_of_rdfs_literal_is_ill_typed_whatever_its_text() {
    for lexical in ["x", "", "42", "text@en"] {
        let literal = untypable(lexical);
        assert_reported(&assertion(literal.clone()), &literal).await;
    }
}

#[tokio::test]
async fn an_enumerated_literal_of_rdfs_literal_is_ill_typed() {
    let literal = untypable("x");
    let one_of = DataRange::data_one_of(vec![OwlLiteral::string("ok"), literal.clone()]).unwrap();
    assert_reported(&range(one_of), &literal).await;
}

#[tokio::test]
async fn a_facet_value_of_rdfs_literal_is_ill_typed() {
    let literal = untypable("5");
    let restriction = DataRange::datatype_restriction(
        iri("http://www.w3.org/2001/XMLSchema#integer"),
        vec![FacetRestriction::new(
            iri("http://www.w3.org/2001/XMLSchema#minInclusive"),
            literal.clone(),
        )],
    )
    .unwrap();
    assert_reported(&range(restriction), &literal).await;
}

#[tokio::test]
async fn an_axiom_annotation_of_rdfs_literal_is_ill_typed() {
    let literal = untypable("x");
    let annotated = assertion(OwlLiteral::string("ok"))
        .with_annotations(AxiomAnnotations::new(vec![comment(literal.clone())]));
    assert_reported(&annotated, &literal).await;
}

#[tokio::test]
async fn an_ontology_annotation_of_rdfs_literal_is_ill_typed_when_nested_too() {
    let literal = untypable("x");
    let direct = comment(literal.clone());
    let nested = comment(OwlLiteral::string("ok"))
        .with_annotations(AxiomAnnotations::new(vec![direct.clone()]));
    for annotation in [direct, nested] {
        let violation =
            check_ontology_annotation_literal_lexical_forms(std::slice::from_ref(&annotation))
                .await
                .unwrap()
                .expect("the literal is reported");
        assert_eq!(violation.literal, &literal);
        assert_eq!(violation.datatype, LexicalSpace::RdfsLiteral);
    }
}

#[tokio::test]
async fn rdfs_literal_stays_a_data_range_and_a_declarable_datatype() {
    let named = range(DataRange::datatype(iri(RDFS_LITERAL)));
    let declared: TestAxiom = Axiom::Declaration {
        entity: Entity::datatype(iri(RDFS_LITERAL)),
        annotations: AxiomAnnotations::empty(),
    };
    for axiom in [&named, &declared] {
        assert_eq!(check_axiom_literal_lexical_forms(axiom).await, Ok(None));
    }
}

/// The scan reports the literal against OWL 2 DL and, because each profile
/// includes the OWL 2 DL rules, against EL, QL and RL.
#[tokio::test]
async fn the_scan_refuses_the_literal_for_every_target() {
    let document = DocumentId::new(0);
    let items = [
        ClosureItem::ontology(document, OntologyId::anonymous()),
        ClosureItem::ontology_annotation(document, comment(untypable("x"))),
    ]
    .map(Ok::<_, std::convert::Infallible>);
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::new(100))
        .scan(stream::iter(items), &mut DiscardViolations)
        .await
        .unwrap();
    for verdict in &verdicts {
        assert!(matches!(verdict, Verdict::NonMember(_)));
        let violated: Vec<_> = verdict
            .report()
            .violated()
            .map(|(check, _)| check)
            .collect();
        assert_eq!(
            violated,
            [CheckKind::OntologyAnnotationLiteralLexicalForms],
            "{}",
            verdict.target()
        );
    }
}
