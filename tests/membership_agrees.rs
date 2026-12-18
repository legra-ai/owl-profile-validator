//! The entry point reaches the verdict a caller would assemble by hand from
//! the individual checks, on a few representative closures.

mod common;

use std::collections::BTreeSet;

use common::{
    closure::{Ax, Item, class, declare_class, declare_object_property, iri, property},
    scan as scan_check,
};
use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, AnonymousIndividualForest, AnonymousIndividualGraph,
    AnonymousOperands, Applicability, CheckBudget, CheckKind, ClosureCheck, ClosureItem,
    DatatypeAdmission, DatatypeDefinitionOrder, DatatypeDefinitions, DeclarationDisjointness,
    DefinedDatatypeUses, DiscardViolations, DocumentId, ElChainRanges, EntityDeclarationCoverage,
    MembershipScan, Profile, PropertyHierarchyRegularity, ReservedDeclarations, ScopedAxiom,
    SimpleObjectProperties, Target, Verdict, check_annotation_anonymous_individuals,
    check_assertion_individuals, check_axiom_data_ranges, check_axiom_form,
    check_axiom_literal_datatypes, check_axiom_literal_lexical_forms, check_datatype_declaration,
    check_el_axiom_object_properties, check_el_class_expressions,
    check_ontology_annotation_anonymous_individuals, check_ontology_annotation_literal_datatypes,
    check_ontology_annotation_literal_lexical_forms, check_ql_class_positions,
    check_reserved_ontology_iri, check_rl_class_positions, check_rl_predefined_properties,
    check_top_data_property_usage,
};
use owl_structural_model::{
    Annotation, AnnotationValue, Axiom, ClassExpression, DataRange, Entity, Individual,
    ObjectPropertyChain, OntologyId, OwlLiteral, SubObjectPropertyExpression,
};

const BUDGET: usize = 1 << 20;

/// One ontology document of a closure.
#[derive(Clone)]
struct Document {
    id: OntologyId,
    annotations: Vec<Annotation<OwlLiteral, u32>>,
    axioms: Vec<Ax>,
}

impl Document {
    fn of(index: usize, axioms: Vec<Ax>) -> Self {
        Self {
            id: OntologyId::named(iri(&format!("urn:ontology:{index}"))),
            annotations: Vec::new(),
            axioms,
        }
    }
}

fn items(documents: &[Document]) -> Vec<Item> {
    let mut items = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let id = DocumentId::new(index);
        items.push(ClosureItem::ontology(id, document.id.clone()));
        for annotation in &document.annotations {
            items.push(ClosureItem::ontology_annotation(id, annotation.clone()));
        }
        for axiom in &document.axioms {
            items.push(ClosureItem::axiom(id, axiom.clone()));
        }
    }
    items
}

/// The names of the checks that report, collected one check at a time.
#[derive(Default)]
struct ByHand {
    violated: BTreeSet<&'static str>,
}

impl ByHand {
    fn note(&mut self, name: &'static str, violated: bool) {
        if violated {
            self.violated.insert(name);
        }
    }

