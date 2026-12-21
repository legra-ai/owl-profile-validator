//! The verdict a caller would assemble by hand: every public check called
//! on its own, one after the other.

use std::collections::BTreeSet;

use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, AnonymousIndividualForest, AnonymousIndividualGraph,
    AnonymousOperands, Applicability, CheckKind, ClosureCheck, DatatypeAdmission,
    DatatypeDefinitionOrder, DatatypeDefinitions, DeclarationDisjointness, DefinedDatatypeUses,
    DocumentId, ElChainRanges, EntityDeclarationCoverage, Profile, PropertyHierarchyRegularity,
    ReservedDeclarations, ScopedAxiom, SimpleObjectProperties, Target, Verdict,
    check_annotation_anonymous_individuals, check_assertion_individuals, check_axiom_data_ranges,
    check_axiom_form, check_axiom_literal_datatypes, check_axiom_literal_lexical_forms,
    check_datatype_declaration, check_el_axiom_object_properties, check_el_class_expressions,
    check_ontology_annotation_anonymous_individuals, check_ontology_annotation_datatype_admission,
    check_ontology_annotation_literal_datatypes, check_ontology_annotation_literal_lexical_forms,
    check_ontology_annotation_reserved_properties, check_ql_class_positions,
    check_reserved_ontology_iri, check_rl_class_positions, check_rl_predefined_properties,
    check_top_data_property_usage,
};
use owl_structural_model::OwlLiteral;

use crate::{
    common::{closure::Ax, scan as scan_check},
    fixtures::Document,
};

pub const BUDGET: usize = 1 << 20;

/// The names of the checks that report, collected one check at a time.
#[derive(Default)]
pub struct ByHand {
    pub violated: BTreeSet<&'static str>,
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
            let undefined =
                check_ontology_annotation_datatype_admission(&document.annotations).await;
            self.note(
                "check_ontology_annotation_datatype_admission",
                undefined.is_some(),
            );
            let reserved =
                check_ontology_annotation_reserved_properties(&document.annotations).await;
            self.note(
                "check_ontology_annotation_reserved_properties",
                reserved.is_some(),
            );
        }
        for axiom in &axioms {
            let ill_typed = check_axiom_literal_lexical_forms(axiom).await.unwrap();
            self.note("check_axiom_literal_lexical_forms", ill_typed.is_some());
            let top = check_top_data_property_usage(axiom).await;
            self.note("check_top_data_property_usage", top.is_some());
        }
        self.axiom_closure(&axioms).await;
        let b = BUDGET;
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

    /// The closure-wide OWL 2 DL checks that need no document scope.
    async fn axiom_closure(&mut self, axioms: &[Ax]) {
        let b = BUDGET;
        self.closure("ReservedDeclarations", ReservedDeclarations::new(b), axioms)
            .await;
        self.closure(
            "DeclarationDisjointness",
            DeclarationDisjointness::new(b),
            axioms,
        )
        .await;
        self.closure(
            "EntityDeclarationCoverage",
            EntityDeclarationCoverage::new(b),
            axioms,
        )
        .await;
        self.closure(
            "AnnotationPropertyDeclarationCoverage",
            AnnotationPropertyDeclarationCoverage::new(b),
            axioms,
        )
        .await;
        self.closure("DatatypeAdmission", DatatypeAdmission::new(b), axioms)
            .await;
        self.closure("DatatypeDefinitions", DatatypeDefinitions::new(b), axioms)
            .await;
        self.closure(
            "DatatypeDefinitionOrder",
            DatatypeDefinitionOrder::new(b),
            axioms,
        )
        .await;
        self.closure("DefinedDatatypeUses", DefinedDatatypeUses::new(b), axioms)
            .await;
        self.closure(
            "SimpleObjectProperties",
            SimpleObjectProperties::new(b),
            axioms,
        )
        .await;
        self.closure(
            "PropertyHierarchyRegularity",
            PropertyHierarchyRegularity::new(b),
            axioms,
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

    pub async fn assemble(target: Target, documents: &[Document]) -> Self {
        let mut by_hand = Self::default();
        by_hand.owl_dl(documents).await;
        if let Target::Profile(profile) = target {
            by_hand.profile(profile, documents).await;
        }
        by_hand
    }

    /// The entry point does not call a covered check; it reports the
    /// covering one. Fold the hand-assembled names the same way.
    pub fn folded(&self, target: Target) -> BTreeSet<&'static str> {
        self.violated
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
}

/// The checks the entry point reports, by name.
pub fn reported(verdict: &Verdict) -> BTreeSet<&'static str> {
    verdict
        .report()
        .violated()
        .map(|(check, _)| check.name())
        .collect()
}
