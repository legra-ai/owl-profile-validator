//! A scan over a set of targets: how the sink stops single targets or the
//! whole scan, and what a stopped or exhausted check means per target.

mod common;

use std::{
    convert::Infallible,
    sync::atomic::{AtomicUsize, Ordering},
};

use common::closure::{
    Ax, Item, class, closure, declare_class, declare_object_property, header, property,
};
use futures_util::stream::{self, StreamExt};
use owl_profile_validator::{
    CheckBudget, CheckKind, CheckOutcome, ClosureItem, DiscardViolations, DocumentId,
    MembershipScan, Profile, SinkFlow, StopAtFirstViolation, Target, TargetSet, UndecidedReason,
    Verdict, Verdicts, Violation, ViolationSink,
};
use owl_structural_model::Axiom;

const EL: Target = Target::Profile(Profile::El);
const QL: Target = Target::Profile(Profile::Ql);
const RL: Target = Target::Profile(Profile::Rl);

fn taxonomy() -> Vec<Ax> {
    vec![
        declare_class("urn:A"),
        declare_class("urn:B"),
        declare_object_property("urn:p"),
        Axiom::sub_class_of(class("urn:A"), class("urn:B")),
    ]
}

/// The taxonomy, then `extra`, then two more axioms of the taxonomy.
fn around(extra: Ax) -> Vec<Item> {
    let mut axioms = taxonomy();
    axioms.push(extra);
    axioms.push(Axiom::sub_class_of(class("urn:B"), class("urn:A")));
    axioms.push(Axiom::sub_class_of(class("urn:A"), class("urn:A")));
    closure(&[&axioms])
}

/// Outside EL only.
fn symmetric() -> Ax {
    Axiom::symmetric_object_property(property("urn:p"))
}

/// Outside OWL 2 DL, and so outside every target: `urn:C` is not declared.
fn undeclared() -> Ax {
    Axiom::sub_class_of(class("urn:A"), class("urn:C"))
}

/// Answers every violation with the flow `decide` picks and keeps the
/// targets each violation named.
struct Deciding<F> {
    decide: F,
    named: Vec<(CheckKind, TargetSet)>,
}

impl<F: FnMut(&Violation<'_, u32>) -> SinkFlow + Send> ViolationSink<u32> for Deciding<F> {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_, u32>) -> Result<SinkFlow, Self::Error> {
        self.named.push((violation.check(), violation.targets));
        Ok((self.decide)(&violation))
    }
}

