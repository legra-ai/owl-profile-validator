use std::sync::atomic::{AtomicUsize, Ordering};

use futures_util::stream::{self, StreamExt};
use iri_rfc3987::Iri;
use owl_profile_validator::{
    AxiomPosition, ClosureCheck, EntityDeclarationCoverage, ReservedDeclarations, ScanError,
};
use owl_structural_model::{Axiom, ClassExpression, Entity};

fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

fn reserved() -> Axiom {
    Axiom::declaration(Entity::class(iri("http://www.w3.org/2002/07/owl#first")))
}

#[derive(Debug, PartialEq, Eq)]
struct SourceFailed;

#[tokio::test]
async fn stops_pulling_once_the_verdict_is_decided() {
    let pulled = AtomicUsize::new(0);
    let axioms = stream::iter(0..).map(|index| {
        pulled.fetch_add(1, Ordering::Relaxed);
        assert!(index < 2, "pulled past the decided verdict");
        Ok::<_, SourceFailed>(reserved())
    });
    let violation = ReservedDeclarations::new(10)
        .scan(axioms)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(violation.position, AxiomPosition::FIRST);
    assert_eq!(pulled.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn propagates_a_failing_source_without_a_verdict() {
    let axioms = stream::iter([
        Ok(Axiom::<owl_structural_model::OwlLiteral>::sub_class_of(
            ClassExpression::named(iri("urn:a")),
            ClassExpression::thing(),
        )),
        Err(SourceFailed),
    ]);
    assert_eq!(
        EntityDeclarationCoverage::new(10).scan(axioms).await,
        Err(ScanError::Source(SourceFailed))
    );
}

#[tokio::test]
async fn a_declaration_after_its_use_covers_it() {
    let axioms: [Axiom; 2] = [
        Axiom::sub_class_of(
            ClassExpression::named(iri("urn:a")),
            ClassExpression::thing(),
        ),
        Axiom::declaration(Entity::class(iri("urn:a"))),
    ];
    let source = stream::iter(axioms.map(Ok::<_, SourceFailed>));
    assert_eq!(
        EntityDeclarationCoverage::new(10).scan(source).await,
        Ok(None)
    );
}
