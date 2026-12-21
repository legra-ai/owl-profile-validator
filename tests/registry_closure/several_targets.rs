//! One scan over a set of targets reads a resolved closure once: one pin
//! and at most one decode per document, whatever the number of targets.

use std::sync::Arc;

use owl_ontology_pool::{InProcessPool, MemoryBudget};
use owl_profile_validator::{
    CheckBudget, DiscardViolations, MembershipScan, Profile, Target, TargetSet,
};
use owl_structural_model::OntologyRegistry;

use crate::{Closure, RDFS, XSD, scan};

#[tokio::test]
async fn all_four_targets_read_an_evicting_closure_in_one_pass() {
    // The root's ontology annotation is outside EL and QL only.
    let closure = Closure::with_annotation_on_root(&format!(
        "Annotation(<{RDFS}comment> \"true\"^^<{XSD}boolean>)\n"
    ));
    let roomy = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = closure.registry(&roomy);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    // bounded: one verdict per target.
    let mut expected = Vec::new();
    for target in Target::ALL {
        let verdict = scan(target)
            .scan_resolution(&registry, &resolution, &mut DiscardViolations)
            .await
            .unwrap();
        expected.push(verdict);
    }
    let largest = roomy.contents().iter().map(|c| c.size().get()).max();
    // Room for one and a half documents: every document is evicted before
    // the scan comes back to it.
    let budget = MemoryBudget::bytes(largest.unwrap() * 3 / 2);

    let reads = |pool: &InProcessPool| {
        let stats = pool.stats();
        (stats.released_pins(), stats.loads() + stats.reloads())
    };
    let pool = InProcessPool::new(budget);
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    let (pins_before, decodes_before) = reads(&pool);
    let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
        .scan_resolution(&registry, &resolution, &mut DiscardViolations)
        .await
        .unwrap();
    let (pins_after, decodes_after) = reads(&pool);
    assert_eq!(verdicts.iter().cloned().collect::<Vec<_>>(), expected);
    assert_eq!(
        verdicts.members().collect::<Vec<_>>(),
        [Target::OwlDl, Target::Profile(Profile::Rl)]
    );
    let one_pass = (pins_after - pins_before, decodes_after - decodes_before);
    assert_eq!(one_pass.0, 3, "one pin per document for all four targets");
    assert!(
        one_pass.1 <= 3,
        "each document decoded at most once: {one_pass:?}"
    );
    assert!(pool.stats().peak() <= budget.limit(), "{}", pool.stats());
    assert_eq!(pool.stats().dropped_pins(), 0, "{}", pool.stats());

    // The same answers from one scan per target cost four passes.
    for (target, expected) in Target::ALL.into_iter().zip(&expected) {
        let verdict = scan(target)
            .scan_resolution(&registry, &resolution, &mut DiscardViolations)
            .await
            .unwrap();
        assert_eq!(&verdict, expected);
    }
    let (pins_end, decodes_end) = reads(&pool);
    let four_passes = (pins_end - pins_after, decodes_end - decodes_after);
    assert_eq!(
        four_passes.0,
        4 * one_pass.0,
        "one pin per document and scan"
    );
    assert!(
        four_passes.1 > 3 * one_pass.1.max(1),
        "four passes reload the evicted documents again and again: {four_passes:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_through_several_targets_of_a_registry_runs_on_a_multi_threaded_executor() {
    let closure = Closure::new();
    let pool = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = Arc::new(closure.registry(&pool));
    // `tokio::spawn` only compiles while the scan future is `Send`.
    let members = tokio::spawn({
        let registry = Arc::clone(&registry);
        async move {
            let resolution = registry.resolve(&Closure::root()).await.unwrap();
            let verdicts = MembershipScan::new(TargetSet::ALL, CheckBudget::UNLIMITED)
                .scan_resolution(&*registry, &resolution, &mut DiscardViolations)
                .await;
            verdicts.map(|verdicts| verdicts.members().count()).ok()
        }
    })
    .await
    .unwrap();
    assert_eq!(members, Some(4));
}
