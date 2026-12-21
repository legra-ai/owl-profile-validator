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

/// One closure-wide check over items of type `I`, absent when no selected
/// target runs it, once it has ended, or once the sink has stopped every
/// target it counts against.
struct Slot<C, I> {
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
            check: targets.map(|_| check()),
            targets,
            item: PhantomData,
        }
    }

    /// The check, while one of its targets is among `active`. A check no
    /// active target needs is dropped with its state.
    fn wanted(&mut self, active: TargetSet) -> Option<&mut C> {
        if self.targets?.intersection(active).is_none() {
            self.check = None;
        }
        self.check.as_mut()
    }

    /// Offer the next item; `Some` once the check has ended early, by
    /// deciding its verdict or by giving up.
    async fn observe(
        &mut self,
        active: TargetSet,
        position: AxiomPosition,
        item: &I,
    ) -> Option<Result<Option<C::Violation>, C::Error>> {
        let check = self.wanted(active)?;
        if let Err(error) = check.observe(position, item).await {
            self.check = None;
            return Some(Err(error));
        }
        if !check.is_decided() {
            return None;
        }
        Some(self.check.take()?.finish().await)
    }

    /// The verdict after the last item; `None` when the check is absent.
    async fn finish(mut self, active: TargetSet) -> Option<Result<Option<C::Violation>, C::Error>> {
        self.wanted(active)?;
        Some(self.check?.finish().await)
    }
}

/// Collects the checks that end during one step.
struct Settlements<B: 'static> {
    // bounded: at most one entry per closure-wide check.
    ended: Vec<Settlement<B>>,
}

impl<B: 'static> Settlements<B> {
    fn note<V: Blamed, E: GaveUp>(
        &mut self,
        check: CheckKind,
        ended: Option<Result<Option<V>, E>>,
        evidence: fn(V) -> Evidence<'static, B>,
    ) {
        let Some(result) = ended else {
            return;
        };
        let ending = match result {
            Ok(None) => Ending::Passed,
            Ok(Some(violation)) => Ending::Violated {
                position: violation.blamed_axiom(),
                evidence: evidence(violation),
            },
            Err(error) => Ending::GaveUp(error.reason()),
        };
        self.ended.push(Settlement { check, ending });
    }
}

type Plain<C, B> = Slot<C, Axiom<OwlLiteral, B>>;
type Scoped<C, B> = Slot<C, ScopedAxiom<OwlLiteral, B>>;

/// Every closure-wide check the selected targets run.
pub(super) struct ClosureChecks<B> {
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

