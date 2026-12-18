//! The single streaming pass that runs every check of a target.

use std::{convert::Infallible, fmt, future::poll_fn, hash::Hash, pin::pin};

use futures_core::Stream;
use owl_structural_model::{Annotation, BlankNodeId, OntologyId, OwlLiteral};

use crate::{
    AxiomPosition, DocumentId, ScopedAxiom,
    cooperative::Cooperation,
    membership::{
        budget::CheckBudget,
        check_kind::{CheckKind, CheckSubject},
        closure_checks::{ClosureChecks, Ending, Settlement},
        documents::Documents,
        item::{ClosureInputError, ClosureItem, Site},
        local_checks::Finding,
        sink::{SinkFlow, ViolationSink},
        target::Target,
        verdict::{Ledger, UndecidedReason, Verdict},
        violation::Violation,
    },
};

/// Why a membership scan ended without a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipError<S, K> {
    /// The closure source failed.
    Source(S),
    /// The violation sink failed.
    Sink(K),
    /// The closure stream did not follow the document protocol.
    Input(ClosureInputError),
}

impl<K> MembershipError<Infallible, K> {
    /// The same error for a caller whose own closure source can fail:
    /// [`MembershipScan::observe`] has no source, so its error names none.
    #[must_use]
    pub fn with_source<S>(self) -> MembershipError<S, K> {
        match self {
            Self::Source(never) => match never {},
            Self::Sink(error) => MembershipError::Sink(error),
            Self::Input(error) => MembershipError::Input(error),
        }
    }
}

impl<S: fmt::Display, K: fmt::Display> fmt::Display for MembershipError<S, K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => write!(formatter, "closure source failed: {error}"),
            Self::Sink(error) => write!(formatter, "violation sink failed: {error}"),
            Self::Input(error) => error.fmt(formatter),
        }
    }
}

impl<S: std::error::Error, K: std::error::Error> std::error::Error for MembershipError<S, K> {}

/// Decides whether an imports closure is in an OWL 2 profile, or satisfies
/// the OWL 2 DL restrictions, in one pass.
///
/// The scan runs every check that [`CheckKind::applicability`] lists for the
/// target: each item is offered to every per-item check and to every
/// closure-wide check, then dropped. Violations go to a [`ViolationSink`]
/// one at a time; the [`Verdict`] carries one outcome per check.
///
/// [`scan`](Self::scan) pulls the closure from a stream. A caller that
/// produces the items itself calls [`observe`](Self::observe) for each one
/// and then [`finish`](Self::finish).
pub struct MembershipScan<B = BlankNodeId> {
    target: Target,
    // bounded: fixed lists of checks, independent of the input.
    header_checks: Vec<CheckKind>,
    annotation_checks: Vec<CheckKind>,
    axiom_checks: Vec<CheckKind>,
    closure: ClosureChecks<B>,
    ledger: Ledger,
    documents: Documents,
    next_axiom: AxiomPosition,
    stopped: bool,
}

