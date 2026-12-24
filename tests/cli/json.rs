//! The JSON output is documented; programs depend on its shape.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::support::Workspace;

/// Has violations of statements, of an annotation of the ontology, a missing
/// import and a refused statement.
const EVERYTHING: &str = "@prefix : <http://example.org/e#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
<http://example.org/e> a owl:Ontology ; owl:imports <http://example.org/gone> ;
    rdfs:comment \"soon\"^^xsd:date .
:d a owl:DatatypeProperty ; rdfs:range xsd:double .
:rex a owl:NamedIndividual ; :undeclared :rex .
";

fn keys(record: &Value) -> BTreeSet<&str> {
    record
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[tokio::test]
async fn every_record_has_the_documented_fields() {
    let place = Workspace::new();
    place.write("e.ttl", EVERYTHING).await;
    let run = place.run(&["e.ttl", "--format", "json"]).await;
    let mut kinds = BTreeSet::new();
    for record in run.records() {
        let kind = record["type"].as_str().unwrap();
        kinds.insert(kind.to_owned());
        let mut fields = keys(&record);
        fields.remove("type");
        fields.remove("term");
        let expected = match kind {
            "violation" => BTreeSet::from([
                "certain",
                "check",
                "file",
                "ontology",
                "part",
                "reason",
                "spec",
                "statement",
                "targets",
                "title",
            ]),
            "missing-import" => BTreeSet::from(["hint", "import", "imported_by"]),
            "unreadable" => BTreeSet::from(["count", "examples", "kind", "reason", "spec"]),
            "verdict" => BTreeSet::from(["because", "checks", "outcome", "target", "violations"]),
            "summary" => BTreeSet::from([
                "axioms",
                "documents",
                "elapsed_ms",
                "exit_code",
                "inputs",
                "missing_imports",
                "required",
                "unreadable_statements",
                "version",
            ]),
            other => panic!("undocumented record {other}"),
        };
        assert_eq!(fields, expected, "{kind}");
    }
    let all = [
        "missing-import",
        "summary",
        "unreadable",
        "verdict",
        "violation",
    ];
    assert_eq!(kinds, all.map(str::to_owned).into());
}

#[tokio::test]
async fn violations_come_first_and_the_summary_last() {
    let place = Workspace::new();
    place.write("e.ttl", EVERYTHING).await;
    let run = place.run(&["e.ttl", "--format", "json"]).await;
    let kinds: Vec<_> = run
        .records()
        .iter()
        .map(|record| record["type"].as_str().unwrap().to_owned())
        .collect();
    let last_violation = kinds.iter().rposition(|kind| kind == "violation").unwrap();
    let first_verdict = kinds.iter().position(|kind| kind == "verdict").unwrap();
    assert!(last_violation < first_verdict);
    assert_eq!(kinds.last().unwrap(), "summary");
    let summary = &run.of_type("summary")[0];
    assert_eq!(summary["exit_code"].as_i64(), run.code.map(i64::from));
    assert_eq!(summary["required"], serde_json::json!(["dl"]));
}

#[tokio::test]
async fn the_counts_of_the_verdicts_are_the_violations_written() {
    let place = Workspace::new();
    place.write("e.ttl", EVERYTHING).await;
    let run = place.run(&["e.ttl", "--format", "json"]).await;
    for verdict in run.of_type("verdict") {
        let written = run
            .of_type("violation")
            .iter()
            .filter(|found| {
                found["targets"]
                    .as_array()
                    .unwrap()
                    .contains(&verdict["target"])
            })
            .count();
        assert_eq!(verdict["violations"], written, "{}", verdict["target"]);
    }
}

#[tokio::test]
async fn a_failed_run_ends_with_an_error_record() {
    let place = Workspace::new();
    let run = place.run(&["absent.ttl", "--format", "json"]).await;
    assert_eq!(run.code, Some(5));
    let records = run.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["type"], "error");
    assert_eq!(records[0]["exit_code"], 5);
    assert!(run.stderr.contains("absent.ttl"));
}