async fn scan_all<F>(items: Vec<Item>, decide: F) -> (Verdicts, Vec<(CheckKind, TargetSet)>)
where
    F: FnMut(&Violation<'_, u32>) -> SinkFlow + Send,
{
    let mut sink = Deciding {
        decide,
        named: Vec::new(),
    };
    let source = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
        .scan(source, &mut sink)
        .await
        .unwrap();
    (verdicts, sink.named)
}

fn stopped(verdict: &Verdict) -> bool {
    verdict
        .report()
        .undecided()
        .any(|(_, reason)| reason == UndecidedReason::Stopped)
}

#[test]
fn a_target_set_holds_each_target_once_and_is_never_empty() {
    assert_eq!(TargetSet::from_targets([]), None);
    let twice = TargetSet::from_targets([EL, Target::OwlDl, EL]).unwrap();
    assert_eq!(twice, Target::OwlDl | EL);
    assert_eq!(twice.len(), 2);
    assert_eq!(twice.iter().collect::<Vec<_>>(), [Target::OwlDl, EL]);
    assert_eq!(twice.to_string(), "OWL 2 DL, OWL 2 EL");
    assert_eq!(TargetSet::from_targets(Target::ALL), Some(TargetSet::ALL));
    assert_eq!(TargetSet::PROFILES | Target::OwlDl, TargetSet::ALL);
    assert_eq!(
        TargetSet::ALL.without(TargetSet::PROFILES),
        Some(Target::OwlDl.into())
    );
    assert_eq!(twice.without(TargetSet::ALL), None);
    assert_eq!(twice.intersection(TargetSet::PROFILES), Some(EL.into()));
    assert_eq!(TargetSet::only(QL).intersection(RL.into()), None);
}

#[tokio::test]
async fn all_four_targets_are_answered_from_one_pass() {
    let pulled = AtomicUsize::new(0);
    let items = around(symmetric());
    let count = items.len();
    let source = stream::iter(items).map(|item| {
        pulled.fetch_add(1, Ordering::Relaxed);
        Ok::<_, Infallible>(item)
    });
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
        .scan(source, &mut DiscardViolations)
        .await
        .unwrap();
    assert_eq!(
        pulled.load(Ordering::Relaxed),
        count,
        "each item pulled once"
    );
    assert_eq!(
        verdicts.members().collect::<Vec<_>>(),
        [Target::OwlDl, QL, RL]
    );
    assert!(matches!(verdicts.verdict(EL), Some(Verdict::NonMember(_))));
    assert_eq!((verdicts.documents(), verdicts.axioms()), (1, 7));
    for verdict in &verdicts {
        assert_eq!(verdict.report().axioms(), 7, "{}", verdict.target());
    }
}

#[tokio::test]
async fn a_single_target_is_the_one_element_set() {
    for target in Target::ALL {
        let source = || stream::iter(around(symmetric()).into_iter().map(Ok::<_, Infallible>));
        let alone = MembershipScan::new(target, CheckBudget::UNLIMITED)
            .scan(source(), &mut DiscardViolations)
            .await
            .unwrap();
        let set = MembershipScan::new(TargetSet::only(target), CheckBudget::UNLIMITED)
            .scan(source(), &mut DiscardViolations)
            .await
            .unwrap();
        assert_eq!(set.iter().collect::<Vec<_>>(), [&alone]);
    }
}

#[tokio::test]
async fn stopping_one_target_lets_the_others_finish() {
    // The sink stops EL at EL's violation. The other targets see the whole
    // closure and are members.
    let (verdicts, named) = scan_all(around(symmetric()), |violation| {
        SinkFlow::StopFor(violation.targets)
    })
    .await;
    assert_eq!(named, [(CheckKind::AxiomForm, TargetSet::only(EL))]);
    let Some(Verdict::NonMember(report)) = verdicts.verdict(EL) else {
        panic!("{verdicts:?}");
    };
    // What EL had not finished is reported as stopped, never as passed.
    assert_eq!(
        report.outcome(CheckKind::EntityDeclarationCoverage),
        CheckOutcome::Undecided(UndecidedReason::Stopped)
    );
    assert_eq!(
        report.outcome(CheckKind::ElClassExpressions),
        CheckOutcome::Undecided(UndecidedReason::Stopped)
    );
    for target in [Target::OwlDl, QL, RL] {
        let verdict = verdicts.verdict(target).unwrap();
        assert!(verdict.is_member(), "{target}: {verdict:?}");
        assert_eq!(verdict.report().axioms(), 7);
    }
}

#[tokio::test]
async fn stopping_the_scan_leaves_the_other_targets_undecided() {
    // `SinkFlow::Stop` at EL's violation cuts every target short: the
    // others have no violation, but they did not see the whole closure.
    let (verdicts, _) = scan_all(around(symmetric()), |_| SinkFlow::Stop).await;
    assert!(matches!(verdicts.verdict(EL), Some(Verdict::NonMember(_))));
    for target in [Target::OwlDl, QL, RL] {
        let verdict = verdicts.verdict(target).unwrap();
        assert!(
            matches!(verdict, Verdict::Undecided(_)),
            "{target}: {verdict:?}"
        );
        assert!(stopped(verdict), "{target}");
    }
    assert_eq!(verdicts.members().count(), 0);
}

#[tokio::test]
async fn a_target_stopped_without_a_violation_is_undecided() {
    // The sink gives up on RL when EL is violated.
    let (verdicts, _) = scan_all(around(symmetric()), |_| SinkFlow::StopFor(RL.into())).await;
    let rl = verdicts.verdict(RL).unwrap();
    assert!(matches!(rl, Verdict::Undecided(_)), "{rl:?}");
    assert!(stopped(rl));
    assert!(matches!(verdicts.verdict(EL), Some(Verdict::NonMember(_))));
    assert_eq!(verdicts.members().collect::<Vec<_>>(), [Target::OwlDl, QL]);
}

#[tokio::test]
async fn an_owl_dl_violation_names_only_the_targets_still_scanned() {
    let mut axioms = taxonomy();
    axioms.extend([symmetric(), undeclared()]);
    let (verdicts, named) = scan_all(closure(&[&axioms]), |violation| {
        SinkFlow::StopFor(violation.targets)
    })
    .await;
    let rest = TargetSet::ALL.without(EL.into()).unwrap();
    assert_eq!(
        named,
        [
            (CheckKind::AxiomForm, TargetSet::only(EL)),
            (CheckKind::EntityDeclarationCoverage, rest),
        ]
    );
    for verdict in &verdicts {
        assert!(matches!(verdict, Verdict::NonMember(_)), "{verdict:?}");
    }
    // EL was stopped before the declaration check ended, so its report does
    // not count that violation.
    let el = verdicts.verdict(EL).unwrap().report();
    assert_eq!(
        el.violated().map(|(check, _)| check).collect::<Vec<_>>(),
        [CheckKind::AxiomForm]
    );
}

#[tokio::test]
async fn the_first_violation_per_target_ends_the_scan_once_all_are_settled() {
    // An OWL 2 DL violation that is known at once (a reserved ontology IRI)
    // settles all four targets; nothing more is pulled.
    let reserved = owl_structural_model::OntologyId::named(common::closure::iri(
        "http://www.w3.org/2002/07/owl#Thing",
    ));
    let pulled = AtomicUsize::new(0);
    let items = std::iter::once(ClosureItem::ontology(DocumentId::new(0), reserved)).chain(
        std::iter::repeat(symmetric()).map(|axiom| ClosureItem::axiom(DocumentId::new(0), axiom)),
    );
    let source = stream::iter(items).map(|item: Item| {
        assert!(
            pulled.fetch_add(1, Ordering::Relaxed) < 1,
            "pulled past the stop"
        );
        Ok::<_, Infallible>(item)
    });
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
        .scan(source, &mut StopAtFirstViolation)
        .await
        .unwrap();
    for verdict in &verdicts {
        assert!(matches!(verdict, Verdict::NonMember(_)), "{verdict:?}");
    }
}

#[tokio::test]
async fn the_first_violation_of_one_target_does_not_end_the_others() {
    let source = stream::iter(around(symmetric()).into_iter().map(Ok::<_, Infallible>));
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
        .scan(source, &mut StopAtFirstViolation)
        .await
        .unwrap();
    assert_eq!(
        verdicts.members().collect::<Vec<_>>(),
        [Target::OwlDl, QL, RL]
    );
    assert!(matches!(verdicts.verdict(EL), Some(Verdict::NonMember(_))));
}

#[tokio::test]
async fn an_exhausted_budget_is_undecided_for_every_target() {
    let source = stream::iter(closure(&[&taxonomy()]).into_iter().map(Ok::<_, Infallible>));
    let budget = CheckBudget::new(2);
    let verdicts = MembershipScan::new(TargetSet::ALL, budget)
        .scan(source, &mut DiscardViolations)
        .await
        .unwrap();
    assert_eq!(verdicts.iter().count(), 4);
    for verdict in &verdicts {
        let Verdict::Undecided(report) = verdict else {
            panic!("{verdict:?}");
        };
        assert_eq!(
            report.outcome(CheckKind::ReservedDeclarations),
            CheckOutcome::Undecided(UndecidedReason::WorkLimit { budget })
        );
    }
    assert_eq!(verdicts.members().count(), 0);
}

#[tokio::test]
async fn observing_reports_stop_only_when_every_target_is_stopped() {
    let mut scan = MembershipScan::new(Target::OwlDl | EL, CheckBudget::UNLIMITED);
    let mut sink = StopAtFirstViolation;
    let document = DocumentId::new(0);
    let mut flows = Vec::new();
    for item in [
        header(0),
        ClosureItem::axiom(document, declare_object_property("urn:p")),
        ClosureItem::axiom(document, symmetric()),
        ClosureItem::axiom(document, declare_class("urn:A")),
    ] {
        flows.push(scan.observe(&item, &mut sink).await.unwrap());
    }
    // EL stopped at the third item; OWL 2 DL goes on.
    assert_eq!(flows, [SinkFlow::Continue; 4]);
    assert_eq!(scan.targets(), Target::OwlDl | EL);
    let verdicts = scan.finish(&mut sink).await.unwrap();
    assert!(verdicts.is_member(Target::OwlDl));
    assert!(!verdicts.is_member(EL));
    assert!(!verdicts.is_member(RL), "RL was not asked");
    assert_eq!(verdicts.verdict(RL), None);
}
