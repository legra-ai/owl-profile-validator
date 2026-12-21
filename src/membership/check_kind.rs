//! The registry of every public check of the crate, and which target runs it.
//!
//! This is the one place that says which checks make up each [`Target`]. The
//! membership scan, the per-check table in `docs/checks/README.md` and the
//! completeness test in `tests/check_registry.rs` all derive from it.

use crate::{Profile, membership::target::Target};

/// One public check of this crate: a `check_…` function or a
/// [`ClosureCheck`](crate::ClosureCheck) type.
///
/// The enum is exhaustive on purpose. Adding a check means adding a variant,
/// and the compiler then demands its [`name`](Self::name),
/// [`scope`](Self::scope), [`subject`](Self::subject) and
/// [`applicability`](Self::applicability), and a decision in every dispatch
/// of the membership scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CheckKind {
    /// [`check_axiom_form`](crate::check_axiom_form).
    AxiomForm,
    /// [`check_el_class_expressions`](crate::check_el_class_expressions).
    ElClassExpressions,
    /// [`check_el_axiom_object_properties`](crate::check_el_axiom_object_properties).
    ElAxiomObjectProperties,
    /// [`ElChainRanges`](crate::ElChainRanges).
    ElChainRanges,
    /// [`check_ql_class_positions`](crate::check_ql_class_positions).
    QlClassPositions,
    /// [`check_rl_class_positions`](crate::check_rl_class_positions).
    RlClassPositions,
    /// [`check_rl_predefined_properties`](crate::check_rl_predefined_properties).
    RlPredefinedProperties,
    /// [`check_data_range`](crate::check_data_range).
    DataRange,
    /// [`check_axiom_data_ranges`](crate::check_axiom_data_ranges).
    AxiomDataRanges,
    /// [`check_datatype_declaration`](crate::check_datatype_declaration).
    DatatypeDeclaration,
    /// [`check_axiom_literal_datatypes`](crate::check_axiom_literal_datatypes).
    AxiomLiteralDatatypes,
    /// [`check_ontology_annotation_literal_datatypes`](crate::check_ontology_annotation_literal_datatypes).
    OntologyAnnotationLiteralDatatypes,
    /// [`check_assertion_individuals`](crate::check_assertion_individuals).
    AssertionIndividuals,
    /// [`check_annotation_anonymous_individuals`](crate::check_annotation_anonymous_individuals).
    AnnotationAnonymousIndividuals,
    /// [`check_ontology_annotation_anonymous_individuals`](crate::check_ontology_annotation_anonymous_individuals).
    OntologyAnnotationAnonymousIndividuals,
    /// [`check_axiom_literal_lexical_forms`](crate::check_axiom_literal_lexical_forms).
    AxiomLiteralLexicalForms,
    /// [`check_ontology_annotation_literal_lexical_forms`](crate::check_ontology_annotation_literal_lexical_forms).
    OntologyAnnotationLiteralLexicalForms,
    /// [`check_ontology_annotation_datatype_admission`](crate::check_ontology_annotation_datatype_admission).
    OntologyAnnotationDatatypeAdmission,
    /// [`check_ontology_annotation_reserved_properties`](crate::check_ontology_annotation_reserved_properties).
    OntologyAnnotationReservedProperties,
    /// [`check_top_data_property_usage`](crate::check_top_data_property_usage).
    TopDataPropertyUsage,
    /// [`check_reserved_ontology_iri`](crate::check_reserved_ontology_iri).
    ReservedOntologyIri,
    /// [`check_reserved_entity`](crate::check_reserved_entity).
    ReservedEntity,
    /// [`ReservedDeclarations`](crate::ReservedDeclarations).
    ReservedDeclarations,
    /// [`DeclarationDisjointness`](crate::DeclarationDisjointness).
    DeclarationDisjointness,
    /// [`EntityDeclarationCoverage`](crate::EntityDeclarationCoverage).
    EntityDeclarationCoverage,
    /// [`AnnotationPropertyDeclarationCoverage`](crate::AnnotationPropertyDeclarationCoverage).
    AnnotationPropertyDeclarationCoverage,
    /// [`DatatypeAdmission`](crate::DatatypeAdmission).
    DatatypeAdmission,
    /// [`DatatypeDefinitions`](crate::DatatypeDefinitions).
    DatatypeDefinitions,
    /// [`DatatypeDefinitionOrder`](crate::DatatypeDefinitionOrder).
    DatatypeDefinitionOrder,
    /// [`DefinedDatatypeUses`](crate::DefinedDatatypeUses).
    DefinedDatatypeUses,
    /// [`SimpleObjectProperties`](crate::SimpleObjectProperties).
    SimpleObjectProperties,
    /// [`PropertyHierarchyRegularity`](crate::PropertyHierarchyRegularity).
    PropertyHierarchyRegularity,
    /// [`AnonymousOperands`](crate::AnonymousOperands).
    AnonymousOperands,
    /// [`AnonymousIndividualForest`](crate::AnonymousIndividualForest).
    AnonymousIndividualForest,
    /// [`AnonymousIndividualGraph`](crate::AnonymousIndividualGraph).
    AnonymousIndividualGraph,
}

