//! From the library's verdicts to answers an author can rely on.

use owl_profile_validator::{CheckKind, CheckOutcome, Target, TargetSet, Verdict, Verdicts};

use crate::exit::ExitStatus;

/// Whether the ontology fits one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Every rule holds, and everything was seen.
    Fits,
    /// A rule is broken, whatever the parts that were not seen say.
    DoesNotFit,
    /// Some statements are not OWL 2, so they could not be checked.
    Unreadable,
    /// Not everything could be checked, and nothing seen settles it.
    Undecided,
}

/// What a run could not see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Doubt {
    /// An imported ontology is missing.
    pub missing_imports: bool,
    /// Statements were refused by the mapping from RDF.
    pub refusals: bool,
}

impl Doubt {
    /// Whether a violation of `check` stands in spite of what was not seen.
    ///
    /// Most rules forbid something: a statement that breaks one stays wrong
    /// whatever else the ontology says. These demand something, such as a
    /// declaration, and what was not seen may contain it.
    pub const fn leaves_certain(self, check: CheckKind) -> bool {
        let demands = matches!(
            check,
            CheckKind::EntityDeclarationCoverage
                | CheckKind::AnnotationPropertyDeclarationCoverage
                | CheckKind::DatatypeAdmission
                | CheckKind::ElChainRanges
        );
        !(demands && (self.missing_imports || self.refusals))
    }
}

/// The result for one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetAnswer {
    pub target: Target,
    pub answer: Answer,
    /// The violations reported.
    pub violations: u64,
    /// Whether there may be more, because a rule that looks at the whole
    /// ontology reports only the first statement breaking it.
    pub at_least: bool,
    /// Whether a rule gave up, for example at the work limit.
    pub gave_up: bool,
}

/// The result for every requested target.
#[derive(Debug, Clone)]
pub struct Answers {
    // bounded: one entry per target.
    answers: Vec<TargetAnswer>,
}

impl Answers {
    /// Weigh `verdicts` with what the run could not see.
    pub fn new(verdicts: &Verdicts, doubt: Doubt) -> Self {
        Self {
            answers: verdicts
                .iter()
                .map(|verdict| TargetAnswer::new(verdict, doubt))
                .collect(),
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, TargetAnswer> {
        self.answers.iter()
    }

    /// The exit status for the targets the run was asked about: a certain
    /// "no" outweighs what could not be read, and that outweighs doubt.
    pub fn status(&self, required: TargetSet) -> ExitStatus {
        let any = |answer| {
            self.iter()
                .any(|one| required.contains(one.target) && one.answer == answer)
        };
        if any(Answer::DoesNotFit) {
            ExitStatus::DoesNotFit
        } else if any(Answer::Unreadable) {
            ExitStatus::Unreadable
        } else if any(Answer::Undecided) {
            ExitStatus::Undecided
        } else {
            ExitStatus::Fits
        }
    }
}

impl TargetAnswer {
    fn new(verdict: &Verdict, doubt: Doubt) -> Self {
        let report = verdict.report();
        let certain = report
            .violated()
            .any(|(check, _)| doubt.leaves_certain(check));
        let answer = if certain {
            Answer::DoesNotFit
        } else if doubt.missing_imports {
            Answer::Undecided
        } else if doubt.refusals {
            Answer::Unreadable
        } else if verdict.is_member() {
            Answer::Fits
        } else {
            Answer::Undecided
        };
        Self {
            target: verdict.target(),
            answer,
            violations: report.violated().map(|(_, count)| count.get()).sum(),
            at_least: report
                .violated()
                .any(|(check, _)| check.subject() == owl_profile_validator::CheckSubject::Closure),
            gave_up: report
                .outcomes()
                .any(|(_, outcome)| matches!(outcome, CheckOutcome::Undecided(_))),
        }
    }
}
