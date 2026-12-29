//! `--memory` is a limit: a run that goes above it says so.

use std::fmt::Write as _;

use crate::support::Workspace;

/// An ontology of `count` classes.
fn classes(count: usize) -> String {
    let mut text = String::from("Ontology(<http://example.org/many>\n");
    for number in 0..count {
        writeln!(
            text,
            "Declaration(Class(<http://example.org/many#C{number}>))"
        )
        .unwrap();
    }
    text.push(')');
    text
}

#[tokio::test]
async fn names_above_the_limit_are_told_and_change_no_answer() {
    const NOTE: &str = "The names that these ontologies declare took";
    let place = Workspace::new();
    place.write("many.ofn", &classes(4_000)).await;

    let small = place.run(&["many.ofn", "--memory", "128K"]).await;
    assert_eq!(small.code, Some(0), "{}", small.stderr);
    assert!(
        small.stdout.contains(&format!("Note: {NOTE}")),
        "{}",
        small.stdout
    );
    assert!(
        small.stdout.contains("Use --memory 1M or more."),
        "{}",
        small.stdout
    );

    let json = place
        .run(&["many.ofn", "--memory", "128K", "--format", "json"])
        .await;
    assert_eq!(json.code, Some(0));
    assert_eq!(json.stdout.matches(NOTE).count(), 1, "{}", json.stdout);

    // What the note asks for is enough.
    let enough = place.run(&["many.ofn", "--memory", "1M"]).await;
    assert_eq!(enough.code, Some(0));
    assert!(!enough.stdout.contains(NOTE), "{}", enough.stdout);
}