/// The rule set a check belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckScope {
    /// An OWL 2 DL restriction of the Structural Specification. Every target
    /// includes it.
    OwlDl,
    /// A rule of the OWL 2 Profiles document, on top of OWL 2 DL.
    ProfileGrammar,
}

/// What a check looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckSubject {
    /// The ontology and version IRI of one ontology document.
    OntologyHeader,
    /// One annotation of an ontology (not of an axiom).
    OntologyAnnotation,
    /// One axiom at a time.
    Axiom,
    /// The whole imports closure, one axiom at a time.
    Closure,
    /// One operand that a caller has taken out of an axiom itself.
    Operand,
}

/// Whether a target's membership scan runs a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Applicability {
    /// The scan runs the check, and a positive verdict needs it to pass.
    Runs,
    /// The scan does not call the check because another check it runs
    /// applies the same rule to every place this one could be called on.
    CoveredBy(CheckKind),
    /// The rule is not part of the target.
    NotApplicable,
}

impl CheckKind {
    /// How many checks the crate has.
    pub const COUNT: usize = 35;

    /// Every check, grouped as in the documentation: the profile rules
    /// first, then the OWL 2 DL rules.
    pub const ALL: [Self; Self::COUNT] = [
        Self::AxiomForm,
        Self::ElClassExpressions,
        Self::ElAxiomObjectProperties,
        Self::ElChainRanges,
        Self::QlClassPositions,
        Self::RlClassPositions,
        Self::RlPredefinedProperties,
        Self::DataRange,
        Self::AxiomDataRanges,
        Self::DatatypeDeclaration,
        Self::AxiomLiteralDatatypes,
        Self::OntologyAnnotationLiteralDatatypes,
        Self::AssertionIndividuals,
        Self::AnnotationAnonymousIndividuals,
        Self::OntologyAnnotationAnonymousIndividuals,
        Self::AxiomLiteralLexicalForms,
        Self::OntologyAnnotationLiteralLexicalForms,
        Self::OntologyAnnotationDatatypeAdmission,
        Self::OntologyAnnotationReservedProperties,
        Self::TopDataPropertyUsage,
        Self::ReservedOntologyIri,
        Self::ReservedEntity,
        Self::ReservedDeclarations,
        Self::DeclarationDisjointness,
        Self::EntityDeclarationCoverage,
        Self::AnnotationPropertyDeclarationCoverage,
        Self::DatatypeAdmission,
        Self::DatatypeDefinitions,
        Self::DatatypeDefinitionOrder,
        Self::DefinedDatatypeUses,
        Self::SimpleObjectProperties,
        Self::PropertyHierarchyRegularity,
        Self::AnonymousOperands,
        Self::AnonymousIndividualForest,
        Self::AnonymousIndividualGraph,
    ];

