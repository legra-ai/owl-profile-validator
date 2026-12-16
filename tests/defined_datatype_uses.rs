use iri_rfc3987::Iri;
use owl_profile_validator::{DefinedDatatypeOperand, check_defined_datatype_uses};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, AxiomAnnotations, ClassExpression, DataRange,
    FacetRestriction, Individual, ObjectPropertyExpression, OwlLiteral,
};

const DEFINED: &str = "urn:defined";

fn iri(value: &str) -> Iri<String> {
    Iri::parse_owned(value.to_owned()).unwrap()
}

fn definition() -> Axiom {
    Axiom::DatatypeDefinition {
        datatype: iri(DEFINED),
        range: DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#string")),
        annotations: Default::default(),
    }
}

#[test]
fn uses_from_other_axioms_resolve_to_a_later_definition() {
    let range = DataRange::datatype_restriction(
        iri(DEFINED),
        vec![FacetRestriction::new(
            iri("http://www.w3.org/2001/XMLSchema#pattern"),
            OwlLiteral::string("a"),
        )],
    )
    .unwrap();
    let axiom = Axiom::class_assertion(
        ClassExpression::ObjectSomeValuesFrom {
            property: ObjectPropertyExpression::named(iri("urn:p")),
            filler: Box::new(ClassExpression::DataAllValuesFrom {
                properties: owl_structural_model::OperandList::try_new(vec![iri("urn:d")]).unwrap(),
                range: range.clone(),
            }),
        },
        Individual::Named(iri("urn:i")),
    );
    let axioms = [axiom, definition()];
    let violation = check_defined_datatype_uses(&axioms, 4).unwrap().unwrap();
    assert!(std::ptr::eq(violation.axiom, &axioms[0]));
    assert!(std::ptr::eq(violation.definition, &axioms[1]));
    assert_eq!(
        violation.operand,
        DefinedDatatypeOperand::Restriction(&range)
    );
}

#[test]
fn permits_defined_names_as_ranges_but_rejects_defined_literal_datatypes() {
    let allowed = Axiom::DataPropertyRange {
        property: iri("urn:d"),
        range: DataRange::Datatype(iri(DEFINED)),
        annotations: Default::default(),
    };
    assert!(
        check_defined_datatype_uses(&[allowed, definition()], 4)
            .unwrap()
            .is_none()
    );
    let literal = OwlLiteral::typed("value", iri(DEFINED)).unwrap();
    let axiom = Axiom::class_assertion(
        ClassExpression::Named(iri("urn:C")),
        Individual::Named(iri("urn:i")),
    )
    .with_annotations(AxiomAnnotations::new(vec![
        Annotation::new(iri("urn:outer"), AnnotationValue::Iri(iri("urn:x"))).with_annotations(
            AxiomAnnotations::new(vec![Annotation::new(
                iri("urn:inner"),
                AnnotationValue::Literal(literal.clone()),
            )]),
        ),
    ]));
    let axioms = [definition(), axiom];
    let violation = check_defined_datatype_uses(&axioms, 4).unwrap().unwrap();
    assert!(std::ptr::eq(violation.axiom, &axioms[1]));
    assert_eq!(violation.operand, DefinedDatatypeOperand::Literal(&literal));
    assert!(check_defined_datatype_uses(&axioms, 2).is_err());
}
