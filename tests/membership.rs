//! The single entry point: one streaming pass over an imports closure that
//! runs every check of a target and returns a typed verdict.

mod common;

use std::{
    convert::Infallible,
    sync::atomic::{AtomicUsize, Ordering},
};

use common::closure::{
    Ax, Item, class, closure, declare_class, declare_object_property, header, iri, property, scan,
    scan_with, verdict,
};
use futures_util::stream::{self, StreamExt};
use owl_profile_validator::{
    CheckBudget, CheckKind, CheckOutcome, ClosureInputError, ClosureItem, DiscardViolations,
    DocumentId, MembershipError, MembershipScan, Profile, ReopenedDocument, Site,
    StopAtFirstViolation, Target, UndecidedReason, Verdict,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, Individual, OntologyId, OwlLiteral,
};

const EL: Target = Target::Profile(Profile::El);
const QL: Target = Target::Profile(Profile::Ql);
const RL: Target = Target::Profile(Profile::Rl);

fn subclass(sub: &str, sup: &str) -> Ax {
    Axiom::sub_class_of(class(sub), class(sup))
}

/// `urn:A ⊑ urn:B` with both classes and `urn:p` declared.
fn taxonomy() -> Vec<Ax> {
    vec![
        declare_class("urn:A"),
        declare_class("urn:B"),
        declare_object_property("urn:p"),
        subclass("urn:A", "urn:B"),
    ]
}

fn with(mut axioms: Vec<Ax>, extra: Ax) -> Vec<Item> {
    axioms.push(extra);
    closure(&[&axioms])
}

fn violated(verdict: &Verdict) -> Vec<CheckKind> {
    verdict
        .report()
        .violated()
        .map(|(check, _)| check)
        .collect()
}

fn double(lexical: &str) -> OwlLiteral {
    OwlLiteral::typed(lexical, iri("http://www.w3.org/2001/XMLSchema#double")).unwrap()
}

fn note(value: OwlLiteral) -> Annotation<OwlLiteral, u32> {
    Annotation::new(iri("urn:note"), AnnotationValue::Literal(value))
}

#[tokio::test]
async fn a_declared_taxonomy_is_a_member_of_every_target() {
    for target in Target::ALL {
        let (verdict, sink) = scan(target, closure(&[&taxonomy()])).await;
        assert!(verdict.is_member(), "{target}: {verdict:?}");
        assert!(sink.seen.is_empty());
        assert_eq!(verdict.report().target(), target);
        assert_eq!(verdict.report().axioms(), 4);
        assert_eq!(verdict.report().documents(), 1);
    }
}

#[tokio::test]
async fn an_empty_closure_is_a_member_of_every_target() {
    for target in Target::ALL {
        assert!(verdict(target, Vec::new()).await.is_member(), "{target}");
    }
}

#[tokio::test]
async fn each_profile_rejects_what_only_its_grammar_excludes() {
    let cases = [
        (Axiom::symmetric_object_property(property("urn:p")), EL),
        (Axiom::transitive_object_property(property("urn:p")), QL),
        (Axiom::reflexive_object_property(property("urn:p")), RL),
    ];
    for (axiom, excluded_by) in cases {
        for target in Target::ALL {
            let (verdict, sink) = scan(target, with(taxonomy(), axiom.clone())).await;
            if target == excluded_by {
                assert!(matches!(verdict, Verdict::NonMember(_)), "{target}");
                assert_eq!(violated(&verdict), [CheckKind::AxiomForm]);
                let site = Site::Axiom {
                    document: DocumentId::new(0),
                    position: owl_profile_validator::AxiomPosition::new(4),
                };
                assert_eq!(sink.seen, [(CheckKind::AxiomForm, site)]);
            } else {
                assert!(verdict.is_member(), "{target}: {verdict:?}");
            }
        }
    }
}

#[tokio::test]
async fn a_profile_verdict_includes_the_owl_2_dl_restrictions() {
    // `urn:C` is used but never declared: an OWL 2 DL typing violation that
    // no profile grammar mentions.
    let items = with(taxonomy(), subclass("urn:A", "urn:C"));
    for target in Target::ALL {
        let verdict = verdict(target, items.clone()).await;
        assert!(matches!(verdict, Verdict::NonMember(_)), "{target}");
        assert_eq!(violated(&verdict), [CheckKind::EntityDeclarationCoverage]);
    }
}

