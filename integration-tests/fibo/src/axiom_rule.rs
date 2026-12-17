//! Per-axiom profile checks behind the probe interface.

use owl_profile_validator::{
    AxiomPosition, Profile, check_annotation_anonymous_individuals, check_assertion_individuals,
    check_axiom_data_ranges, check_axiom_form, check_axiom_literal_datatypes,
    check_axiom_literal_lexical_forms, check_datatype_declaration,
    check_el_axiom_object_properties, check_el_class_expressions, check_ql_class_positions,
    check_rl_class_positions, check_rl_predefined_properties, check_top_data_property_usage,
};
use owl_structural_model::Axiom;

use crate::{
    item::ClosureAxiom,
    probe::{Outcome, Probe, ProbeFuture, ProbeReport, Scope, Stopwatch, summarize},
};

/// One per-axiom check of the validator; profile-specific rules carry their
/// profile.
#[derive(Debug, Clone, Copy)]
pub enum Rule {
    LexicalFormsIllTyped,
    LexicalFormsUndecided,
    TopDataPropertyUsage,
    ElClassExpressions,
    ElAxiomObjectProperties,
    QlClassPositions,
    RlClassPositions,
    RlPredefinedProperties,
    AxiomForm(Profile),
    AxiomDataRanges(Profile),
    AssertionIndividuals(Profile),
    AxiomLiteralDatatypes(Profile),
    DatatypeDeclaration(Profile),
    AnnotationAnonymousIndividuals(Profile),
}

impl Rule {
    /// The rules that apply whatever the profile.
    pub const GENERAL: [Self; 8] = [
        Self::LexicalFormsIllTyped,
        Self::LexicalFormsUndecided,
        Self::TopDataPropertyUsage,
        Self::ElClassExpressions,
        Self::ElAxiomObjectProperties,
        Self::QlClassPositions,
        Self::RlClassPositions,
        Self::RlPredefinedProperties,
    ];

