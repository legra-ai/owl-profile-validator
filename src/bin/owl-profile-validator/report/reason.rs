//! Why a statement is not allowed, in one sentence.

use std::borrow::Cow;

use owl_profile_validator::{
    AnonymousForestCondition, AnonymousGraphViolation, AnonymousOperandPosition,
    AxiomFormCondition, DataRangeCondition, DatatypeDefinitionViolation, DeclarationConflict,
    DefinedDatatypeOperand, ElClassCondition, Evidence, OntologyIriPosition, Profile,
    QlClassCondition, QlClassPosition, RegularityCondition, RlClassCondition, RlClassPosition,
    SimplePropertyPosition,
};
use owl_structural_model::{DataRange, EntityKind, ObjectPropertyExpression, OwlLiteral};

/// The names of the profiles.
pub struct ProfileName;

impl ProfileName {
    pub const fn of(profile: Profile) -> &'static str {
        match profile {
            Profile::El => "OWL 2 EL",
            Profile::Ql => "OWL 2 QL",
            Profile::Rl => "OWL 2 RL",
        }
    }
}

/// Why one statement is not allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    /// One sentence. It names kinds of things only, never a name from the
    /// ontology, so there are only as many sentences as OWL has kinds.
    pub sentence: Cow<'static, str>,
    /// The name or value of the ontology at fault.
    pub term: Option<String>,
}

impl Reason {
    /// The reason behind `evidence`.
    pub fn of(evidence: &Evidence<'_>) -> Self {
        match evidence {
            Evidence::AxiomForm(found) => {
                Self::plain(Self::axiom_form(found.profile, found.condition))
            }
            Evidence::ElClassExpressions(found) => Self::plain(Self::el_class(found.condition)),
            Evidence::ElAxiomObjectProperties(found) => Self::about(
                "OWL 2 EL has no inverse properties.",
                Self::property(found.property),
            ),
            Evidence::ElChainRanges(_) => Self::plain(
                "In OWL 2 EL, when a property chain implies a property that has a range, the last \
                 property of the chain must have that range too.",
            ),
            Evidence::QlClassPositions(found) => {
                Self::plain(Self::ql_class(found.position, found.condition))
            }
            Evidence::RlClassPositions(found) => {
                Self::plain(Self::rl_class(found.position, found.condition))
            }
            Evidence::RlPredefinedProperties(found) => Self::about(
                "OWL 2 RL does not have the built-in top and bottom properties.",
                found.property,
            ),
            Evidence::AxiomDataRanges(found) => {
                let term = match (&found.violation.condition, found.violation.range) {
                    (DataRangeCondition::UnsupportedDatatype, DataRange::Datatype(datatype)) => {
                        Some(datatype.as_str().to_owned())
                    }
                    _ => None,
                };
                let profile = ProfileName::of(found.violation.profile);
                Self {
                    sentence: Self::data_range(profile, found.violation.condition),
                    term,
                }
            }
            Evidence::DatatypeDeclaration(found) => {
                Self::about(Self::no_datatype(found.profile), found.datatype)
            }
            Evidence::AxiomLiteralDatatypes(found) => Self::about(
                Self::no_datatype(found.profile),
                Self::literal(found.literal),
            ),
            Evidence::OntologyAnnotationLiteralDatatypes(found) => Self::about(
                Self::no_datatype(found.profile),
                Self::literal(found.literal),
            ),
            Evidence::AssertionIndividuals(found) => Self::plain(Self::unnamed(found.profile)),
            Evidence::AnnotationAnonymousIndividuals(found) => {
                Self::plain(Self::unnamed(found.profile))
            }
            Evidence::OntologyAnnotationAnonymousIndividuals(found) => {
                Self::plain(Self::unnamed(found.profile))
            }
            Evidence::AxiomLiteralLexicalForms(found) => Self::ill_typed(found.literal),
            Evidence::OntologyAnnotationLiteralLexicalForms(found) => {
                Self::ill_typed(found.literal)
            }
            Evidence::OntologyAnnotationDatatypeAdmission(found) => Self::about(
                "A value in an annotation of the ontology must have a datatype built into OWL 2.",
                Self::literal(found.literal),
            ),
            Evidence::OntologyAnnotationReservedProperties(found) => Self::about(
                "This name belongs to OWL, RDF or XML Schema and is not an annotation property.",
                found.annotation.property().as_str(),
            ),
            Evidence::TopDataPropertyUsage(found) => Self::about(
                "owl:topDataProperty may only be the more general property of a \
                 SubDataPropertyOf statement.",
                found.property,
            ),
            Evidence::ReservedOntologyIri(position) => Self::plain(match position {
                OntologyIriPosition::Ontology => {
                    "The ontology is named with an IRI that is reserved for OWL, RDF or XML Schema."
                }
                OntologyIriPosition::Version => {
                    "The version is named with an IRI that is reserved for OWL, RDF or XML Schema."
                }
            }),
            other => Self::of_closure(other),
        }
    }

