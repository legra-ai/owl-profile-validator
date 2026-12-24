//! The single streaming pass that runs every check of the selected targets.

use std::{convert::Infallible, future::poll_fn, hash::Hash, pin::pin};

use futures_core::Stream;
use owl_structural_model::{Annotation, BlankNodeId, OntologyId, OwlLiteral};

use crate::{
    AxiomPosition, DocumentId, ScopedAxiom,
    cooperative::Cooperation,
    membership::{
        budget::CheckBudget,
        check_kind::CheckSubject,
        closure_checks::{ClosureChecks, Ending, Settlement},
        documents::Documents,
        error::MembershipError,
        item::{ClosureItem, Site},
        local_checks::Finding,
        run::CheckRun,
        selection::TargetSelection,
        sink::{SinkFlow, ViolationSink},
        tally::Tally,
        target::Target,
        target_set::TargetSet,
        verdict::UndecidedReason,
        violation::Violation,
    },
};

/// Decides whether an imports closure is in an OWL 2 profile, or satisfies
/// the OWL 2 DL restrictions, in one pass.
///
/// The scan is created for a single [`Target`] and returns one
/// [`Verdict`](crate::Verdict), or for a [`TargetSet`] and returns
/// [`Verdicts`](crate::Verdicts), one per target. Either way the closure is
/// read once and each check is executed once: every target includes the
/// OWL 2 DL restrictions, so their checks and the state they keep are
/// shared, and only the rules of each selected profile are added. Asking
/// about all four targets therefore costs little more than asking about one.
///
/// The scan runs every check that [`CheckKind::applicability`] lists for a
/// selected target: each item is offered to every per-item check and to
/// every closure-wide check, then dropped. Violations go to a
/// [`ViolationSink`] one at a time, each naming the targets it counts
/// against; every verdict carries one outcome per check.
///
/// [`scan`](Self::scan) pulls the closure from a stream. A caller that
/// produces the items itself calls [`observe`](Self::observe) for each one
/// and then [`finish`](Self::finish).
///
/// [`CheckKind::applicability`]: crate::CheckKind::applicability
pub struct MembershipScan<B = BlankNodeId, T = Target> {
    selection: T,
    // bounded: fixed lists of check executions, independent of the input.
    header_runs: Vec<CheckRun>,
    annotation_runs: Vec<CheckRun>,
    axiom_runs: Vec<CheckRun>,
    closure: ClosureChecks<B>,
    tally: Tally,
    documents: Documents,
    next_axiom: AxiomPosition,
}

