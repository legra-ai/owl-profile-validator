use std::num::NonZeroUsize;

use owl_functional_codec::{Event, FunctionalReader, Limits};
use owl_profile_validator::{
    CheckBudget, ClosureItem, DiscardViolations, DocumentId, MembershipScan, TargetSet,
};
use owl_structural_model::OntologyId;
use tokio::runtime::Runtime;

use crate::subjects::Verdict;

/// The validator, driven through its async API on a current-thread runtime.
pub struct Validator {
    runtime: Runtime,
}

/// The parsed corpus, as the one document of its closure.
pub type Closure = Vec<ClosureItem>;

impl Validator {
    /// The closure checks' work budget: far above the corpus's needs.
    const BUDGET: CheckBudget = CheckBudget::new(1 << 40);

    pub fn new() -> Self {
        Self {
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .expect("current-thread runtime"),
        }
    }

    pub fn read(&self, text: &str) -> Closure {
        self.runtime.block_on(async {
            let limits = Limits {
                token_bytes: NonZeroUsize::new(4096).expect("nonzero"),
                prefixes: 16,
            };
            let mut reader = FunctionalReader::new(text.as_bytes(), limits);
            let document = DocumentId::new(0);
            let mut closure = vec![ClosureItem::ontology(document, OntologyId::anonymous())];
            while let Some(event) = reader.next_event().await.expect("corpus reads") {
                if let Event::Axiom(axiom) = event {
                    closure.push(ClosureItem::axiom(document, *axiom));
                }
            }
            closure
        })
    }

    /// Run every check of `targets` over the whole closure in one scan.
    pub fn check(&self, closure: &Closure, targets: TargetSet) -> Verdict {
        self.runtime.block_on(async {
            let mut scan = MembershipScan::new(targets, Self::BUDGET);
            for item in closure {
                scan.observe(item, &mut DiscardViolations)
                    .await
                    .expect("the closure is well ordered");
            }
            let verdicts = scan
                .finish(&mut DiscardViolations)
                .await
                .expect("discarding never fails");
            verdicts
                .into_iter()
                .map(|verdict| match verdict {
                    owl_profile_validator::Verdict::Undecided(report) => {
                        panic!("{} was not decided", report.target())
                    }
                    decided => decided.is_member(),
                })
                .collect()
        })
    }
}
