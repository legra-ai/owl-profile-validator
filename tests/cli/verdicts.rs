//! Each profile is told apart from the others.

use crate::support::{PLAIN, Workspace};

/// An ontology with `axioms` about classes `A` and `B`, object property `p`
/// and data property `d`.
fn ontology(axioms: &str) -> String {
    format!(
        "Prefix(:=<http://example.org/o#>)
Ontology(<http://example.org/o>
Declaration(Class(:A)) Declaration(Class(:B))
Declaration(ObjectProperty(:p)) Declaration(ObjectProperty(:q)) Declaration(DataProperty(:d))
{axioms})"
    )
}

#[tokio::test]
async fn every_combination_of_profiles_is_recognised() {
    const FITS: &str = "fits";
    const NOT: &str = "does-not-fit";
    for (axioms, dl, el, ql, rl) in [
        ("SubClassOf(:A :B)", FITS, FITS, FITS, FITS),
        ("TransitiveObjectProperty(:p)", FITS, FITS, NOT, FITS),
        ("InverseObjectProperties(:p :q)", FITS, NOT, FITS, FITS),
        ("ReflexiveObjectProperty(:p)", FITS, FITS, FITS, NOT),
        ("SubClassOf(:A ObjectUnionOf(:A :B))", FITS, NOT, NOT, NOT),
        // Transitive and functional at once is outside OWL 2 DL, so it is
        // outside every profile.
        (
            "TransitiveObjectProperty(:p) FunctionalObjectProperty(:p)",
            NOT,
            NOT,
            NOT,
            NOT,
        ),
    ] {
        let place = Workspace::new();
        place.write("o.ofn", &ontology(axioms)).await;
        let run = place.run(&["o.ofn", "--format", "json"]).await;
        for (target, outcome) in [("dl", dl), ("el", el), ("ql", ql), ("rl", rl)] {
            assert_eq!(run.outcome(target), outcome, "{axioms}: {target}");
        }
        assert_eq!(run.code, Some(i32::from(dl == NOT)), "{axioms}");
    }
}

#[tokio::test]
async fn only_the_targets_asked_for_are_reported() {
    let place = Workspace::new();
    place.write("o.ofn", PLAIN).await;
    let run = place
        .run(&["o.ofn", "-t", "el", "-t", "rl", "--format=json"])
        .await;
    let targets: Vec<_> = run
        .of_type("verdict")
        .iter()
        .map(|verdict| verdict["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(targets, ["el", "rl"]);
    assert_eq!(run.code, Some(0));
}
