//! The rules, in the words of an ontology author.

use owl_profile_validator::{CheckKind, Profile, Target, Violation};

use super::reason::ProfileName;

/// A rule of OWL 2 DL or of one profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rule {
    /// The profile whose own rule it is; none for a rule of OWL 2 DL, which
    /// every profile includes.
    owner: Option<Owner>,
    check: CheckKind,
}

/// A profile, in the order results are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Owner {
    El,
    Ql,
    Rl,
}

impl Owner {
    const fn profile(self) -> Profile {
        match self {
            Self::El => Profile::El,
            Self::Ql => Profile::Ql,
            Self::Rl => Profile::Rl,
        }
    }
}

impl From<Profile> for Owner {
    fn from(profile: Profile) -> Self {
        match profile {
            Profile::El => Self::El,
            Profile::Ql => Self::Ql,
            Profile::Rl => Self::Rl,
        }
    }
}

const SYNTAX: &str = "https://www.w3.org/TR/owl2-syntax/#";
const PROFILES: &str = "https://www.w3.org/TR/owl2-profiles/#";

impl Rule {
    /// The rule `violation` breaks.
    pub fn of(violation: &Violation<'_>) -> Self {
        let check = violation.check();
        let owner = match check.applicability(Target::OwlDl) {
            owl_profile_validator::Applicability::NotApplicable => violation
                .targets
                .iter()
                .find_map(Target::profile)
                .map(Owner::from),
            _ => None,
        };
        Self { owner, check }
    }

    pub const fn check(self) -> CheckKind {
        self.check
    }

    /// The profile whose own rule it is.
    pub fn profile(self) -> Option<Profile> {
        self.owner.map(Owner::profile)
    }

    /// Whether the check stops at the first statement that breaks the rule.
    pub fn stops_at_first(self) -> bool {
        self.check.subject() == owl_profile_validator::CheckSubject::Closure
    }

    /// The rule as a short heading.
    pub fn title(self) -> &'static str {
        match self.check {
            CheckKind::AxiomForm => "Kinds of statement the profile does not have",
            CheckKind::ElClassExpressions
            | CheckKind::QlClassPositions
            | CheckKind::RlClassPositions => "Class expressions the profile does not allow here",
            CheckKind::ElAxiomObjectProperties => "Inverse properties",
            CheckKind::ElChainRanges => "Property chains and ranges that do not match",
            CheckKind::RlPredefinedProperties => "The built-in top and bottom properties",
            CheckKind::DataRange | CheckKind::AxiomDataRanges => {
                "Data ranges the profile does not have"
            }
            CheckKind::DatatypeDeclaration => "Declared datatypes the profile does not have",
            CheckKind::AxiomLiteralDatatypes | CheckKind::OntologyAnnotationLiteralDatatypes => {
                "Values of a datatype the profile does not have"
            }
            CheckKind::AssertionIndividuals
            | CheckKind::AnnotationAnonymousIndividuals
            | CheckKind::OntologyAnnotationAnonymousIndividuals => "Individuals without a name",
            CheckKind::AxiomLiteralLexicalForms
            | CheckKind::OntologyAnnotationLiteralLexicalForms => {
                "Values that do not match their datatype"
            }
            CheckKind::OntologyAnnotationDatatypeAdmission | CheckKind::DatatypeAdmission => {
                "Datatypes that are neither built in nor defined"
            }
            CheckKind::OntologyAnnotationReservedProperties
            | CheckKind::ReservedOntologyIri
            | CheckKind::ReservedEntity
            | CheckKind::ReservedDeclarations => "Names reserved for OWL itself",
            CheckKind::TopDataPropertyUsage => "Use of owl:topDataProperty",
            CheckKind::DeclarationDisjointness => "Names declared in two roles",
            CheckKind::EntityDeclarationCoverage
            | CheckKind::AnnotationPropertyDeclarationCoverage => "Names that are not declared",
            CheckKind::DatatypeDefinitions => "Datatype definitions that clash",
            CheckKind::DatatypeDefinitionOrder => "Datatypes defined by themselves",
            CheckKind::DefinedDatatypeUses => "Defined datatypes used as built-in ones",
            CheckKind::SimpleObjectProperties => "Restrictions on properties with chains",
            CheckKind::PropertyHierarchyRegularity => "Property chains that go in circles",
            CheckKind::AnonymousOperands
            | CheckKind::AnonymousIndividualForest
            | CheckKind::AnonymousIndividualGraph => "Use of individuals without a name",
        }
    }

    /// The section of the W3C standard that states the rule.
    pub fn spec(self) -> String {
        let (document, section) = match self.check {
            CheckKind::AxiomForm => (PROFILES, "Axioms"),
            CheckKind::ElClassExpressions
            | CheckKind::QlClassPositions
            | CheckKind::RlClassPositions => (PROFILES, "Class_Expressions"),
            CheckKind::ElAxiomObjectProperties => (PROFILES, "Property_Expressions"),
            CheckKind::ElChainRanges => (PROFILES, "Global_Restrictions"),
            CheckKind::DataRange | CheckKind::AxiomDataRanges => (PROFILES, "Data_Ranges"),
            CheckKind::RlPredefinedProperties
            | CheckKind::DatatypeDeclaration
            | CheckKind::AxiomLiteralDatatypes
            | CheckKind::OntologyAnnotationLiteralDatatypes
            | CheckKind::AssertionIndividuals
            | CheckKind::AnnotationAnonymousIndividuals
            | CheckKind::OntologyAnnotationAnonymousIndividuals => (PROFILES, "Entities"),
            CheckKind::AxiomLiteralLexicalForms
            | CheckKind::OntologyAnnotationLiteralLexicalForms => (SYNTAX, "Literals"),
            CheckKind::OntologyAnnotationDatatypeAdmission => (SYNTAX, "Datatypes"),
            CheckKind::OntologyAnnotationReservedProperties => (SYNTAX, "Annotation_Properties"),
            CheckKind::ReservedOntologyIri => (SYNTAX, "Ontology_IRI_and_Version_IRI"),
            CheckKind::ReservedEntity | CheckKind::ReservedDeclarations => (SYNTAX, "IRIs"),
            CheckKind::DeclarationDisjointness
            | CheckKind::EntityDeclarationCoverage
            | CheckKind::AnnotationPropertyDeclarationCoverage => {
                (SYNTAX, "Typing_Constraints_of_OWL_2_DL")
            }
            CheckKind::DatatypeDefinitions | CheckKind::DefinedDatatypeUses => {
                (SYNTAX, "Datatype_Definitions")
            }
            _ => (SYNTAX, "The_Restrictions_on_the_Axiom_Closure"),
        };
        let suffix = match self.owner {
            Some(Owner::Ql) if document == PROFILES => "_2",
            Some(Owner::Rl) if document == PROFILES => "_3",
            _ => "",
        };
        format!("{document}{section}{suffix}")
    }

    /// Whose rule it is.
    pub fn owner_name(self) -> &'static str {
        self.profile().map_or("OWL 2 DL", ProfileName::of)
    }
}
