//! Human-readable output of a run.

use std::fmt;

use owl_profile_validator::{CheckKind, CheckOutcome, CheckScope, Target, Verdict};

use crate::{membership::TargetReport, run::FiboRun};

impl FiboRun {
    /// Checks that ended without a verdict, such as on budget exhaustion,
    /// with the target whose scan ran them.
    pub fn without_verdict(&self) -> impl Iterator<Item = (Target, CheckKind)> + '_ {
        self.scan.targets.iter().flat_map(|report| {
            let target = report.target();
            report
                .verdict
                .report()
                .undecided()
                .map(move |(check, _)| (target, check))
        })
    }

    fn write_closure(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let closure = &self.closure;
        writeln!(f, "FIBO tree: {}", self.tree.display())?;
        writeln!(f, "root document: {}", self.root.display())?;
        if let Some(merged) = &self.merged {
            writeln!(
                f,
                "merged file: {} (not pinned)",
                merged.url.unwrap_or("supplied by FIBO_QUICKSTART_FILE")
            )?;
            writeln!(f, "merged file size: {} bytes", merged.bytes)?;
            writeln!(f, "merged file sha256: {}", merged.sha256)?;
        }
        writeln!(f, "catalog entries: {}", self.catalog_entries)?;
        writeln!(f, "documents in closure: {}", closure.documents().len())?;
        writeln!(f, "triples: {}", closure.triples())?;
        writeln!(f, "distinct IRIs: {}", closure.distinct_iris())?;
        writeln!(f, "declared entities: {}", closure.declarations().len())?;
        writeln!(f, "discovery pass: {:.2?}", closure.elapsed())?;
        writeln!(f, "parse failures: {}", closure.failures().len())?;
        for failure in closure.failures() {
            writeln!(
                f,
                "  {} after {} triples: {}",
                failure.path.display(),
                failure.triples,
                failure.error
            )?;
        }
        writeln!(f, "unresolved imports: {}", closure.unresolved().len())?;
        for (iri, count) in closure.unresolved() {
            writeln!(f, "  {iri} ({count}x)")?;
        }
        Ok(())
    }

    fn write_decode(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let decode = &self.decode;
        writeln!(f, "decode + check pass: {:.2?}", decode.elapsed)?;
        writeln!(f, "axioms: {}", decode.axioms)?;
        writeln!(
            f,
            "ontology headers: {}, imports: {}, ontology annotations: {}",
            decode.ontologies, decode.imports, decode.ontology_annotations
        )?;
        writeln!(f, "refused main triples: {}", decode.refused())?;
        writeln!(
            f,
            "documents ended by a read failure: {}",
            decode.access_failures
        )?;
        writeln!(
            f,
            "largest document graph: {} triples",
            decode.largest_document_triples
        )?;
        writeln!(f, "refused main triples by kind:")?;
        for (kind, refusal) in &decode.refusals {
            writeln!(f, "  {:>7}  {kind}", refusal.count)?;
            writeln!(f, "           first: {}", refusal.first)?;
        }
        writeln!(
            f,
            "entities refused for missing typing: {} distinct; most frequent:",
            decode.untyped.len()
        )?;
        for (entity, refusals) in decode.top_untyped(15) {
            writeln!(f, "  {refusals:>7}  {entity}")?;
        }
        Ok(())
    }

    fn write_targets(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "verdicts (one MembershipScan over all four targets, {:.2?} inside the scan):",
            self.scan.elapsed
        )?;
        let targets = &self.scan.targets;
        let dl = targets
            .iter()
            .find(|report| report.target() == Target::OwlDl);
        for report in targets {
            report.write(f, dl)?;
        }
        Ok(())
    }
}

impl TargetReport {
    /// Whether a profile's report repeats this check with the outcome the
    /// OWL 2 DL report already printed.
    fn repeats(&self, dl: Option<&Self>, check: CheckKind) -> bool {
        self.target() != Target::OwlDl
            && check.scope() == CheckScope::OwlDl
            && dl.is_some_and(|dl| {
                dl.verdict.report().outcome(check) == self.verdict.report().outcome(check)
            })
    }

    fn write(&self, f: &mut fmt::Formatter<'_>, dl: Option<&Self>) -> fmt::Result {
        let membership = self.verdict.report();
        let verdict = match &self.verdict {
            Verdict::Member(_) => "member",
            Verdict::NonMember(_) => "NOT a member",
            Verdict::Undecided(_) => "UNDECIDED",
        };
        writeln!(
            f,
            "{}: {verdict} ({} documents, {} axioms)",
            self.target(),
            membership.documents(),
            membership.axioms()
        )?;
        let mut repeated = 0usize;
        for (check, outcome) in membership.outcomes() {
            if self.repeats(dl, check) {
                repeated += 1;
                continue;
            }
            let line = match outcome {
                CheckOutcome::NotApplicable => continue,
                CheckOutcome::CoveredBy(other) => format!("covered by {}", other.name()),
                CheckOutcome::Passed => "clean".to_owned(),
                CheckOutcome::Violated(count) => format!(
                    "{count} violation(s); first: {}",
                    self.first_violation(check).unwrap_or("not delivered")
                ),
                CheckOutcome::Undecided(reason) => format!("NO VERDICT: {reason}"),
            };
            writeln!(f, "  {}: {line}", check.name())?;
        }
        if repeated > 0 {
            writeln!(
                f,
                "  {repeated} OWL 2 DL checks: shared with OWL 2 DL, same outcomes"
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for FiboRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_closure(f)?;
        self.write_decode(f)?;
        self.write_targets(f)?;
        writeln!(
            f,
            "peak RSS: {:.1} MiB after discovery, {:.1} MiB after checks",
            self.peaks.after_discovery.mebibytes(),
            self.peaks.after_checks.mebibytes()
        )?;
        writeln!(f, "total: {:.2?}", self.total)
    }
}
