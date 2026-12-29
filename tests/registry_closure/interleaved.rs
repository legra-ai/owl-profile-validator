//! The registry contract promises no order between a document's ontology
//! annotations and its axioms, and the scan needs none: every item is
//! checked where it arrives, and the verdict is the same as for the same
//! items with the annotations first.

use std::convert::Infallible;

use futures_util::StreamExt;
use owl_ontology_pool::{InProcessPool, LocalLoader, MemoryBudget, SessionRegistry};
use owl_profile_validator::{CheckKind, ClosureItem, DocumentId, Site, Verdict};
use owl_structural_model::{DocumentItem, ImportIri, OntologyRegistry};

use crate::{EL, EX, RDFS, Recorded, XSD, formats::formats, scan};

const OWL: &str = "http://www.w3.org/2002/07/owl#";

/// One Turtle document whose ontology node is also an individual: its
/// property assertion is an axiom read from the node's own triples, between
/// the node's annotations. One annotation holds a literal outside EL.
fn turtle() -> String {
    format!(
        "@prefix owl: <{OWL}> .\n@prefix rdfs: <{RDFS}> .\n\
         <{EX}a> a owl:Ontology , owl:NamedIndividual ;\n\
         <{EX}a-note> \"first\" ; <{EX}aaa> <{EX}y> ; \
         rdfs:comment \"true\"^^<{XSD}boolean> ; owl:versionInfo \"1\" .\n\
         <{EX}a-note> a owl:AnnotationProperty .\n\
         <{EX}aaa> a owl:ObjectProperty .\n<{EX}y> a owl:NamedIndividual .\n"
    )
}

#[tokio::test]
async fn annotations_between_axioms_give_the_verdict_of_annotations_first() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.ttl"), turtle()).unwrap();
    let pool = InProcessPool::new(MemoryBudget::mebibytes(16));
    let loader = LocalLoader::reading(formats())
        .directory(dir.path())
        .build();
    let registry = SessionRegistry::builder(pool, loader).build();
    let root = ImportIri::new(iri_rfc3987::Iri::parse_owned(format!("{EX}a")).unwrap());
    let resolution = registry.resolve(&root).await.unwrap();
    let handle = resolution
        .graph()
        .components_in_dependency_order()
        .flat_map(|component| component.members())
        .next()
        .unwrap();

    // The body as the registry yields it: an annotation follows an axiom.
    // bounded: a test fixture's handful of items.
    let mut body = Vec::new();
    let mut items = registry.items(handle).await.unwrap();
    while let Some(item) = items.next().await {
        body.push(item.unwrap());
    }
    drop(items);
    let first_axiom = body.iter().position(|item| item.as_axiom().is_some());
    let last_annotation = body
        .iter()
        .rposition(|item| item.as_ontology_annotation().is_some());
    assert!(
        first_axiom < last_annotation,
        "the fixture must interleave annotations and axioms: {body:?}"
    );
    let annotations = body
        .iter()
        .filter(|item| item.as_ontology_annotation().is_some())
        .count();
    assert_eq!(annotations, 3, "{body:?}");

    let mut seen = Recorded::default();
    let interleaved = scan(EL)
        .scan_resolution(&registry, &resolution, &mut seen)
        .await
        .unwrap();
    let Verdict::NonMember(report) = &interleaved else {
        panic!("the boolean annotation is outside EL: {interleaved:?}");
    };
    let violated: Vec<_> = report.violated().map(|(check, _)| check).collect();
    assert_eq!(violated, [CheckKind::OntologyAnnotationLiteralDatatypes]);
    assert!(
        matches!(
            seen.seen.as_slice(),
            [(
                CheckKind::OntologyAnnotationLiteralDatatypes,
                Site::OntologyAnnotation { .. }
            )]
        ),
        "{:?}",
        seen.seen
    );

    // The same items, annotations first: the same checks fail and the same
    // counts are reported.
    let document = DocumentId::new(0);
    let (first, rest): (Vec<_>, Vec<_>) = body
        .into_iter()
        .partition(|item| item.as_ontology_annotation().is_some());
    let ordered = std::iter::once(ClosureItem::ontology(document, handle.id().clone())).chain(
        first.into_iter().chain(rest).map(|item| match item {
            DocumentItem::OntologyAnnotation(annotation) => {
                ClosureItem::ontology_annotation(document, *annotation)
            }
            DocumentItem::Axiom(axiom) => ClosureItem::axiom(document, axiom),
        }),
    );
    let source = futures_util::stream::iter(ordered.map(Ok::<_, Infallible>));
    let mut reordered = Recorded::default();
    let annotations_first = scan(EL).scan(source, &mut reordered).await.unwrap();
    let Verdict::NonMember(expected) = &annotations_first else {
        panic!("{annotations_first:?}");
    };
    assert_eq!(
        expected
            .violated()
            .map(|(check, _)| check)
            .collect::<Vec<_>>(),
        violated
    );
    assert_eq!(
        (report.documents(), report.axioms()),
        (expected.documents(), expected.axioms())
    );
    assert_eq!(seen.seen.len(), reordered.seen.len());
}
