//! `MembershipScan::scan_resolution` validates a closure resolved by an
//! ontology registry, reading every document through the registry's pool.
//!
//! The tests run against `owl-ontology-pool`, the reference implementation
//! of the registry contracts; the library itself depends on the contracts
//! only.

use std::{convert::Infallible, path::PathBuf, sync::Arc};

use futures_util::StreamExt;
use iri_rfc3987::Iri;
use owl_ontology_pool::{
    DocumentDigest, InProcessPool, LoaderError, LocalLoader, MemoryBudget, SessionRegistry,
};
use owl_profile_validator::{
    CheckBudget, CheckKind, ClosureItem, DiscardViolations, DocumentId, MembershipError,
    MembershipScan, Profile, SinkFlow, Site, Target, Verdict, Violation, ViolationSink,
};
use owl_structural_model::{
    DocumentItem, ImportIri, OntologyPool, OntologyRegistry, RegistryError, Residency, Resolution,
    ThrashCause,
};
use tempfile::TempDir;

#[path = "registry_closure/formats.rs"]
mod formats;
#[path = "registry_closure/interleaved.rs"]
mod interleaved;
#[path = "registry_closure/several_targets.rs"]
mod several_targets;

use formats::{Formats, formats};

const EX: &str = "http://example.org/";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const EL: Target = Target::Profile(Profile::El);

type Registry = SessionRegistry<LocalLoader<Formats>>;

/// A directory of Functional-Style documents: `a` imports `b` imports `c`.
struct Closure {
    dir: TempDir,
}

impl Closure {
    /// `a`'s ontology carries `annotation`, written verbatim.
    fn with_annotation_on_root(annotation: &str) -> Self {
        let closure = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        closure.write("c", &[], "", 40);
        closure.write("b", &["c"], "", 40);
        closure.write("a", &["b"], annotation, 40);
        closure
    }

    fn new() -> Self {
        Self::with_annotation_on_root("")
    }

    /// Ontology `name`: `classes` declared classes, each a subclass of the
    /// first, so every document is in every profile.
    fn write(&self, name: &str, imports: &[&str], annotation: &str, classes: usize) -> PathBuf {
        let mut text = format!("Ontology(<{EX}{name}>\n");
        for import in imports {
            text.push_str(&format!("Import(<{EX}{import}>)\n"));
        }
        text.push_str(annotation);
        for class in 0..classes {
            text.push_str(&format!("Declaration(Class(<{EX}{name}#C{class}>))\n"));
            text.push_str(&format!(
                "SubClassOf(<{EX}{name}#C{class}> <{EX}{name}#C0>)\n"
            ));
        }
        text.push_str(")\n");
        let path = self.dir.path().join(format!("{name}.ofn"));
        std::fs::write(&path, text).unwrap();
        path
    }

    fn registry(&self, pool: &InProcessPool) -> Registry {
        let loader = LocalLoader::reading(formats())
            .directory(self.dir.path())
            .build();
        SessionRegistry::builder(pool.clone(), loader).build()
    }

    fn root() -> ImportIri {
        ImportIri::new(Iri::parse_owned(format!("{EX}a")).unwrap())
    }
}

/// A sink that keeps the check and site of every violation.
#[derive(Debug, Default)]
struct Recorded {
    seen: Vec<(CheckKind, Site)>,
}

impl ViolationSink for Recorded {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_>) -> Result<SinkFlow, Self::Error> {
        self.seen.push((violation.check(), violation.site));
        Ok(SinkFlow::Continue)
    }
}

fn scan(target: Target) -> MembershipScan {
    MembershipScan::new(target, CheckBudget::UNLIMITED)
}