    /// The reasons of the rules that look at the whole ontology.
    fn of_closure(evidence: &Evidence<'_>) -> Self {
        match evidence {
            Evidence::ReservedDeclarations(found) => Self::about(
                "This name belongs to OWL, RDF or XML Schema and cannot be declared in this role.",
                found.entity.iri().as_str(),
            ),
            Evidence::DeclarationDisjointness(conflict) => {
                let entity = match conflict {
                    DeclarationConflict::Explicit { second, .. } => &second.entity,
                    DeclarationConflict::Implicit { declaration, .. } => &declaration.entity,
                };
                Self::about(
                    "One name cannot be both a class and a datatype, or two kinds of property.",
                    entity.iri().as_str(),
                )
            }
            Evidence::EntityDeclarationCoverage(found) => {
                Self::about(Self::undeclared(found.kind), found.iri.as_str())
            }
            Evidence::AnnotationPropertyDeclarationCoverage(found) => Self::about(
                Self::undeclared(EntityKind::AnnotationProperty),
                found.property.as_str(),
            ),
            Evidence::DatatypeAdmission(found) => Self::about(
                "A datatype must be built into OWL 2 or be defined by a DatatypeDefinition.",
                found.datatype.as_str(),
            ),
            Evidence::DatatypeDefinitions(found) => match found {
                DatatypeDefinitionViolation::PredefinedDatatype { datatype, .. } => Self::about(
                    "A built-in datatype cannot be defined again.",
                    datatype.as_str(),
                ),
                DatatypeDefinitionViolation::MultipleDefinitions { datatype, .. } => Self::about(
                    "A datatype can have only one definition.",
                    datatype.as_str(),
                ),
            },
            Evidence::DatatypeDefinitionOrder(found) => Self::about(
                "The definition of a datatype leads back to the datatype itself.",
                found.datatype.as_str(),
            ),
            Evidence::DefinedDatatypeUses(found) => Self::about(
                match found.operand {
                    DefinedDatatypeOperand::Restriction => {
                        "A datatype you defined yourself cannot be restricted further."
                    }
                    DefinedDatatypeOperand::Literal => {
                        "A datatype you defined yourself cannot be the datatype of a value."
                    }
                },
                found.datatype.as_str(),
            ),
            Evidence::SimpleObjectProperties(found) => Self {
                sentence: format!(
                    "A property that is transitive or implied by a property chain cannot be used \
                     in {}.",
                    Self::simple(found.restriction)
                )
                .into(),
                term: Some(Self::property(&found.property)),
            },
            Evidence::PropertyHierarchyRegularity(found) => Self::about(
                match found.condition {
                    RegularityCondition::SuperPropertyAtBothEnds => {
                        "A chain of three or more properties cannot both start and end with the \
                         property it implies."
                    }
                    RegularityCondition::OrderCycle => {
                        "This property chain is part of a circle: a property in the chain depends \
                         on the property the chain implies."
                    }
                },
                Self::property(&found.member),
            ),
            Evidence::AnonymousOperands(found) => Self::plain(match found.operand {
                AnonymousOperandPosition::Assertion => {
                    "An individual without a name cannot be used in this kind of statement."
                }
                AnonymousOperandPosition::ObjectOneOf => {
                    "An individual without a name cannot be listed in ObjectOneOf."
                }
                AnonymousOperandPosition::ObjectHasValue => {
                    "An individual without a name cannot be the value of ObjectHasValue."
                }
                AnonymousOperandPosition::AxiomAnnotation(_) => {
                    "An individual without a name cannot be used in an annotation of this kind of \
                     statement."
                }
            }),
            Evidence::AnonymousIndividualGraph(found) => Self::plain(match found {
                AnonymousGraphViolation::Forest(forest) => match forest.condition {
                    AnonymousForestCondition::SelfLoop => {
                        "An individual without a name cannot be related to itself."
                    }
                    AnonymousForestCondition::Cycle => {
                        "Relations between individuals without a name cannot form a circle."
                    }
                },
                AnonymousGraphViolation::ParallelAssertions { .. } => {
                    "Two individuals without a name can be related in only one way."
                }
                AnonymousGraphViolation::NamedAttachments { .. } => {
                    "A group of connected individuals without a name has too many relations to \
                     named individuals."
                }
            }),
            _ => Self::plain("The statement breaks this rule."),
        }
    }

