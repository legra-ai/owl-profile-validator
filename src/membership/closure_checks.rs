//! The closure-wide checks of the selected targets, all fed from the same
//! pass. Each check exists once, whatever the number of targets it counts
//! against.

use std::{hash::Hash, marker::PhantomData};

use owl_structural_model::{Axiom, OwlLiteral};

use crate::{
    AnnotationDeclarationWorkLimit, AnnotationPropertyDeclarationCoverage, AnonymousGraphWorkLimit,
    AnonymousIndividualGraph, AnonymousOperandWorkLimit, AnonymousOperands, AxiomPosition,
    ClosureCheck, DatatypeAdmission, DatatypeAdmissionWorkLimit, DatatypeDefinitionLimit,
    DatatypeDefinitionOrder, DatatypeDefinitions, DatatypeOrderWorkLimit, DeclarationDisjointness,
    DeclarationLimit, DefinedDatatypeUses, DocumentScanError, ElChainRangeWorkLimit, ElChainRanges,
    EntityDeclarationCoverage, EntityDeclarationWorkLimit, PropertyHierarchyRegularity,
    PropertyHierarchyWorkLimit, ReservedDeclarations, ScopedAxiom, SimpleObjectProperties,
    membership::{
        budget::CheckBudget,
        check_kind::CheckKind,
        target_set::TargetSet,
        verdict::UndecidedReason,
        violation::{Blamed, Evidence},
    },
};

/// Why a closure-wide check stopped without a verdict.
trait GaveUp {
    fn reason(&self) -> UndecidedReason;
}

macro_rules! work_limits {
    ($($limit:ty),* $(,)?) => {$(
        impl GaveUp for $limit {
            fn reason(&self) -> UndecidedReason {
                UndecidedReason::WorkLimit {
                    budget: CheckBudget::new(self.limit),
                }
            }
        }
    )*};
}

work_limits!(
    AnnotationDeclarationWorkLimit,
    AnonymousGraphWorkLimit,
    AnonymousOperandWorkLimit,
    DatatypeAdmissionWorkLimit,
    DatatypeDefinitionLimit,
    DatatypeOrderWorkLimit,
    DeclarationLimit,
    ElChainRangeWorkLimit,
    EntityDeclarationWorkLimit,
    PropertyHierarchyWorkLimit,
);

impl<W: GaveUp> GaveUp for DocumentScanError<W> {
    fn reason(&self) -> UndecidedReason {
        match self {
            Self::WorkLimit(limit) => limit.reason(),
            Self::Reopened(reopened) => UndecidedReason::DocumentReopened(*reopened),
        }
    }
}

/// How one closure-wide check ended.
pub(super) enum Ending<B: 'static> {
    Passed,
    Violated {
        /// The axiom the check blames.
        position: AxiomPosition,
        evidence: Evidence<'static, B>,
    },
    GaveUp(UndecidedReason),
}

/// A closure-wide check that has ended.
pub(super) struct Settlement<B: 'static> {
    pub(super) check: CheckKind,
    pub(super) ending: Ending<B>,
}

/// Collects the checks that end during one step.
struct Settlements<B: 'static> {
    // bounded: at most one entry per closure-wide check.
    ended: Vec<Settlement<B>>,
}

/// One closure-wide check over items of type `I`, absent when no selected
/// target runs it, once it has ended, or once the sink has stopped every
/// target it counts against.
struct Slot<C, I> {
    kind: CheckKind,
    check: Option<C>,
    /// The selected targets the check counts against.
    targets: Option<TargetSet>,
    item: PhantomData<fn(&I)>,
}