    /// The rules parameterized by `profile`.
    #[must_use]
    pub fn of_profile(profile: Profile) -> [Self; 6] {
        [
            Self::AxiomForm(profile),
            Self::AxiomDataRanges(profile),
            Self::AssertionIndividuals(profile),
            Self::AxiomLiteralDatatypes(profile),
            Self::DatatypeDeclaration(profile),
            Self::AnnotationAnonymousIndividuals(profile),
        ]
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::LexicalFormsIllTyped => "check_axiom_literal_lexical_forms (ill-typed)",
            Self::LexicalFormsUndecided => "check_axiom_literal_lexical_forms (undecided)",
            Self::TopDataPropertyUsage => "check_top_data_property_usage",
            Self::ElClassExpressions => "check_el_class_expressions",
            Self::ElAxiomObjectProperties => "check_el_axiom_object_properties",
            Self::QlClassPositions => "check_ql_class_positions",
            Self::RlClassPositions => "check_rl_class_positions",
            Self::RlPredefinedProperties => "check_rl_predefined_properties",
            Self::AxiomForm(_) => "check_axiom_form",
            Self::AxiomDataRanges(_) => "check_axiom_data_ranges",
            Self::AssertionIndividuals(_) => "check_assertion_individuals",
            Self::AxiomLiteralDatatypes(_) => "check_axiom_literal_datatypes",
            Self::DatatypeDeclaration(_) => "check_datatype_declaration",
            Self::AnnotationAnonymousIndividuals(_) => "check_annotation_anonymous_individuals",
        }
    }

    #[must_use]
    pub fn scope(self) -> Scope {
        match self {
            Self::LexicalFormsIllTyped
            | Self::LexicalFormsUndecided
            | Self::TopDataPropertyUsage => Scope::Dl,
            Self::ElClassExpressions | Self::ElAxiomObjectProperties => Scope::Profile(Profile::El),
            Self::QlClassPositions => Scope::Profile(Profile::Ql),
            Self::RlClassPositions | Self::RlPredefinedProperties => Scope::Profile(Profile::Rl),
            Self::AxiomForm(profile)
            | Self::AxiomDataRanges(profile)
            | Self::AssertionIndividuals(profile)
            | Self::AxiomLiteralDatatypes(profile)
            | Self::DatatypeDeclaration(profile)
            | Self::AnnotationAnonymousIndividuals(profile) => Scope::Profile(profile),
        }
    }

    /// The first violation's summary, if `axiom` violates the rule.
    pub async fn evaluate(self, axiom: &Axiom) -> Option<String> {
        match self {
            Self::LexicalFormsIllTyped => check_axiom_literal_lexical_forms(axiom)
                .await
                .ok()
                .flatten()
                .map(|v| summarize(&v)),
            Self::LexicalFormsUndecided => check_axiom_literal_lexical_forms(axiom)
                .await
                .err()
                .map(|v| summarize(&v)),
            Self::TopDataPropertyUsage => check_top_data_property_usage(axiom)
                .await
                .map(|v| summarize(&v)),
            Self::ElClassExpressions => check_el_class_expressions(axiom)
                .await
                .map(|v| summarize(&v)),
            Self::ElAxiomObjectProperties => check_el_axiom_object_properties(axiom)
                .await
                .map(|v| summarize(&v)),
            Self::QlClassPositions => check_ql_class_positions(axiom).await.map(|v| summarize(&v)),
            Self::RlClassPositions => check_rl_class_positions(axiom).await.map(|v| summarize(&v)),
            Self::RlPredefinedProperties => check_rl_predefined_properties(axiom)
                .await
                .map(|v| summarize(&v)),
            Self::AxiomForm(profile) => check_axiom_form(profile, axiom)
                .await
                .map(|v| summarize(&v)),
            Self::AxiomDataRanges(profile) => check_axiom_data_ranges(profile, axiom)
                .await
                .map(|v| summarize(&v)),
            Self::AssertionIndividuals(profile) => check_assertion_individuals(profile, axiom)
                .await
                .map(|v| summarize(&v)),
            Self::AxiomLiteralDatatypes(profile) => check_axiom_literal_datatypes(profile, axiom)
                .await
                .map(|v| summarize(&v)),
            Self::DatatypeDeclaration(profile) => check_datatype_declaration(profile, axiom)
                .await
                .map(|v| summarize(&v)),
            Self::AnnotationAnonymousIndividuals(profile) => {
                check_annotation_anonymous_individuals(profile, axiom)
                    .await
                    .map(|v| summarize(&v))
            }
        }
    }
}

/// A per-axiom check applied to every axiom of the closure.
pub struct AxiomRule {
    rule: Rule,
    stopwatch: Stopwatch,
    observed: u64,
    violations: u64,
    first: Option<String>,
}

impl AxiomRule {
    /// Wrap a rule; every violation is counted, the first one is kept.
    #[must_use]
    pub fn boxed(rule: Rule) -> Box<dyn Probe> {
        Box::new(Self {
            rule,
            stopwatch: Stopwatch::default(),
            observed: 0,
            violations: 0,
            first: None,
        })
    }
}

impl Probe for AxiomRule {
    fn observe<'a>(
        &'a mut self,
        position: AxiomPosition,
        item: &'a ClosureAxiom,
    ) -> ProbeFuture<'a, ()> {
        Box::pin(async move {
            self.observed += 1;
            let verdict = self.stopwatch.time(self.rule.evaluate(item.axiom())).await;
            if let Some(summary) = verdict {
                self.violations += 1;
                if self.first.is_none() {
                    self.first = Some(format!("{position} in {}: {summary}", item.document()));
                }
            }
        })
    }

    fn finish(self: Box<Self>) -> ProbeFuture<'static, ProbeReport> {
        Box::pin(async move {
            let outcome = match self.first {
                None => Outcome::Clean,
                Some(first) => Outcome::Violation {
                    first,
                    count: Some(self.violations),
                },
            };
            ProbeReport {
                name: self.rule.name(),
                scope: self.rule.scope(),
                elapsed: self.stopwatch.elapsed(),
                observed: self.observed,
                outcome,
            }
        })
    }
}
