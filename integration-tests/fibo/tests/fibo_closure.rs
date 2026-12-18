//! Run the validator over the pinned FIBO imports closure, and over the
//! published Quickstart file that merges FIBO with its imports, and print the
//! measurements. Slow and networked; see README.md for the commands.

use std::path::Path;

use owl_profile_validator_fibo::{FiboRun, RunConfig};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads FIBO and runs for minutes; run explicitly"]
async fn fibo_closure_streams_through_every_check() {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let run = FiboRun::execute(RunConfig::from_env(cache))
        .await
        .unwrap_or_else(|error| panic!("FIBO run could not start: {error}"));
    println!("{run}");

    assert!(
        !run.closure.documents().is_empty(),
        "no documents discovered"
    );
    assert!(run.decode.axioms > 0, "no axioms decoded");
    let stuck: Vec<_> = run
        .without_verdict()
        .map(|(target, check)| format!("{target}: {}", check.name()))
        .collect();
    assert!(stuck.is_empty(), "checks without a verdict: {stuck:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads the FIBO Quickstart file and runs for minutes; run explicitly"]
async fn fibo_quickstart_streams_through_every_check() {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let run = FiboRun::execute(RunConfig::quickstart_from_env(cache))
        .await
        .unwrap_or_else(|error| panic!("FIBO Quickstart run could not start: {error}"));
    println!("{run}");

    assert!(
        run.closure.failures().is_empty(),
        "the Quickstart file did not parse completely"
    );
    assert!(run.decode.axioms > 0, "no axioms decoded");
    let stuck: Vec<_> = run
        .without_verdict()
        .map(|(target, check)| format!("{target}: {}", check.name()))
        .collect();
    assert!(stuck.is_empty(), "checks without a verdict: {stuck:?}");
}