impl<C, I> Slot<C, I>
where
    C: ClosureCheck<I> + Send,
    C::Violation: Blamed + Send,
    C::Error: GaveUp + Send,
    I: Sync,
{
    fn new(kind: CheckKind, selected: TargetSet, check: impl FnOnce() -> C) -> Self {
        let targets = kind.counts_against(selected);
        Self {
            kind,
            check: targets.map(|_| check()),
            targets,
            item: PhantomData,
        }
    }

    /// Drop the check with its state when none of its targets is among
    /// `active`.
    fn retain(&mut self, active: TargetSet) {
        if self
            .targets
            .is_none_or(|targets| targets.intersection(active).is_none())
        {
            self.check = None;
        }
    }

    /// Offer the next item, and settle the check if it ends early, by
    /// deciding its verdict or by giving up.
    ///
    /// Almost every item leaves almost every check running, so that path
    /// moves no violation or settlement about.
    async fn observe<B>(
        &mut self,
        position: AxiomPosition,
        item: &I,
        evidence: fn(C::Violation) -> Evidence<'static, B>,
        out: &mut Settlements<B>,
    ) {
        let Some(check) = self.check.as_mut() else {
            return;
        };
        if let Err(error) = check.observe(position, item).await {
            self.check = None;
            self.settle(Err(error), evidence, out);
            return;
        }
        if check.is_decided()
            && let Some(check) = self.check.take()
        {
            let result = check.finish().await;
            self.settle(result, evidence, out);
        }
    }

    /// Settle the check after the last item; nothing when it is absent.
    async fn finish<B>(
        mut self,
        evidence: fn(C::Violation) -> Evidence<'static, B>,
        out: &mut Settlements<B>,
    ) {
        if let Some(check) = self.check.take() {
            let result = check.finish().await;
            self.settle(result, evidence, out);
        }
    }

    #[cold]
    fn settle<B>(
        &self,
        result: Result<Option<C::Violation>, C::Error>,
        evidence: fn(C::Violation) -> Evidence<'static, B>,
        out: &mut Settlements<B>,
    ) {
        let ending = match result {
            Ok(None) => Ending::Passed,
            Ok(Some(violation)) => Ending::Violated {
                position: violation.blamed_axiom(),
                evidence: evidence(violation),
            },
            Err(error) => Ending::GaveUp(error.reason()),
        };
        out.ended.push(Settlement {
            check: self.kind,
            ending,
        });
    }
}

type Plain<C, B> = Slot<C, Axiom<OwlLiteral, B>>;
type Scoped<C, B> = Slot<C, ScopedAxiom<OwlLiteral, B>>;

/// Every closure-wide check the selected targets run.
pub(super) struct ClosureChecks<B> {
    /// The targets the scan worked for when it last offered an axiom.
    active: TargetSet,
    el_chain_ranges: Plain<ElChainRanges<OwlLiteral, B>, B>,
    reserved_declarations: Plain<ReservedDeclarations, B>,
    declaration_disjointness: Plain<DeclarationDisjointness, B>,
    entity_declarations: Plain<EntityDeclarationCoverage, B>,
    annotation_declarations: Plain<AnnotationPropertyDeclarationCoverage, B>,
    datatype_admission: Plain<DatatypeAdmission, B>,
    datatype_definitions: Plain<DatatypeDefinitions<OwlLiteral, B>, B>,
    datatype_order: Plain<DatatypeDefinitionOrder, B>,
    defined_datatype_uses: Plain<DefinedDatatypeUses, B>,
    simple_properties: Plain<SimpleObjectProperties, B>,
    regularity: Plain<PropertyHierarchyRegularity, B>,
    anonymous_operands: Scoped<AnonymousOperands<B>, B>,
    anonymous_graph: Scoped<AnonymousIndividualGraph<OwlLiteral, B>, B>,
}

