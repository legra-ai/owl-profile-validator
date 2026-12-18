//! Profile-check time and peak heap of owl-profile-validator against
//! horned-profile 7.1, the only other Rust OWL 2 EL/QL/RL/DL checker.
//!
//! Both sides check the same generated OWL 2 Functional-Style ontology,
//! parsed outside the measurement (owl-functional-codec for us, horned-owl's
//! `io::ofn` for horned-profile). Ours runs every closure check of OWL 2 DL
//! and every per-axiom rule of EL, QL and RL over the axioms in one pass;
//! horned-profile runs `check` for `OWL2DL`, `EL`, `QL` and `RL`.
//!
//! Not compared: ontologos-profile reports one coarse profile per ontology
//! and ontomark-reason checks EL only, so neither answers the same question.
//!
//! Run with `cargo bench --bench comparison` from this directory.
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
    for subject in Subject::ALL {
        let measurement = Measurement::take(&ALLOCATOR, subject, &corpus);
        println!("{measurement}");
        results.record(&measurement);
    }
    results.finish();
}
