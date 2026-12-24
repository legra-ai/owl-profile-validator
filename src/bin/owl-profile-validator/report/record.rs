//! The JSON records, one per line.
//!
//! Documented in `docs/command-line/json.md`. Fields are added over time,
//! never renamed or removed.

use serde::Serialize;

use super::finding::Part;
use crate::args::TargetName;

/// One line of JSON output, told apart by `type`.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Record<'a> {
    /// A statement that breaks a rule, written when it is found.
    Violation(ViolationRecord<'a>),
    /// An imported ontology no local file was found for.
    MissingImport {
        import: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        imported_by: Option<&'a str>,
        hint: String,
    },
    /// Statements that are not OWL 2, one record per kind.
    Unreadable {
        kind: &'static str,
        reason: &'static str,
        spec: &'static str,
        count: u64,
        // bounded: the first few statements of the kind.
        examples: Vec<UnreadableRecord<'a>>,
    },
    /// Something worth knowing that changes no answer.
    Note { message: String },
    /// The answer for one target.
    Verdict(VerdictRecord),
    /// The last record of a run that ended with verdicts.
    Summary(SummaryRecord<'a>),
    /// The last record of a run that failed.
    Error { message: String, exit_code: u8 },
}

#[derive(Debug, Serialize)]
pub struct ViolationRecord<'a> {
    /// The library's name of the check.
    pub check: &'static str,
    /// The requested targets the violation counts against.
    // bounded: the four targets.
    pub targets: Vec<TargetName>,
    pub title: &'static str,
    pub reason: &'a str,
    /// The name or value at fault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub term: Option<&'a str>,
    pub spec: String,
    /// The statement in OWL functional syntax, with full IRIs.
    pub statement: Option<&'a str>,
    /// Why there is no statement, such as one longer than 64 KiB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement_omitted: Option<&'a str>,
    pub part: Part,
    pub file: &'a str,
    pub ontology: Option<&'a str>,
    pub certain: bool,
}

#[derive(Debug, Serialize)]
pub struct UnreadableRecord<'a> {
    pub statement: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub term: Option<&'a str>,
    pub file: &'a str,
}

/// Whether the ontology fits a target.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Fits,
    DoesNotFit,
    Undecided,
}

/// Why an answer is undecided.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Doubted {
    MissingImport,
    UnreadableStatements,
    IncompleteCheck,
}

#[derive(Debug, Serialize)]
pub struct VerdictRecord {
    pub target: TargetName,
    pub outcome: Outcome,
    /// Empty unless the outcome is `undecided`.
    // bounded: the three reasons.
    pub because: Vec<Doubted>,
    pub violations: u64,
    // bounded: the checks of the library.
    pub checks: Vec<CheckRecord>,
}

/// A check that did not pass.
#[derive(Debug, Serialize)]
pub struct CheckRecord {
    pub check: &'static str,
    pub violations: u64,
    /// Whether the check stops at the first violation, so that there may be
    /// more.
    pub first_only: bool,
    /// Why the check could not finish.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undecided: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SummaryRecord<'a> {
    // bounded: one name per input file.
    pub inputs: Vec<&'a str>,
    /// The targets the exit code answers for.
    // bounded: the four targets.
    pub required: Vec<TargetName>,
    pub documents: usize,
    pub axioms: u64,
    pub missing_imports: usize,
    pub unreadable_statements: u64,
    pub elapsed_ms: u128,
    pub version: &'static str,
    pub exit_code: u8,
}