impl<B: Clone + Eq + Hash + Send + Sync + 'static> ClosureChecks<B> {
    pub(super) fn new(selected: TargetSet, budget: CheckBudget) -> Self {
        use CheckKind as K;
        let units = budget.units();
        Self {
            active: selected,
            el_chain_ranges: Slot::new(K::ElChainRanges, selected, || ElChainRanges::new(units)),
            reserved_declarations: Slot::new(K::ReservedDeclarations, selected, || {
                ReservedDeclarations::new(units)
            }),
            declaration_disjointness: Slot::new(K::DeclarationDisjointness, selected, || {
                DeclarationDisjointness::new(units)
            }),
            entity_declarations: Slot::new(K::EntityDeclarationCoverage, selected, || {
                EntityDeclarationCoverage::new(units)
            }),
            annotation_declarations: Slot::new(
                K::AnnotationPropertyDeclarationCoverage,
                selected,
                || AnnotationPropertyDeclarationCoverage::new(units),
            ),
            datatype_admission: Slot::new(K::DatatypeAdmission, selected, || {
                DatatypeAdmission::new(units)
            }),
            datatype_definitions: Slot::new(K::DatatypeDefinitions, selected, || {
                DatatypeDefinitions::new(units)
            }),
            datatype_order: Slot::new(K::DatatypeDefinitionOrder, selected, || {
                DatatypeDefinitionOrder::new(units)
            }),
            defined_datatype_uses: Slot::new(K::DefinedDatatypeUses, selected, || {
                DefinedDatatypeUses::new(units)
            }),
            simple_properties: Slot::new(K::SimpleObjectProperties, selected, || {
                SimpleObjectProperties::new(units)
            }),
            regularity: Slot::new(K::PropertyHierarchyRegularity, selected, || {
                PropertyHierarchyRegularity::new(units)
            }),
            anonymous_operands: Slot::new(K::AnonymousOperands, selected, || {
                AnonymousOperands::new(units)
            }),
            anonymous_graph: Slot::new(K::AnonymousIndividualGraph, selected, || {
                AnonymousIndividualGraph::new(units)
            }),
        }
    }

    /// Drop every check that no target in `active` needs. The targets rarely
    /// change, so the checks are asked only when they do.
    fn retain(&mut self, active: TargetSet) {
        if active == self.active {
            return;
        }
        self.active = active;
        self.el_chain_ranges.retain(active);
        self.reserved_declarations.retain(active);
        self.declaration_disjointness.retain(active);
        self.entity_declarations.retain(active);
        self.annotation_declarations.retain(active);
        self.datatype_admission.retain(active);
        self.datatype_definitions.retain(active);
        self.datatype_order.retain(active);
        self.defined_datatype_uses.retain(active);
        self.simple_properties.retain(active);
        self.regularity.retain(active);
        self.anonymous_operands.retain(active);
        self.anonymous_graph.retain(active);
    }

    /// Offer one axiom to every running check that an `active` target needs;
    /// the checks that ended on it.
    pub(super) async fn observe(
        &mut self,
        active: TargetSet,
        position: AxiomPosition,
        scoped: &ScopedAxiom<OwlLiteral, B>,
    ) -> Vec<Settlement<B>> {
        use Evidence as E;
        self.retain(active);
        let axiom = scoped.axiom();
        let mut out = Settlements { ended: Vec::new() };
        self.el_chain_ranges
            .observe(position, axiom, E::ElChainRanges, &mut out)
            .await;
        self.reserved_declarations
            .observe(position, axiom, E::ReservedDeclarations, &mut out)
            .await;
        self.declaration_disjointness
            .observe(position, axiom, E::DeclarationDisjointness, &mut out)
            .await;
        self.entity_declarations
            .observe(position, axiom, E::EntityDeclarationCoverage, &mut out)
            .await;
        self.annotation_declarations
            .observe(
                position,
                axiom,
                E::AnnotationPropertyDeclarationCoverage,
                &mut out,
            )
            .await;
        self.datatype_admission
            .observe(position, axiom, E::DatatypeAdmission, &mut out)
            .await;
        self.datatype_definitions
            .observe(position, axiom, E::DatatypeDefinitions, &mut out)
            .await;
        self.datatype_order
            .observe(position, axiom, E::DatatypeDefinitionOrder, &mut out)
            .await;
        self.defined_datatype_uses
            .observe(position, axiom, E::DefinedDatatypeUses, &mut out)
            .await;
        self.simple_properties
            .observe(position, axiom, E::SimpleObjectProperties, &mut out)
            .await;
        self.regularity
            .observe(position, axiom, E::PropertyHierarchyRegularity, &mut out)
            .await;
        self.anonymous_operands
            .observe(position, scoped, E::AnonymousOperands, &mut out)
            .await;
        self.anonymous_graph
            .observe(position, scoped, E::AnonymousIndividualGraph, &mut out)
            .await;
        out.ended
    }

    /// The verdict of every check still running for an `active` target
    /// after the last axiom.
    pub(super) async fn finish(mut self, active: TargetSet) -> Vec<Settlement<B>> {
        use Evidence as E;
        self.retain(active);
        let mut out = Settlements { ended: Vec::new() };
        self.el_chain_ranges
            .finish(E::ElChainRanges, &mut out)
            .await;
        self.reserved_declarations
            .finish(E::ReservedDeclarations, &mut out)
            .await;
        self.declaration_disjointness
            .finish(E::DeclarationDisjointness, &mut out)
            .await;
        self.entity_declarations
            .finish(E::EntityDeclarationCoverage, &mut out)
            .await;
        self.annotation_declarations
            .finish(E::AnnotationPropertyDeclarationCoverage, &mut out)
            .await;
        self.datatype_admission
            .finish(E::DatatypeAdmission, &mut out)
            .await;
        self.datatype_definitions
            .finish(E::DatatypeDefinitions, &mut out)
            .await;
        self.datatype_order
            .finish(E::DatatypeDefinitionOrder, &mut out)
            .await;
        self.defined_datatype_uses
            .finish(E::DefinedDatatypeUses, &mut out)
            .await;
        self.simple_properties
            .finish(E::SimpleObjectProperties, &mut out)
            .await;
        self.regularity
            .finish(E::PropertyHierarchyRegularity, &mut out)
            .await;
        self.anonymous_operands
            .finish(E::AnonymousOperands, &mut out)
            .await;
        self.anonymous_graph
            .finish(E::AnonymousIndividualGraph, &mut out)
            .await;
        out.ended
    }
}
