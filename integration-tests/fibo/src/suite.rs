//! Every closure check and per-axiom check of the validator, as probes.
//!
//! Every check is async and awaited on the test's runtime; a check may
//! consult a store that has to load data, so none is driven synchronously.

use owl_profile_validator::{
    AnnotationPropertyDeclarationCoverage, AnonymousIndividualForest, AnonymousIndividualGraph,
    AnonymousOperands, DatatypeAdmission, DatatypeDefinitionOrder, DatatypeDefinitions,
    DeclarationDisjointness, DefinedDatatypeUses, ElChainRanges, EntityDeclarationCoverage,
    Profile, PropertyHierarchyRegularity, ReservedDeclarations, SimpleObjectProperties,
};

use crate::{
    axiom_rule::{AxiomRule, Rule},
    closure_probe::ClosureProbe,
    probe::{Probe, Scope},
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
        ClosureProbe::over_scoped_axioms("AnonymousOperands", dl, AnonymousOperands::new(budget)),
        ClosureProbe::over_scoped_axioms(
            "AnonymousIndividualForest",
            dl,
            AnonymousIndividualForest::new(budget),
        ),
        ClosureProbe::over_scoped_axioms(
            "AnonymousIndividualGraph",
            dl,
            AnonymousIndividualGraph::new(budget),
        ),
    ]
}

fn rule_probes() -> Vec<Box<dyn Probe>> {
    Rule::GENERAL
        .into_iter()
        .chain(PROFILES.into_iter().flat_map(Rule::of_profile))
        .map(AxiomRule::boxed)
        .collect()
}
