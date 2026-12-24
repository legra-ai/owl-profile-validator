//! Profile-check time and peak heap of owl-profile-validator against
//! horned-profile, the only other Rust OWL 2 EL/QL/RL/DL checker.
//!
//! Both sides check the same generated OWL 2 Functional-Style ontology,
//! parsed outside the measurement (owl-functional-codec for us, horned-owl's
//! `io::ofn` for horned-profile). Each of OWL 2 DL, EL, QL and RL is measured
//! on its own, and then all four together: ours with one `MembershipScan`,
//! horned-profile with one `check` per profile. The two do not run the same
//! rules. In particular our EL, QL and RL answers include every OWL 2 DL
//! restriction.
//!
//! Not compared: ontologos-profile reports one coarse profile per ontology
//! and ontomark-reason checks EL only, so neither answers the same question.
//!
//! Run with `cargo bench --bench comparison` from this directory; run
//! `cargo update` first to measure the current releases.
//! `BENCH_CLASSES` sets the ontology size; without `--bench` a small corpus
//! runs as a smoke test. `BENCH_RESULTS=<path>` also writes the measurements
//! as TSV for `competitor_watch.py`.
//!
//! The file is not named `main.rs`, so the validator's own package does not
//! discover it as one of its benchmarks.

mod corpus;
mod horned;
mod measure;
mod ours;
mod subjects;

use measure::{Measurement, PeakAllocator, Results};
use subjects::Subject;

#[global_allocator]
static ALLOCATOR: PeakAllocator = PeakAllocator::new();

fn main() {
    let corpus = corpus::Corpus::from_env();
    println!(
        "corpus: {} classes, {} bytes",
        corpus.classes(),
        corpus.text().len()
    );
    let mut results = Results::from_env();
    println!("{}", Measurement::HEADER);
    for subject in Subject::all() {
        let measurement = Measurement::take(&ALLOCATOR, subject, &corpus);
        println!("{measurement}");
        results.record(&measurement);
    }
    results.finish();
}
