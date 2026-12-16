//! Run the validator over the pinned FIBO imports closure and print the
//! measurements. Slow and networked; see README.md for the command.

use std::path::Path;

use owl_profile_validator_fibo::{FiboRun, RunConfig};

#[tokio::test(flavor = "current_thread")]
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
    let stuck: Vec<_> = run.without_verdict().map(|probe| probe.name).collect();
    assert!(stuck.is_empty(), "checks without a verdict: {stuck:?}");
}
