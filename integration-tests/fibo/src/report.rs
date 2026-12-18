//! Human-readable output of a run.

use std::fmt;

use owl_profile_validator::Profile;

use crate::{
    probe::{Outcome, ProbeReport, Scope},
    run::FiboRun,
};

impl FiboRun {
    /// Probes that ended without a verdict, such as on budget exhaustion.
    pub fn without_verdict(&self) -> impl Iterator<Item = &ProbeReport> {
        self.probes
            .iter()
            .filter(|probe| matches!(probe.outcome, Outcome::NoVerdict(_)))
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

    fn write_probes(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "checks (time inside the check, axioms observed, verdict):"
        )?;
        for probe in &self.probes {
            let verdict = match &probe.outcome {
                Outcome::Clean => "clean".to_owned(),
                Outcome::Violation { first, count } => match count {
                    Some(count) => format!("{count} violating axioms; first: {first}"),
                    None => format!("violation: {first}"),
                },
                Outcome::NoVerdict(error) => format!("NO VERDICT: {error}"),
            };
            writeln!(
                f,
                "  [{}] {} {:.2?} {} axioms: {verdict}",
                probe.scope, probe.name, probe.elapsed, probe.observed
            )?;
        }
        Ok(())
    }

    fn write_profiles(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.first_violation(Scope::Dl) {
            None => writeln!(f, "OWL 2 DL global restrictions: no violation found")?,
            Some(probe) => writeln!(
                f,
                "OWL 2 DL global restrictions: violated; first by {}",
                probe.name
            )?,
        }
        for profile in [Profile::El, Profile::Ql, Profile::Rl] {
            match self.first_violation(Scope::Profile(profile)) {
                None => writeln!(f, "OWL 2 {profile:?} grammar: no violation found")?,
                Some(probe) => {
                    writeln!(
                        f,
                        "OWL 2 {profile:?} grammar: violated; first by {}",
                        probe.name
                    )?;
                }
            }
        }
        Ok(())
    }

    fn first_violation(&self, scope: Scope) -> Option<&ProbeReport> {
        self.probes.iter().find(|probe| {
            probe.scope == scope && matches!(probe.outcome, Outcome::Violation { .. })
        })
    }
}

impl fmt::Display for FiboRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_closure(f)?;
        self.write_decode(f)?;
        self.write_probes(f)?;
        self.write_profiles(f)?;
        writeln!(
            f,
            "peak RSS: {:.1} MiB after discovery, {:.1} MiB after checks",
            self.peaks.after_discovery.mebibytes(),
            self.peaks.after_checks.mebibytes()
        )?;
        writeln!(f, "total: {:.2?}", self.total)
    }
}