/// The closure's axioms only, as a scan fed without ontology annotations
/// would see them.
async fn axioms_only(
    registry: &Registry,
    resolution: &Resolution<DocumentDigest>,
) -> Vec<ClosureItem> {
    // bounded: a test fixture's few hundred items.
    let mut closure = Vec::new();
    let handles = resolution
        .graph()
        .components_in_dependency_order()
        .flat_map(|component| component.members());
    for (index, handle) in handles.enumerate() {
        let document = DocumentId::new(index);
        closure.push(ClosureItem::ontology(document, handle.id().clone()));
        let mut items = registry.items(handle).await.unwrap();
        while let Some(item) = items.next().await {
            if let DocumentItem::Axiom(axiom) = item.unwrap() {
                closure.push(ClosureItem::axiom(document, axiom));
            }
        }
    }
    closure
}

#[tokio::test]
async fn a_closure_with_imports_is_validated_document_by_document() {
    let closure = Closure::new();
    let pool = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    let resolved_pins = pool.stats().released_pins();
    for target in Target::ALL {
        let mut sink = Recorded::default();
        let verdict = scan(target)
            .scan_resolution(&registry, &resolution, &mut sink)
            .await
            .unwrap();
        assert!(verdict.is_member(), "{target}: {:?}", sink.seen);
        assert_eq!(verdict.report().documents(), 3);
        assert_eq!(verdict.report().axioms(), 3 * 80);
    }
    let stats = pool.stats();
    let scans = Target::ALL.len() as u64;
    assert_eq!(
        stats.released_pins() - resolved_pins,
        3 * scans,
        "one pin per document and scan, each released: {stats}"
    );
    assert_eq!(stats.dropped_pins(), 0, "{stats}");
    assert_eq!(stats.loads(), 3, "each document decoded once: {stats}");
}

#[tokio::test]
async fn an_ontology_annotation_violation_is_caught_because_annotations_flow() {
    // EL has no xsd:boolean; the literal sits in a nested annotation of an
    // annotation of the root ontology. Every axiom of the closure is in EL.
    let closure = Closure::with_annotation_on_root(&format!(
        "Annotation(Annotation(<{RDFS}comment> \"true\"^^<{XSD}boolean>) <{RDFS}label> \"A\")\n"
    ));
    let pool = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();

    let mut sink = Recorded::default();
    let verdict = scan(EL)
        .scan_resolution(&registry, &resolution, &mut sink)
        .await
        .unwrap();
    let Verdict::NonMember(report) = &verdict else {
        panic!("expected a violation, got {verdict:?}");
    };
    let violated: Vec<_> = report.violated().map(|(check, _)| check).collect();
    assert_eq!(violated, [CheckKind::OntologyAnnotationLiteralDatatypes]);
    let [
        (
            check,
            Site::OntologyAnnotation {
                document,
                annotation,
            },
        ),
    ] = sink.seen.as_slice()
    else {
        panic!("one violation at an ontology annotation: {:?}", sink.seen);
    };
    assert_eq!(*check, CheckKind::OntologyAnnotationLiteralDatatypes);
    assert_eq!(*document, DocumentId::new(2), "the root is read last");
    assert_eq!(annotation.ordinal(), 0);

    // The same closure without its ontology annotations is wrongly "in EL".
    let items = axioms_only(&registry, &resolution).await;
    let source = futures_util::stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    let blind = scan(EL).scan(source, &mut DiscardViolations).await.unwrap();
    assert!(blind.is_member());
}

