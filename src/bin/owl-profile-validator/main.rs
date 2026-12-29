//! `owl-profile-validator`: which OWL 2 profiles does an ontology fit, and
//! which statements break them?
//!
//! The tool loads the ontologies it is given and everything they import
//! from local files, runs one [`MembershipScan`] over that closure for every
//! requested target, and writes each violation as the scan finds it. All
//! input and output is asynchronous, so a slow reader of the output slows
//! the scan instead of filling memory.
//!
//! [`MembershipScan`]: owl_profile_validator::MembershipScan

// The scan's futures nest one level per check.
#![recursion_limit = "256"]

mod args;
mod command;
mod exit;
mod failure;
mod formats;
mod imports;
mod input;
mod memory;
mod place;
mod report;
mod scan;

use std::process::ExitCode;

use clap::Parser;

use crate::{args::Args, command::Command};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args = match Args::try_parse() {
        Ok(args) => args,
        Err(refusal) => return Args::refuse(&refusal).await.into(),
    };
    Command::new(args).run().await.into()
}
