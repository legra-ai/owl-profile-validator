//! The result for people.

use super::{
    count::Count,
    finding::Finding,
    group::{Groups, ReasonGroup},
    output::{Output, OutputError},
    paint::{Paint, Tone},
    quote::Quote,
    refused::Refused,
    rule::Rule,
    shorten::Shorten,
    summary::Summary,
    table::ResultTable,
};
use crate::{exit::ExitStatus, scan::RefusalExample};

/// Writes text for people: the table, then the violations by rule.
#[derive(Debug)]
pub struct Human {
    output: Output,
    paint: Paint,
    groups: Groups,
    /// Write each violation when it is found, instead of examples at the end.
    all: bool,
}

impl Human {
    /// Names shown before a list is cut short.
    const LISTED: usize = 10;

    pub fn new(all: bool) -> Self {
        Self {
            output: Output::new(),
            paint: Paint::for_stdout(),
            groups: Groups::default(),
            all,
        }
    }

    pub fn quotes(&self, finding: &Finding) -> bool {
        self.all || self.groups.has_room(finding)
    }

    pub async fn finding(&mut self, finding: Finding) -> Result<(), OutputError> {
        if !self.all {
            self.groups.add(finding);
            return Ok(());
        }
        let text = format!(
            "{}: {}\n{}\n",
            self.paint.text(Tone::Heading, finding.rule.owner_name()),
            finding.reason.sentence,
            self.example(&finding, "  ")
        );
        self.output.write(&text).await
    }

    pub async fn tick(&mut self) -> Result<(), OutputError> {
        self.output.tick().await
    }

    pub async fn finish(&mut self, summary: &Summary) -> Result<(), OutputError> {
        let mut text = Self::headline(summary);
        text.push_str("\n\n");
        text.push_str(&ResultTable::render(summary, self.paint));
        self.output.write(&text).await?;
        self.missing(summary).await?;
        self.refused(summary).await?;
        let mut last_owner = None;
        for (rule, reasons) in self.groups.by_rule() {
            let owner = rule.owner_name();
            if last_owner != Some(owner) {
                let note = if rule.profile().is_none() {
                    " (every profile includes these rules)"
                } else {
                    ""
                };
                let heading = self.paint.text(Tone::Heading, format!("Rules of {owner}"));
                self.output.write(&format!("\n{heading}{note}\n")).await?;
                last_owner = Some(owner);
            }
            let text = self.group(rule, &reasons);
            self.output.write(&text).await?;
        }
        for note in summary.notes() {
            self.output.write(&format!("\nNote: {note}\n")).await?;
        }
        self.output
            .write(&format!("\n{}\n", Self::conclusion(summary)))
            .await?;
        self.output.flush().await
    }

    fn headline(summary: &Summary) -> String {
        let named = match summary.inputs.as_slice() {
            [one] => one.to_string(),
            several => Count::from(several.len()).of("file", "files"),
        };
        let imported = summary.documents.saturating_sub(summary.inputs.len());
        let imports = if imported == 0 {
            String::new()
        } else {
            let count = Count::from(imported);
            format!(
                " and {}",
                count.of("imported ontology", "imported ontologies")
            )
        };
        format!(
            "Checked {named}{imports}: {}.",
            Count(summary.axioms).of("statement", "statements")
        )
    }

    async fn missing(&mut self, summary: &Summary) -> Result<(), OutputError> {
        if summary.missing.is_empty() {
            return Ok(());
        }
        let count = Count::from(summary.missing.len());
        let heading = format!(
            "{} not found",
            count.of("imported ontology was", "imported ontologies were")
        );
        let mut text = format!("\n{}\n", self.paint.text(Tone::Heading, heading));
        text.push_str(
            "  Without them no profile can be confirmed. Nothing was looked up online.\n",
        );
        let shown = if self.all { usize::MAX } else { Self::LISTED };
        for missing in summary.missing.iter().take(shown) {
            let importer = missing
                .importer
                .as_ref()
                .map(|file| format!(" (imported by {file})"))
                .unwrap_or_default();
            text.push_str(&format!("    {}{importer}\n", missing.import.iri()));
            text.push_str(&format!(
                "      {}\n",
                self.paint.text(Tone::Quiet, missing.hint())
            ));
        }
        text.push_str(&Self::more("    ", summary.missing.len(), shown));
        self.output.write(&text).await
    }