    fn plain(sentence: impl Into<Cow<'static, str>>) -> Self {
        Self {
            sentence: sentence.into(),
            term: None,
        }
    }

    fn about(sentence: impl Into<Cow<'static, str>>, term: impl Into<String>) -> Self {
        Self {
            sentence: sentence.into(),
            term: Some(term.into()),
        }
    }

    fn axiom_form(profile: Profile, condition: AxiomFormCondition) -> String {
        let profile = ProfileName::of(profile);
        match condition {
            AxiomFormCondition::ExcludedKind(kind) => format!(
                "{profile} has no {} statements.",
                kind.functional_syntax_production()
            ),
            AxiomFormCondition::ObjectPropertyChain => {
                format!("{profile} has no property chains (ObjectPropertyChain).")
            }
        }
    }

    fn el_class(condition: ElClassCondition) -> Cow<'static, str> {
        match condition {
            ElClassCondition::DisallowedKind(kind) => format!(
                "OWL 2 EL has no {} class expressions.",
                kind.functional_syntax_production()
            )
            .into(),
            ElClassCondition::NominalArity { .. } => {
                "In OWL 2 EL, ObjectOneOf lists exactly one individual.".into()
            }
            ElClassCondition::InverseObjectProperty => "OWL 2 EL has no inverse properties.".into(),
            ElClassCondition::AnonymousIndividual => Self::unnamed(Profile::El),
        }
    }

    fn ql_class(position: QlClassPosition, condition: QlClassCondition) -> Cow<'static, str> {
        let place = match position {
            QlClassPosition::SubClass => "as the more specific class",
            QlClassPosition::SuperClass => "as the more general class",
            QlClassPosition::Assertion => "as the class of an individual",
        };
        match condition {
            QlClassCondition::DisallowedKind(kind) => format!(
                "OWL 2 QL does not allow {} {place}.",
                kind.functional_syntax_production()
            ),
            QlClassCondition::ExpectedOwlThingFiller => {
                format!("In OWL 2 QL, ObjectSomeValuesFrom used {place} must end in owl:Thing.")
            }
            QlClassCondition::ExpectedNamedFiller => {
                format!("In OWL 2 QL, ObjectSomeValuesFrom used {place} must end in a named class.")
            }
        }
        .into()
    }

    fn rl_class(position: RlClassPosition, condition: RlClassCondition) -> Cow<'static, str> {
        let place = match position {
            RlClassPosition::SubClass => "as the more specific class",
            RlClassPosition::SuperClass => "as the more general class",
            RlClassPosition::Equivalent => "in an EquivalentClasses statement",
        };
        match condition {
            RlClassCondition::DisallowedKind(kind) => format!(
                "OWL 2 RL does not allow {} {place}.",
                kind.functional_syntax_production()
            ),
            RlClassCondition::OwlThing => format!("OWL 2 RL does not allow owl:Thing {place}."),
            RlClassCondition::MaximumCardinality => {
                "In OWL 2 RL, a maximum cardinality can only be 0 or 1.".to_owned()
            }
        }
        .into()
    }

    fn data_range(profile: &str, condition: DataRangeCondition) -> Cow<'static, str> {
        match condition {
            DataRangeCondition::DisallowedKind(kind) => format!(
                "{profile} has no {} data ranges.",
                kind.functional_syntax_production()
            ),
            DataRangeCondition::UnsupportedDatatype => {
                format!("{profile} does not have this datatype.")
            }
            DataRangeCondition::EnumerationArity { .. } => {
                format!("In {profile}, DataOneOf lists exactly one value.")
            }
        }
        .into()
    }

    fn no_datatype(profile: Profile) -> Cow<'static, str> {
        format!("{} does not have this datatype.", ProfileName::of(profile)).into()
    }

    fn unnamed(profile: Profile) -> Cow<'static, str> {
        format!(
            "{} has no individuals without a name (blank nodes).",
            ProfileName::of(profile)
        )
        .into()
    }

    fn ill_typed(literal: &OwlLiteral) -> Self {
        Self::about(
            "The text of the value is not a valid value of its datatype.",
            Self::literal(literal),
        )
    }

    const fn undeclared(kind: EntityKind) -> &'static str {
        match kind {
            EntityKind::Class => "A class is used but never declared.",
            EntityKind::ObjectProperty => "An object property is used but never declared.",
            EntityKind::DataProperty => "A data property is used but never declared.",
            EntityKind::AnnotationProperty => "An annotation property is used but never declared.",
            EntityKind::NamedIndividual => "An individual is used but never declared.",
            EntityKind::Datatype => "A datatype is used but never declared.",
        }
    }

    const fn simple(position: SimplePropertyPosition) -> &'static str {
        match position {
            SimplePropertyPosition::ObjectMinCardinality => "ObjectMinCardinality",
            SimplePropertyPosition::ObjectMaxCardinality => "ObjectMaxCardinality",
            SimplePropertyPosition::ObjectExactCardinality => "ObjectExactCardinality",
            SimplePropertyPosition::ObjectHasSelf => "ObjectHasSelf",
            SimplePropertyPosition::FunctionalObjectProperty => "FunctionalObjectProperty",
            SimplePropertyPosition::InverseFunctionalObjectProperty => {
                "InverseFunctionalObjectProperty"
            }
            SimplePropertyPosition::IrreflexiveObjectProperty => "IrreflexiveObjectProperty",
            SimplePropertyPosition::AsymmetricObjectProperty => "AsymmetricObjectProperty",
            SimplePropertyPosition::DisjointObjectProperties => "DisjointObjectProperties",
        }
    }

    fn property(property: &ObjectPropertyExpression) -> String {
        match property {
            ObjectPropertyExpression::Named(iri) | ObjectPropertyExpression::InverseOf(iri) => {
                iri.as_str().to_owned()
            }
        }
    }

    /// The value and its datatype, with long text cut.
    fn literal(literal: &OwlLiteral) -> String {
        const CHARACTERS: usize = 80;
        let text = literal.lexical();
        let text = match text.char_indices().nth(CHARACTERS) {
            Some((end, _)) => format!("{}…", &text[..end]),
            None => text.to_owned(),
        };
        format!("{text:?}^^{}", literal.metadata().datatype().as_str())
    }
}
