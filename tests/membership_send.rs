//! A membership scan is a `Send + 'static` future that yields to the
//! executor, so it can be spawned next to the work that loads the closure.

mod common;

use std::{
    convert::Infallible,
    pin::pin,
    task::{Context, Poll, Waker},
};

use common::closure::{Item, Recorded, class, closure, declare_class, header};
use futures_util::stream;
use owl_profile_validator::{
    CheckBudget, ClosureItem, DiscardViolations, DocumentId, MembershipScan, Profile, SinkFlow,
    Target, TargetSet, Verdict,
};
use owl_structural_model::Axiom;

fn subclasses(count: usize) -> Vec<Item> {
    let axiom = Axiom::sub_class_of(class("urn:A"), class("urn:A"));
    let mut items = closure(&[&[declare_class("urn:A")]]);
    items.extend(
        std::iter::repeat_n(axiom, count)
            .map(|axiom| ClosureItem::axiom(DocumentId::new(0), axiom)),
    );
    items
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_runs_on_a_multi_threaded_executor() {
    for target in Target::ALL {
        // `tokio::spawn` only compiles while the scan future is `Send`.
        let scan = tokio::spawn(async move {
            let source = stream::iter(subclasses(64).into_iter().map(Ok::<_, Infallible>));
            let mut sink = Recorded::default();
            let verdict = MembershipScan::new(target, CheckBudget::UNLIMITED)
                .scan(source, &mut sink)
                .await;
            (verdict, sink.seen.len())
        });
        let (verdict, violations) = scan.await.unwrap();
        assert!(verdict.unwrap().is_member(), "{target}");
        assert_eq!(violations, 0);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_over_several_targets_runs_on_a_multi_threaded_executor() {
    // `tokio::spawn` only compiles while the scan future is `Send`.
    let scan = tokio::spawn(async move {
        let source = stream::iter(subclasses(64).into_iter().map(Ok::<_, Infallible>));
        let mut sink = Recorded::default();
        let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
            .scan(source, &mut sink)
            .await;
        (verdicts, sink.seen.len())
    });
    let (verdicts, violations) = scan.await.unwrap();
    let members: Vec<Target> = verdicts.unwrap().members().collect();
    assert_eq!(members, Target::ALL);
    assert_eq!(violations, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn observing_item_by_item_for_several_targets_runs_on_a_multi_threaded_executor() {
    let scan = tokio::spawn(async move {
        let mut scan = MembershipScan::new(TargetSet::PROFILES, CheckBudget::UNLIMITED);
        let mut sink = DiscardViolations;
        for item in subclasses(8) {
            let flow = scan.observe(&item, &mut sink).await.unwrap();
            assert_eq!(flow, SinkFlow::Continue);
        }
        scan.finish(&mut sink).await
    });
    assert_eq!(scan.await.unwrap().unwrap().members().count(), 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn observing_item_by_item_runs_on_a_multi_threaded_executor() {
    let scan = tokio::spawn(async move {
        let mut scan = MembershipScan::new(Target::OwlDl, CheckBudget::UNLIMITED);
        let mut sink = DiscardViolations;
        for item in subclasses(8) {
            let flow = scan.observe(&item, &mut sink).await.unwrap();
            assert_eq!(flow, SinkFlow::Continue);
        }
        scan.finish(&mut sink).await
    });
    assert!(scan.await.unwrap().unwrap().is_member());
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

#[test]
fn a_scan_yields_even_when_the_stream_and_the_sink_are_always_ready() {
    const AXIOMS: usize = 2_000;
    let source = stream::iter(subclasses(AXIOMS).into_iter().map(Ok::<_, Infallible>));
    let mut sink = DiscardViolations;
    let scan = MembershipScan::new(Target::Profile(Profile::El), CheckBudget::UNLIMITED)
        .scan(source, &mut sink);
    let (verdict, yields) = drive(scan);
    assert!(matches!(verdict, Ok(Verdict::Member(_))));
    // One yield per 256 items at least.
    assert!(yields >= AXIOMS / 256, "{yields} yields");
}

#[test]
fn a_scan_over_several_targets_yields_like_a_scan_for_one() {
    const AXIOMS: usize = 2_000;
    let source = stream::iter(subclasses(AXIOMS).into_iter().map(Ok::<_, Infallible>));
    let mut sink = DiscardViolations;
    let scan = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED).scan(source, &mut sink);
    let (verdicts, yields) = drive(scan);
    assert_eq!(verdicts.unwrap().members().count(), 4);
    // One yield per 256 items at least.
    assert!(yields >= AXIOMS / 256, "{yields} yields");
}

#[test]
fn a_wide_axiom_yields_inside_the_scan() {
    let operands = (0..2_000)
        .map(|index| class(&format!("urn:C{index}")))
        .collect();
    let wide = Axiom::equivalent_classes(operands).unwrap();
    let items = vec![header(0), ClosureItem::axiom(DocumentId::new(0), wide)];
    let source = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    let mut sink = DiscardViolations;
    let scan = MembershipScan::new(Target::Profile(Profile::El), CheckBudget::UNLIMITED)
        .scan(source, &mut sink);
    let (verdict, yields) = drive(scan);
    // The classes are undeclared, so the closure is not a member; the point
    // is that two items alone already made the scan yield.
    assert!(matches!(verdict, Ok(Verdict::NonMember(_))));
    assert!(yields > 0);
}
