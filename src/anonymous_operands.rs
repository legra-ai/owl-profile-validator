use owl_structural_model::{AnnotationValue, Axiom, ClassExpression, Individual};

use crate::{
    cooperative::Cooperation,
    declaration_index::AnnotationOrdinal,
    individuals::direct_assertion_individuals,
    literal::find_annotation,
    ontology_document::{ScopedAnonymous, ScopedAxiom},
    operand_walk::{OperandVisitor, OperandWalk},
    scan::{AxiomPosition, ClosureCheck},
    shared_cell::SharedCell,
};

/// The source position of a forbidden anonymous individual in its axiom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnonymousOperandPosition {
    /// A direct operand of the assertion.
    Assertion,
    /// An operand of a nested `ObjectOneOf`.
    ObjectOneOf,
    /// The value of a nested `ObjectHasValue`.
    ObjectHasValue,
    /// The value of the nested axiom annotation with this visit order.
    AxiomAnnotation(AnnotationOrdinal),
}

/// An OWL 2 DL §11.2 anonymous individual in a prohibited source position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnonymousOperandViolation<B> {
    pub position: AxiomPosition,
    pub individual: ScopedAnonymous<B>,
    pub operand: AnonymousOperandPosition,
}

/// The scan exhausted its visit budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousOperandWorkLimit {
    pub limit: usize,
}

impl std::fmt::Display for AnonymousOperandWorkLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "anonymous operand check exceeded {} visits",
            self.limit
        )
    }
}

impl std::error::Error for AnonymousOperandWorkLimit {}

/// Checks the OWL 2 Structural Specification §11.2 restrictions on
/// anonymous individuals in SameIndividual, DifferentIndividuals, negative
/// property assertions, ObjectOneOf and ObjectHasValue. The axiom-wide
/// prohibition includes nested annotations on the four listed axiom forms.
/// Scan the closure as [`ScopedAxiom`]s; the reported individual is scoped
/// to its document (§5.6.2). Each axiom is judged on its own, so the check
/// keeps no state and stops pulling input at the first violation. The budget
/// charges each input axiom, visited class expression, inspected individual
/// operand and inspected annotation. The anonymous-individual graph has a
/// separate check.
pub struct AnonymousOperands<B> {
    remaining: usize,
    limit: usize,
    found: Option<AnonymousOperandViolation<B>>,
}

impl<B> AnonymousOperands<B> {
    /// Allow at most `max_visits` visits.
    #[must_use]
    pub fn new(max_visits: usize) -> Self {
        Self {
            remaining: max_visits,
            limit: max_visits,
            found: None,
        }
    }
}

impl<L: Send + Sync + 'static, B: Clone + Send + Sync + 'static> ClosureCheck<ScopedAxiom<L, B>>
    for AnonymousOperands<B>
{
    type Violation = AnonymousOperandViolation<B>;
    type Error = AnonymousOperandWorkLimit;

    async fn observe(
        &mut self,
        position: AxiomPosition,
        scoped: &ScopedAxiom<L, B>,
    ) -> Result<(), Self::Error> {
        let limit = AnonymousOperandWorkLimit { limit: self.limit };
        let remaining = SharedCell::new(self.remaining);
        let found = find_anonymous_operand(scoped.axiom(), &|| {
            let next = remaining.get().checked_sub(1).ok_or(limit)?;
            remaining.set(next);
            Ok(())
        })
        .await;
        self.remaining = remaining.get();
        if let Some((node, operand)) = found.transpose()? {
            self.found = Some(AnonymousOperandViolation {
                position,
                individual: ScopedAnonymous {
                    document: scoped.document(),
                    node,
                },
                operand,
            });
        }
        Ok(())
    }

    fn is_decided(&self) -> bool {
        self.found.is_some()
    }

    async fn finish(self) -> Result<Option<Self::Violation>, Self::Error> {
        Ok(self.found)
    }
}

type Found<B> = Option<Result<(B, AnonymousOperandPosition), AnonymousOperandWorkLimit>>;

async fn find_anonymous_operand<L, B: Clone>(
    axiom: &Axiom<L, B>,
    visit: &impl Fn() -> Result<(), AnonymousOperandWorkLimit>,
) -> Found<B> {
    if let Err(error) = visit() {
        return Some(Err(error));
    }
    let check = |operand: &Individual<B>, position| -> Found<B> {
        if let Err(error) = visit() {
            return Some(Err(error));
        }
        match operand {
            Individual::Anonymous(node) => Some(Ok((node.clone(), position))),
            Individual::Named(_) => None,
        }
    };
    if !matches!(
        axiom,
        Axiom::SameIndividual { .. }
            | Axiom::DifferentIndividuals { .. }
            | Axiom::NegativeObjectPropertyAssertion { .. }
            | Axiom::NegativeDataPropertyAssertion { .. }
    ) {
        let mut operands = NestedIndividuals { visit, check };
        return OperandWalk::new(&mut operands).axiom(axiom).await;
    }
    if let Some(found) = Cooperation::find_map(direct_assertion_individuals(axiom), |operand| {
        check(operand, AnonymousOperandPosition::Assertion)
    })
    .await
    {
        return Some(found);
    }
    let ordinal = SharedCell::new(0);
    find_annotation(axiom.annotations().as_slice(), |annotation| {
        if let Err(error) = visit() {
            return Some(Err(error));
        }
        let at = AnnotationOrdinal::new(ordinal.get());
        ordinal.set(ordinal.get() + 1);
        let AnnotationValue::AnonymousIndividual(node) = annotation.value() else {
            return None;
        };
        Some(Ok((
            node.clone(),
            AnonymousOperandPosition::AxiomAnnotation(at),
        )))
    })
    .await
}

/// Charges every nested class expression and checks the individuals of
/// `ObjectOneOf` and `ObjectHasValue`.
struct NestedIndividuals<'v, V, C> {
    visit: &'v V,
    check: C,
}

impl<'a, L: 'a, B: Clone + 'a, V, C> OperandVisitor<'a, L, B> for NestedIndividuals<'_, V, C>
where
    V: Fn() -> Result<(), AnonymousOperandWorkLimit>,
    C: Fn(&'a Individual<B>, AnonymousOperandPosition) -> Found<B>,
{
    type Found = Result<(B, AnonymousOperandPosition), AnonymousOperandWorkLimit>;

    fn class(&mut self, expression: &'a ClassExpression<L, B>) -> Found<B> {
        if let Err(error) = (self.visit)() {
            return Some(Err(error));
        }
        match expression {
            ClassExpression::ObjectHasValue { individual, .. } => {
                (self.check)(individual, AnonymousOperandPosition::ObjectHasValue)
            }
            _ => None,
        }
    }

    fn one_of_member(&mut self, member: &'a Individual<B>) -> Found<B> {
        (self.check)(member, AnonymousOperandPosition::ObjectOneOf)
    }
}