    /// The name of the public function or type that implements the check.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AxiomForm => "check_axiom_form",
            Self::ElClassExpressions => "check_el_class_expressions",
            Self::ElAxiomObjectProperties => "check_el_axiom_object_properties",
            Self::ElChainRanges => "ElChainRanges",
            Self::QlClassPositions => "check_ql_class_positions",
            Self::RlClassPositions => "check_rl_class_positions",
            Self::RlPredefinedProperties => "check_rl_predefined_properties",
            Self::DataRange => "check_data_range",
            Self::AxiomDataRanges => "check_axiom_data_ranges",
            Self::DatatypeDeclaration => "check_datatype_declaration",
            Self::AxiomLiteralDatatypes => "check_axiom_literal_datatypes",
            Self::OntologyAnnotationLiteralDatatypes => {
                "check_ontology_annotation_literal_datatypes"
            }
            Self::AssertionIndividuals => "check_assertion_individuals",
            Self::AnnotationAnonymousIndividuals => "check_annotation_anonymous_individuals",
            Self::OntologyAnnotationAnonymousIndividuals => {
                "check_ontology_annotation_anonymous_individuals"
            }
            Self::AxiomLiteralLexicalForms => "check_axiom_literal_lexical_forms",
            Self::OntologyAnnotationLiteralLexicalForms => {
                "check_ontology_annotation_literal_lexical_forms"
            }
            Self::OntologyAnnotationDatatypeAdmission => {
                "check_ontology_annotation_datatype_admission"
            }
            Self::OntologyAnnotationReservedProperties => {
                "check_ontology_annotation_reserved_properties"
            }
            Self::TopDataPropertyUsage => "check_top_data_property_usage",
            Self::ReservedOntologyIri => "check_reserved_ontology_iri",
            Self::ReservedEntity => "check_reserved_entity",
            Self::ReservedDeclarations => "ReservedDeclarations",
            Self::DeclarationDisjointness => "DeclarationDisjointness",
            Self::EntityDeclarationCoverage => "EntityDeclarationCoverage",
            Self::AnnotationPropertyDeclarationCoverage => "AnnotationPropertyDeclarationCoverage",
            Self::DatatypeAdmission => "DatatypeAdmission",
            Self::DatatypeDefinitions => "DatatypeDefinitions",
            Self::DatatypeDefinitionOrder => "DatatypeDefinitionOrder",
            Self::DefinedDatatypeUses => "DefinedDatatypeUses",
            Self::SimpleObjectProperties => "SimpleObjectProperties",
            Self::PropertyHierarchyRegularity => "PropertyHierarchyRegularity",
            Self::AnonymousOperands => "AnonymousOperands",
            Self::AnonymousIndividualForest => "AnonymousIndividualForest",
            Self::AnonymousIndividualGraph => "AnonymousIndividualGraph",
        }
    }

    /// The rule set the check belongs to.
    #[must_use]
    pub const fn scope(self) -> CheckScope {
        match self {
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
            | Self::OntologyAnnotationAnonymousIndividuals => CheckScope::ProfileGrammar,
            Self::AxiomLiteralLexicalForms
            | Self::OntologyAnnotationLiteralLexicalForms
            | Self::OntologyAnnotationDatatypeAdmission
            | Self::OntologyAnnotationReservedProperties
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
            | Self::AnonymousIndividualGraph => CheckScope::OwlDl,
        }
    }

    /// What the check looks at.
    #[must_use]
    pub const fn subject(self) -> CheckSubject {
        match self {
            Self::ReservedOntologyIri => CheckSubject::OntologyHeader,
            Self::OntologyAnnotationLiteralDatatypes
            | Self::OntologyAnnotationAnonymousIndividuals
            | Self::OntologyAnnotationLiteralLexicalForms
            | Self::OntologyAnnotationDatatypeAdmission
            | Self::OntologyAnnotationReservedProperties => CheckSubject::OntologyAnnotation,
            Self::AxiomForm
            | Self::ElClassExpressions
            | Self::ElAxiomObjectProperties
            | Self::QlClassPositions
            | Self::RlClassPositions
            | Self::RlPredefinedProperties
            | Self::AxiomDataRanges
            | Self::DatatypeDeclaration
            | Self::AxiomLiteralDatatypes
            | Self::AssertionIndividuals
            | Self::AnnotationAnonymousIndividuals
            | Self::AxiomLiteralLexicalForms
            | Self::TopDataPropertyUsage => CheckSubject::Axiom,
            Self::ElChainRanges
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
            | Self::AnonymousIndividualGraph => CheckSubject::Closure,
            Self::DataRange | Self::ReservedEntity => CheckSubject::Operand,
        }
    }

    /// Whether the membership scan of `target` runs the check.
    #[must_use]
    pub const fn applicability(self, target: Target) -> Applicability {
        let profile = target.profile();
        match self {
            // Every profile target; OWL 2 DL has no such rule.
            Self::AxiomForm
            | Self::AxiomDataRanges
            | Self::DatatypeDeclaration
            | Self::AxiomLiteralDatatypes
            | Self::OntologyAnnotationLiteralDatatypes => Self::when(profile.is_some()),
            // `check_axiom_data_ranges` applies the same rules to every data
            // range of every axiom, nested ones included.
            Self::DataRange => match profile {
                Some(_) => Applicability::CoveredBy(Self::AxiomDataRanges),
                None => Applicability::NotApplicable,
            },
            Self::ElClassExpressions | Self::ElAxiomObjectProperties | Self::ElChainRanges => {
                Self::when(matches!(profile, Some(Profile::El)))
            }
            Self::QlClassPositions => Self::when(matches!(profile, Some(Profile::Ql))),
            Self::RlClassPositions | Self::RlPredefinedProperties => {
                Self::when(matches!(profile, Some(Profile::Rl)))
            }
            // RL admits anonymous individuals, so these never report for RL.
            Self::AssertionIndividuals
            | Self::AnnotationAnonymousIndividuals
            | Self::OntologyAnnotationAnonymousIndividuals => {
                Self::when(matches!(profile, Some(Profile::El | Profile::Ql)))
            }
            // A reserved IRI in the wrong role is either declared in that
            // role, which `ReservedDeclarations` reports, or not declared in
            // it, which `EntityDeclarationCoverage` reports.
            Self::ReservedEntity => Applicability::CoveredBy(Self::ReservedDeclarations),
            // The graph check applies the forest clause together with the
            // parallel-assertion and named-attachment clauses.
            Self::AnonymousIndividualForest => {
                Applicability::CoveredBy(Self::AnonymousIndividualGraph)
            }
            // OWL 2 DL restrictions: part of every target.
            Self::AxiomLiteralLexicalForms
            | Self::OntologyAnnotationLiteralLexicalForms
            | Self::OntologyAnnotationDatatypeAdmission
            | Self::OntologyAnnotationReservedProperties
            | Self::TopDataPropertyUsage
            | Self::ReservedOntologyIri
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
            | Self::AnonymousIndividualGraph => Applicability::Runs,
        }
    }

    /// True when the membership scan of `target` runs the check.
    #[must_use]
    pub const fn runs_for(self, target: Target) -> bool {
        matches!(self.applicability(target), Applicability::Runs)
    }

    const fn when(runs: bool) -> Applicability {
        if runs {
            Applicability::Runs
        } else {
            Applicability::NotApplicable
        }
    }

    /// The position of the check in [`Self::ALL`].
    pub(super) const fn index(self) -> usize {
        self as usize
    }
}