    async fn refused(&mut self, summary: &Summary) -> Result<(), OutputError> {
        if summary.refusals.is_empty() {
            return Ok(());
        }
        let heading = format!(
            "{} not OWL 2 and could not be checked",
            Count(summary.refused()).of("statement is", "statements are")
        );
        let mut text = format!("\n{}\n", self.paint.text(Tone::Heading, heading));
        text.push_str(&format!(
            "  {}\n",
            self.paint.text(Tone::Quiet, Refused::SPEC)
        ));
        if !summary.missing.is_empty() {
            text.push_str("  Names declared in the missing ontologies are one likely cause.\n");
        }
        for (kind, group) in &summary.refusals {
            text.push_str(&format!(
                "    {} ({})\n",
                Refused::sentence(*kind),
                Count(group.count)
            ));
            for example in &group.examples {
                text.push_str(&self.refused_example(example));
            }
        }
        self.output.write(&text).await
    }

    fn refused_example(&self, example: &RefusalExample) -> String {
        let term = example
            .term
            .as_ref()
            .map(|term| format!("        about {term}\n"))
            .unwrap_or_default();
        format!(
            "      {}\n{term}        {}\n",
            Shorten::statement(&example.statement),
            self.paint.text(Tone::Quiet, format!("in {}", example.file))
        )
    }

    fn group(&self, rule: Rule, reasons: &[(&str, &ReasonGroup)]) -> String {
        let total = reasons.iter().map(|(_, group)| group.count).sum();
        let count = if rule.stops_at_first() {
            "the first one found".to_owned()
        } else {
            Count(total).to_string()
        };
        let mut text = format!(
            "\n  {} ({count})\n  {}\n",
            self.paint.text(Tone::Heading, rule.title()),
            self.paint.text(Tone::Quiet, rule.spec())
        );
        // One reason gets a few examples; several get one each.
        let examples = if reasons.len() == 1 {
            Groups::EXAMPLES
        } else {
            1
        };
        for (sentence, group) in reasons {
            if reasons.len() == 1 {
                text.push_str(&format!("    {sentence}\n"));
            } else {
                text.push_str(&format!("    {sentence} ({})\n", Count(group.count)));
            }
            for example in group.examples.iter().take(examples) {
                text.push_str(&self.example(example, "      "));
            }
            if reasons.len() == 1 {
                let count = usize::try_from(group.count).unwrap_or(usize::MAX);
                text.push_str(&Self::more("      ", count, examples));
            }
        }
        text
    }

    fn example(&self, finding: &Finding, indent: &str) -> String {
        let statement = match &finding.quote {
            Quote::Statement(text) => Shorten::statement(text),
            Quote::Omitted(reason) => format!("(statement not shown: {reason})"),
            Quote::None => "(the statement could not be found again)".to_owned(),
        };
        let mut text = format!("{indent}{statement}\n");
        if let Some(term) = &finding.reason.term {
            text.push_str(&format!("{indent}  about {term}\n"));
        }
        if !finding.certain {
            text.push_str(&format!(
                "{indent}  This may be settled by what is missing, so it does not count yet.\n"
            ));
        }
        let place = format!("in {}", finding.file);
        text.push_str(&format!(
            "{indent}  {}\n",
            self.paint.text(Tone::Quiet, place)
        ));
        text
    }

    fn more(indent: &str, count: usize, shown: usize) -> String {
        match count.saturating_sub(shown) {
            0 => String::new(),
            more => format!("{indent}... and {} more\n", Count::from(more)),
        }
    }

    fn conclusion(summary: &Summary) -> String {
        let names: Vec<_> = summary.required.iter().map(ResultTable::name).collect();
        let names = names.join(", ");
        match summary.status {
            ExitStatus::Fits if summary.required.len() > 1 => {
                format!("The ontology fits every profile asked for: {names}.")
            }
            ExitStatus::Fits => format!("The ontology fits {names}."),
            ExitStatus::DoesNotFit => {
                let broken: Vec<_> = summary
                    .answers
                    .iter()
                    .filter(|one| {
                        summary.required.contains(one.target)
                            && one.answer == crate::scan::Answer::DoesNotFit
                    })
                    .map(|one| ResultTable::name(one.target))
                    .collect();
                format!("The ontology does not fit {}.", broken.join(", "))
            }
            ExitStatus::Unreadable => format!(
                "Undecided for {names}: some statements are not OWL 2 and could not be checked."
            ),
            _ if !summary.missing.is_empty() => {
                format!("Undecided for {names}: an imported ontology is missing.")
            }
            _ => format!("Undecided for {names}: some rules could not be fully checked."),
        }
    }
}
