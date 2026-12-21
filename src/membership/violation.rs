//! A violation found by a membership scan: the check, the site and the
//! check's own evidence.

use owl_structural_model::{BlankNodeId, OwlLiteral};

use crate::{
    AnnotationAnonymousViolation, AnnotationLiteralDatatypeViolation, AnonymousGraphViolation,
    AnonymousOperandViolation, AssertionIndividualViolation, AxiomDataRangeViolation,
    AxiomFormViolation, AxiomPosition, DatatypeDefinitionCycle, DatatypeDefinitionViolation,
    DeclarationConflict, DefinedDatatypeUse, ElAxiomObjectPropertyViolation, ElChainRangeViolation,
    ElClassViolation, ExcludedDatatypeDeclaration, IllTypedAnnotationLiteral, IllTypedLiteral,
    IrregularPropertyChain, LiteralDatatypeViolation, MissingAnnotationPropertyDeclaration,
    MissingEntityDeclaration, NonSimplePropertyViolation, OntologyAnnotationAnonymousViolation,
    OntologyIriPosition, QlClassViolation, ReservedDeclaration, ReservedOntologyAnnotationProperty,
    RlClassViolation, RlPredefinedPropertyViolation, TopDataPropertyViolation,
    UndefinedAnnotationDatatype, UndefinedDatatype,
    membership::{check_kind::CheckKind, item::Site, target_set::TargetSet},
};

/// One violation, handed to a [`ViolationSink`](crate::ViolationSink) while
/// the offending item is still in memory.
///
/// The evidence of a per-axiom check borrows the axiom, which the scan drops
/// as soon as the sink returns. A sink that wants to keep something copies
/// what it needs; the [`site`](Self::site) is always cheap to keep.
#[derive(Debug, Clone)]
pub struct Violation<'a, B = BlankNodeId> {
    /// Where the violation is.
    pub site: Site,
    /// What the check found.
    pub evidence: Evidence<'a, B>,
    /// The targets the violation counts against: every one of them is "not
    /// a member" because of it. A violation of an OWL 2 DL restriction
    /// names every target the scan still works for; a violation of a
    /// profile's own rule names that profile alone.
    pub targets: TargetSet,
}

impl<B> Violation<'_, B> {
    /// The check that found the violation.
    #[must_use]
    pub const fn check(&self) -> CheckKind {
        self.evidence.check()
    }
}

