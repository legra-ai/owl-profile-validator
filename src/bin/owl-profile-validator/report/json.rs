//! The result for programs: one JSON object per line.

use owl_profile_validator::{CheckOutcome, CheckSubject, Verdict};

use super::{
    finding::Finding,
    output::{Output, OutputError},
    record::{
        CheckRecord, Doubted, Outcome, Record, SummaryRecord, UnreadableRecord, VerdictRecord,
        ViolationRecord,
    },
    refused::Refused,
    summary::Summary,
};
use crate::{
    args::TargetName,
    exit::ExitStatus,
    scan::{Answer, TargetAnswer},
};

/// Writes one JSON object per line.
#[derive(Debug)]
pub struct Json {
    output: Output,
}

impl Json {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub async fn finding(&mut self, finding: Finding) -> Result<(), OutputError> {
        self.record(&Record::Violation(ViolationRecord {
            check: finding.rule.check().name(),
            targets: finding.targets.iter().map(TargetName::from).collect(),
            title: finding.rule.title(),
            reason: &finding.reason.sentence,
            term: finding.reason.term.as_deref(),
            spec: finding.rule.spec(),
            statement: finding.quote.text(),
            statement_omitted: finding.quote.omitted(),
            part: finding.part,
            file: finding.file.as_str(),
            ontology: finding.ontology.as_deref(),
            certain: finding.certain,
        }))
        .await
    }

    pub async fn tick(&mut self) -> Result<(), OutputError> {
        self.output.tick().await
    }

    pub async fn finish(&mut self, summary: &Summary) -> Result<(), OutputError> {
        for missing in &summary.missing {
            self.record(&Record::MissingImport {
                import: missing.import.iri().as_str(),
                imported_by: missing.importer.as_ref().map(|file| file.as_str()),
                hint: missing.hint(),
            })
            .await?;
        }
        for (kind, group) in &summary.refusals {
            self.record(&Record::Unreadable {
                kind: Refused::code(*kind),
                reason: Refused::sentence(*kind),
                spec: Refused::SPEC,
                count: group.count,
                examples: group
                    .examples
                    .iter()
                    .map(|example| UnreadableRecord {
                        statement: &example.statement,
                        term: example.term.as_deref(),
                        file: example.file.as_str(),
                    })
                    .collect(),
            })
            .await?;
        }
        for message in summary.notes() {
            self.record(&Record::Note { message }).await?;
        }
        for answer in summary.answers.iter() {
            if let Some(verdict) = summary.verdicts.verdict(answer.target) {
                self.record(&Record::Verdict(Self::verdict(answer, verdict, summary)))
                    .await?;
            }
        }
        self.record(&Record::Summary(SummaryRecord {
            inputs: summary.inputs.iter().map(|file| file.as_str()).collect(),
            required: summary.required.iter().map(TargetName::from).collect(),
            documents: summary.documents,
            axioms: summary.axioms,
            missing_imports: summary.missing.len(),
            unreadable_statements: summary.refused(),
            elapsed_ms: summary.elapsed.as_millis(),
            version: env!("CARGO_PKG_VERSION"),
            exit_code: summary.status.code(),
        }))
        .await?;
        self.output.flush().await
    }

    pub async fn failed(&mut self, message: String, status: ExitStatus) -> Result<(), OutputError> {
        self.record(&Record::Error {
            message,
            exit_code: status.code(),
        })
        .await?;
        self.output.flush().await
    }

    fn verdict(answer: &TargetAnswer, verdict: &Verdict, summary: &Summary) -> VerdictRecord {
        let outcome = match answer.answer {
            Answer::Fits => Outcome::Fits,
            Answer::DoesNotFit => Outcome::DoesNotFit,
            Answer::Unreadable | Answer::Undecided => Outcome::Undecided,
        };
        let because = if matches!(outcome, Outcome::Undecided) {
            [
                (!summary.missing.is_empty(), Doubted::MissingImport),
                (!summary.refusals.is_empty(), Doubted::UnreadableStatements),
                (answer.gave_up, Doubted::IncompleteCheck),
            ]
            .into_iter()
            .filter_map(|(holds, reason)| holds.then_some(reason))
            .collect()
        } else {
            Vec::new()
        };
        VerdictRecord {
            target: answer.target.into(),
            outcome,
            because,
            violations: answer.violations,
            checks: verdict
                .report()
                .outcomes()
                .filter_map(|(check, outcome)| {
                    let (violations, undecided) = match outcome {
                        CheckOutcome::Violated(count) => (count.get(), None),
                        CheckOutcome::Undecided(reason) => (0, Some(reason.to_string())),
                        _ => return None,
                    };
                    Some(CheckRecord {
                        check: check.name(),
                        violations,
                        first_only: check.subject() == CheckSubject::Closure,
                        undecided,
                    })
                })
                .collect(),
        }
    }

    async fn record(&mut self, record: &Record<'_>) -> Result<(), OutputError> {
        let mut line = serde_json::to_string(record)?;
        line.push('\n');
        self.output.write(&line).await
    }
}
