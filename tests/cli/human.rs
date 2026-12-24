//! The text output, for ontology authors.

use crate::support::Workspace;

fn many_functional_properties(count: usize) -> String {
    let mut text =
        "Prefix(:=<http://example.org/m#>)\nOntology(<http://example.org/m>\n".to_owned();
    for number in 0..count {
        text.push_str(&format!(
            "Declaration(ObjectProperty(:p{number})) FunctionalObjectProperty(:p{number})\n"
        ));
    }
    text.push(')');
    text
}

#[tokio::test]
async fn a_long_list_is_cut_short_and_all_shows_it() {
    let place = Workspace::new();
    place
        .write("m.ofn", &many_functional_properties(1200))
        .await;
    let short = place.run(&["m.ofn", "-t", "el"]).await;
    assert_eq!(
        short.stdout.matches("FunctionalObjectProperty(p").count(),
        3
    );
    assert!(
        short.stdout.contains("... and 1,197 more"),
        "{}",
        short.stdout
    );
    let all = place.run(&["m.ofn", "-t", "el", "--all"]).await;
    assert_eq!(
        all.stdout.matches("FunctionalObjectProperty(p").count(),
        1200
    );
}

#[tokio::test]
async fn each_violation_has_its_statement_file_reason_and_rule() {
    let place = Workspace::new();
    place.write("m.ofn", &many_functional_properties(1)).await;
    let run = place.run(&["m.ofn"]).await;
    for words in [
        "Checked m.ofn: 2 statements.",
        "OWL 2 DL  fits",
        "OWL 2 EL  does not fit  1",
        "OWL 2 EL has no FunctionalObjectProperty statements.",
        "FunctionalObjectProperty(p0)",
        "in m.ofn",
        "https://www.w3.org/TR/owl2-profiles/#Axioms",
    ] {
        assert!(run.stdout.contains(words), "{words}\n{}", run.stdout);
    }
    // Standard output is a pipe here, not a terminal.
    assert!(!run.stdout.contains('\u{1b}'));
}
