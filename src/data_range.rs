use owl_structural_model::{
    AnnotationValue, Axiom, BlankNodeId, ClassExpression, DataRange, DataRangeKind, OwlLiteral,
};

use crate::{Profile, cooperative::Cooperation};

/// Why a data range is excluded by a profile's structural grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataRangeCondition {
    DisallowedKind(DataRangeKind),
    UnsupportedDatatype,
    EnumerationArity { actual: usize },
}

/// Evidence borrowed from the exact offending range, including nested operands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRangeViolation<'a, L = OwlLiteral> {
    pub profile: Profile,
    pub range: &'a DataRange<L>,
    pub condition: DataRangeCondition,
}

/// Find the first structural violation within a caller-supplied data range.
///
/// Applies the data range productions and predefined datatype lists in sections
/// 2.2.1, 2.2.4, 3.2.1, 3.2.4, 4.2.1, and 4.2.4 of OWL 2 Profiles (Second
/// Edition). The caller supplies range occurrences from axioms and their class
/// expressions. Literal datatypes, lexical forms, and global restrictions are
/// separate checks.
pub async fn check_data_range<L>(
    profile: Profile,
    root: &DataRange<L>,
) -> Option<DataRangeViolation<'_, L>> {
    let mut cooperation = Cooperation::new();
    let mut cursors = vec![std::slice::from_ref(root).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        cooperation.tick().await;
        match RangeStep::of(profile, range) {
            RangeStep::Admitted => {}
            RangeStep::Descend(operands) => cursors.push(operands.iter()),
            RangeStep::Rejected(violation) => return Some(violation),
        }
    }
    None
}

/// The same walk as [`check_data_range`] for callers inside a synchronous
/// operand visitor over an axiom that is already in memory.
fn first_data_range_violation<L>(
    profile: Profile,
    root: &DataRange<L>,
) -> Option<DataRangeViolation<'_, L>> {
    let mut cursors = vec![std::slice::from_ref(root).iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(range) = cursor.next() else {
            cursors.pop();
            continue;
        };
        match RangeStep::of(profile, range) {
            RangeStep::Admitted => {}
            RangeStep::Descend(operands) => cursors.push(operands.iter()),
            RangeStep::Rejected(violation) => return Some(violation),
        }
    }
    None
}

/// What one data range node means for the walk.
enum RangeStep<'a, L> {
    Admitted,
    Descend(&'a [DataRange<L>]),
    Rejected(DataRangeViolation<'a, L>),
}

impl<'a, L> RangeStep<'a, L> {
    fn of(profile: Profile, range: &'a DataRange<L>) -> Self {
        let condition = match range {
            DataRange::Datatype(datatype) if admits_datatype(profile, datatype.as_str()) => {
                return Self::Admitted;
            }
            DataRange::Datatype(_) => DataRangeCondition::UnsupportedDatatype,
            DataRange::DataIntersectionOf(operands) => return Self::Descend(operands),
            DataRange::DataOneOf(operands) if profile == Profile::El => {
                if operands.len() == 1 {
                    return Self::Admitted;
                }
                DataRangeCondition::EnumerationArity {
                    actual: operands.len(),
                }
            }
            _ => DataRangeCondition::DisallowedKind(range.kind()),
        };
        Self::Rejected(DataRangeViolation {
            profile,
            range,
            condition,
        })
    }
}

pub(crate) fn admits_datatype(profile: Profile, iri: &str) -> bool {
    match iri {
        "http://www.w3.org/1999/02/22-rdf-syntax-ns#PlainLiteral"
        | "http://www.w3.org/1999/02/22-rdf-syntax-ns#XMLLiteral"
        | "http://www.w3.org/2000/01/rdf-schema#Literal" => return true,
        "http://www.w3.org/2002/07/owl#real" | "http://www.w3.org/2002/07/owl#rational" => {
            return profile != Profile::Rl;
        }
        _ => {}
    }

    match iri.strip_prefix("http://www.w3.org/2001/XMLSchema#") {
        Some(
            "decimal" | "integer" | "nonNegativeInteger" | "string" | "normalizedString" | "token"
            | "Name" | "NCName" | "NMTOKEN" | "hexBinary" | "base64Binary" | "anyURI" | "dateTime"
            | "dateTimeStamp",
        ) => true,
        Some(
            "nonPositiveInteger" | "positiveInteger" | "negativeInteger" | "long" | "int" | "short"
            | "byte" | "unsignedLong" | "unsignedInt" | "unsignedShort" | "unsignedByte" | "float"
            | "double" | "language" | "boolean",
        ) => profile == Profile::Rl,
        _ => false,
    }
}

/// The enclosing axiom and exact offending data range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxiomDataRangeViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub axiom: &'a Axiom<L, B>,
    pub violation: DataRangeViolation<'a, L>,
}

