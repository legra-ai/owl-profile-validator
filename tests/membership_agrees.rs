//! The entry point reaches the verdict a caller would assemble by hand from
//! the individual checks, on a few representative closures, whether it is
//! asked about one target or about several at once.

mod common;

#[path = "membership_agrees/by_hand.rs"]
mod by_hand;
#[path = "membership_agrees/fixtures.rs"]
mod fixtures;
#[path = "membership_agrees/several_targets.rs"]
mod several_targets;

use by_hand::{BUDGET, ByHand, reported};
use fixtures::Case;
use owl_profile_validator::{CheckBudget, DiscardViolations, MembershipScan, Target, Verdict};

async fn assert_agreement(case: &Case) {
    let label = case.label;
    for target in Target::ALL {
        let by_hand = ByHand::assemble(target, &case.documents).await;
        let source = futures_util::stream::iter(
            case.items()
                .into_iter()
                .map(Ok::<_, std::convert::Infallible>),
        );
        let verdict = MembershipScan::new(target, CheckBudget::new(BUDGET))
            .scan(source, &mut DiscardViolations)
            .await
            .unwrap();
        assert!(
            !matches!(verdict, Verdict::Undecided(_)),
            "{label}, {target}: {verdict:?}"
        );
        assert_eq!(
            verdict.is_member(),
            by_hand.violated.is_empty(),
            "{label}, {target}: by hand {:?}",
            by_hand.violated
        );
        assert_eq!(
            reported(&verdict),
            by_hand.folded(target),
            "{label}, {target}"
        );
        assert_eq!(
            verdict.is_member(),
            case.members.contains(&target),
            "{label}, {target}"
        );
    }
}

#[tokio::test]
async fn a_clean_taxonomy() {
    assert_agreement(&fixtures::clean_taxonomy()).await;
}

#[tokio::test]
async fn profile_grammar_violations() {
    assert_agreement(&fixtures::profile_grammar_violations()).await;
}

#[tokio::test]
async fn datatypes_and_literals() {
    for case in fixtures::datatypes_and_literals() {
        assert_agreement(&case).await;
    }
}

#[tokio::test]
async fn property_hierarchy_and_chains() {
    assert_agreement(&fixtures::property_hierarchy_and_chains()).await;
}

#[tokio::test]
async fn several_documents_with_anonymous_individuals_and_ontology_annotations() {
    for case in fixtures::several_documents() {
        assert_agreement(&case).await;
    }
}
