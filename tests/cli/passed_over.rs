//! What a file has beside the ontology is not checked, and the tool says so.

use crate::support::Workspace;

/// An ontology in the default graph, and two statements in a named graph.
const BOTH: &str = r#"{
  "@context": {"owl": "http://www.w3.org/2002/07/owl#"},
  "@graph": [
    {"@id": "http://example.org/s", "@type": "owl:Ontology"},
    {"@id": "http://example.org/s#C", "@type": "owl:Class"},
    {"@id": "http://example.org/other", "@graph": [
      {"@id": "http://example.org/s#D", "@type": ["owl:Class", "owl:NamedIndividual"]}
    ]}
  ]
}
"#;
const NOTE: &str =
    "s.jsonld: 2 statements in named graphs were not read. An ontology is in the default graph.";

#[tokio::test]
async fn statements_in_named_graphs_give_a_note() {
    let place = Workspace::new();
    place.write("s.jsonld", BOTH).await;
    let run = place.run(&["s.jsonld"]).await;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(
        run.stdout.contains(&format!("Note: {NOTE}\n")),
        "{}",
        run.stdout
    );

    let run = place.run(&["s.jsonld", "--format", "json"]).await;
    let notes = run.of_type("note");
    assert_eq!(notes.len(), 1, "{}", run.stdout);
    assert_eq!(notes[0]["message"], NOTE);
}

/// The note is there once, also when two of the inputs import the file.
#[tokio::test]
async fn an_imported_file_gives_the_note_once() {
    let place = Workspace::new();
    place.write("s.jsonld", BOTH).await;
    for name in ["a", "b"] {
        let text = format!("Ontology(<http://example.org/{name}> Import(<http://example.org/s>))");
        place.write(&format!("{name}.ofn"), &text).await;
    }
    let run = place.run(&["a.ofn", "b.ofn", "--format", "json"]).await;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let notes = run.of_type("note");
    assert_eq!(notes.len(), 1, "{}", run.stdout);
    assert_eq!(notes[0]["message"], NOTE);
}

/// An ontology that is in a named graph only: the message says why none was
/// found.
#[tokio::test]
async fn an_ontology_in_a_named_graph_only_is_3_with_the_reason() {
    let place = Workspace::new();
    let text = r#"{
  "@context": {"owl": "http://www.w3.org/2002/07/owl#"},
  "@id": "http://example.org/graph",
  "@graph": [{"@id": "http://example.org/s", "@type": "owl:Ontology"}]
}
"#;
    place.write("s.jsonld", text).await;
    let run = place.run(&["s.jsonld"]).await;
    assert_eq!(run.code, Some(3), "{}", run.stdout);
    let words = "1 statement in a named graph was not read";
    assert!(run.stderr.contains(words), "{}", run.stderr);
}
