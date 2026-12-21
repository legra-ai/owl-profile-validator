//! Structural checks for the OWL 2 EL, QL and RL profiles and the OWL 2 DL
//! restrictions.
//!
//! [`MembershipScan`] is the entry point: it runs every check that applies to
//! a [`Target`] over an imports closure in one streaming pass and returns a
//! typed [`Verdict`]. The individual checks stay public for callers that want
//! one rule only; no result from one of them does not establish conformance
//! to a profile. Callers own ontology and import traversal.

use owl_structural_model::{
    Axiom, AxiomKind, BlankNodeId, OwlLiteral, SubObjectPropertyExpression,
};

/// The OWL 2 profile whose structural grammar is being checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    El,
    Ql,
    Rl,
}

/// Why the outer form of an axiom is excluded by the selected profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxiomFormCondition {
    /// The profile's grammar does not contain this axiom production.
    ExcludedKind(AxiomKind),
    /// The QL sub-object-property production permits one property expression.
    ObjectPropertyChain,
}

/// Evidence borrowed from the exact input axiom, including its annotations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxiomFormViolation<'a, L = OwlLiteral, B = BlankNodeId> {
    pub profile: Profile,
    pub axiom: &'a Axiom<L, B>,
    pub condition: AxiomFormCondition,
}

/// Check the top-level axiom production and the QL subproperty-chain condition.
///
/// Screens explicit outer form exclusions from OWL 2 Profiles (Second Edition)
/// sections 2.2.5, 3.2.5, and 4.2.5. The QL feature overview (section 3.1)
/// lists irreflexive properties as supported, while the `ObjectPropertyAxiom`
/// production of section 3.2.5 and the complete grammar of section 6.2 omit
/// `IrreflexiveObjectProperty`. The grammar defines the profile, so this
/// check excludes that form from QL.
/// Operand expressions, datatype and entity restrictions, and ontology-wide
/// conditions require separate checks.
pub async fn check_axiom_form<L, B>(
    profile: Profile,
    axiom: &Axiom<L, B>,
) -> Option<AxiomFormViolation<'_, L, B>> {
    use AxiomKind::{
        AsymmetricObjectProperty, DisjointDataProperties, DisjointObjectProperties, DisjointUnion,
        FunctionalDataProperty, FunctionalObjectProperty, HasKey, InverseFunctionalObjectProperty,
        InverseObjectProperties, IrreflexiveObjectProperty, NegativeDataPropertyAssertion,
        NegativeObjectPropertyAssertion, ReflexiveObjectProperty, SameIndividual,
        SymmetricObjectProperty, TransitiveObjectProperty,
    };
    let kind = axiom.kind();
    let excluded = match profile {
        Profile::El => matches!(
            kind,
            DisjointUnion
                | DisjointObjectProperties
                | DisjointDataProperties
                | AsymmetricObjectProperty
                | FunctionalObjectProperty
                | InverseFunctionalObjectProperty
                | InverseObjectProperties
                | IrreflexiveObjectProperty
                | SymmetricObjectProperty
        ),
        Profile::Ql => matches!(
            kind,
            DisjointUnion
                | FunctionalDataProperty
                | FunctionalObjectProperty
                | HasKey
                | InverseFunctionalObjectProperty
                | IrreflexiveObjectProperty
                | NegativeDataPropertyAssertion
                | NegativeObjectPropertyAssertion
                | SameIndividual
                | TransitiveObjectProperty
        ),
        Profile::Rl => matches!(kind, DisjointUnion | ReflexiveObjectProperty),
    };
    let condition = if excluded {
        AxiomFormCondition::ExcludedKind(kind)
    } else if profile == Profile::Ql
        && matches!(
            axiom,
            Axiom::SubObjectPropertyOf {
                sub_property: SubObjectPropertyExpression::Chain(_),
                ..
            }
        )
    {
        AxiomFormCondition::ObjectPropertyChain
    } else {
        return None;
    };

    Some(AxiomFormViolation {
        profile,
        axiom,
        condition,
    })
}

mod ql;
pub use ql::{QlClassCondition, QlClassPosition, QlClassViolation, check_ql_class_positions};

mod el;
pub use el::{
    ElAxiomObjectPropertyViolation, ElClassCondition, ElClassViolation,
    check_el_axiom_object_properties, check_el_class_expressions,
};

mod rl;
pub use rl::{RlClassCondition, RlClassPosition, RlClassViolation, check_rl_class_positions};

mod data_range;
pub use data_range::{
    AxiomDataRangeViolation, DataRangeCondition, DataRangeViolation, check_axiom_data_ranges,
    check_data_range,
};

mod individuals;
pub use individuals::{AssertionIndividualViolation, check_assertion_individuals};

mod literal;
pub use literal::{
    AnnotationLiteralDatatypeViolation, LiteralDatatypeViolation, check_axiom_literal_datatypes,
    check_ontology_annotation_literal_datatypes,
};

