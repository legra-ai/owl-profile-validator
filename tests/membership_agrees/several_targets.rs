//! One scan over a set of targets answers each target exactly as a scan
//! for that target alone: the same verdict, the same report and the same
//! violations.

use std::convert::Infallible;

use futures_util::stream;
use owl_profile_validator::{
    CheckBudget, CheckKind, MembershipScan, Profile, SinkFlow, Site, Target, TargetSet, Verdict,
    Verdicts, Violation, ViolationSink,
};

use crate::{
    by_hand::BUDGET,
    common::closure::{Item, Recorded},
    fixtures::{self, Case},
};

/// Keeps the check, the site and the targets of every violation.
#[derive(Debug, Default)]
struct RecordedTargets {
    seen: Vec<(CheckKind, Site, TargetSet)>,
}

impl RecordedTargets {
    /// The violations that count against `target`, in order.
    fn against(&self, target: Target) -> Vec<(CheckKind, Site)> {
        self.seen
            .iter()
            .filter(|(_, _, targets)| targets.contains(target))
            .map(|(check, site, _)| (*check, *site))
            .collect()
    }
}

impl ViolationSink<u32> for RecordedTargets {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_, u32>) -> Result<SinkFlow, Self::Error> {
        self.seen
            .push((violation.check(), violation.site, violation.targets));
        Ok(SinkFlow::Continue)
    }
}

fn source(items: Vec<Item>) -> impl futures_util::Stream<Item = Result<Item, Infallible>> + Send {
    stream::iter(items.into_iter().map(Ok::<_, Infallible>))
}

async fn alone(target: Target, case: &Case) -> (Verdict, Recorded) {
    let mut sink = Recorded::default();
    let verdict = MembershipScan::new(target, CheckBudget::new(BUDGET))
        .scan(source(case.items()), &mut sink)
        .await
        .unwrap();
    (verdict, sink)
}

async fn together(targets: TargetSet, case: &Case) -> (Verdicts, RecordedTargets) {
    let mut sink = RecordedTargets::default();
    let verdicts = MembershipScan::new(targets, CheckBudget::new(BUDGET))
        .scan(source(case.items()), &mut sink)
        .await
        .unwrap();
    (verdicts, sink)
}

fn selections() -> Vec<TargetSet> {
    let el = Target::Profile(Profile::El);
    let mut selections = vec![
        TargetSet::ALL,
        TargetSet::PROFILES,
        Target::OwlDl | fixtures::RL,
        el | Target::Profile(Profile::Ql),
    ];
    selections.extend(Target::ALL.map(TargetSet::only));
    selections
}

#[tokio::test]
async fn one_scan_over_several_targets_equals_one_scan_per_target() {
    for case in fixtures::all() {
        let label = case.label;
        for targets in selections() {
            let (verdicts, sink) = together(targets, &case).await;
            assert_eq!(verdicts.targets(), targets, "{label}");
            assert_eq!(verdicts.iter().count(), targets.len(), "{label}");
            for target in Target::ALL {
                let Some(verdict) = verdicts.verdict(target) else {
                    assert!(!targets.contains(target), "{label}, {targets}: {target}");
                    continue;
                };
                let (expected, expected_sink) = alone(target, &case).await;
                // The whole report: every check's outcome and count.
                assert_eq!(verdict, &expected, "{label}, {targets}: {target}");
                assert_eq!(
                    sink.against(target),
                    expected_sink.seen,
                    "{label}, {targets}: {target}"
                );
                assert_eq!(
                    verdicts.is_member(target),
                    case.members.contains(&target),
                    "{label}, {targets}: {target}"
                );
            }
            let members: Vec<Target> = verdicts.members().collect();
            let expected: Vec<Target> = targets
                .iter()
                .filter(|target| case.members.contains(target))
                .collect();
            assert_eq!(members, expected, "{label}, {targets}");
        }
    }
}

#[tokio::test]
async fn a_shared_check_reports_once_and_names_every_target() {
    // The cyclic anonymous individuals break an OWL 2 DL restriction, which
    // every target includes: one violation, counted against all four.
    let [_, _, cyclic, _] = fixtures::several_documents();
    let (verdicts, sink) = together(TargetSet::ALL, &cyclic).await;
    let graph: Vec<_> = sink
        .seen
        .iter()
        .filter(|(check, _, _)| *check == CheckKind::AnonymousIndividualGraph)
        .collect();
    let [(_, _, targets)] = graph[..] else {
        panic!("one report for the shared check: {graph:?}");
    };
    assert_eq!(*targets, TargetSet::ALL);
    assert_eq!(verdicts.members().count(), 0);
}

#[tokio::test]
async fn a_profile_rule_names_its_profile_alone() {
    let case = fixtures::profile_grammar_violations();
    let (_, sink) = together(TargetSet::ALL, &case).await;
    assert!(!sink.seen.is_empty());
    for (check, site, targets) in &sink.seen {
        assert_eq!(targets.len(), 1, "{check:?} at {site}: {targets}");
        assert!(!targets.contains(Target::OwlDl), "{check:?} at {site}");
    }
}
