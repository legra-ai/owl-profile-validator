//! What is known once a scan has ended.

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use owl_profile_validator::{TargetSet, Verdicts};
use owl_rdf_mapping::RefusalKind;

use crate::{
    exit::ExitStatus,
    imports::MissingImport,
    memory::MemoryShortage,
    place::FileName,
    scan::{Answers, RefusalGroup, Rivals, Unread},
};

/// What is known once a scan has ended.
#[derive(Debug)]
pub struct Summary {
    // bounded: one name per input file.
    pub inputs: Vec<FileName>,
    /// Documents loaded, the inputs included.
    pub documents: usize,
    /// Axioms checked.
    pub axioms: u64,
    pub elapsed: Duration,
    pub verdicts: Verdicts,
    pub answers: Answers,
    /// The targets the exit code answers for.
    pub required: TargetSet,
    pub status: ExitStatus,
    // bounded: one entry per missing import.
    pub missing: Vec<MissingImport>,
    // bounded: one group per refusal kind.
    pub refusals: BTreeMap<RefusalKind, RefusalGroup>,
    // bounded: one entry per ontology IRI declared by several documents.
    pub rivals: Vec<Rivals>,
    // bounded: one entry per document that was not read completely.
    pub unread: Vec<Unread>,
    // bounded: one entry per file searched for imports.
    pub unreadable: Vec<PathBuf>,
    // bounded: one entry per file passed over in a named directory.
    pub skipped: Vec<PathBuf>,
    /// Whether the run used more memory than it was given.
    pub shortage: Option<MemoryShortage>,
}

impl Summary {
    /// Statements that are not OWL 2.
    pub fn refused(&self) -> u64 {
        self.refusals.values().map(|group| group.count).sum()
    }

    /// Things worth knowing that change no answer, one sentence each.
    pub fn notes(&self) -> impl Iterator<Item = String> + '_ {
        let rivals = self.rivals.iter().map(|rivals| {
            format!(
                "{} and {} both say they are the ontology {}, but differ. Both were checked.",
                rivals.files[0], rivals.files[1], rivals.ontology
            )
        });
        let unread = self.unread.iter().map(|one| {
            let why = if one.passed_over.named_graph_statements > 0 {
                " An ontology is in the default graph."
            } else {
                ""
            };
            format!("{}: {}.{why}", one.file, one.passed_over)
        });
        let skipped = self.skipped.iter().map(|path| {
            format!(
                "{} was passed over: it is not an ontology.",
                FileName::of(path)
            )
        });
        // Only worth a word when an import was not found.
        let unreadable = self
            .unreadable
            .iter()
            .filter(|_| !self.missing.is_empty())
            .map(|path| {
                format!(
                    "{} could not be read while looking for imports.",
                    FileName::of(path)
                )
            });
        let shortage = self.shortage.iter().map(ToString::to_string);
        rivals
            .chain(unread)
            .chain(skipped)
            .chain(unreadable)
            .chain(shortage)
    }
}
