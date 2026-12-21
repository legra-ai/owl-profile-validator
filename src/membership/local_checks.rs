//! The checks that judge one item at a time: an ontology header, an ontology
//! annotation or an axiom.
//!
//! Each dispatch names every [`CheckKind`] without a wildcard, so a new check
//! does not compile until it has been placed.

use owl_structural_model::{Annotation, Axiom, OntologyId, OwlLiteral};

use crate::{
    Profile, check_annotation_anonymous_individuals, check_assertion_individuals,
    check_axiom_data_ranges, check_axiom_form, check_axiom_literal_datatypes,
    check_axiom_literal_lexical_forms, check_datatype_declaration,
    check_el_axiom_object_properties, check_el_class_expressions,
    check_ontology_annotation_anonymous_individuals, check_ontology_annotation_datatype_admission,
    check_ontology_annotation_literal_datatypes, check_ontology_annotation_literal_lexical_forms,
    check_ontology_annotation_reserved_properties, check_ql_class_positions,
    check_reserved_ontology_iri, check_rl_class_positions, check_rl_predefined_properties,
    check_top_data_property_usage,
    membership::{check_kind::CheckKind, violation::Evidence},
};

/// What one check found in one item.
pub(super) enum Finding<'a, B> {
    /// Nothing wrong under this check's rule.
    Clean,
    /// The first violation in the item.
    Violation(Evidence<'a, B>),
    /// A literal beyond the lexical validator's limits.
    LiteralBeyondLimits,
    /// The check does not judge this kind of item, or needs a profile and
    /// was given none.
    NotExecuted,
}

impl<'a, B> Finding<'a, B> {
    fn of<V>(found: Option<V>, evidence: impl FnOnce(V) -> Evidence<'a, B>) -> Self {
        found.map_or(Self::Clean, |violation| {
            Self::Violation(evidence(violation))
        })
    }
}

impl CheckKind {
    /// Judge the header of one ontology document.
    pub(super) async fn judge_ontology<B: 'static>(self, id: &OntologyId) -> Finding<'static, B> {
        match self {
            Self::ReservedOntologyIri => Finding::of(
                check_reserved_ontology_iri(id).await,
                Evidence::ReservedOntologyIri,
            ),
            Self::AxiomForm
            | Self::ElClassExpressions
            | Self::ElAxiomObjectProperties
            | Self::ElChainRanges
            | Self::QlClassPositions
            | Self::RlClassPositions
            | Self::RlPredefinedProperties
            | Self::DataRange
            | Self::AxiomDataRanges
            | Self::DatatypeDeclaration
            | Self::AxiomLiteralDatatypes
            | Self::OntologyAnnotationLiteralDatatypes
            | Self::AssertionIndividuals
            | Self::AnnotationAnonymousIndividuals
            | Self::OntologyAnnotationAnonymousIndividuals
            | Self::AxiomLiteralLexicalForms
            | Self::OntologyAnnotationLiteralLexicalForms
            | Self::OntologyAnnotationDatatypeAdmission
            | Self::OntologyAnnotationReservedProperties
            | Self::TopDataPropertyUsage
            | Self::ReservedEntity
            | Self::ReservedDeclarations
            | Self::DeclarationDisjointness
            | Self::EntityDeclarationCoverage
            | Self::AnnotationPropertyDeclarationCoverage
            | Self::DatatypeAdmission
            | Self::DatatypeDefinitions
            | Self::DatatypeDefinitionOrder
            | Self::DefinedDatatypeUses
            | Self::SimpleObjectProperties
            | Self::PropertyHierarchyRegularity
            | Self::AnonymousOperands
            | Self::AnonymousIndividualForest
            | Self::AnonymousIndividualGraph => Finding::NotExecuted,
        }
    }

