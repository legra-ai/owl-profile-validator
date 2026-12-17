//! A closure scan is a `Send + 'static` future, so it can be spawned on a
//! multi-threaded executor.

use std::convert::Infallible;

use futures_util::stream;
use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, ClosureCheck, EntityDeclarationCoverage,
    ReservedDeclarations, ScanError,
};
use owl_structural_model::Axiom;
use tokio::task::JoinHandle;

type Verdict<C> = Result<
    Option<<C as ClosureCheck<Axiom>>::Violation>,
    ScanError<Infallible, <C as ClosureCheck<Axiom>>::Error>,
>;

/// Spawn the scan of `check` over `items`; this only compiles while
/// `ClosureCheck::scan` returns a `Send` future.
fn spawnable<C>(check: C, items: Vec<Axiom>) -> JoinHandle<Verdict<C>>
where
    C: ClosureCheck<Axiom> + Send + 'static,
    C::Violation: Send + 'static,
    C::Error: Send + 'static,
{
    tokio::spawn(check.scan(stream::iter(items.into_iter().map(Ok::<_, Infallible>))))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scans_run_on_a_multi_threaded_executor() {
    let reserved = spawnable(ReservedDeclarations::new(1_000), Vec::new());
    assert!(reserved.await.unwrap().unwrap().is_none());
    let annotations = spawnable(
        AnnotationPropertyDeclarationCoverage::new(1_000),
        Vec::new(),
    );
    assert!(annotations.await.unwrap().unwrap().is_none());
    let entities = spawnable(EntityDeclarationCoverage::new(1_000), Vec::new());
    assert!(entities.await.unwrap().unwrap().is_none());
}
