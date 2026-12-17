//! Every closure check and per-axiom check of the validator, as probes.
//!
//! The checks are async but do no I/O; each call is driven to completion
//! in place so its time is measured inside the check.

use futures_executor::block_on;
use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, AnonymousIndividualForest, AnonymousIndividualGraph,
    AnonymousOperands, DatatypeAdmission, DatatypeDefinitionOrder, DatatypeDefinitions,
    DeclarationDisjointness, DefinedDatatypeUses, ElChainRanges, EntityDeclarationCoverage,
    Profile, PropertyHierarchyRegularity, ReservedDeclarations, SimpleObjectProperties,
    check_annotation_anonymous_individuals, check_assertion_individuals, check_axiom_data_ranges,
    check_axiom_form, check_axiom_literal_datatypes, check_axiom_literal_lexical_forms,
    check_datatype_declaration, check_el_axiom_object_properties, check_el_class_expressions,
    check_ql_class_positions, check_rl_class_positions, check_rl_predefined_properties,
    check_top_data_property_usage,
};

use crate::{
    axiom_rule::AxiomRule,
    closure_probe::{ClosureProbe, ScopedProbe},
    probe::{Probe, Scope, summarize},
};

/// The work budget given to every closure check: far above FIBO's needs, so
/// exhaustion is a finding about the check rather than about the input.
pub const GENEROUS_BUDGET: usize = 1 << 40;

const PROFILES: [Profile; 3] = [Profile::El, Profile::Ql, Profile::Rl];

/// Build one probe per closure check and per (rule, profile) pair.
#[must_use]
pub fn probes(budget: usize) -> Vec<Box<dyn Probe>> {
    // bounded: a fixed list of checks, independent of the input.
    let mut probes = closure_probes(budget);
    probes.extend(rule_probes());
    probes
}

fn closure_probes(budget: usize) -> Vec<Box<dyn Probe>> {
    let dl = Scope::Dl;
    vec![
        ClosureProbe::over_axioms(
            "AnnotationPropertyDeclarationCoverage",
            dl,
            AnnotationPropertyDeclarationCoverage::new(budget),
        ),
        ClosureProbe::over_axioms(
            "EntityDeclarationCoverage",
            dl,
            EntityDeclarationCoverage::new(budget),
        ),
        ClosureProbe::over_axioms(
            "ReservedDeclarations",
            dl,
            ReservedDeclarations::new(budget),
        ),
        ClosureProbe::over_axioms(
            "DeclarationDisjointness",
            dl,
            DeclarationDisjointness::new(budget),
        ),
        ClosureProbe::over_axioms("DatatypeAdmission", dl, DatatypeAdmission::new(budget)),
        ClosureProbe::over_axioms("DatatypeDefinitions", dl, DatatypeDefinitions::new(budget)),
        ClosureProbe::over_axioms(
            "DatatypeDefinitionOrder",
            dl,
            DatatypeDefinitionOrder::new(budget),
        ),
        ClosureProbe::over_axioms("DefinedDatatypeUses", dl, DefinedDatatypeUses::new(budget)),
        ClosureProbe::over_axioms(
            "SimpleObjectProperties",
            dl,
            SimpleObjectProperties::new(budget),
        ),
        ClosureProbe::over_axioms(
            "PropertyHierarchyRegularity",
            dl,
            PropertyHierarchyRegularity::new(budget),
        ),
        ClosureProbe::over_axioms(
            "ElChainRanges",
            Scope::Profile(Profile::El),
            ElChainRanges::new(budget),
        ),
        ScopedProbe::boxed("AnonymousOperands", dl, AnonymousOperands::new(budget)),
        ScopedProbe::boxed(
            "AnonymousIndividualForest",
            dl,
            AnonymousIndividualForest::new(budget),
        ),
        ScopedProbe::boxed(
            "AnonymousIndividualGraph",
            dl,
            AnonymousIndividualGraph::new(budget),
        ),
    ]
}

fn rule_probes() -> Vec<Box<dyn Probe>> {
    let mut probes: Vec<Box<dyn Probe>> = vec![
        AxiomRule::boxed(
            "check_axiom_literal_lexical_forms (ill-typed)",
            Scope::Dl,
            Box::new(|axiom| {
                block_on(check_axiom_literal_lexical_forms(axiom))
                    .ok()
                    .flatten()
                    .map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_axiom_literal_lexical_forms (undecided)",
            Scope::Dl,
            Box::new(|axiom| {
                block_on(check_axiom_literal_lexical_forms(axiom))
                    .err()
                    .map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_top_data_property_usage",
            Scope::Dl,
            Box::new(|axiom| block_on(check_top_data_property_usage(axiom)).map(|v| summarize(&v))),
        ),
        AxiomRule::boxed(
            "check_el_class_expressions",
            Scope::Profile(Profile::El),
            Box::new(|axiom| block_on(check_el_class_expressions(axiom)).map(|v| summarize(&v))),
        ),
        AxiomRule::boxed(
            "check_el_axiom_object_properties",
            Scope::Profile(Profile::El),
            Box::new(|axiom| {
                block_on(check_el_axiom_object_properties(axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_ql_class_positions",
            Scope::Profile(Profile::Ql),
            Box::new(|axiom| block_on(check_ql_class_positions(axiom)).map(|v| summarize(&v))),
        ),
        AxiomRule::boxed(
            "check_rl_class_positions",
            Scope::Profile(Profile::Rl),
            Box::new(|axiom| block_on(check_rl_class_positions(axiom)).map(|v| summarize(&v))),
        ),
        AxiomRule::boxed(
            "check_rl_predefined_properties",
            Scope::Profile(Profile::Rl),
            Box::new(|axiom| {
                block_on(check_rl_predefined_properties(axiom)).map(|v| summarize(&v))
            }),
        ),
    ];
    for profile in PROFILES {
        probes.extend(profile_rules(profile));
    }
    probes
}

fn profile_rules(profile: Profile) -> Vec<Box<dyn Probe>> {
    let scope = Scope::Profile(profile);
    vec![
        AxiomRule::boxed(
            "check_axiom_form",
            scope,
            Box::new(move |axiom| {
                block_on(check_axiom_form(profile, axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_axiom_data_ranges",
            scope,
            Box::new(move |axiom| {
                block_on(check_axiom_data_ranges(profile, axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_assertion_individuals",
            scope,
            Box::new(move |axiom| {
                block_on(check_assertion_individuals(profile, axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_axiom_literal_datatypes",
            scope,
            Box::new(move |axiom| {
                block_on(check_axiom_literal_datatypes(profile, axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_datatype_declaration",
            scope,
            Box::new(move |axiom| {
                block_on(check_datatype_declaration(profile, axiom)).map(|v| summarize(&v))
            }),
        ),
        AxiomRule::boxed(
            "check_annotation_anonymous_individuals",
            scope,
            Box::new(move |axiom| {
                block_on(check_annotation_anonymous_individuals(profile, axiom))
                    .map(|v| summarize(&v))
            }),
        ),
    ]
}
