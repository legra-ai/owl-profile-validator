//! Imported ontologies are found on this machine or reported by name.

use std::path::Path;

use crate::support::{Run, Workspace};

/// Declares `Dog` a subclass of the imported `Animal`.
const PETS: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
<http://example.org/pets> a owl:Ontology ; owl:imports <http://example.org/animals> .
<http://example.org/pets#Dog> a owl:Class ;
    rdfs:subClassOf <http://example.org/animals#Animal> .
";
const ANIMALS: &str = "@prefix owl: <http://www.w3.org/2002/07/owl#> .
<http://example.org/animals> a owl:Ontology ; owl:versionIRI <http://example.org/animals/2> .
<http://example.org/animals#Animal> a owl:Class .
";
const CATALOG: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<catalog prefer="public" xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri id="x" name="http://example.org/animals" uri="elsewhere/zoo.ttl"/>
</catalog>
"#;

/// The `file:` IRI of `path`, with its spaces escaped.
fn file_iri(path: &Path) -> String {
    let path = path
        .to_str()
        .unwrap()
        .replace('\\', "/")
        .replace(' ', "%20");
    format!("file:///{}", path.trim_start_matches('/'))
}

fn assert_complete(run: &Run) {
    assert_eq!(run.code, Some(0), "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout.contains("and 1 imported ontology"),
        "{}",
        run.stdout
    );
}

#[tokio::test]
async fn an_import_is_found_next_to_the_ontology() {
    let place = Workspace::new();
    place
        .write("pets.ttl", PETS)
        .await
        .write("zoo.ttl", ANIMALS)
        .await
        // Neither is any business of this run.
        .write("broken.ttl", "@prefix")
        .await
        .write("catalog-old.xml", "<?xml version=\"1.0\"?><x/>")
        .await;
    assert_complete(&place.run(&["pets.ttl"]).await);
}

#[tokio::test]
async fn an_import_may_name_the_version() {
    let place = Workspace::new();
    let pets = PETS.replace("org/animals> .", "org/animals/2> .");
    place
        .write("pets.ttl", &pets)
        .await
        .write("zoo.ttl", ANIMALS)
        .await;
    assert_complete(&place.run(&["pets.ttl"]).await);
}

#[tokio::test]
async fn a_protege_catalog_is_used_without_being_asked() {
    let place = Workspace::new();
    place
        .write("pets.ttl", PETS)
        .await
        .write("catalog-v001.xml", CATALOG)
        .await
        .write("elsewhere/zoo.ttl", ANIMALS)
        .await;
    assert_complete(&place.run(&["pets.ttl"]).await);
}

#[tokio::test]
async fn a_catalog_entry_may_be_an_escaped_reference_or_a_file_iri() {
    let place = Workspace::new();
    let zoo = file_iri(&place.path().join("else where/zoo.ttl"));
    place
        .write("pets.ttl", PETS)
        .await
        .write("else where/zoo.ttl", ANIMALS)
        .await;
    for reference in ["else%20where/zoo.ttl", zoo.as_str()] {
        place
            .write(
                "catalog-v001.xml",
                &CATALOG.replace("elsewhere/zoo.ttl", reference),
            )
            .await;
        assert_complete(&place.run(&["pets.ttl"]).await);
    }
}

#[tokio::test]
async fn the_catalog_at_the_top_of_a_repository_counts() {
    let place = Workspace::new();
    place
        .write("repo/domain/pets.ttl", PETS)
        .await
        .write("repo/catalog-v001.xml", CATALOG)
        .await
        .write("repo/elsewhere/zoo.ttl", ANIMALS)
        .await;
    assert_eq!(place.run(&["repo/domain/pets.ttl"]).await.code, Some(4));
    place.write("repo/.git/HEAD", "ref").await;
    assert_complete(&place.run(&["repo/domain/pets.ttl"]).await);
}

#[tokio::test]
async fn a_catalog_or_a_directory_can_be_named() {
    let place = Workspace::new();
    place
        .write("mine/pets.ttl", PETS)
        .await
        .write("shared/my-catalog.xml", CATALOG)
        .await
        .write("shared/elsewhere/zoo.ttl", ANIMALS)
        .await;
    let catalog = ["mine/pets.ttl", "--catalog", "shared/my-catalog.xml"];
    assert_complete(&place.run(&catalog).await);
    assert_complete(&place.run(&["mine/pets.ttl", "--search", "shared"]).await);
}

