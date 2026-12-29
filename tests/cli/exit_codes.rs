//! The exit codes are a contract: CI jobs branch on them.

use crate::support::{PLAIN, Workspace};

const FUNCTIONAL: &str = "Prefix(:=<http://example.org/f#>)
Ontology(<http://example.org/f> Declaration(ObjectProperty(:p)) FunctionalObjectProperty(:p))";

#[tokio::test]
async fn a_named_target_is_a_requirement() {
    let place = Workspace::new();
    place.write("f.ofn", FUNCTIONAL).await;
    // In OWL 2 DL and RL, not in EL and QL.
    assert_eq!(place.run(&["f.ofn"]).await.code, Some(0));
    assert_eq!(place.run(&["f.ofn", "-t", "rl"]).await.code, Some(0));
    assert_eq!(place.run(&["f.ofn", "-t", "el"]).await.code, Some(1));
    let both = place.run(&["f.ofn", "-t", "rl", "-t", "el"]).await;
    assert_eq!(both.code, Some(1));
    assert!(both.stdout.contains("The ontology does not fit OWL 2 EL."));
}

#[tokio::test]
async fn a_wrong_command_line_is_2() {
    let place = Workspace::new();
    for arguments in [
        &[][..],
        &["o.ofn", "--target", "full"],
        &["o.ofn", "--memory", "lots"],
        &["o.ofn", "--no-such-option"],
    ] {
        let run = place.run(arguments).await;
        assert_eq!(run.code, Some(2), "{arguments:?}");
        assert!(run.stdout.is_empty() && !run.stderr.is_empty());
    }
    let help = place.run(&["--help"]).await;
    assert_eq!(help.code, Some(0));
    assert!(help.stdout.contains("Exit codes: 0 fits"));
    let version = place.run(&["--version"]).await;
    assert_eq!(
        version.stdout.trim(),
        concat!("owl-profile-validator ", env!("CARGO_PKG_VERSION"))
    );
}

#[tokio::test]
async fn an_input_that_does_not_parse_is_3() {
    let place = Workspace::new();
    place
        .write("broken.ttl", "@prefix : <http://example.org/> .\n:a :b")
        .await
        .write("headless.ttl", "<http://e.org/a> a <http://e.org/B> .")
        .await
        .write("catalog.xml", "<?xml version=\"1.0\"?><catalog/>")
        .await
        .write("rule.n3", "{ ?x a <u:A> } => { ?x a <u:B> } .")
        .await
        .write("prose.html", "<!DOCTYPE html><p>No ontology here.</p>")
        .await
        .write(
            "typo.omn",
            "Ontology: <http://example.org/o> Clas: <http://example.org/o#C>",
        )
        .await
        .write(
            "typo.owj",
            "{\"owlJson\": \"1\", \"axioms\": [{\"Clas\": \"<u:C>\"}]}",
        )
        .await
        .write("empty/readme.txt", "nothing here")
        .await;
    for (input, words) in [
        ("broken.ttl", "cannot be read"),
        ("headless.ttl", "not one ontology"),
        ("catalog.xml", "not a recognised ontology file"),
        (
            "rule.n3",
            "a formula or rule of Notation3 has no meaning in OWL 2",
        ),
        ("prose.html", "not one ontology"),
        ("typo.omn", "cannot be read"),
        ("typo.owj", "cannot be read"),
        ("empty", "no ontology files here"),
    ] {
        let run = place.run(&[input]).await;
        assert_eq!(run.code, Some(3), "{input}: {}", run.stderr);
        assert!(run.stderr.contains(words), "{input}: {}", run.stderr);
        assert!(run.stdout.is_empty());
    }
}

#[tokio::test]
async fn statements_that_are_not_owl_are_3_unless_a_violation_settles_it() {
    let place = Workspace::new();
    let turtle = "@prefix : <http://example.org/o#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
<http://example.org/o> a owl:Ontology .
:rex a owl:NamedIndividual ; :undeclared \"text\" .
:p a owl:ObjectProperty, owl:FunctionalProperty .
";
    place.write("o.ttl", turtle).await;
    let run = place.run(&["o.ttl", "--format", "json"]).await;
    assert_eq!(run.code, Some(3));
    assert_eq!(run.outcome("dl"), "undecided");
    assert_eq!(run.outcome("el"), "does-not-fit");
    let unreadable = &run.of_type("unreadable")[0];
    assert_eq!(unreadable["kind"], "property-declaration");
    assert_eq!(unreadable["count"], 1);
    assert_eq!(
        unreadable["examples"][0]["term"],
        "http://example.org/o#undeclared"
    );
    assert_eq!(place.run(&["o.ttl", "-t", "el"]).await.code, Some(1));
}

#[tokio::test]
async fn an_exhausted_work_limit_is_4() {
    let place = Workspace::new();
    place.write("o.ofn", PLAIN).await;
    let run = place.run(&["o.ofn", "--work-limit", "1"]).await;
    assert_eq!(run.code, Some(4), "{}", run.stdout);
    assert!(run.stdout.contains("some rules not fully checked"));
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_5() {
    let place = Workspace::new();
    place.write("o.ofn", PLAIN).await;
    for arguments in [
        &["absent.ttl"][..],
        &["o.ofn", "--catalog", "absent.xml"],
        &["o.ofn", "--search", "absent"],
        &["o.ofn", "--search", "o.ofn"],
    ] {
        let run = place.run(arguments).await;
        assert_eq!(run.code, Some(5), "{arguments:?}: {}", run.stderr);
        assert!(run.stderr.contains(arguments.last().unwrap()));
    }
}
