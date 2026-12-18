//! Build small imports closures and run membership scans over them.

use std::convert::Infallible;

use futures_util::stream;
use iri_rfc3987::Iri;
use owl_profile_validator::{
    CheckBudget, CheckKind, ClosureItem, DiscardViolations, DocumentId, MembershipScan, SinkFlow,
    Site, Target, Verdict, Violation, ViolationSink,
};
use owl_structural_model::{
    Axiom, ClassExpression, Entity, ObjectPropertyExpression, OntologyId, OwlLiteral,
};

/// Axioms with `u32` anonymous-individual node IDs.
pub type Ax = Axiom<OwlLiteral, u32>;
/// Closure items over [`Ax`].
pub type Item = ClosureItem<OwlLiteral, u32>;

pub fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

pub fn class(name: &str) -> ClassExpression<OwlLiteral, u32> {
    ClassExpression::named(iri(name))
}

pub fn property(name: &str) -> ObjectPropertyExpression {
    ObjectPropertyExpression::named(iri(name))
}

pub fn declare_class(name: &str) -> Ax {
    Axiom::declaration(Entity::class(iri(name)))
}

pub fn declare_object_property(name: &str) -> Ax {
    Axiom::declaration(Entity::object_property(iri(name)))
}

/// The header of the document at `index`, named after its index.
pub fn header(index: usize) -> Item {
    ClosureItem::ontology(
        DocumentId::new(index),
        OntologyId::named(iri(&format!("urn:ontology:{index}"))),
    )
}

/// One document per slice: its header, then its axioms.
pub fn closure(documents: &[&[Ax]]) -> Vec<Item> {
    documents
        .iter()
        .enumerate()
        .flat_map(|(index, axioms)| {
            let document = DocumentId::new(index);
            std::iter::once(header(index)).chain(
                axioms
                    .iter()
                    .cloned()
                    .map(move |axiom| ClosureItem::axiom(document, axiom)),
            )
        })
        .collect()
}

/// A sink that keeps the check and site of every violation.
#[derive(Debug, Default)]
pub struct Recorded {
    pub seen: Vec<(CheckKind, Site)>,
}

impl ViolationSink<u32> for Recorded {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_, u32>) -> Result<SinkFlow, Self::Error> {
        self.seen.push((violation.check(), violation.site));
        Ok(SinkFlow::Continue)
    }
}

/// Scan `items` for `target` with `budget`, recording every violation.
pub async fn scan_with(
    target: Target,
    budget: CheckBudget,
    items: Vec<Item>,
) -> (Verdict, Recorded) {
    let mut sink = Recorded::default();
    let source = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    let verdict = MembershipScan::new(target, budget)
        .scan(source, &mut sink)
        .await
        .unwrap();
    (verdict, sink)
}

/// Scan `items` for `target` with a budget no closure exhausts.
pub async fn scan(target: Target, items: Vec<Item>) -> (Verdict, Recorded) {
    scan_with(target, CheckBudget::UNLIMITED, items).await
}

/// The verdict alone, dropping the violations.
pub async fn verdict(target: Target, items: Vec<Item>) -> Verdict {
    let source = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    MembershipScan::new(target, CheckBudget::UNLIMITED)
        .scan(source, &mut DiscardViolations)
        .await
        .unwrap()
}