#[tokio::test]
async fn a_missing_import_is_named_and_nothing_is_confirmed() {
    let place = Workspace::new();
    place.write("pets.ttl", PETS).await;
    let run = place.run(&["pets.ttl", "--format", "json"]).await;
    assert_eq!(run.code, Some(4));
    for target in ["dl", "el", "ql", "rl"] {
        assert_eq!(run.outcome(target), "undecided");
    }
    let missing = &run.of_type("missing-import")[0];
    assert_eq!(missing["import"], "http://example.org/animals");
    assert_eq!(missing["imported_by"], "pets.ttl");
    assert!(missing["hint"].as_str().unwrap().contains("--search"));
    // `Animal` is probably declared in the missing ontology.
    let found = run.of_type("violation");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["certain"], false);
    let human = place.run(&["pets.ttl"]).await;
    assert!(human.stdout.contains("1 imported ontology was not found"));
    assert!(human.stdout.contains("http://example.org/animals"));
}

/// OWL/JSON may say where a copy is. Nothing opens it, not even a file.
#[tokio::test]
async fn the_places_that_a_document_states_for_a_missing_import_are_named() {
    let place = Workspace::new();
    let pets = r#"{"owlJson":"1","prefixes":{"":"http://example.org/pets#"},"ontology":"<http://example.org/pets>","imports":[["<http://example.org/animals>","copies/zoo.ttl","https://example.org/b","https://example.org/c","https://example.org/d"]]}
{"Class":":Dog"}
"#;
    place
        .write("pets.owjl", pets)
        .await
        .write("copies/zoo.ttl", "@prefix")
        .await;
    let run = place.run(&["pets.owjl", "--format", "json"]).await;
    assert_eq!(run.code, Some(4), "{}{}", run.stdout, run.stderr);
    let hint = run.of_type("missing-import")[0]["hint"].to_string();
    assert!(
        hint.contains(
            "says that a copy is at copies/zoo.ttl or https://example.org/b or \
             https://example.org/c and 1 more."
        ),
        "{hint}"
    );
}

#[tokio::test]
async fn a_violation_that_no_import_can_mend_settles_the_answer() {
    let place = Workspace::new();
    let pets =
        format!("{PETS}<http://example.org/pets#p> a owl:ObjectProperty, owl:FunctionalProperty .");
    place.write("pets.ttl", &pets).await;
    let run = place
        .run(&["pets.ttl", "-t", "el", "--format", "json"])
        .await;
    assert_eq!(run.code, Some(1));
    assert_eq!(run.outcome("el"), "does-not-fit");
}

#[tokio::test]
async fn every_missing_import_is_named_in_one_run() {
    let place = Workspace::new();
    let pets = PETS.replace(
        "owl:imports ",
        "owl:imports <http://example.org/plants>, <http://example.org/minerals>, ",
    );
    place.write("pets.ttl", &pets).await;
    let run = place.run(&["pets.ttl", "--format", "json"]).await;
    assert_eq!(run.of_type("missing-import").len(), 3);
}

#[tokio::test]
async fn a_catalog_that_names_an_absent_file_says_so() {
    let place = Workspace::new();
    place
        .write("pets.ttl", PETS)
        .await
        .write("catalog-v001.xml", CATALOG)
        .await;
    let run = place.run(&["pets.ttl"]).await;
    assert_eq!(run.code, Some(4));
    assert!(run.stdout.contains("The catalog says"), "{}", run.stdout);
}

#[tokio::test]
async fn two_candidates_are_never_chosen_between_silently() {
    let place = Workspace::new();
    let other = format!("{ANIMALS}<http://example.org/animals#Cat> a owl:Class .");
    place
        .write("pets.ttl", PETS)
        .await
        .write("zoo.ttl", ANIMALS)
        .await
        .write("zoo2.ttl", &other)
        .await;
    let run = place.run(&["pets.ttl"]).await;
    assert_eq!(run.code, Some(4));
    assert!(
        run.stdout
            .contains("Several files declare it: zoo.ttl, zoo2.ttl")
    );
    // Naming one of them is a choice.
    assert_eq!(place.run(&["pets.ttl", "zoo2.ttl"]).await.code, Some(0));
}

#[tokio::test]
async fn ontologies_that_import_each_other_are_fine() {
    let place = Workspace::new();
    let animals =
        format!("{ANIMALS}<http://example.org/animals> owl:imports <http://example.org/pets> .");
    place
        .write("pets.ttl", PETS)
        .await
        .write("zoo.ttl", &animals)
        .await;
    assert_complete(&place.run(&["pets.ttl"]).await);
}
