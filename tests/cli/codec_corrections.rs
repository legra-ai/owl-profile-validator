//! Documents that earlier versions of the codecs refused, or read as another
//! ontology.

use crate::support::Workspace;

const RDF: &str = "xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
                   xmlns:owl=\"http://www.w3.org/2002/07/owl#\"";

/// A transitive property `property` of ontology `s`, after `prolog`.
fn rdf_xml(prolog: &str, property: &str) -> String {
    format!(
        "{prolog}<rdf:RDF {RDF}>\n<owl:Ontology rdf:about=\"http://example.org/s\"/>\n\
         <owl:ObjectProperty rdf:about=\"{property}\">\
         <rdf:type rdf:resource=\"http://www.w3.org/2002/07/owl#TransitiveProperty\"/>\
         </owl:ObjectProperty>\n</rdf:RDF>\n"
    )
}

fn owl_xml(prolog: &str, property: &str) -> String {
    format!(
        "{prolog}<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
         ontologyIRI=\"http://example.org/s\">\n\
         <Prefix name=\"ex\" IRI=\"http://example.org/s#p\"/>\n\
         <Declaration><ObjectProperty {property}/></Declaration>\n\
         <TransitiveObjectProperty><ObjectProperty {property}/></TransitiveObjectProperty>\n\
         </Ontology>\n"
    )
}

/// The document has one statement outside OWL 2 QL, about `property`.
async fn finds(name: &str, document: &[u8], property: &str) {
    let place = Workspace::new();
    place.write_bytes(name, document).await;
    let run = place.run(&[name, "--format", "json"]).await;
    assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
    let found = run.of_type("violation");
    assert_eq!(found.len(), 1, "{name}: {}", run.stdout);
    assert_eq!(
        found[0]["statement"],
        format!("TransitiveObjectProperty(<{property}>)"),
        "{name}"
    );
}

/// The bytes are decoded by the encoding that the document names.
#[tokio::test]
async fn xml_is_read_in_its_own_encoding() {
    let property = "http://example.org/s#caf\u{E9}";
    let prolog = |name: &str| format!("<?xml version=\"1.0\" encoding=\"{name}\"?>\n");
    let latin1 = |text: String| -> Vec<u8> {
        text.chars()
            .map(|character| u8::try_from(character).unwrap())
            .collect()
    };
    for name in ["ISO-8859-1", "windows-1252"] {
        let document = latin1(rdf_xml(&prolog(name), property));
        finds("s.rdf", &document, property).await;
        let document = latin1(owl_xml(&prolog(name), &format!("IRI=\"{property}\"")));
        finds("s.owx", &document, property).await;
    }
}

/// An absolute IRI is not normalized: another spelling is another entity.
#[tokio::test]
async fn an_absolute_iri_stays_as_written() {
    let property = "http://example.org/a/../s#p";
    finds("s.rdf", rdf_xml("", property).as_bytes(), property).await;
    let document = owl_xml("", &format!("IRI=\"{property}\""));
    finds("s.owx", document.as_bytes(), property).await;
}

/// Comments, element declarations and entities that refer to others.
#[tokio::test]
async fn a_document_type_declaration_is_read() {
    let doctype = |root: &str| {
        format!(
            "<?xml version=\"1.0\"?>\n<!DOCTYPE {root} [\n<!-- names -->\n\
             <!ELEMENT note ANY>\n<!ENTITY ex \"http://example.org/\">\n\
             <!ENTITY s \"&ex;s#\">\n]>\n"
        )
    };
    let property = "http://example.org/s#p";
    let document = rdf_xml(&doctype("rdf:RDF"), "&s;p");
    finds("s.rdf", document.as_bytes(), property).await;
    let document = owl_xml(&doctype("Ontology"), "IRI=\"&s;p\"");
    finds("s.owx", document.as_bytes(), property).await;
}

/// Some editors write one at the start of a file.
#[tokio::test]
async fn a_byte_order_mark_is_no_part_of_the_text() {
    let property = "http://example.org/s#p";
    let turtle = format!(
        "\u{FEFF}@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
         <http://example.org/s> a owl:Ontology .\n\
         <{property}> a owl:ObjectProperty , owl:TransitiveProperty .\n"
    );
    finds("s.ttl", turtle.as_bytes(), property).await;
    let functional = format!(
        "\u{FEFF}Ontology(<http://example.org/s> Declaration(ObjectProperty(<{property}>)) \
         TransitiveObjectProperty(<{property}>))\n"
    );
    finds("s.ofn", functional.as_bytes(), property).await;
}

/// The OWL API, and so Protégé and ROBOT, writes an abbreviated IRI that is a
/// prefix alone.
#[tokio::test]
async fn an_abbreviated_iri_may_be_a_prefix_alone() {
    let document = owl_xml("", "abbreviatedIRI=\"ex:\"");
    finds("s.owx", document.as_bytes(), "http://example.org/s#p").await;
}

/// The label of a node without a name can be written in the functional syntax,
/// so the report shows the statement.
#[tokio::test]
async fn a_statement_about_a_node_without_a_name_is_shown() {
    let turtle = "@prefix : <http://example.org/s#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
<http://example.org/s> a owl:Ontology .
:p a owl:ObjectProperty .
:a :p [ a owl:Thing ] .
";
    let rdf_xml = rdf_xml("", "http://example.org/s#p").replace(
        "</rdf:RDF>",
        "<rdf:Description rdf:about=\"http://example.org/s#a\" xmlns=\"http://example.org/s#\">\
         <p><owl:Thing/></p></rdf:Description>\n</rdf:RDF>",
    );
    let json_ld = r#"{
  "@context": {"@vocab": "http://example.org/s#", "owl": "http://www.w3.org/2002/07/owl#"},
  "@graph": [
    {"@id": "http://example.org/s", "@type": "owl:Ontology"},
    {"@id": "http://example.org/s#p", "@type": "owl:ObjectProperty"},
    {"@id": "http://example.org/s#a", "p": {"@type": "owl:Thing"}}
  ]
}"#;
    let place = Workspace::new();
    for (name, document) in [
        ("s.ttl", turtle),
        ("s.n3", turtle),
        ("s.rdf", &rdf_xml),
        ("s.jsonld", json_ld),
    ] {
        place.write(name, document).await;
        let run = place.run(&[name, "--format", "json"]).await;
        let shown = run.of_type("violation").iter().any(|found| {
            let statement = found["statement"].as_str().unwrap_or_default();
            statement.starts_with("ObjectPropertyAssertion(") && statement.contains(" _:")
        });
        assert!(shown, "{name}: {}{}", run.stdout, run.stderr);
        assert!(!run.stdout.contains("statement_omitted"), "{}", run.stdout);
    }
}