    /// Offer one axiom to every running check that an `active` target needs;
    /// the checks that ended on it.
    pub(super) async fn observe(
        &mut self,
        active: TargetSet,
        position: AxiomPosition,
        scoped: &ScopedAxiom<OwlLiteral, B>,
    ) -> Vec<Settlement<B>> {
        use CheckKind as K;
        use Evidence as E;
        let axiom = scoped.axiom();
        let mut out = Settlements { ended: Vec::new() };
        let ended = self.el_chain_ranges.observe(active, position, axiom).await;
        out.note(K::ElChainRanges, ended, E::ElChainRanges);
        let ended = self
            .reserved_declarations
            .observe(active, position, axiom)
            .await;
        out.note(K::ReservedDeclarations, ended, E::ReservedDeclarations);
        let ended = self
            .declaration_disjointness
            .observe(active, position, axiom)
            .await;
        out.note(
            K::DeclarationDisjointness,
            ended,
            E::DeclarationDisjointness,
        );
        let ended = self
            .entity_declarations
            .observe(active, position, axiom)
            .await;
        out.note(
            K::EntityDeclarationCoverage,
            ended,
            E::EntityDeclarationCoverage,
        );
        let ended = self
            .annotation_declarations
            .observe(active, position, axiom)
            .await;
        out.note(
            K::AnnotationPropertyDeclarationCoverage,
            ended,
            E::AnnotationPropertyDeclarationCoverage,
        );
        let ended = self
            .datatype_admission
            .observe(active, position, axiom)
            .await;
        out.note(K::DatatypeAdmission, ended, E::DatatypeAdmission);
        let ended = self
            .datatype_definitions
            .observe(active, position, axiom)
            .await;
        out.note(K::DatatypeDefinitions, ended, E::DatatypeDefinitions);
        let ended = self.datatype_order.observe(active, position, axiom).await;
        out.note(
            K::DatatypeDefinitionOrder,
            ended,
            E::DatatypeDefinitionOrder,
        );
        let ended = self
            .defined_datatype_uses
            .observe(active, position, axiom)
            .await;
        out.note(K::DefinedDatatypeUses, ended, E::DefinedDatatypeUses);
        let ended = self
            .simple_properties
            .observe(active, position, axiom)
            .await;
        out.note(K::SimpleObjectProperties, ended, E::SimpleObjectProperties);
        let ended = self.regularity.observe(active, position, axiom).await;
        out.note(
            K::PropertyHierarchyRegularity,
            ended,
            E::PropertyHierarchyRegularity,
        );
        let ended = self
            .anonymous_operands
            .observe(active, position, scoped)
            .await;
        out.note(K::AnonymousOperands, ended, E::AnonymousOperands);
        let ended = self.anonymous_graph.observe(active, position, scoped).await;
        out.note(
            K::AnonymousIndividualGraph,
            ended,
            E::AnonymousIndividualGraph,
        );
        out.ended
    }

    /// The verdict of every check still running for an `active` target
    /// after the last axiom.
    pub(super) async fn finish(self, active: TargetSet) -> Vec<Settlement<B>> {
        use CheckKind as K;
        use Evidence as E;
        let mut out = Settlements { ended: Vec::new() };
        let ended = self.el_chain_ranges.finish(active).await;
        out.note(K::ElChainRanges, ended, E::ElChainRanges);
        let ended = self.reserved_declarations.finish(active).await;
        out.note(K::ReservedDeclarations, ended, E::ReservedDeclarations);
        let ended = self.declaration_disjointness.finish(active).await;
        out.note(
            K::DeclarationDisjointness,
            ended,
            E::DeclarationDisjointness,
        );
        let ended = self.entity_declarations.finish(active).await;
        out.note(
            K::EntityDeclarationCoverage,
            ended,
            E::EntityDeclarationCoverage,
        );
        let ended = self.annotation_declarations.finish(active).await;
        out.note(
            K::AnnotationPropertyDeclarationCoverage,
            ended,
            E::AnnotationPropertyDeclarationCoverage,
        );
        let ended = self.datatype_admission.finish(active).await;
        out.note(K::DatatypeAdmission, ended, E::DatatypeAdmission);
        let ended = self.datatype_definitions.finish(active).await;
        out.note(K::DatatypeDefinitions, ended, E::DatatypeDefinitions);
        let ended = self.datatype_order.finish(active).await;
        out.note(
            K::DatatypeDefinitionOrder,
            ended,
            E::DatatypeDefinitionOrder,
        );
        let ended = self.defined_datatype_uses.finish(active).await;
        out.note(K::DefinedDatatypeUses, ended, E::DefinedDatatypeUses);
        let ended = self.simple_properties.finish(active).await;
        out.note(K::SimpleObjectProperties, ended, E::SimpleObjectProperties);
        let ended = self.regularity.finish(active).await;
        out.note(
            K::PropertyHierarchyRegularity,
            ended,
            E::PropertyHierarchyRegularity,
        );
        let ended = self.anonymous_operands.finish(active).await;
        out.note(K::AnonymousOperands, ended, E::AnonymousOperands);
        let ended = self.anonymous_graph.finish(active).await;
        out.note(
            K::AnonymousIndividualGraph,
            ended,
            E::AnonymousIndividualGraph,
        );
        out.ended
    }
}
