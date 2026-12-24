//! Takes the violations of a scan, one at a time.

use owl_profile_validator::{ClosureItem, SinkFlow, Site, Violation, ViolationSink};

use super::{
    answers::Doubt,
    closure::{Closure, Handle},
    refusals::Refusals,
};
use crate::report::{Finding, OutputError, Quote, Report};

/// A violation blaming a statement that is no longer at hand.
///
/// The rules that look at the whole ontology report at the end, or blame an
/// earlier statement. The statement is read again after the scan.
#[derive(Debug)]
pub struct Pending {
    pub finding: Finding,
    pub document: usize,
    /// The statement's place among the axioms of its document.
    pub axiom: u64,
}

/// What a scan knows between two items.
#[derive(Debug)]
pub struct Progress {
    // bounded: one entry per document: the number of axioms before it.
    pub starts: Vec<u64>,
    /// Axioms offered to the scan so far.
    pub axioms: u64,
    // bounded: each whole-ontology rule reports at most one violation per
    // target it judges.
    pub pending: Vec<Pending>,
}

/// The sink for the violations found while one item is checked.
pub struct ItemSink<'s> {
    pub report: &'s mut Report,
    pub progress: &'s mut Progress,
    pub closure: &'s Closure,
    pub refusals: &'s Refusals,
    /// The item being checked; none once the closure has ended.
    pub item: Option<&'s ClosureItem>,
}

impl ItemSink<'_> {
    fn document(&self, site: Site) -> Option<&Handle> {
        self.closure.documents().get(site.document().index())
    }

    /// The item at hand, when it is what `site` names.
    fn at_hand(&self, site: Site) -> Option<&ClosureItem> {
        match (site, self.item?) {
            (Site::Axiom { position, .. }, item @ ClosureItem::Axiom(_)) => {
                (position.ordinal() == self.progress.axioms).then_some(item)
            }
            (Site::OntologyAnnotation { .. }, item @ ClosureItem::OntologyAnnotation { .. })
            | (Site::Ontology(_), item @ ClosureItem::Ontology { .. }) => Some(item),
            _ => None,
        }
    }
}

impl ViolationSink for ItemSink<'_> {
    type Error = OutputError;

    async fn report(&mut self, violation: Violation<'_>) -> Result<SinkFlow, OutputError> {
        let doubt = Doubt {
            missing_imports: !self.closure.missing().is_empty(),
            refusals: !self.refusals.is_empty(),
        };
        let certain = doubt.leaves_certain(violation.check());
        let mut finding = Finding::new(&violation, certain, self.document(violation.site));
        if self.report.quotes(&finding) {
            if let Some(item) = self.at_hand(violation.site) {
                finding.quote = Quote::of(item).await;
            } else if let Site::Axiom { document, position } = violation.site {
                let start = self.progress.starts.get(document.index()).copied();
                self.progress.pending.push(Pending {
                    finding,
                    document: document.index(),
                    axiom: position.ordinal().saturating_sub(start.unwrap_or(0)),
                });
                return Ok(SinkFlow::Continue);
            }
        }
        self.report.finding(finding).await?;
        Ok(SinkFlow::Continue)
    }
}