/// Apply the local data-range rules to an axiom's explicit ranges, including
/// ranges nested within class expressions. This does not check the surrounding
/// class grammar, declared datatype entities, or literal contents.
pub async fn check_axiom_data_ranges<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AxiomDataRangeViolation<'_, L, B>> {
    let violation = check_axiom_operands(
        axiom,
        |range| first_data_range_violation(profile, range),
        |_| None,
        |_| None,
    )?;
    Some(AxiomDataRangeViolation { axiom, violation })
}

pub(crate) fn check_axiom_operands<'a, L, B, V>(
    axiom: &'a Axiom<L, B>,
    check_range: impl Fn(&'a DataRange<L>) -> Option<V>,
    check_literal: impl Fn(&'a L) -> Option<V>,
    check_class: impl Fn(&'a ClassExpression<L, B>) -> Option<V>,
) -> Option<V> {
    use Axiom::*;
    match axiom {
        DataPropertyRange { range, .. } | DatatypeDefinition { range, .. } => check_range(range),
        SubClassOf {
            sub_class,
            super_class,
            ..
        } => check_class_operands(
            std::slice::from_ref(sub_class),
            &check_range,
            &check_literal,
            &check_class,
        )
        .or_else(|| {
            check_class_operands(
                std::slice::from_ref(super_class),
                &check_range,
                &check_literal,
                &check_class,
            )
        }),
        EquivalentClasses { classes, .. }
        | DisjointClasses { classes, .. }
        | DisjointUnion { classes, .. } => {
            check_class_operands(classes, &check_range, &check_literal, &check_class)
        }
        ObjectPropertyDomain { domain: class, .. }
        | ObjectPropertyRange { range: class, .. }
        | DataPropertyDomain { domain: class, .. }
        | HasKey { class, .. }
        | ClassAssertion { class, .. } => check_class_operands(
            std::slice::from_ref(class),
            &check_range,
            &check_literal,
            &check_class,
        ),
        DataPropertyAssertion { value, .. }
        | NegativeDataPropertyAssertion { value, .. }
        | AnnotationAssertion {
            value: AnnotationValue::Literal(value),
            ..
        } => check_literal(value),
        Declaration { .. }
        | SubObjectPropertyOf { .. }
        | FunctionalObjectProperty { .. }
        | InverseFunctionalObjectProperty { .. }
        | ReflexiveObjectProperty { .. }
        | IrreflexiveObjectProperty { .. }
        | SymmetricObjectProperty { .. }
        | AsymmetricObjectProperty { .. }
        | TransitiveObjectProperty { .. }
        | EquivalentObjectProperties { .. }
        | DisjointObjectProperties { .. }
        | InverseObjectProperties { .. }
        | SubDataPropertyOf { .. }
        | EquivalentDataProperties { .. }
        | DisjointDataProperties { .. }
        | FunctionalDataProperty { .. }
        | SameIndividual { .. }
        | DifferentIndividuals { .. }
        | ObjectPropertyAssertion { .. }
        | NegativeObjectPropertyAssertion { .. }
        | AnnotationAssertion { .. }
        | SubAnnotationPropertyOf { .. }
        | AnnotationPropertyDomain { .. }
        | AnnotationPropertyRange { .. } => None,
    }
}

fn check_class_operands<'a, L, B, V>(
    roots: &'a [ClassExpression<L, B>],
    check_range: &impl Fn(&'a DataRange<L>) -> Option<V>,
    check_literal: &impl Fn(&'a L) -> Option<V>,
    check_class: &impl Fn(&'a ClassExpression<L, B>) -> Option<V>,
) -> Option<V> {
    use ClassExpression::*;
    let mut cursors = vec![roots.iter()];
    while let Some(cursor) = cursors.last_mut() {
        let Some(expression) = cursor.next() else {
            cursors.pop();
            continue;
        };
        if let Some(violation) = check_class(expression) {
            return Some(violation);
        }
        match expression {
            ObjectIntersectionOf(operands) | ObjectUnionOf(operands) => {
                cursors.push(operands.iter());
            }
            ObjectComplementOf(filler)
            | ObjectSomeValuesFrom { filler, .. }
            | ObjectAllValuesFrom { filler, .. }
            | ObjectMinCardinality { filler, .. }
            | ObjectMaxCardinality { filler, .. }
            | ObjectExactCardinality { filler, .. } => {
                cursors.push(std::slice::from_ref(filler.as_ref()).iter());
            }
            DataSomeValuesFrom { range, .. }
            | DataAllValuesFrom { range, .. }
            | DataMinCardinality { range, .. }
            | DataMaxCardinality { range, .. }
            | DataExactCardinality { range, .. } => {
                if let Some(violation) = check_range(range) {
                    return Some(violation);
                }
            }
            DataHasValue { value, .. } => {
                if let Some(violation) = check_literal(value) {
                    return Some(violation);
                }
            }
            Named(_) | ObjectOneOf(_) | ObjectHasValue { .. } | ObjectHasSelf { .. } => {}
        }
    }
    None
}
