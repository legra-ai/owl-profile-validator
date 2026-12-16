use std::collections::HashMap;

use owl_structural_model::{Axiom, BlankNodeId, DataRange, OwlLiteral};

use crate::DatatypeDefinitionLimit;
use crate::data_range::check_axiom_operands;
use crate::literal::{check_annotation_literals, check_range_operands, owl_literal_datatype};

/// A structural operand requiring a datatype with lexical forms or facets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinedDatatypeOperand<'a> {
    Restriction(&'a DataRange),
    Literal(&'a OwlLiteral),
}

/// The offending operand, its enclosing axiom, and the defining axiom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinedDatatypeUse<'a, B = BlankNodeId> {
    pub axiom: &'a Axiom<OwlLiteral, B>,
    pub definition: &'a Axiom<OwlLiteral, B>,
    pub operand: DefinedDatatypeOperand<'a>,
}

/// Check the defined-datatype restriction and literal rules in OWL 2
/// Structural Specification §9.4 throughout a caller-supplied axiom closure.
///
/// Supply all axioms including imports. The index pass borrows the first
/// definition of each datatype. The use pass checks nested class and range
/// operands and axiom annotations. Plain named range uses are allowed.
/// The caller's budget counts visits in both passes, independently of the
/// cost of traversing caller-owned nested operands. Ontology annotations
/// outside axioms and the validity of the definitions are separate checks.
pub fn check_defined_datatype_uses<'a, B>(
    axioms: &'a [Axiom<OwlLiteral, B>],
    max_axiom_visits: usize,
) -> Result<Option<DefinedDatatypeUse<'a, B>>, DatatypeDefinitionLimit> {
    let limit = DatatypeDefinitionLimit {
        limit: max_axiom_visits,
    };
    let remaining = max_axiom_visits.checked_sub(axioms.len()).ok_or(limit)?;
    let mut definitions = HashMap::new();
    for axiom in axioms {
        if let Axiom::DatatypeDefinition { datatype, .. } = axiom {
            definitions.entry(datatype.as_str()).or_insert(axiom);
        }
    }
    if definitions.is_empty() {
        return Ok(None);
    }

    for (index, axiom) in axioms.iter().enumerate() {
        if index == remaining {
            return Err(limit);
        }
        let find = |datatype, operand| {
            definitions
                .get(datatype)
                .map(|&definition| DefinedDatatypeUse {
                    axiom,
                    definition,
                    operand,
                })
        };
        let check_literal = |literal| {
            find(
                owl_literal_datatype(literal),
                DefinedDatatypeOperand::Literal(literal),
            )
        };
        let check_restriction = |range: &'a DataRange| match range {
            DataRange::DatatypeRestriction { datatype, .. } => find(
                datatype.as_str(),
                DefinedDatatypeOperand::Restriction(range),
            ),
            _ => None,
        };
        if let Some(violation) = check_axiom_operands(
            axiom,
            |range| check_range_operands(range, &check_restriction, &check_literal),
            check_literal,
            |_| None,
        )
        .or_else(|| {
            check_annotation_literals(axiom.annotations().as_slice(), |_, literal| {
                check_literal(literal)
            })
        }) {
            return Ok(Some(violation));
        }
    }
    Ok(None)
}
