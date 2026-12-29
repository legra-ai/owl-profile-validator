//! The command line.

use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf, str::FromStr};

use clap::{Parser, ValueEnum, error::ErrorKind};
use owl_profile_validator::{CheckBudget, Profile, Target, TargetSet};
use tokio::io::AsyncWriteExt;

use crate::exit::ExitStatus;

/// Find out which OWL 2 profiles an ontology fits, and which statements
/// break them.
///
/// Give one ontology file, several, or a directory. Everything the files
/// import is loaded too, from local files only: next to your file, through an
/// XML catalog such as Protégé's catalog-v001.xml, or from a --search
/// directory. Files given together are checked together, as one ontology.
#[derive(Debug, Parser)]
#[command(
    name = "owl-profile-validator",
    version,
    max_term_width = 100,
    after_help = "Exit codes: 0 fits, 1 does not fit, 2 wrong usage, 3 unreadable input, \
                  4 undecided, 5 file or output error.\n\
                  Without --target, 0 means the ontology fits OWL 2 DL and 1 means it fits none \
                  of the four.\n\n\
                  Documentation: https://legra-ai.github.io/owl-profile-validator/command-line/"
)]
pub struct Args {
    /// Ontology files or directories; `-` reads one ontology from standard input.
    #[arg(required = true, value_name = "ONTOLOGY")]
    pub inputs: Vec<InputPath>,

    /// Require this profile (repeatable). The exit code then says whether the
    /// ontology fits every profile you named.
    #[arg(short, long = "target", value_name = "PROFILE", value_enum)]
    pub targets: Vec<TargetName>,

    /// How to write the result.
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Human)]
    pub format: OutputFormat,

    /// Write every violation instead of the first few of each rule.
    #[arg(short, long)]
    pub all: bool,

    /// An XML catalog that says which local file holds an imported ontology
    /// (repeatable).
    #[arg(short, long = "catalog", value_name = "FILE")]
    pub catalogs: Vec<PathBuf>,

    /// A directory to search for imported ontologies, with its
    /// subdirectories (repeatable).
    #[arg(short, long = "search", value_name = "DIRECTORY")]
    pub searches: Vec<PathBuf>,

    /// Memory for ontologies, for example 512M or 2G: one half to keep them,
    /// the other half is the most that one RDF axiom may take
    /// [default: an eighth of this machine's or container's, at most 256M].
    #[arg(long, value_name = "SIZE")]
    pub memory: Option<MemorySize>,

    /// Give up on a whole-ontology rule after this many steps; the answer is
    /// then undecided.
    #[arg(long, value_name = "STEPS", default_value_t = 1 << 40)]
    pub work_limit: usize,
}

impl Args {
    /// The targets to scan for.
    pub fn target_set(&self) -> TargetSet {
        TargetSet::from_targets(self.targets.iter().map(|name| name.target()))
            .unwrap_or(TargetSet::ALL)
    }

    /// The targets the exit code answers for. Without `--target` that is OWL
    /// 2 DL: every profile includes its rules, so an ontology outside OWL 2
    /// DL fits none of the four, and one inside it is a valid OWL 2 DL
    /// ontology whichever profiles it also fits.
    pub fn required(&self) -> TargetSet {
        if self.targets.is_empty() {
            TargetSet::only(Target::OwlDl)
        } else {
            self.target_set()
        }
    }

    /// The work budget of each whole-ontology check.
    pub const fn budget(&self) -> CheckBudget {
        CheckBudget::new(self.work_limit)
    }

    /// Print why the command line was refused, or the help or version that
    /// was asked for.
    pub async fn refuse(refusal: &clap::Error) -> ExitStatus {
        let asked = matches!(
            refusal.kind(),
            ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
        );
        let text = refusal.render().to_string();
        let written = if asked {
            let mut out = tokio::io::stdout();
            match out.write_all(text.as_bytes()).await {
                Ok(()) => out.flush().await,
                Err(error) => Err(error),
            }
        } else {
            let mut out = tokio::io::stderr();
            match out.write_all(text.as_bytes()).await {
                Ok(()) => out.flush().await,
                Err(error) => Err(error),
            }
        };
        match (asked, written) {
            (true, Ok(())) => ExitStatus::Fits,
            (true, Err(_)) => ExitStatus::Io,
            (false, _) => ExitStatus::Usage,
        }
    }
}