    async fn closure<I, C>(&mut self, name: &'static str, check: C, items: &[I])
    where
        I: Clone + Send + Sync,
        C: ClosureCheck<I> + Send,
        C::Violation: Send,
        C::Error: Send + std::fmt::Debug,
    {
        let violation = scan_check(check, items).await.unwrap();
        self.note(name, violation.is_some());
    }

    /// The OWL 2 DL restrictions, as `docs/checks/README.md` lists them.
    async fn owl_dl(&mut self, documents: &[Document]) {
        let axioms: Vec<Ax> = documents.iter().flat_map(|d| d.axioms.clone()).collect();
        let scoped: Vec<ScopedAxiom<OwlLiteral, u32>> = documents
            .iter()
            .enumerate()
            .flat_map(|(index, document)| {
                document
                    .axioms
                    .iter()
                    .map(move |axiom| ScopedAxiom::new(DocumentId::new(index), axiom.clone()))
            })
            .collect();
        for document in documents {
            let reserved = check_reserved_ontology_iri(&document.id).await;
            self.note("check_reserved_ontology_iri", reserved.is_some());
            let ill_typed =
                check_ontology_annotation_literal_lexical_forms(&document.annotations).await;
            self.note(
                "check_ontology_annotation_literal_lexical_forms",
                ill_typed.unwrap().is_some(),
            );
        }
        for axiom in &axioms {
            let ill_typed = check_axiom_literal_lexical_forms(axiom).await.unwrap();
            self.note("check_axiom_literal_lexical_forms", ill_typed.is_some());
            let top = check_top_data_property_usage(axiom).await;
            self.note("check_top_data_property_usage", top.is_some());
        }
        let b = BUDGET;
        self.closure(
            "ReservedDeclarations",
            ReservedDeclarations::new(b),
            &axioms,
        )
        .await;
        self.closure(
            "DeclarationDisjointness",
            DeclarationDisjointness::new(b),
            &axioms,
        )
        .await;
        self.closure(
            "EntityDeclarationCoverage",
            EntityDeclarationCoverage::new(b),
            &axioms,
        )
        .await;
        self.closure(
            "AnnotationPropertyDeclarationCoverage",
            AnnotationPropertyDeclarationCoverage::new(b),
            &axioms,
        )
        .await;
        self.closure("DatatypeAdmission", DatatypeAdmission::new(b), &axioms)
            .await;
        self.closure("DatatypeDefinitions", DatatypeDefinitions::new(b), &axioms)
            .await;
        self.closure(
            "DatatypeDefinitionOrder",
            DatatypeDefinitionOrder::new(b),
            &axioms,
        )
        .await;
        self.closure("DefinedDatatypeUses", DefinedDatatypeUses::new(b), &axioms)
            .await;
        self.closure(
            "SimpleObjectProperties",
            SimpleObjectProperties::new(b),
            &axioms,
        )
        .await;
        self.closure(
            "PropertyHierarchyRegularity",
            PropertyHierarchyRegularity::new(b),
            &axioms,
        )
        .await;
        self.closure("AnonymousOperands", AnonymousOperands::new(b), &scoped)
            .await;
        self.closure(
            "AnonymousIndividualForest",
            AnonymousIndividualForest::new(b),
            &scoped,
        )
        .await;
        self.closure(
            "AnonymousIndividualGraph",
            AnonymousIndividualGraph::new(b),
            &scoped,
        )
        .await;
    }

    /// The rules of one profile on top of OWL 2 DL.
    async fn profile(&mut self, profile: Profile, documents: &[Document]) {
        let axioms: Vec<Ax> = documents.iter().flat_map(|d| d.axioms.clone()).collect();
        for document in documents {
            let annotations = &document.annotations;
            let datatypes = check_ontology_annotation_literal_datatypes(profile, annotations).await;
            self.note(
                "check_ontology_annotation_literal_datatypes",
                datatypes.is_some(),
            );
            let anonymous =
                check_ontology_annotation_anonymous_individuals(profile, annotations).await;
            self.note(
                "check_ontology_annotation_anonymous_individuals",
                anonymous.is_some(),
            );
        }
        for axiom in &axioms {
            let form = check_axiom_form(profile, axiom).await;
            self.note("check_axiom_form", form.is_some());
            let ranges = check_axiom_data_ranges(profile, axiom).await;
            self.note("check_axiom_data_ranges", ranges.is_some());
            let declaration = check_datatype_declaration(profile, axiom).await;
            self.note("check_datatype_declaration", declaration.is_some());
            let literals = check_axiom_literal_datatypes(profile, axiom).await;
            self.note("check_axiom_literal_datatypes", literals.is_some());
            let individuals = check_assertion_individuals(profile, axiom).await;
            self.note("check_assertion_individuals", individuals.is_some());
            let anonymous = check_annotation_anonymous_individuals(profile, axiom).await;
            self.note(
                "check_annotation_anonymous_individuals",
                anonymous.is_some(),
            );
            match profile {
                Profile::El => {
                    let classes = check_el_class_expressions(axiom).await;
                    self.note("check_el_class_expressions", classes.is_some());
                    let properties = check_el_axiom_object_properties(axiom).await;
                    self.note("check_el_axiom_object_properties", properties.is_some());
                }
                Profile::Ql => {
                    let classes = check_ql_class_positions(axiom).await;
                    self.note("check_ql_class_positions", classes.is_some());
                }
                Profile::Rl => {
                    let classes = check_rl_class_positions(axiom).await;
                    self.note("check_rl_class_positions", classes.is_some());
                    let properties = check_rl_predefined_properties(axiom).await;
                    self.note("check_rl_predefined_properties", properties.is_some());
                }
            }
        }
        if profile == Profile::El {
            self.closure("ElChainRanges", ElChainRanges::new(BUDGET), &axioms)
                .await;
        }
    }

    async fn assemble(target: Target, documents: &[Document]) -> Self {
        let mut by_hand = Self::default();
        by_hand.owl_dl(documents).await;
        if let Target::Profile(profile) = target {
            by_hand.profile(profile, documents).await;
        }
        by_hand
    }
}

/// The checks the entry point reports, by name.
fn reported(verdict: &Verdict) -> BTreeSet<&'static str> {
    verdict
        .report()
        .violated()
        .map(|(check, _)| check.name())
        .collect()
}