/// The evidence of one check, in that check's own diagnostic type.
///
/// Per-axiom checks report their first violation in each axiom. A
/// closure-wide check reports the first violation it finds in the closure
/// and then stops looking.
#[derive(Debug, Clone)]
pub enum Evidence<'a, B = BlankNodeId> {
    /// From [`check_axiom_form`](crate::check_axiom_form).
    AxiomForm(AxiomFormViolation<'a, OwlLiteral, B>),
    /// From [`check_el_class_expressions`](crate::check_el_class_expressions).
    ElClassExpressions(ElClassViolation<'a, OwlLiteral, B>),
    /// From [`check_el_axiom_object_properties`](crate::check_el_axiom_object_properties).
    ElAxiomObjectProperties(ElAxiomObjectPropertyViolation<'a, OwlLiteral, B>),
    /// From [`ElChainRanges`](crate::ElChainRanges).
    ElChainRanges(ElChainRangeViolation),
    /// From [`check_ql_class_positions`](crate::check_ql_class_positions).
    QlClassPositions(QlClassViolation<'a, OwlLiteral, B>),
    /// From [`check_rl_class_positions`](crate::check_rl_class_positions).
    RlClassPositions(RlClassViolation<'a, OwlLiteral, B>),
    /// From [`check_rl_predefined_properties`](crate::check_rl_predefined_properties).
    RlPredefinedProperties(RlPredefinedPropertyViolation<'a, OwlLiteral, B>),
    /// From [`check_axiom_data_ranges`](crate::check_axiom_data_ranges).
    AxiomDataRanges(AxiomDataRangeViolation<'a, OwlLiteral, B>),
    /// From [`check_datatype_declaration`](crate::check_datatype_declaration).
    DatatypeDeclaration(ExcludedDatatypeDeclaration<'a, OwlLiteral, B>),
    /// From [`check_axiom_literal_datatypes`](crate::check_axiom_literal_datatypes).
    AxiomLiteralDatatypes(LiteralDatatypeViolation<'a, B>),
    /// From [`check_ontology_annotation_literal_datatypes`](crate::check_ontology_annotation_literal_datatypes).
    OntologyAnnotationLiteralDatatypes(AnnotationLiteralDatatypeViolation<'a, B>),
    /// From [`check_assertion_individuals`](crate::check_assertion_individuals).
    AssertionIndividuals(AssertionIndividualViolation<'a, OwlLiteral, B>),
    /// From [`check_annotation_anonymous_individuals`](crate::check_annotation_anonymous_individuals).
    AnnotationAnonymousIndividuals(AnnotationAnonymousViolation<'a, OwlLiteral, B>),
    /// From [`check_ontology_annotation_anonymous_individuals`](crate::check_ontology_annotation_anonymous_individuals).
    OntologyAnnotationAnonymousIndividuals(OntologyAnnotationAnonymousViolation<'a, OwlLiteral, B>),
    /// From [`check_axiom_literal_lexical_forms`](crate::check_axiom_literal_lexical_forms).
    AxiomLiteralLexicalForms(IllTypedLiteral<'a, B>),
    /// From [`check_ontology_annotation_literal_lexical_forms`](crate::check_ontology_annotation_literal_lexical_forms).
    OntologyAnnotationLiteralLexicalForms(IllTypedAnnotationLiteral<'a, B>),
    /// From [`check_ontology_annotation_datatype_admission`](crate::check_ontology_annotation_datatype_admission).
    OntologyAnnotationDatatypeAdmission(UndefinedAnnotationDatatype<'a, B>),
    /// From [`check_ontology_annotation_reserved_properties`](crate::check_ontology_annotation_reserved_properties).
    OntologyAnnotationReservedProperties(ReservedOntologyAnnotationProperty<'a, OwlLiteral, B>),
    /// From [`check_top_data_property_usage`](crate::check_top_data_property_usage).
    TopDataPropertyUsage(TopDataPropertyViolation<'a, OwlLiteral, B>),
    /// From [`check_reserved_ontology_iri`](crate::check_reserved_ontology_iri).
    ReservedOntologyIri(OntologyIriPosition),
    /// From [`ReservedDeclarations`](crate::ReservedDeclarations).
    ReservedDeclarations(ReservedDeclaration),
    /// From [`DeclarationDisjointness`](crate::DeclarationDisjointness).
    DeclarationDisjointness(DeclarationConflict),
    /// From [`EntityDeclarationCoverage`](crate::EntityDeclarationCoverage).
    EntityDeclarationCoverage(MissingEntityDeclaration),
    /// From [`AnnotationPropertyDeclarationCoverage`](crate::AnnotationPropertyDeclarationCoverage).
    AnnotationPropertyDeclarationCoverage(MissingAnnotationPropertyDeclaration),
    /// From [`DatatypeAdmission`](crate::DatatypeAdmission).
    DatatypeAdmission(UndefinedDatatype),
    /// From [`DatatypeDefinitions`](crate::DatatypeDefinitions).
    DatatypeDefinitions(DatatypeDefinitionViolation),
    /// From [`DatatypeDefinitionOrder`](crate::DatatypeDefinitionOrder).
    DatatypeDefinitionOrder(DatatypeDefinitionCycle),
    /// From [`DefinedDatatypeUses`](crate::DefinedDatatypeUses).
    DefinedDatatypeUses(DefinedDatatypeUse),
    /// From [`SimpleObjectProperties`](crate::SimpleObjectProperties).
    SimpleObjectProperties(NonSimplePropertyViolation),
    /// From [`PropertyHierarchyRegularity`](crate::PropertyHierarchyRegularity).
    PropertyHierarchyRegularity(IrregularPropertyChain),
    /// From [`AnonymousOperands`](crate::AnonymousOperands).
    AnonymousOperands(AnonymousOperandViolation<B>),
    /// From [`AnonymousIndividualGraph`](crate::AnonymousIndividualGraph).
    AnonymousIndividualGraph(AnonymousGraphViolation<B>),
}

impl<B> Evidence<'_, B> {
    /// The check that produces this evidence.
    #[must_use]
    pub const fn check(&self) -> CheckKind {
        match self {
            Self::AxiomForm(_) => CheckKind::AxiomForm,
            Self::ElClassExpressions(_) => CheckKind::ElClassExpressions,
            Self::ElAxiomObjectProperties(_) => CheckKind::ElAxiomObjectProperties,
            Self::ElChainRanges(_) => CheckKind::ElChainRanges,
            Self::QlClassPositions(_) => CheckKind::QlClassPositions,
            Self::RlClassPositions(_) => CheckKind::RlClassPositions,
            Self::RlPredefinedProperties(_) => CheckKind::RlPredefinedProperties,
            Self::AxiomDataRanges(_) => CheckKind::AxiomDataRanges,
            Self::DatatypeDeclaration(_) => CheckKind::DatatypeDeclaration,
            Self::AxiomLiteralDatatypes(_) => CheckKind::AxiomLiteralDatatypes,
            Self::OntologyAnnotationLiteralDatatypes(_) => {
                CheckKind::OntologyAnnotationLiteralDatatypes
            }
            Self::AssertionIndividuals(_) => CheckKind::AssertionIndividuals,
            Self::AnnotationAnonymousIndividuals(_) => CheckKind::AnnotationAnonymousIndividuals,
            Self::OntologyAnnotationAnonymousIndividuals(_) => {
                CheckKind::OntologyAnnotationAnonymousIndividuals
            }
            Self::AxiomLiteralLexicalForms(_) => CheckKind::AxiomLiteralLexicalForms,
            Self::OntologyAnnotationLiteralLexicalForms(_) => {
                CheckKind::OntologyAnnotationLiteralLexicalForms
            }
            Self::OntologyAnnotationDatatypeAdmission(_) => {
                CheckKind::OntologyAnnotationDatatypeAdmission
            }
            Self::OntologyAnnotationReservedProperties(_) => {
                CheckKind::OntologyAnnotationReservedProperties
            }
            Self::TopDataPropertyUsage(_) => CheckKind::TopDataPropertyUsage,
            Self::ReservedOntologyIri(_) => CheckKind::ReservedOntologyIri,
            Self::ReservedDeclarations(_) => CheckKind::ReservedDeclarations,
            Self::DeclarationDisjointness(_) => CheckKind::DeclarationDisjointness,
            Self::EntityDeclarationCoverage(_) => CheckKind::EntityDeclarationCoverage,
            Self::AnnotationPropertyDeclarationCoverage(_) => {
                CheckKind::AnnotationPropertyDeclarationCoverage
            }
            Self::DatatypeAdmission(_) => CheckKind::DatatypeAdmission,
            Self::DatatypeDefinitions(_) => CheckKind::DatatypeDefinitions,
            Self::DatatypeDefinitionOrder(_) => CheckKind::DatatypeDefinitionOrder,
            Self::DefinedDatatypeUses(_) => CheckKind::DefinedDatatypeUses,
            Self::SimpleObjectProperties(_) => CheckKind::SimpleObjectProperties,
            Self::PropertyHierarchyRegularity(_) => CheckKind::PropertyHierarchyRegularity,
            Self::AnonymousOperands(_) => CheckKind::AnonymousOperands,
            Self::AnonymousIndividualGraph(_) => CheckKind::AnonymousIndividualGraph,
        }
    }
}

/// The axiom a closure-wide check blames: the one whose arrival completed
/// the violation.
pub(super) trait Blamed {
    fn blamed_axiom(&self) -> AxiomPosition;
}

macro_rules! blamed {
    ($($violation:ty => |$this:ident| $position:expr;)*) => {$(
        impl Blamed for $violation {
            fn blamed_axiom(&self) -> AxiomPosition {
                let $this = self;
                $position
            }
        }
    )*};
}

blamed! {
    ElChainRangeViolation => |v| v.chain_axiom;
    ReservedDeclaration => |v| v.position;
    MissingEntityDeclaration => |v| v.position;
    MissingAnnotationPropertyDeclaration => |v| v.position;
    UndefinedDatatype => |v| v.position;
    DatatypeDefinitionCycle => |v| v.definition;
    DefinedDatatypeUse => |v| v.position;
    NonSimplePropertyViolation => |v| v.position;
    IrregularPropertyChain => |v| v.position;
    DeclarationConflict => |v| match v {
        DeclarationConflict::Explicit { second, .. } => second.position,
        DeclarationConflict::Implicit { declaration, .. } => declaration.position,
    };
    DatatypeDefinitionViolation => |v| match v {
        DatatypeDefinitionViolation::PredefinedDatatype { definition, .. } => *definition,
        DatatypeDefinitionViolation::MultipleDefinitions { second, .. } => *second,
    };
}

impl<B> Blamed for AnonymousOperandViolation<B> {
    fn blamed_axiom(&self) -> AxiomPosition {
        self.position
    }
}

impl<B> Blamed for AnonymousGraphViolation<B> {
    fn blamed_axiom(&self) -> AxiomPosition {
        match self {
            Self::Forest(forest) => forest.position,
            Self::ParallelAssertions { second, .. } => *second,
            Self::NamedAttachments { witness, .. } => witness.second,
        }
    }
}