/// One input as named on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputPath {
    /// `-`.
    StandardInput,
    /// A file or a directory.
    Path(PathBuf),
}

impl From<&OsStr> for InputPath {
    fn from(text: &OsStr) -> Self {
        if text == "-" {
            Self::StandardInput
        } else {
            Self::Path(PathBuf::from(text))
        }
    }
}

impl From<std::ffi::OsString> for InputPath {
    fn from(text: std::ffi::OsString) -> Self {
        Self::from(text.as_os_str())
    }
}

/// A target as named on the command line and in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetName {
    /// OWL 2 DL: the rules every profile includes
    Dl,
    /// OWL 2 EL: large vocabularies
    El,
    /// OWL 2 QL: querying databases
    Ql,
    /// OWL 2 RL: rule engines
    Rl,
}

impl TargetName {
    /// The library's target.
    pub const fn target(self) -> Target {
        match self {
            Self::Dl => Target::OwlDl,
            Self::El => Target::Profile(Profile::El),
            Self::Ql => Target::Profile(Profile::Ql),
            Self::Rl => Target::Profile(Profile::Rl),
        }
    }
}

impl From<Target> for TargetName {
    fn from(target: Target) -> Self {
        match target {
            Target::OwlDl => Self::Dl,
            Target::Profile(Profile::El) => Self::El,
            Target::Profile(Profile::Ql) => Self::Ql,
            Target::Profile(Profile::Rl) => Self::Rl,
        }
    }
}

/// How the result is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Text for people
    Human,
    /// One JSON object per line, for programs
    Json,
}

/// A number of bytes, written like `512M`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemorySize(NonZeroU64);

impl MemorySize {
    /// The number of bytes.
    pub const fn bytes(self) -> u64 {
        self.0.get()
    }
}

/// Text that is not a memory size.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("write a size as a number with an optional K, M, G or T, for example 512M")]
pub struct NotAMemorySize;

impl FromStr for MemorySize {
    type Err = NotAMemorySize;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
        let shift = match text[digits.len()..].to_ascii_uppercase().as_str() {
            "" | "B" => 0,
            "K" | "KB" | "KIB" => 10,
            "M" | "MB" | "MIB" => 20,
            "G" | "GB" | "GIB" => 30,
            "T" | "TB" | "TIB" => 40,
            _ => return Err(NotAMemorySize),
        };
        digits
            .parse::<u64>()
            .ok()
            .and_then(|count| count.checked_mul(1 << shift))
            .and_then(NonZeroU64::new)
            .map(Self)
            .ok_or(NotAMemorySize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_well_formed() {
        <Args as clap::CommandFactory>::command().debug_assert();
    }

    #[test]
    fn sizes_are_read_with_binary_units() {
        assert_eq!("512M".parse::<MemorySize>().unwrap().bytes(), 512 << 20);
        assert_eq!("2gib".parse::<MemorySize>().unwrap().bytes(), 2 << 30);
        assert_eq!("7".parse::<MemorySize>().unwrap().bytes(), 7);
        for wrong in ["", "0", "M", "-1", "1X", "99999999999T"] {
            assert_eq!(wrong.parse::<MemorySize>(), Err(NotAMemorySize), "{wrong}");
        }
    }

    #[test]
    fn without_a_target_the_exit_code_answers_for_owl_2_dl() {
        let args = Args::try_parse_from(["tool", "a.ttl"]).unwrap();
        assert_eq!(args.target_set(), TargetSet::ALL);
        assert_eq!(args.required(), TargetSet::only(Target::OwlDl));
        let args = Args::try_parse_from(["tool", "a.ttl", "-t", "el", "--target=rl"]).unwrap();
        assert_eq!(args.required(), args.target_set());
        assert_eq!(args.required().len(), 2);
    }
}