    /// Judge one ontology annotation, nested annotations included, under
    /// the rule of `profile` where the check has one per profile.
    pub(super) async fn judge_ontology_annotation<B: Send + Sync>(
        self,
        profile: Option<Profile>,
        annotation: &Annotation<OwlLiteral, B>,
    ) -> Finding<'_, B> {
        let annotations = std::slice::from_ref(annotation);
        match (self, profile) {
            (Self::OntologyAnnotationLiteralDatatypes, Some(profile)) => Finding::of(
                check_ontology_annotation_literal_datatypes(profile, annotations).await,
                Evidence::OntologyAnnotationLiteralDatatypes,
            ),
            (Self::OntologyAnnotationAnonymousIndividuals, Some(profile)) => Finding::of(
                check_ontology_annotation_anonymous_individuals(profile, annotations).await,
                Evidence::OntologyAnnotationAnonymousIndividuals,
            ),
            (Self::OntologyAnnotationLiteralLexicalForms, _) => {
                match check_ontology_annotation_literal_lexical_forms(annotations).await {
                    Ok(found) => {
                        Finding::of(found, Evidence::OntologyAnnotationLiteralLexicalForms)
                    }
                    Err(_) => Finding::LiteralBeyondLimits,
                }
            }
            (Self::OntologyAnnotationDatatypeAdmission, _) => Finding::of(
                check_ontology_annotation_datatype_admission(annotations).await,
                Evidence::OntologyAnnotationDatatypeAdmission,
            ),
            (Self::OntologyAnnotationReservedProperties, _) => Finding::of(
                check_ontology_annotation_reserved_properties(annotations).await,
                Evidence::OntologyAnnotationReservedProperties,
            ),
            (
                Self::OntologyAnnotationLiteralDatatypes
                | Self::OntologyAnnotationAnonymousIndividuals,
                None,
            )
            | (
                Self::AxiomForm
                | Self::ElClassExpressions
                | Self::ElAxiomObjectProperties
                | Self::ElChainRanges
                | Self::QlClassPositions
                | Self::RlClassPositions
                | Self::RlPredefinedProperties
                | Self::DataRange
                | Self::AxiomDataRanges
                | Self::DatatypeDeclaration
                | Self::AxiomLiteralDatatypes
                | Self::AssertionIndividuals
                | Self::AnnotationAnonymousIndividuals
                | Self::AxiomLiteralLexicalForms
                | Self::TopDataPropertyUsage
                | Self::ReservedOntologyIri
                | Self::ReservedEntity
                | Self::ReservedDeclarations
                | Self::DeclarationDisjointness
                | Self::EntityDeclarationCoverage
                | Self::AnnotationPropertyDeclarationCoverage
                | Self::DatatypeAdmission
                | Self::DatatypeDefinitions
                | Self::DatatypeDefinitionOrder
                | Self::DefinedDatatypeUses
                | Self::SimpleObjectProperties
                | Self::PropertyHierarchyRegularity
                | Self::AnonymousOperands
                | Self::AnonymousIndividualForest
                | Self::AnonymousIndividualGraph,
                _,
            ) => Finding::NotExecuted,
        }
    }

    /// Judge one axiom on its own, under the rule of `profile` where the
    /// check has one per profile.
    pub(super) async fn judge_axiom<B: Send + Sync>(
        self,
        profile: Option<Profile>,
        axiom: &Axiom<OwlLiteral, B>,
    ) -> Finding<'_, B> {
        match (self, profile) {
            (Self::AxiomForm, Some(profile)) => {
                Finding::of(check_axiom_form(profile, axiom).await, Evidence::AxiomForm)
            }
            (Self::AxiomDataRanges, Some(profile)) => Finding::of(
                check_axiom_data_ranges(profile, axiom).await,
                Evidence::AxiomDataRanges,
            ),
            (Self::DatatypeDeclaration, Some(profile)) => Finding::of(
                check_datatype_declaration(profile, axiom).await,
                Evidence::DatatypeDeclaration,
            ),
            (Self::AxiomLiteralDatatypes, Some(profile)) => Finding::of(
                check_axiom_literal_datatypes(profile, axiom).await,
                Evidence::AxiomLiteralDatatypes,
            ),
            (Self::AssertionIndividuals, Some(profile)) => Finding::of(
                check_assertion_individuals(profile, axiom).await,
                Evidence::AssertionIndividuals,
            ),
            (Self::AnnotationAnonymousIndividuals, Some(profile)) => Finding::of(
                check_annotation_anonymous_individuals(profile, axiom).await,
                Evidence::AnnotationAnonymousIndividuals,
            ),
            (Self::ElClassExpressions, _) => Finding::of(
                check_el_class_expressions(axiom).await,
                Evidence::ElClassExpressions,
            ),
            (Self::ElAxiomObjectProperties, _) => Finding::of(
                check_el_axiom_object_properties(axiom).await,
                Evidence::ElAxiomObjectProperties,
            ),
            (Self::QlClassPositions, _) => Finding::of(
                check_ql_class_positions(axiom).await,
                Evidence::QlClassPositions,
            ),
            (Self::RlClassPositions, _) => Finding::of(
                check_rl_class_positions(axiom).await,
                Evidence::RlClassPositions,
            ),
            (Self::RlPredefinedProperties, _) => Finding::of(
                check_rl_predefined_properties(axiom).await,
                Evidence::RlPredefinedProperties,
            ),
            (Self::TopDataPropertyUsage, _) => Finding::of(
                check_top_data_property_usage(axiom).await,
                Evidence::TopDataPropertyUsage,
            ),
            (Self::AxiomLiteralLexicalForms, _) => {
                match check_axiom_literal_lexical_forms(axiom).await {
                    Ok(found) => Finding::of(found, Evidence::AxiomLiteralLexicalForms),
                    Err(_) => Finding::LiteralBeyondLimits,
                }
            }
            (
                Self::AxiomForm
                | Self::AxiomDataRanges
                | Self::DatatypeDeclaration
                | Self::AxiomLiteralDatatypes
                | Self::AssertionIndividuals
                | Self::AnnotationAnonymousIndividuals,
                None,
            )
            | (
                Self::ElChainRanges
                | Self::DataRange
                | Self::OntologyAnnotationLiteralDatatypes
                | Self::OntologyAnnotationAnonymousIndividuals
                | Self::OntologyAnnotationLiteralLexicalForms
                | Self::OntologyAnnotationDatatypeAdmission
                | Self::OntologyAnnotationReservedProperties
                | Self::ReservedOntologyIri
                | Self::ReservedEntity
                | Self::ReservedDeclarations
                | Self::DeclarationDisjointness
                | Self::EntityDeclarationCoverage
                | Self::AnnotationPropertyDeclarationCoverage
                | Self::DatatypeAdmission
                | Self::DatatypeDefinitions
                | Self::DatatypeDefinitionOrder
                | Self::DefinedDatatypeUses
                | Self::SimpleObjectProperties
                | Self::PropertyHierarchyRegularity
                | Self::AnonymousOperands
                | Self::AnonymousIndividualForest
                | Self::AnonymousIndividualGraph,
                _,
            ) => Finding::NotExecuted,
        }
    }
}
