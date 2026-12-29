//! One ontology in every syntax, recognised without being told.

use crate::support::{PLAIN, Workspace};

const TURTLE: &str = "# A comment first.
@prefix : <http://example.org/s#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
<http://example.org/s> a owl:Ontology .
:p a owl:ObjectProperty , owl:TransitiveProperty .
";
const N_TRIPLES: &str =
    "<http://example.org/s> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/2002/07/owl#Ontology> .
<http://example.org/s#p> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/2002/07/owl#ObjectProperty> .
<http://example.org/s#p> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://www.w3.org/2002/07/owl#TransitiveProperty> .
";
const RDF_XML: &str = r#"<?xml version="1.0"?>
<!DOCTYPE rdf:RDF [ <!ENTITY owl "http://www.w3.org/2002/07/owl#"> ]>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:owl="http://www.w3.org/2002/07/owl#">
  <owl:Ontology rdf:about="http://example.org/s"/>
  <owl:ObjectProperty rdf:about="http://example.org/s#p">
    <rdf:type rdf:resource="&owl;TransitiveProperty"/>
  </owl:ObjectProperty>
</rdf:RDF>
"#;
const JSON_LD: &str = r#"{
  "@context": {"owl": "http://www.w3.org/2002/07/owl#"},
  "@graph": [
    {"@id": "http://example.org/s", "@type": "owl:Ontology"},
    {"@id": "http://example.org/s#p", "@type": ["owl:ObjectProperty", "owl:TransitiveProperty"]}
  ]
}
"#;
const FUNCTIONAL: &str = "Prefix(:=<http://example.org/s#>)
Ontology(<http://example.org/s> Declaration(ObjectProperty(:p)) TransitiveObjectProperty(:p))
";
const OWL_XML: &str = r##"<?xml version="1.0"?>
<Ontology xmlns="http://www.w3.org/2002/07/owl#" ontologyIRI="http://example.org/s">
  <Declaration><ObjectProperty IRI="http://example.org/s#p"/></Declaration>
  <TransitiveObjectProperty><ObjectProperty IRI="http://example.org/s#p"/></TransitiveObjectProperty>
</Ontology>
"##;

const MANCHESTER: &str = "Prefix: : <http://example.org/s#>
Ontology: <http://example.org/s>
ObjectProperty: :p
    Characteristics: Transitive
";
const OWL_JSON: &str = r#"{
  "owlJson": "1",
  "prefixes": {"": "http://example.org/s#"},
  "ontology": "<http://example.org/s>",
  "axioms": [
    {"ObjectProperty": ":p"},
    {"TransitiveObjectProperty": ":p"}
  ]
}
"#;
const N3: &str = "@prefix : <http://example.org/s#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
<http://example.org/s> a owl:Ontology .
owl:TransitiveProperty is rdf:type of :p .
:p a owl:ObjectProperty .
";
const HTML: &str = r#"<!DOCTYPE html>
<html prefix="owl: http://www.w3.org/2002/07/owl#">
<title>Parts</title>
<h1 about="http://example.org/s" typeof="owl:Ontology">Parts</h1>
<p about="http://example.org/s#p" typeof="owl:ObjectProperty owl:TransitiveProperty">A part.
</html>
"#;
const XHTML: &str = r#"<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml" prefix="owl: http://www.w3.org/2002/07/owl#">
<head><title>Parts</title></head>
<body>
<div about="http://example.org/s" typeof="owl:Ontology"/>
<p about="http://example.org/s#p" typeof="owl:ObjectProperty owl:TransitiveProperty">A part.</p>
</body>
</html>
"#;

#[tokio::test]
async fn every_syntax_gives_the_same_answer() {
    for (name, text) in [
        ("s.ttl", TURTLE),
        ("s.nt", N_TRIPLES),
        ("s.rdf", RDF_XML),
        ("s.jsonld", JSON_LD),
        ("s.ofn", FUNCTIONAL),
        ("s.owx", OWL_XML),
        ("s.omn", MANCHESTER),
        ("s.owj", OWL_JSON),
        ("s.n3", N3),
        ("s.html", HTML),
        ("s.htm", HTML),
        ("s.xhtml", XHTML),
        // The extension says nothing: the content decides.
        ("turtle.owl", TURTLE),
        ("rdfxml.owl", RDF_XML),
        ("functional.owl", FUNCTIONAL),
        ("owlxml.owl", OWL_XML),
        ("jsonld.owl", JSON_LD),
        ("manchester.owl", MANCHESTER),
        ("owljson.owl", OWL_JSON),
        ("no-extension", TURTLE),
    ] {
        let place = Workspace::new();
        place.write(name, text).await;
        let run = place.run(&[name, "--format", "json"]).await;
        assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
        assert_eq!(run.outcome("rl"), "fits", "{name}");
        assert_eq!(run.outcome("ql"), "does-not-fit", "{name}");
        let found = run.of_type("violation");
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(
            found[0]["statement"], "TransitiveObjectProperty(<http://example.org/s#p>)",
            "{name}"
        );
        assert_eq!(found[0]["file"], name);
    }
}