impl<B: Clone + Eq + Hash + Send + Sync + 'static> MembershipScan<B> {
    /// Prepare every check of `target`, giving each closure-wide check
    /// `budget`.
    #[must_use]
    pub fn new(target: Target, budget: CheckBudget) -> Self {
        let checks_of = |subject: CheckSubject| {
            CheckKind::ALL
                .into_iter()
                .filter(|check| check.subject() == subject && check.runs_for(target))
                .collect()
        };
        Self {
            target,
            header_checks: checks_of(CheckSubject::OntologyHeader),
            annotation_checks: checks_of(CheckSubject::OntologyAnnotation),
            axiom_checks: checks_of(CheckSubject::Axiom),
            closure: ClosureChecks::new(target, budget),
            ledger: Ledger::new(target),
            documents: Documents::default(),
            next_axiom: AxiomPosition::FIRST,
            stopped: false,
        }
    }

    /// What the closure is validated against.
    #[must_use]
    pub const fn target(&self) -> Target {
        self.target
    }

    /// Offer the next item of the closure to every check.
    ///
    /// Returns [`SinkFlow::Stop`] once the sink has asked to stop; further
    /// items are then ignored.
    ///
    /// # Errors
    ///
    /// Returns the sink's error, or a [`ClosureInputError`] when the item
    /// does not follow the document protocol of [`ClosureItem`].
    pub async fn observe<K>(
        &mut self,
        item: &ClosureItem<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<SinkFlow, MembershipError<Infallible, K::Error>>
    where
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        if self.stopped {
            return Ok(SinkFlow::Stop);
        }
        let flow = match item {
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
        self.stopped = flow == SinkFlow::Stop;
        Ok(flow)
    }

    /// The verdict after the last item.
    ///
    /// # Errors
    ///
    /// Returns the sink's error when it cannot take a violation that a
    /// closure-wide check reports at the end of the closure.
    pub async fn finish<K>(mut self, sink: &mut K) -> Result<Verdict, K::Error>
    where
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        let documents = self.documents.count();
        let axioms = self.next_axiom.ordinal();
        if self.stopped {
            return Ok(self
                .ledger
                .verdict(UndecidedReason::Stopped, documents, axioms));
        }
        let ended = self.closure.finish().await;
        let flow = Self::settle(&mut self.ledger, &self.documents, ended, sink).await?;
        if flow == SinkFlow::Stop {
            return Ok(self
                .ledger
                .verdict(UndecidedReason::Stopped, documents, axioms));
        }
        // The per-item checks have now seen every item.
        for check in self
            .header_checks
            .iter()
            .chain(&self.annotation_checks)
            .chain(&self.axiom_checks)
        {
            self.ledger.passed(*check);
        }
        Ok(self
            .ledger
            .verdict(UndecidedReason::NotExecuted, documents, axioms))
    }

    /// Pull the closure from `items` one item at a time and return the
    /// verdict.
    ///
    /// The next item is requested only after the previous one has been
    /// checked, its violations delivered and the item dropped. Pulling stops
    /// when the sink asks to stop. The scan hands control back to the
    /// executor at a fixed interval, even when the stream and the sink are
    /// always ready.
    ///
    /// # Errors
    ///
    /// Returns the source's error, the sink's error, or a
    /// [`ClosureInputError`].
    pub async fn scan<S, E, K>(
        mut self,
        items: S,
        sink: &mut K,
    ) -> Result<Verdict, MembershipError<E, K::Error>>
    where
        S: Stream<Item = Result<ClosureItem<OwlLiteral, B>, E>> + Send,
        E: Send,
        K: ViolationSink<B> + Send,
        K::Error: Send,
    {
        let mut items = pin!(items);
        let mut cooperation = Cooperation::new();
        while !self.stopped {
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
    ) -> Result<SinkFlow, K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let site = Site::Ontology(document);
        for check in &self.header_checks {
            let finding = check.judge_ontology(id).await;
            if Self::deliver(&mut self.ledger, *check, site, finding, sink).await? == SinkFlow::Stop
            {
                return Ok(SinkFlow::Stop);
            }
        }
        Ok(SinkFlow::Continue)
    }

    async fn observe_annotation<K>(
        &mut self,
        document: DocumentId,
        annotation: &Annotation<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<SinkFlow, K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let site = Site::OntologyAnnotation {
            document,
            annotation: self.documents.annotation(),
        };
        for check in &self.annotation_checks {
            let finding = check
                .judge_ontology_annotation(self.target, annotation)
                .await;
            if Self::deliver(&mut self.ledger, *check, site, finding, sink).await? == SinkFlow::Stop
            {
                return Ok(SinkFlow::Stop);
            }
        }
        Ok(SinkFlow::Continue)
    }

    async fn observe_axiom<K>(
        &mut self,
        scoped: &ScopedAxiom<OwlLiteral, B>,
        sink: &mut K,
    ) -> Result<SinkFlow, K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let position = self.next_axiom;
        self.next_axiom = position.next();
        let site = Site::Axiom {
            document: scoped.document(),
            position,
        };
        for check in &self.axiom_checks {
            let finding = check.judge_axiom(self.target, scoped.axiom()).await;
            if Self::deliver(&mut self.ledger, *check, site, finding, sink).await? == SinkFlow::Stop
            {
                return Ok(SinkFlow::Stop);
            }
        }
        let ended = self.closure.observe(position, scoped).await;
        Self::settle(&mut self.ledger, &self.documents, ended, sink).await
    }

    /// Record one per-item finding and hand a violation to the sink.
    async fn deliver<K>(
        ledger: &mut Ledger,
        check: CheckKind,
        site: Site,
        finding: Finding<'_, B>,
        sink: &mut K,
    ) -> Result<SinkFlow, K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        match finding {
            Finding::Clean => Ok(SinkFlow::Continue),
            Finding::Violation(evidence) => {
                ledger.violated(check);
                sink.report(Violation { site, evidence }).await
            }
            Finding::LiteralBeyondLimits => {
                ledger.undecided(check, UndecidedReason::LiteralBeyondLimits { first: site });
                Ok(SinkFlow::Continue)
            }
            Finding::NotExecuted => {
                ledger.undecided(check, UndecidedReason::NotExecuted);
                Ok(SinkFlow::Continue)
            }
        }
    }

    /// Record the closure-wide checks that ended and hand their violations
    /// to the sink.
    async fn settle<K>(
        ledger: &mut Ledger,
        documents: &Documents,
        ended: Vec<Settlement<B>>,
        sink: &mut K,
    ) -> Result<SinkFlow, K::Error>
    where
        K: ViolationSink<B> + Send,
    {
        let mut flow = SinkFlow::Continue;
        for Settlement { check, ending } in ended {
            match ending {
                Ending::Passed => ledger.passed(check),
                Ending::GaveUp(reason) => ledger.undecided(check, reason),
                Ending::Violated { position, evidence } => {
                    ledger.violated(check);
                    // Every position a check reports is one this scan
                    // assigned to an axiom, after its document's header.
                    let Some(document) = documents.document_of(position) else {
                        continue;
                    };
                    let site = Site::Axiom { document, position };
                    if flow == SinkFlow::Continue {
                        flow = sink.report(Violation { site, evidence }).await?;
                    }
                }
            }
        }
        Ok(flow)
    }
}
