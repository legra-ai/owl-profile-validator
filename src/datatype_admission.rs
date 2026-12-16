//! The OWL 2 DL restriction on datatypes, Structural Specification §11.2:
//! each datatype occurring in the axiom closure is `rdfs:Literal`, a member
//! of the OWL 2 datatype map, or defined by a datatype definition axiom.

use std::{cell::Cell, collections::HashSet};

use owl_structural_model::{
    AnnotationValue, Axiom, BlankNodeId, DataRange, EntityKind, OwlLiteral,
};

use crate::{
    LexicalSpace,
    data_range::check_axiom_operands,
    literal::{check_range_operands, find_annotation, owl_literal_datatype},
};

const RDFS_LITERAL: &str = "http://www.w3.org/2000/01/rdf-schema#Literal";

/// A datatype outside the datatype map that no axiom of the closure defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndefinedDatatype<'a, B = BlankNodeId> {
    pub axiom: &'a Axiom<OwlLiteral, B>,
    pub datatype: &'a str,
}

/// The check exhausted its caller-supplied visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatatypeAdmissionWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for DatatypeAdmissionWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "datatype admission check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for DatatypeAdmissionWorkLimit {}

/// The datatypes the closure may use: the map, `rdfs:Literal`, and the
/// defined datatypes.
struct AdmittedDatatypes<'a> {
    // bounded: one entry per distinct defined datatype IRI.
    defined: HashSet<&'a str>,
}

impl<'a> AdmittedDatatypes<'a> {
    fn of<B>(
        axioms: &'a [Axiom<OwlLiteral, B>],
        visit: &impl Fn() -> Result<(), DatatypeAdmissionWorkLimit>,
    ) -> Result<Self, DatatypeAdmissionWorkLimit> {
        let mut defined = HashSet::new();
        for axiom in axioms {
            visit()?;
            if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
                defined.insert(datatype.as_str());
            }
        }
        Ok(Self { defined })
    }

    fn admits(&self, datatype: &str) -> bool {
        datatype == RDFS_LITERAL
            || LexicalSpace::of(datatype).is_some()
            || self.defined.contains(datatype)
    }
}

/// Check the §11.2 restriction on datatypes over the complete axiom closure,
/// including imports. Occurrences are datatype declarations, named data
/// ranges and restricted datatypes (nested in class expressions too), and
/// literal datatypes, including literals in axiom annotations. Ordinary
/// language-tagged literals have the datatype `rdf:PlainLiteral`. Whether a
/// definition is unique or acyclic is checked by `check_datatype_definitions`
/// and `check_datatype_definition_order`.
///
/// The budget counts axiom visits in both passes and each visited data
/// range, literal and annotation.
///
/// # Errors
/// Returns [`DatatypeAdmissionWorkLimit`] when the budget is exhausted.
pub fn check_datatype_admission<'a, B>(
    axioms: &'a [Axiom<OwlLiteral, B>],
    max_visits: usize,
) -> Result<Option<UndefinedDatatype<'a, B>>, DatatypeAdmissionWorkLimit> {
    let limit = DatatypeAdmissionWorkLimit { limit: max_visits };
    let remaining = Cell::new(max_visits);
    let visit = || {
        remaining.set(remaining.get().checked_sub(1).ok_or(limit)?);
        Ok(())
    };
    let admitted = AdmittedDatatypes::of(axioms, &visit)?;
    for axiom in axioms {
        visit()?;
        let check = |datatype: &'a str| -> Option<Result<&'a str, DatatypeAdmissionWorkLimit>> {
            if let Err(error) = visit() {
                return Some(Err(error));
            }
            (!admitted.admits(datatype)).then_some(Ok(datatype))
        };
        let found = match axiom {
            Axiom::Declaration { entity, .. } if entity.kind() == EntityKind::Datatype => {
                check(entity.iri().as_str())
            }
            _ => None,
        }
        .or_else(|| {
            let check_literal = |literal| check(owl_literal_datatype(literal));
            check_axiom_operands(
                axiom,
                |range| {
                    check_range_operands(
                        range,
                        &|range| match range {
                            DataRange::Datatype(iri)
                            | DataRange::DatatypeRestriction { datatype: iri, .. } => {
                                check(iri.as_str())
                            }
                            _ => None,
                        },
                        &check_literal,
                    )
                },
                check_literal,
                |_| None,
            )
        })
        .or_else(|| {
            find_annotation(
                axiom.annotations().as_slice(),
                |annotation| match annotation.value() {
                    AnnotationValue::Literal(literal) => check(owl_literal_datatype(literal)),
                    _ => None,
                },
            )
        });
        if let Some(result) = found {
            return result.map(|datatype| Some(UndefinedDatatype { axiom, datatype }));
        }
    }
    Ok(None)
}