#[tokio::test]
async fn standard_input_is_read_in_any_syntax() {
    let place = Workspace::new();
    for text in [
        TURTLE, RDF_XML, JSON_LD, FUNCTIONAL, OWL_XML, MANCHESTER, OWL_JSON, HTML, XHTML,
    ] {
        let run = place.run_with_input(&["-", "-t", "ql"], text).await;
        assert_eq!(run.code, Some(1), "{}", run.stderr);
        assert!(run.stdout.contains("in standard input"), "{}", run.stdout);
    }
    let broken = place.run_with_input(&["-"], "@prefix").await;
    assert_eq!(broken.code, Some(3));
    assert!(
        broken.stderr.contains("standard input"),
        "{}",
        broken.stderr
    );
}

/// The resource has no name, so it is a blank node of this page.
#[tokio::test]
async fn a_page_can_have_a_resource_without_a_name() {
    let place = Workspace::new();
    let page = HTML.replace(
        "</html>",
        "<p about=\"http://example.org/s\" rel=\"rdfs:seeAlso\"><b typeof=\"owl:Thing\">It</b>\n</html>",
    );
    place.write("s.html", &page).await;
    let run = place.run(&["s.html", "--format", "json"]).await;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(run.outcome("dl"), "fits", "{}", run.stdout);
}

/// Most pages next to an ontology are its documentation.
#[tokio::test]
async fn a_page_is_read_only_when_it_is_named() {
    let place = Workspace::new();
    place
        .write("all/plain.ofn", PLAIN)
        .await
        .write("all/s.html", HTML)
        .await
        .write("all/page.xml", XHTML)
        .await
        .write("user.ofn", "Ontology(<u:o> Import(<http://example.org/s>))")
        .await;
    let run = place.run(&["all", "--format", "json"]).await;
    assert_eq!(run.of_type("summary")[0]["documents"], 1);
    let run = place
        .run(&["user.ofn", "all/s.html", "--format", "json"])
        .await;
    assert_eq!(run.of_type("summary")[0]["documents"], 2, "{}", run.stdout);
    assert_eq!(run.outcome("ql"), "does-not-fit");
}

/// In Manchester syntax only the declaration tells what `:p` is, here in an
/// import.
#[tokio::test]
async fn a_property_of_an_import_is_known_in_manchester_syntax() {
    let place = Workspace::new();
    place
        .write("s.omn", MANCHESTER)
        .await
        .write(
            "user.omn",
            "Prefix: : <http://example.org/s#>\nOntology: <http://example.org/user>\n\
             Import: <http://example.org/s>\nClass: :C\n    SubClassOf: :p some :C\n",
        )
        .await;
    let run = place.run(&["user.omn", "--format", "json"]).await;
    assert_eq!(
        run.outcome("rl"),
        "does-not-fit",
        "{}{}",
        run.stdout,
        run.stderr
    );
    assert_eq!(run.of_type("summary")[0]["documents"], 2);
}

/// Without the declaration the file cannot be read; the message says where it
/// may be.
#[tokio::test]
async fn a_missing_import_is_named_when_a_manchester_file_cannot_be_read() {
    let place = Workspace::new();
    let text = "Prefix: : <http://example.org/s#>\nOntology: <http://example.org/user>\n\
                Import: <http://example.org/s>\nClass: :C\n    SubClassOf: :p some :C\n";
    place.write("user.omn", text).await;
    let run = place.run(&["user.omn"]).await;
    assert_eq!(run.code, Some(3), "{}", run.stdout);
    assert!(run.stderr.contains("line 5"), "{}", run.stderr);
    assert!(
        run.stderr.contains("not found: <http://example.org/s>"),
        "{}",
        run.stderr
    );
}

#[tokio::test]
async fn a_directory_is_checked_as_one_ontology() {
    let place = Workspace::new();
    place
        .write("all/plain.ofn", PLAIN)
        .await
        .write("all/deeper/s.ttl", TURTLE)
        .await
        .write("all/.hidden/broken.ttl", "not turtle")
        .await
        .write("all/notes.txt", "not an ontology")
        .await
        .write("all/build.xml", "<?xml version=\"1.0\"?><project/>")
        .await;
    let run = place.run(&["all", "--format", "json"]).await;
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    let summary = &run.of_type("summary")[0];
    assert_eq!(summary["documents"], 2);
    assert_eq!(run.outcome("ql"), "does-not-fit");
    let notes = run.of_type("note");
    assert_eq!(notes.len(), 1);
    assert!(notes[0]["message"].as_str().unwrap().contains("build.xml"));
}
