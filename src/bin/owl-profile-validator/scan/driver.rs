//! Drives a membership scan over a closure.

use std::convert::Infallible;

use futures_util::StreamExt;
use owl_profile_validator::{
    CheckBudget, ClosureItem, DocumentId, MembershipError, MembershipScan, TargetSet, Verdicts,
};
use owl_structural_model::{BlankNodeId, DocumentItem, OntologyRegistry};

use super::{
    answers::{Answers, Doubt},
    closure::{Closure, Registry},
    refusals::Refusals,
    sink::{ItemSink, Pending, Progress},
};
use crate::{
    failure::Failure,
    report::{OutputError, Quote, Report},
};

/// One scan of a closure, writing to a report.
pub struct Scan<'s> {
    registry: &'s Registry,
    closure: &'s Closure,
    refusals: &'s Refusals,
    report: &'s mut Report,
    progress: Progress,
}

impl<'s> Scan<'s> {
    pub fn new(
        registry: &'s Registry,
        closure: &'s Closure,
        refusals: &'s Refusals,
        report: &'s mut Report,
    ) -> Self {
        Self {
            registry,
            closure,
            refusals,
            report,
            progress: Progress {
                starts: Vec::with_capacity(closure.documents().len()),
                axioms: 0,
                pending: Vec::new(),
            },
        }
    }

    /// Check every statement for `targets`, handing each violation to the
    /// report before the next statement is read.
    pub async fn run(
        mut self,
        targets: TargetSet,
        budget: CheckBudget,
    ) -> Result<(Verdicts, Answers), Failure> {
        let closure = self.closure;
        let mut scan = MembershipScan::new(targets, budget);
        for (index, handle) in closure.documents().iter().enumerate() {
            let document = DocumentId::new(index);
            self.progress.starts.push(self.progress.axioms);
            let header = ClosureItem::ontology(document, handle.id().clone());
            self.observe(&mut scan, &header).await?;
            let mut items = self
                .registry
                .items(handle)
                .await
                .map_err(Failure::Closure)?;
            while let Some(item) = items.next().await {
                match item.map_err(Failure::Closure)? {
                    DocumentItem::Axiom(axiom) => {
                        let item = ClosureItem::axiom(document, axiom);
                        self.observe(&mut scan, &item).await?;
                        self.progress.axioms += 1;
                    }
                    DocumentItem::OntologyAnnotation(annotation) => {
                        let item = ClosureItem::ontology_annotation(document, *annotation);
                        self.observe(&mut scan, &item).await?;
                    }
                }
                self.report.tick().await?;
            }
        }
        let verdicts = scan
            .finish(&mut self.sink(None))
            .await
            .map_err(Failure::Output)?;
        let doubt = Doubt {
            missing_imports: !closure.missing().is_empty(),
            refusals: !self.refusals.is_empty(),
        };
        self.quote_pending().await?;
        let answers = Answers::new(&verdicts, doubt);
        Ok((verdicts, answers))
    }

    async fn observe(
        &mut self,
        scan: &mut MembershipScan<BlankNodeId, TargetSet>,
        item: &ClosureItem,
    ) -> Result<(), Failure> {
        tokio::task::consume_budget().await;
        // No sink of this tool stops a scan early.
        scan.observe(item, &mut self.sink(Some(item)))
            .await
            .map(|_| ())
            .map_err(Self::failure)
    }

    fn sink<'i>(&'i mut self, item: Option<&'i ClosureItem>) -> ItemSink<'i> {
        ItemSink {
            report: self.report,
            progress: &mut self.progress,
            closure: self.closure,
            refusals: self.refusals,
            item,
        }
    }

    /// Report the violations whose statement was not at hand, reading each
    /// document that has some once more.
    async fn quote_pending(&mut self) -> Result<(), Failure> {
        self.refusals.pause();
        let mut pending = std::mem::take(&mut self.progress.pending);
        pending.sort_by_key(|one| (one.document, one.axiom));
        for (index, handle) in self.closure.documents().iter().enumerate() {
            let mut wanted: Vec<&mut Pending> = pending
                .iter_mut()
                .filter(|one| one.document == index)
                .collect();
            let Some(last) = wanted.last().map(|one| one.axiom) else {
                continue;
            };
            let mut items = self
                .registry
                .items(handle)
                .await
                .map_err(Failure::Closure)?;
            let mut axiom = 0;
            while axiom <= last {
                let Some(item) = items.next().await else {
                    break;
                };
                if let DocumentItem::Axiom(found) = item.map_err(Failure::Closure)? {
                    if wanted.iter().any(|one| one.axiom == axiom) {
                        let item = ClosureItem::axiom(DocumentId::new(index), found);
                        let quote = Quote::of(&item).await;
                        for one in wanted.iter_mut().filter(|one| one.axiom == axiom) {
                            one.finding.quote = quote.clone();
                        }
                    }
                    axiom += 1;
                }
            }
        }
        for one in pending {
            self.report.finding(one.finding).await?;
        }
        Ok(())
    }

    fn failure(error: MembershipError<Infallible, OutputError>) -> Failure {
        match error {
            MembershipError::Input(error) => Failure::Protocol(error),
            MembershipError::Sink(error) => Failure::Output(error),
            MembershipError::Source(never) => match never {},
        }
    }
}