#[tokio::test]
async fn a_reserved_iri_in_the_wrong_role_is_rejected_without_a_declaration() {
    // `check_reserved_entity` is listed as covered: an undeclared use of
    // `owl:Thing` as an object property fails declaration coverage.
    let thing = property("http://www.w3.org/2002/07/owl#Thing");
    let items = with(taxonomy(), Axiom::transitive_object_property(thing));
    let verdict = verdict(Target::OwlDl, items).await;
    assert!(matches!(verdict, Verdict::NonMember(_)), "{verdict:?}");
}

#[tokio::test]
async fn an_exhausted_budget_is_undecided_and_never_a_member() {
    for target in Target::ALL {
        let (verdict, sink) = scan_with(target, CheckBudget::new(2), closure(&[&taxonomy()])).await;
        let Verdict::Undecided(report) = &verdict else {
            panic!("{target}: {verdict:?}");
        };
        assert!(sink.seen.is_empty());
        let reason = UndecidedReason::WorkLimit {
            budget: CheckBudget::new(2),
        };
        assert_eq!(
            report.outcome(CheckKind::ReservedDeclarations),
            CheckOutcome::Undecided(reason)
        );
        assert!(report.undecided().count() > 1);
        // The per-axiom checks have no budget and still passed.
        assert_eq!(
            report.outcome(CheckKind::TopDataPropertyUsage),
            CheckOutcome::Passed
        );
    }
}

#[tokio::test]
async fn a_violation_settles_the_verdict_even_when_other_checks_gave_up() {
    let items = with(
        taxonomy(),
        Axiom::symmetric_object_property(property("urn:p")),
    );
    let (verdict, _) = scan_with(EL, CheckBudget::new(2), items).await;
    let Verdict::NonMember(report) = &verdict else {
        panic!("{verdict:?}");
    };
    assert_eq!(violated(&verdict), [CheckKind::AxiomForm]);
    assert!(report.undecided().count() > 0);
}

fn edge(left: u32, right: u32) -> Ax {
    Axiom::object_property_assertion(
        property("urn:p"),
        Individual::Anonymous(left),
        Individual::Anonymous(right),
    )
}

#[tokio::test]
async fn anonymous_individuals_are_scoped_per_ontology_document() {
    let declarations = [declare_object_property("urn:p")];
    // The same node IDs in two documents are different individuals, so the
    // three edges do not close a cycle.
    let first = [edge(1, 2), edge(2, 3)];
    let second = [edge(3, 1)];
    let split = closure(&[&declarations, &first, &second]);
    let verdict_split = verdict(Target::OwlDl, split).await;
    assert!(verdict_split.is_member(), "{verdict_split:?}");
    assert_eq!(verdict_split.report().documents(), 3);

    let merged = [edge(1, 2), edge(2, 3), edge(3, 1)];
    let (verdict, sink) = scan(Target::OwlDl, closure(&[&declarations, &merged])).await;
    assert_eq!(violated(&verdict), [CheckKind::AnonymousIndividualGraph]);
    let site = Site::Axiom {
        document: DocumentId::new(1),
        position: owl_profile_validator::AxiomPosition::new(3),
    };
    assert_eq!(sink.seen, [(CheckKind::AnonymousIndividualGraph, site)]);
}

#[tokio::test]
async fn ontology_annotations_are_checked_with_their_document() {
    let second = DocumentId::new(1);
    let mut items = closure(&[&taxonomy(), &[]]);
    items.push(ClosureItem::ontology_annotation(
        second,
        note(OwlLiteral::string("fine")),
    ));
    items.push(ClosureItem::ontology_annotation(
        second,
        note(double("1.5")),
    ));
    // EL and QL have no `xsd:double`; RL and OWL 2 DL do.
    for target in [EL, QL] {
        let (verdict, sink) = scan(target, items.clone()).await;
        assert_eq!(
            violated(&verdict),
            [CheckKind::OntologyAnnotationLiteralDatatypes]
        );
        let [
            (
                _,
                Site::OntologyAnnotation {
                    document,
                    annotation,
                },
            ),
        ] = sink.seen[..]
        else {
            panic!("{:?}", sink.seen);
        };
        assert_eq!((document, annotation.ordinal()), (second, 1));
    }
    for target in [RL, Target::OwlDl] {
        assert!(verdict(target, items.clone()).await.is_member(), "{target}");
    }

    items.push(ClosureItem::ontology_annotation(
        second,
        note(double("one")),
    ));
    let verdict = verdict(Target::OwlDl, items).await;
    assert_eq!(
        violated(&verdict),
        [CheckKind::OntologyAnnotationLiteralLexicalForms]
    );
}

