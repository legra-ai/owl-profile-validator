//! The report of a run, in the format asked for.

use super::{finding::Finding, human::Human, json::Json, output::OutputError, summary::Summary};
use crate::{args::OutputFormat, exit::ExitStatus};

/// The report of a run, in the format asked for.
#[derive(Debug)]
pub enum Report {
    Human(Human),
    Json(Json),
}

impl Report {
    pub fn new(format: OutputFormat, all: bool) -> Self {
        match format {
            OutputFormat::Human => Self::Human(Human::new(all)),
            OutputFormat::Json => Self::Json(Json::new()),
        }
    }

    /// Whether the text of `finding`'s statement will be shown. Writing out
    /// a statement nobody sees would be a waste of time.
    pub fn quotes(&self, finding: &Finding) -> bool {
        match self {
            Self::Human(human) => human.quotes(finding),
            Self::Json(_) => true,
        }
    }

    /// Take one violation.
    pub async fn finding(&mut self, finding: Finding) -> Result<(), OutputError> {
        match self {
            Self::Human(human) => human.finding(finding).await,
            Self::Json(json) => json.finding(finding).await,
        }
    }

    /// Pass on text that has waited long enough.
    pub async fn tick(&mut self) -> Result<(), OutputError> {
        match self {
            Self::Human(human) => human.tick().await,
            Self::Json(json) => json.tick().await,
        }
    }

    /// Write the result.
    pub async fn finish(&mut self, summary: &Summary) -> Result<(), OutputError> {
        match self {
            Self::Human(human) => human.finish(summary).await,
            Self::Json(json) => json.finish(summary).await,
        }
    }

    /// End the report of a run that failed.
    pub async fn failed(&mut self, message: &str, status: ExitStatus) -> Result<(), OutputError> {
        match self {
            Self::Human(_) => Ok(()),
            Self::Json(json) => json.failed(message.to_owned(), status).await,
        }
    }
}