/// The entry point does not call a covered check; it reports the covering
/// one. Fold the hand-assembled names the same way.
fn folded(target: Target, names: &BTreeSet<&'static str>) -> BTreeSet<&'static str> {
    names
        .iter()
        .map(|name| {
            let check = CheckKind::ALL
                .into_iter()
                .find(|check| check.name() == *name)
                .unwrap();
            match check.applicability(target) {
                Applicability::CoveredBy(other) => other.name(),
                _ => check.name(),
            }
        })
        .collect()
}

async fn assert_agreement(label: &str, documents: &[Document], expect_members: &[Target]) {
    for target in Target::ALL {
        let by_hand = ByHand::assemble(target, documents).await;
        let source = futures_util::stream::iter(
            items(documents)
                .into_iter()
                .map(Ok::<_, std::convert::Infallible>),
        );
        let verdict = MembershipScan::new(target, CheckBudget::new(BUDGET))
            .scan(source, &mut DiscardViolations)
            .await
            .unwrap();
        assert!(
            !matches!(verdict, Verdict::Undecided(_)),
            "{label}, {target}: {verdict:?}"
        );
        assert_eq!(
            verdict.is_member(),
            by_hand.violated.is_empty(),
            "{label}, {target}: by hand {:?}",
            by_hand.violated
        );
        assert_eq!(
            reported(&verdict),
            folded(target, &by_hand.violated),
            "{label}, {target}"
        );
        assert_eq!(
            verdict.is_member(),
            expect_members.contains(&target),
            "{label}, {target}"
        );
    }
}

fn taxonomy() -> Vec<Ax> {
    vec![
        declare_class("urn:A"),
        declare_class("urn:B"),
        declare_object_property("urn:p"),
        declare_object_property("urn:q"),
        declare_object_property("urn:r"),
        Axiom::declaration(Entity::data_property(iri("urn:d"))),
        Axiom::declaration(Entity::named_individual(iri("urn:i"))),
        Axiom::sub_class_of(class("urn:A"), class("urn:B")),
    ]
}

fn with(extra: impl IntoIterator<Item = Ax>) -> Vec<Ax> {
    let mut axioms = taxonomy();
    axioms.extend(extra);
    axioms
}

fn typed(lexical: &str, datatype: &str) -> OwlLiteral {
    OwlLiteral::typed(
        lexical,
        iri(&format!("http://www.w3.org/2001/XMLSchema#{datatype}")),
    )
    .unwrap()
}

fn edge(left: u32, right: u32) -> Ax {
    Axiom::object_property_assertion(
        property("urn:p"),
        Individual::Anonymous(left),
        Individual::Anonymous(right),
    )
}

const RL: Target = Target::Profile(Profile::Rl);

#[tokio::test]
async fn a_clean_taxonomy() {
    let documents = [Document::of(0, taxonomy())];
    assert_agreement("taxonomy", &documents, &Target::ALL).await;
}

#[tokio::test]
async fn profile_grammar_violations() {
    let universal = ClassExpression::object_all_values_from(property("urn:p"), class("urn:B"));
    let documents = [Document::of(
        0,
        with([
            Axiom::symmetric_object_property(property("urn:p")),
            Axiom::transitive_object_property(property("urn:q")),
            Axiom::reflexive_object_property(property("urn:r")),
            Axiom::sub_class_of(class("urn:A"), universal),
        ]),
    )];
    assert_agreement("grammar", &documents, &[Target::OwlDl]).await;
}

#[tokio::test]
async fn datatypes_and_literals() {
    let individual = || Individual::Named(iri("urn:i"));
    let rl_only = [Document::of(
        0,
        with([Axiom::data_property_assertion(
            iri("urn:d"),
            individual(),
            typed("1.5", "double"),
        )]),
    )];
    assert_agreement("xsd:double", &rl_only, &[Target::OwlDl, RL]).await;

    let integer = DataRange::Datatype(iri("http://www.w3.org/2001/XMLSchema#integer"));
    let broken = [Document::of(
        0,
        with([
            Axiom::data_property_assertion(iri("urn:d"), individual(), typed("one", "integer")),
            Axiom::datatype_definition(iri("urn:Undeclared"), integer),
        ]),
    )];
    assert_agreement("ill-typed literal", &broken, &[]).await;
}

#[tokio::test]
async fn property_hierarchy_and_chains() {
    let chain = ObjectPropertyChain::try_new(vec![property("urn:p"), property("urn:q")]).unwrap();
    let documents = [Document::of(
        0,
        with([
            Axiom::sub_object_property_of(
                SubObjectPropertyExpression::Chain(chain),
                property("urn:r"),
            ),
            Axiom::object_property_range(property("urn:r"), class("urn:A")),
            Axiom::functional_object_property(property("urn:r")),
        ]),
    )];
    assert_agreement("chains", &documents, &[]).await;
}

#[tokio::test]
async fn several_documents_with_anonymous_individuals_and_ontology_annotations() {
    let split = [
        Document::of(0, taxonomy()),
        Document::of(1, vec![edge(1, 2), edge(2, 3)]),
        Document::of(2, vec![edge(3, 1)]),
    ];
    assert_agreement("split forest", &split, &[Target::OwlDl, RL]).await;

    let cyclic = [
        Document::of(0, taxonomy()),
        Document::of(1, vec![edge(1, 2), edge(2, 3), edge(3, 1)]),
    ];
    assert_agreement("cycle", &cyclic, &[]).await;

    let mut annotated = Document::of(0, taxonomy());
    annotated.annotations = vec![
        Annotation::new(
            iri("urn:note"),
            AnnotationValue::Literal(typed("1.5", "double")),
        ),
        Annotation::new(iri("urn:note"), AnnotationValue::AnonymousIndividual(4)),
    ];
    assert_agreement("ontology annotations", &[annotated], &[Target::OwlDl, RL]).await;
}