#[tokio::test]
async fn a_small_memory_budget_forces_eviction_and_keeps_the_verdict() {
    let closure = Closure::with_annotation_on_root(&format!(
        "Annotation(<{RDFS}comment> \"true\"^^<{XSD}boolean>)\n"
    ));
    // Measure one document, then allow room for one and a half.
    let roomy = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = closure.registry(&roomy);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    let expected = scan(EL)
        .scan_resolution(&registry, &resolution, &mut DiscardViolations)
        .await
        .unwrap();
    assert_eq!(roomy.stats().evictions(), 0);
    let largest = roomy.contents().iter().map(|c| c.size().get()).max();
    let budget = MemoryBudget::bytes(largest.unwrap() * 3 / 2);

    let pool = InProcessPool::new(budget);
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    for _ in 0..2 {
        let verdict = scan(EL)
            .scan_resolution(&registry, &resolution, &mut DiscardViolations)
            .await
            .unwrap();
        assert_eq!(verdict, expected);
        assert!(!verdict.is_member());
    }
    let stats = pool.stats();
    assert!(stats.evictions() >= 4, "{stats}");
    assert!(stats.reloads() >= 2, "the second scan reloads: {stats}");
    assert!(stats.peak() <= budget.limit(), "{stats}");
    assert_eq!(stats.dropped_pins(), 0, "{stats}");
    let evicted = resolution
        .graph()
        .components_in_dependency_order()
        .flat_map(|component| component.members())
        .filter(|handle| registry.pool().residency(handle) == Residency::Evicted)
        .count();
    assert!(evicted >= 2, "at most one document stays resident");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_through_a_registry_runs_on_a_multi_threaded_executor() {
    let closure = Closure::new();
    let pool = InProcessPool::new(MemoryBudget::mebibytes(16));
    let registry = Arc::new(closure.registry(&pool));
    // `tokio::spawn` only compiles while the scan future is `Send`.
    let verdict = tokio::spawn({
        let registry = Arc::clone(&registry);
        async move {
            let resolution = registry.resolve(&Closure::root()).await?;
            scan(EL)
                .scan_resolution(&*registry, &resolution, &mut DiscardViolations)
                .await
                .map_err(|error| match error {
                    MembershipError::Source(error) => error,
                    other => panic!("{other}"),
                })
        }
    })
    .await
    .unwrap();
    let verdict: Result<Verdict, RegistryError<LoaderError, DocumentDigest>> = verdict;
    assert!(verdict.unwrap().is_member());
}

#[tokio::test]
async fn a_document_changed_since_resolution_is_an_error_not_a_verdict() {
    let closure = Closure::new();
    // Nothing fits, so every read decodes from the file after verifying it.
    let pool = InProcessPool::new(MemoryBudget::bytes(1));
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    let resolved_pins = pool.stats().released_pins();
    closure.write("b", &["c"], "", 41);

    let failure = scan(EL)
        .scan_resolution(&registry, &resolution, &mut DiscardViolations)
        .await
        .unwrap_err();
    let MembershipError::Source(RegistryError::ContentChanged {
        source_doc,
        expected,
        found,
    }) = failure
    else {
        panic!("expected ContentChanged, got {failure:?}");
    };
    assert!(source_doc.location().iri().as_str().ends_with("/b.ofn"));
    assert_ne!(expected, found);
    let stats = pool.stats();
    assert_eq!(
        stats.released_pins() - resolved_pins,
        2,
        "c was read, b failed; both pins were released: {stats}"
    );
    assert_eq!(stats.dropped_pins(), 0, "{stats}");
}

#[tokio::test]
async fn thrashing_is_an_error_not_a_verdict() {
    let closure = Closure::new();
    // Nothing fits, so every scan after the first reloads every document.
    let pool = InProcessPool::new(MemoryBudget::bytes(1));
    let registry = closure.registry(&pool);
    let resolution = registry.resolve(&Closure::root()).await.unwrap();
    let mut failure = None;
    for _ in 0..100_000 {
        let scanned = scan(EL)
            .scan_resolution(&registry, &resolution, &mut DiscardViolations)
            .await;
        match scanned {
            Ok(verdict) => assert!(verdict.is_member()),
            Err(error) => {
                failure = Some(error);
                break;
            }
        }
    }
    let Some(MembershipError::Source(RegistryError::Thrashing { report, .. })) = failure else {
        panic!("expected Thrashing, got {failure:?}");
    };
    assert!(report.reloads() >= 4, "{report}");
    assert_eq!(report.budget(), MemoryBudget::bytes(1));
    assert_eq!(report.cause(), ThrashCause::OntologyExceedsBudget);
    assert_eq!(pool.stats().dropped_pins(), 0, "{}", pool.stats());
}
