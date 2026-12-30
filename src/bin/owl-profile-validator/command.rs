//! One run of the tool.

use std::{sync::Arc, time::Instant};

use owl_ontology_pool::{InProcessPool, SessionRegistry};
use owl_rdf_mapping::{Limits, MappingRefusals};
use owl_structural_model::{OntologyRegistry, RegistryError};
use tokio::io::AsyncWriteExt;

use crate::{
    args::{Args, InputPath},
    exit::ExitStatus,
    failure::Failure,
    formats::SupportedFormats,
    imports::ImportLoader,
    input::{Inputs, SpooledInput, StandardInput},
    memory::{MemoryPlan, MemoryShortage},
    place::FileName,
    report::{Report, Summary},
    scan::{Closure, Refusals, Scan},
};

/// One run of the tool.
pub struct Command {
    args: Args,
    report: Report,
}

impl Command {
    pub fn new(args: Args) -> Self {
        let report = Report::new(args.format, args.all);
        Self { args, report }
    }

    /// Run, and say how it ended.
    ///
    /// The futures of its stages are large and live on the heap: the main
    /// thread of a Windows process has a stack of 1 MiB.
    pub async fn run(mut self) -> ExitStatus {
        let ended = if self.args.inputs.contains(&InputPath::StandardInput) {
            Box::pin(self.with_standard_input()).await
        } else {
            Box::pin(self.check(None)).await
        };
        match ended {
            Ok(status) => status,
            Err(failure) => self.fail(&failure).await,
        }
    }

    /// Check standard input, and remove its copy on disk however the run
    /// ends.
    async fn with_standard_input(&mut self) -> Result<ExitStatus, Failure> {
        let mut spooled = SpooledInput::create();
        let ended = tokio::select! {
            ended = async {
                let input = spooled.fill(tokio::io::stdin()).await;
                let input = input.map_err(Failure::StandardInput)?;
                Box::pin(self.check(Some(&input))).await
            } => ended,
            interrupted = tokio::signal::ctrl_c() => {
                Err(interrupted.map_or_else(Failure::StandardInput, |()| Failure::Interrupted))
            }
        };
        let removed = spooled.remove().await.map_err(Failure::StandardInput);
        if let (Err(_), Err(stays)) = (&ended, &removed) {
            // The run ends with its first error, and this one is told too.
            Self::say(stays).await;
        }
        if matches!(ended, Err(Failure::Interrupted)) {
            // A read of standard input cannot be cancelled, and the runtime
            // would wait for it.
            std::process::exit(ExitStatus::Interrupted.code().into());
        }
        let status = ended?;
        removed?;
        Ok(status)
    }

    async fn check(
        &mut self,
        standard_input: Option<&StandardInput>,
    ) -> Result<ExitStatus, Failure> {
        let start = Instant::now();
        let args = &self.args;
        for directory in &args.searches {
            let file = |source| Failure::File {
                path: directory.clone(),
                source,
            };
            let metadata = tokio::fs::metadata(directory).await.map_err(file)?;
            if !metadata.is_dir() {
                return Err(file(std::io::ErrorKind::NotADirectory.into()));
            }
        }
        let memory = MemoryPlan::choose(args.memory)
            .await
            .map_err(Failure::Memory)?;
        let inputs = Inputs::discover(&args.inputs, standard_input).await?;
        let refusals = Arc::new(Refusals::default());
        let formats = SupportedFormats::observing(
            &MappingRefusals::Observe(refusals.clone()),
            Limits::within(memory.axiom()),
        );
        let loader = ImportLoader::try_new(
            formats,
            inputs.files(),
            &args.catalogs,
            args.searches.clone(),
        )
        .await
        .map_err(|error| Failure::Closure(RegistryError::Source(error.into())))?;
        let registry = SessionRegistry::new(InProcessPool::new(memory.pool()), loader);
        let closure = Box::pin(Closure::resolve(&registry, inputs.files())).await?;
        let scan = Scan::new(&registry, &closure, &refusals, &mut self.report);
        let (verdicts, answers) = Box::pin(scan.run(args.target_set(), args.budget()))
            .await
            .map_err(|failure| failure.within(&closure))?;
        let required = args.required();
        let status = answers.status(required);
        let summary = Summary {
            inputs: inputs
                .files()
                .iter()
                .map(|input| FileName::of(&input.path))
                .collect(),
            documents: closure.documents().len(),
            axioms: verdicts.axioms(),
            elapsed: start.elapsed(),
            verdicts,
            answers,
            required,
            status,
            missing: closure.missing().to_vec(),
            refusals: refusals.groups(),
            rivals: closure.rivals().to_vec(),
            unread: closure.unread().to_vec(),
            unreadable: registry.loader().unreadable().to_vec(),
            shortage: MemoryShortage::of(&registry.pool().stats()),
            skipped: inputs.skipped().to_vec(),
        };
        self.report.finish(&summary).await?;
        Ok(status)
    }

    /// Say why the run failed, unless the reader of the output has left.
    async fn fail(&mut self, failure: &Failure) -> ExitStatus {
        let status = failure.status();
        if failure.is_closed_output() {
            return status;
        }
        let message = failure.to_string();
        // Standard error still says it when standard output cannot.
        let _ = self.report.failed(&message, status).await;
        Self::say(&message).await;
        status
    }

    /// Write one line on standard error.
    async fn say(message: impl std::fmt::Display) {
        let mut stderr = tokio::io::stderr();
        let line = format!("owl-profile-validator: {message}\n");
        // There is nowhere left to report a failure of standard error.
        let _ = stderr.write_all(line.as_bytes()).await;
        let _ = stderr.flush().await;
    }
}