#[tokio::test]
async fn an_anonymous_individual_in_an_ontology_annotation_is_outside_el_and_ql() {
    let annotation = Annotation::new(iri("urn:note"), AnnotationValue::AnonymousIndividual(7));
    let mut items = closure(&[&taxonomy()]);
    items.push(ClosureItem::ontology_annotation(
        DocumentId::new(0),
        annotation,
    ));
    for target in [EL, QL] {
        assert_eq!(
            violated(&verdict(target, items.clone()).await),
            [CheckKind::OntologyAnnotationAnonymousIndividuals]
        );
    }
    assert!(verdict(RL, items).await.is_member());
}

#[tokio::test]
async fn a_reserved_ontology_iri_is_reported_at_the_ontology_header() {
    let reserved = OntologyId::named(iri("http://www.w3.org/2002/07/owl#Thing"));
    let items = vec![ClosureItem::ontology(DocumentId::new(0), reserved)];
    let (verdict, sink) = scan(Target::OwlDl, items).await;
    assert!(matches!(verdict, Verdict::NonMember(_)));
    assert_eq!(
        sink.seen,
        [(
            CheckKind::ReservedOntologyIri,
            Site::Ontology(DocumentId::new(0))
        )]
    );
}

async fn input_error(items: Vec<Item>) -> ClosureInputError {
    let source = stream::iter(items.into_iter().map(Ok::<_, Infallible>));
    match MembershipScan::new(EL, CheckBudget::UNLIMITED)
        .scan(source, &mut DiscardViolations)
        .await
    {
        Err(MembershipError::Input(error)) => error,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn items_must_follow_the_header_of_their_document() {
    let document = DocumentId::new(0);
    let orphan = vec![ClosureItem::axiom(document, declare_class("urn:A"))];
    assert_eq!(
        input_error(orphan).await,
        ClosureInputError::MissingOntologyHeader { document }
    );
    assert_eq!(
        input_error(vec![header(0), header(0)]).await,
        ClosureInputError::RepeatedOntologyHeader { document }
    );
    let reopened = ClosureInputError::Reopened(ReopenedDocument { document });
    let again = vec![header(0), header(1), header(0)];
    assert_eq!(input_error(again).await, reopened);
    let late = vec![
        header(0),
        header(1),
        ClosureItem::axiom(document, declare_class("urn:A")),
    ];
    assert_eq!(input_error(late).await, reopened);
}

#[derive(Debug, PartialEq, Eq)]
struct SourceFailed;

#[tokio::test]
async fn a_failing_source_ends_the_scan_without_a_verdict() {
    let source = stream::iter([Ok(header(0)), Err(SourceFailed)]);
    let outcome = MembershipScan::<u32>::new(EL, CheckBudget::UNLIMITED)
        .scan(source, &mut DiscardViolations)
        .await;
    assert_eq!(outcome, Err(MembershipError::Source(SourceFailed)));
}

#[tokio::test]
async fn a_sink_can_stop_the_scan_at_the_first_violation() {
    let pulled = AtomicUsize::new(0);
    let symmetric = Axiom::symmetric_object_property(property("urn:p"));
    let items = std::iter::once(header(0)).chain(
        std::iter::repeat(symmetric).map(|axiom| ClosureItem::axiom(DocumentId::new(0), axiom)),
    );
    let source = stream::iter(items).map(|item: Item| {
        assert!(
            pulled.fetch_add(1, Ordering::Relaxed) < 2,
            "pulled past the stop"
        );
        Ok::<_, Infallible>(item)
    });
    let verdict = MembershipScan::new(EL, CheckBudget::UNLIMITED)
        .scan(source, &mut StopAtFirstViolation)
        .await
        .unwrap();
    let Verdict::NonMember(report) = verdict else {
        panic!("{verdict:?}");
    };
    assert_eq!(pulled.load(Ordering::Relaxed), 2);
    // The checks that had not finished say so instead of claiming a pass.
    assert_eq!(
        report.outcome(CheckKind::EntityDeclarationCoverage),
        CheckOutcome::Undecided(UndecidedReason::Stopped)
    );
}

#[tokio::test]
async fn every_check_a_target_runs_reaches_an_outcome() {
    // One of each kind of item, so every dispatch of the scan is exercised.
    let mut items = closure(&[&taxonomy()]);
    items.push(ClosureItem::ontology_annotation(
        DocumentId::new(0),
        note(OwlLiteral::string("fine")),
    ));
    for target in Target::ALL {
        let verdict = verdict(target, items.clone()).await;
        assert!(verdict.is_member(), "{target}: {verdict:?}");
        for (check, outcome) in verdict.report().outcomes() {
            assert_eq!(
                outcome == CheckOutcome::Passed,
                check.runs_for(target),
                "{target}: {check:?} ended as {outcome:?}"
            );
        }
    }
}
