//! Long checks hand control back to the executor even when every input is
//! ready, and their futures stay `Send` for `Send` inputs.

use std::{
    convert::Infallible,
    pin::pin,
    task::{Context, Poll, Waker},
};

use futures_util::stream;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AnonymousOperands, ClosureCheck, DocumentId, Profile, ReservedDeclarations, ScopedAxiom,
    check_assertion_individuals, check_axiom_data_ranges, check_axiom_literal_datatypes,
    check_axiom_literal_lexical_forms, check_data_range, check_el_axiom_object_properties,
    check_el_class_expressions, check_ontology_annotation_datatype_admission,
    check_ontology_annotation_literal_datatypes, check_ontology_annotation_reserved_properties,
    check_top_data_property_usage,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, ClassExpression, DataRange, Individual,
    ObjectPropertyExpression, OperandList, OperandSet, OwlLiteral,
};

const WIDTH: usize = 2_000;

fn named(index: usize) -> ClassExpression<(), u32> {
    ClassExpression::Named(Iri::parse_owned(format!("urn:C{index}")).unwrap())
}

fn equivalence(width: usize) -> Axiom<(), u32> {
    Axiom::EquivalentClasses {
        classes: OperandSet::try_new((0..width).map(named).collect()).unwrap(),
        annotations: Default::default(),
    }
}

/// Poll a future to completion, counting how often it yielded.
fn drive<F: Future>(future: F) -> (F::Output, usize) {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    let mut yields = 0;
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return (output, yields),
            Poll::Pending => yields += 1,
        }
    }
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

#[test]
fn a_wide_axiom_yields_while_it_is_checked() {
    let axiom = equivalence(WIDTH);
    let (violation, yields) = drive(assert_send(check_el_class_expressions(&axiom)));
    assert!(violation.is_none());
    assert!(yields > 0);
}

#[test]
fn a_scan_yields_even_when_the_stream_is_always_ready() {
    let axioms = vec![equivalence(2); WIDTH];
    let items = stream::iter(axioms.into_iter().map(Ok::<_, Infallible>));
    let (verdict, yields) = drive(ReservedDeclarations::new(WIDTH).scan(items));
    assert_eq!(verdict, Ok(None));
    assert!(yields > 0);
}

fn iri(value: String) -> Iri<String> {
    Iri::parse_owned(value).unwrap()
}

fn integer(index: usize) -> OwlLiteral {
    OwlLiteral::typed(
        index.to_string(),
        iri("http://www.w3.org/2001/XMLSchema#integer".to_owned()),
    )
    .unwrap()
}

/// A data property range intersecting `WIDTH` admitted datatypes.
fn wide_intersection() -> DataRange {
    let integer = || DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#integer".into()));
    DataRange::DataIntersectionOf(
        OperandSet::try_new((0..WIDTH).map(|_| integer()).collect()).unwrap(),
    )
}

fn data_property_range(range: DataRange) -> Axiom<OwlLiteral, u32> {
    Axiom::DataPropertyRange {
        property: iri("urn:p".to_owned()),
        range: owl_structural_model::UnaryDataRange::try_new(range).unwrap(),
        annotations: Default::default(),
    }
}

/// A class assertion whose class enumerates `WIDTH` named individuals.
fn wide_one_of() -> Axiom<OwlLiteral, u32> {
    let members = (0..WIDTH).map(|index| Individual::Named(iri(format!("urn:i{index}"))));
    Axiom::ClassAssertion {
        class: ClassExpression::ObjectOneOf(OperandSet::try_new(members.collect()).unwrap()),
        individual: Individual::Named(iri("urn:i".to_owned())),
        annotations: Default::default(),
    }
}

#[test]
fn a_wide_data_range_yields_in_the_one_data_range_walk() {
    let range = wide_intersection();
    let (violation, yields) = drive(assert_send(check_data_range(Profile::El, &range)));
    assert!(violation.is_none());
    assert!(yields > 0);
    let axiom = data_property_range(wide_intersection());
    let (violation, yields) = drive(check_axiom_data_ranges(Profile::El, &axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
}

#[test]
fn a_wide_enumeration_yields_while_its_literals_are_checked() {
    let values = OperandSet::try_new((0..WIDTH).map(integer).collect()).unwrap();
    let axiom = data_property_range(DataRange::DataOneOf(values));
    let (violation, yields) = drive(check_axiom_literal_datatypes(Profile::El, &axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
    let (verdict, yields) = drive(check_axiom_literal_lexical_forms(&axiom));
    assert_eq!(verdict, Ok(None));
    assert!(yields > 0);
}

#[test]
fn wide_annotations_yield_while_their_literals_are_checked() {
    let annotations: Vec<Annotation<OwlLiteral, u32>> = (0..WIDTH)
        .map(|index| {
            Annotation::new(
                iri("urn:note".to_owned()),
                AnnotationValue::Literal(integer(index)),
            )
        })
        .collect();
    let (violation, yields) = drive(check_ontology_annotation_literal_datatypes(
        Profile::El,
        &annotations,
    ));
    assert!(violation.is_none());
    assert!(yields > 0);
    let (violation, yields) = drive(assert_send(check_ontology_annotation_datatype_admission(
        &annotations,
    )));
    assert!(violation.is_none());
    assert!(yields > 0);
    let (violation, yields) = drive(assert_send(check_ontology_annotation_reserved_properties(
        &annotations,
    )));
    assert!(violation.is_none());
    assert!(yields > 0);
}

#[test]
fn wide_property_operands_yield_while_they_are_checked() {
    let objects =
        (0..WIDTH).map(|index| ObjectPropertyExpression::Named(iri(format!("urn:o{index}"))));
    let axiom: Axiom<OwlLiteral, u32> = Axiom::EquivalentObjectProperties {
        properties: OperandSet::try_new(objects.collect()).unwrap(),
        annotations: Default::default(),
    };
    let (violation, yields) = drive(check_el_axiom_object_properties(&axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
    let data = (0..WIDTH).map(|index| iri(format!("urn:d{index}")));
    let axiom: Axiom<OwlLiteral, u32> = Axiom::DisjointDataProperties {
        properties: OperandSet::try_new(data.collect()).unwrap(),
        annotations: Default::default(),
    };
    let (violation, yields) = drive(check_top_data_property_usage(&axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
    let data = (0..WIDTH).map(|index| iri(format!("urn:d{index}")));
    let axiom: Axiom<OwlLiteral, u32> = Axiom::class_assertion(
        ClassExpression::DataSomeValuesFrom {
            properties: OperandList::try_new(data.collect()).unwrap(),
            range: DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#integer".into())),
        },
        Individual::Named(iri("urn:i".to_owned())),
    );
    let (violation, yields) = drive(check_top_data_property_usage(&axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
}

#[test]
fn wide_individual_operands_yield_while_they_are_checked() {
    let individuals = (0..WIDTH).map(|index| Individual::Named(iri(format!("urn:i{index}"))));
    let axiom: Axiom<OwlLiteral, u32> = Axiom::SameIndividual {
        individuals: OperandSet::try_new(individuals.collect()).unwrap(),
        annotations: Default::default(),
    };
    let (violation, yields) = drive(check_assertion_individuals(Profile::El, &axiom));
    assert!(violation.is_none());
    assert!(yields > 0);
    let items = [ScopedAxiom::new(DocumentId::new(0), wide_one_of())];
    let items = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    let (verdict, yields) = drive(AnonymousOperands::new(usize::MAX).scan(items));
    assert_eq!(verdict, Ok(None));
    assert!(yields > 0);
}