impl<B, T> MembershipScan<B, T>
where
    B: Clone + Eq + Hash + Send + Sync + 'static,
    T: TargetSelection,
{
    /// Prepare every check of `selection` — one [`Target`] or a
    /// [`TargetSet`] — giving each closure-wide check `budget`.
    #[must_use]
    pub fn new(selection: T, budget: CheckBudget) -> Self {
        let selected = selection.targets();
        Self {
            selection,
            header_runs: CheckRun::of(CheckSubject::OntologyHeader, selected),
            annotation_runs: CheckRun::of(CheckSubject::OntologyAnnotation, selected),
            axiom_runs: CheckRun::of(CheckSubject::Axiom, selected),
            closure: ClosureChecks::new(selected, budget),
            tally: Tally::new(selected),
            documents: Documents::default(),
            next_axiom: AxiomPosition::FIRST,
        }
    }

    /// What the closure is validated against.
    #[must_use]
    pub fn targets(&self) -> TargetSet {
        self.tally.selected()
    }

    /// [`SinkFlow::Stop`] once the sink has stopped every target.
    const fn flow(&self) -> SinkFlow {
        match self.tally.active() {
            Some(_) => SinkFlow::Continue,
            None => SinkFlow::Stop,
        }
    }

    /// Offer the next item of the closure to every check.
    ///
    /// Returns [`SinkFlow::Stop`] once the sink has stopped every target;
    /// further items are then ignored. Otherwise returns
    /// [`SinkFlow::Continue`], also while only some targets are stopped.
    ///
    /// # Errors
    ///
    /// Returns the sink's error, or a
    /// [`ClosureInputError`](crate::ClosureInputError) when the item does
    /// not follow the document protocol of [`ClosureItem`].
    pub async fn observe<K>(
        &mut self,
        item: &ClosureItem<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<SinkFlow, MembershipError<Infallible, K::Error>>
    where
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        if self.tally.active().is_none() {
            return Ok(SinkFlow::Stop);
        }
        match item {
            ClosureItem::Ontology { document, id } => {
                self.documents
                    .open(*document, self.next_axiom)
                    .map_err(MembershipError::Input)?;
                self.observe_ontology(*document, id, sink).await
            }
            ClosureItem::OntologyAnnotation {
                document,
                annotation,
            } => {
                self.documents
                    .within(*document)
                    .map_err(MembershipError::Input)?;
                self.observe_annotation(*document, annotation, sink).await
            }
            ClosureItem::Axiom(scoped) => {
                self.documents
                    .within(scoped.document())
                    .map_err(MembershipError::Input)?;
                self.observe_axiom(scoped, sink).await
            }
        }
        .map_err(MembershipError::Sink)?;
        Ok(self.flow())
    }

    /// The answer after the last item: one verdict for a single target, one
    /// per target for a set.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when it cannot take a violation that a
    /// closure-wide check reports at the end of the closure.
    pub async fn finish<K>(mut self, sink: &mut K) -> Result<T::Answer, K::Error>
    where
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        if let Some(active) = self.tally.active() {
            let ended = self.closure.finish(active).await;
            Self::settle(&mut self.tally, &self.documents, ended, sink).await?;
        }
        // The per-item checks have now seen every item, for the targets the
        // sink did not stop.
        for run in self
            .header_runs
            .iter()
            .chain(&self.annotation_runs)
            .chain(&self.axiom_runs)
        {
            if let Some(targets) = self.tally.live(run.targets()) {
                self.tally.passed(run.check(), targets);
            }
        }
        let verdicts = self
            .tally
            .verdicts(self.documents.count(), self.next_axiom.ordinal());
        Ok(self.selection.answer(verdicts))
    }

    /// Pull the closure from `items` one item at a time and return the
    /// answer: one verdict for a single target, one per target for a set.
    ///
    /// The next item is requested only after the previous one has been
    /// checked, its violations delivered and the item dropped. Pulling stops
    /// when the sink has stopped every target. The scan hands control back
    /// to the executor at a fixed interval, even when the stream and the
    /// sink are always ready.
    ///
    /// # Errors
    ///
    /// Returns the source's error, the sink's error, or a
    /// [`ClosureInputError`](crate::ClosureInputError).
    pub async fn scan<S, E, K>(
        mut self,
        items: S,
        sink: &mut K,
    ) -> Result<T::Answer, MembershipError<E, K::Error>>
    where
        S: Stream<Item = Result<ClosureItem<OwlLiteral, B>, E>> + Send,
        E: Send,
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        let mut items = pin!(items);
        let mut cooperation = Cooperation::new();
        while self.tally.active().is_some() {
            let Some(item) = poll_fn(|context| items.as_mut().poll_next(context)).await else {
                break;
            };
            let item = item.map_err(MembershipError::Source)?;
            self.observe(&item, sink)
                .await
                .map_err(MembershipError::with_source)?;
            cooperation.tick().await;
        }
        self.finish(sink).await.map_err(MembershipError::Sink)
    }

    async fn observe_ontology<K>(
        &mut self,
        document: DocumentId,
        id: &OntologyId,
        sink: &mut K,
    ) -> Result<(), K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let site = Site::Ontology(document);
        for run in &self.header_runs {
            let Some(targets) = self.tally.live(run.targets()) else {
                continue;
            };
            let finding = run.check().judge_ontology(id).await;
            Self::deliver(&mut self.tally, run, targets, site, finding, sink).await?;
        }
        Ok(())
    }

    async fn observe_annotation<K>(
        &mut self,
        document: DocumentId,
        annotation: &Annotation<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<(), K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let site = Site::OntologyAnnotation {
            document,
            annotation: self.documents.annotation(),
        };
        for run in &self.annotation_runs {
            let Some(targets) = self.tally.live(run.targets()) else {
                continue;
            };
            let finding = run
                .check()
                .judge_ontology_annotation(run.profile(), annotation)
                .await;
            Self::deliver(&mut self.tally, run, targets, site, finding, sink).await?;
        }
        Ok(())
    }

    async fn observe_axiom<K>(
        &mut self,
        scoped: &ScopedAxiom<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<(), K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let position = self.next_axiom;
        self.next_axiom = position.next();
        let site = Site::Axiom {
            document: scoped.document(),
            position,
        };
        for run in &self.axiom_runs {
            let Some(targets) = self.tally.live(run.targets()) else {
                continue;
            };
            let finding = run.check().judge_axiom(run.profile(), scoped.axiom()).await;
            if matches!(finding, Finding::Clean) {
                continue;
            }
            Self::deliver(&mut self.tally, run, targets, site, finding, sink).await?;
        }
        let Some(active) = self.tally.active() else {
            return Ok(());
        };
        let ended = self.closure.observe(active, position, scoped).await;
        if ended.is_empty() {
            return Ok(());
        }
        Self::settle(&mut self.tally, &self.documents, ended, sink).await
    }

    /// Record one per-item finding against `targets`, the targets of `run`
    /// the scan still works for, and hand a violation to the sink.
    async fn deliver<K>(
        tally: &mut Tally,
        run: &CheckRun,
        targets: TargetSet,
        site: Site,
        finding: Finding<'_, B>,
        sink: &mut K,
    ) -> Result<(), K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let check = run.check();
        match finding {
            Finding::Clean => {}
            Finding::Violation(evidence) => {
                tally.violated(check, targets);
                let violation = Violation {
                    site,
                    evidence,
                    targets,
                };
                tally.heed(sink.report(violation).await?);
            }
            Finding::LiteralBeyondLimits => tally.undecided(
                check,
                targets,
                UndecidedReason::LiteralBeyondLimits { first: site },
            ),
            Finding::NotExecuted => tally.undecided(check, targets, UndecidedReason::NotExecuted),
        }
        Ok(())
    }

    /// Record the closure-wide checks that ended, for the targets the scan
    /// still works for, and hand their violations to the sink.
    async fn settle<K>(
        tally: &mut Tally,
        documents: &Documents,
        ended: Vec<Settlement<B>>,
        sink: &mut K,
    ) -> Result<(), K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        for Settlement { check, ending } in ended {
            // A check whose targets the sink has stopped meanwhile is cut
            // short like the rest of their scan.
            let Some(targets) = tally.live_for(check) else {
                continue;
            };
            match ending {
                Ending::Passed => tally.passed(check, targets),
                Ending::GaveUp(reason) => tally.undecided(check, targets, reason),
                Ending::Violated { position, evidence } => {
                    tally.violated(check, targets);
                    // Every position a check reports is one this scan
                    // assigned to an axiom, after its document's header.
                    let Some(document) = documents.document_of(position) else {
                        continue;
                    };
                    let site = Site::Axiom { document, position };
                    let violation = Violation {
                        site,
                        evidence,
                        targets,
                    };
                    tally.heed(sink.report(violation).await?);
                }
            }
        }
        Ok(())
    }
}