mod lexical_space;
pub use lexical_space::{LexicalSpace, Undecided};

mod datatype_admission;
pub use datatype_admission::{DatatypeAdmission, DatatypeAdmissionWorkLimit, UndefinedDatatype};

mod datatype_declarations;
pub use datatype_declarations::{ExcludedDatatypeDeclaration, check_datatype_declaration};

mod literal_lexical;
pub use literal_lexical::{
    IllTypedAnnotationLiteral, IllTypedLiteral, UndecidedLiteral,
    check_axiom_literal_lexical_forms, check_ontology_annotation_literal_lexical_forms,
};

mod property_usage;
pub use property_usage::{
    RlPredefinedPropertyViolation, TopDataPropertyViolation, check_rl_predefined_properties,
    check_top_data_property_usage,
};

mod el_chain_ranges;
pub use el_chain_ranges::{ElChainRangeViolation, ElChainRangeWorkLimit, ElChainRanges};

mod datatype_order;
pub use datatype_order::{
    DatatypeDefinitionCycle, DatatypeDefinitionOrder, DatatypeOrderWorkLimit,
};

mod datatype_definitions;
pub use datatype_definitions::{
    DatatypeDefinitionLimit, DatatypeDefinitionViolation, DatatypeDefinitions,
};

mod defined_datatype_uses;
pub use defined_datatype_uses::{DefinedDatatypeOperand, DefinedDatatypeUse, DefinedDatatypeUses};

mod declaration_disjointness;
pub use declaration_disjointness::{
    DeclarationConflict, DeclarationDisjointness, DeclarationLimit, DeclarationWitness,
};

mod reserved_vocabulary;
pub use reserved_vocabulary::{
    OntologyIriPosition, ReservedDeclaration, ReservedDeclarations, check_reserved_entity,
    check_reserved_ontology_iri,
};

mod annotation_declarations;
pub use annotation_declarations::{
    AnnotationDeclarationWorkLimit, AnnotationPropertyDeclarationCoverage,
    EntityDeclarationCoverage, EntityDeclarationWorkLimit, MissingAnnotationPropertyDeclaration,
    MissingEntityDeclaration, OwlLiteralDatatype,
};

mod declaration_index;
pub use declaration_index::AnnotationOrdinal;

mod first_occurrence;

mod cooperative;
mod operand_closures;
mod operand_walk;
mod scan;
mod shared_cell;
pub use scan::{AxiomPosition, ClosureCheck, ScanError};

mod vocabulary_iri;
pub use vocabulary_iri::VocabularyIri;

mod ontology_document;
pub use ontology_document::{
    DocumentId, DocumentScanError, ReopenedDocument, ScopedAnonymous, ScopedAxiom,
};

mod anonymous_forest;
pub use anonymous_forest::{
    AnonymousForestCondition, AnonymousForestViolation, AnonymousForestWorkLimit,
    AnonymousIndividualForest,
};

mod annotation_identity;
mod anonymous_graph;
pub use anonymous_graph::{
    AnonymousGraphViolation, AnonymousGraphWorkLimit, AnonymousIndividualGraph,
    NamedAttachmentWitness,
};

mod anonymous_operands;
pub use anonymous_operands::{
    AnonymousOperandPosition, AnonymousOperandViolation, AnonymousOperandWorkLimit,
    AnonymousOperands,
};

mod annotation_anonymous;
pub use annotation_anonymous::{
    AnnotationAnonymousPosition, AnnotationAnonymousViolation,
    OntologyAnnotationAnonymousViolation, check_annotation_anonymous_individuals,
    check_ontology_annotation_anonymous_individuals,
};

mod property_hierarchy;
pub use property_hierarchy::PropertyHierarchyWorkLimit;

mod simple_properties;
pub use simple_properties::{
    NonSimplePropertyViolation, SimpleObjectProperties, SimplePropertyPosition,
};

mod property_regularity;
pub use property_regularity::{
    IrregularPropertyChain, PropertyHierarchyRegularity, RegularityCondition,
};

mod ontology_annotation_vocabulary;
pub use ontology_annotation_vocabulary::{
    ReservedOntologyAnnotationProperty, UndefinedAnnotationDatatype,
    check_ontology_annotation_datatype_admission, check_ontology_annotation_reserved_properties,
};

mod membership;
pub use membership::Violation;
pub use membership::{
    Applicability, CheckBudget, CheckKind, CheckOutcome, CheckScope, CheckSubject,
    ClosureInputError, ClosureItem, DiscardViolations, Evidence, MembershipError, MembershipReport,
    MembershipScan, OntologyAnnotationPosition, SinkFlow, Site, StopAtFirstViolation, Target,
    TargetSelection, TargetSet, UndecidedReason, Verdict, Verdicts, ViolationCount, ViolationSink,
};
