//! The exit codes, a contract documented in `docs/command-line/exit-codes.md`.

use std::process::ExitCode;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatus {
    /// Every target the run was asked about fits.
    Fits,
    /// At least one target the run was asked about does not fit.
    DoesNotFit,
    /// The command line is wrong.
    Usage,
    /// An input does not parse, or has statements that are not OWL.
    Unreadable,
    /// No violation that settles the answer, and no complete answer either.
    Undecided,
    /// A file or the output failed.
    Io,
    /// The user pressed Ctrl-C while standard input was read.
    Interrupted,
}

impl ExitStatus {
    /// The process exit code.
    pub const fn code(self) -> u8 {
        match self {
            Self::Fits => 0,
            Self::DoesNotFit => 1,
            Self::Usage => 2,
            Self::Unreadable => 3,
            Self::Undecided => 4,
            Self::Io => 5,
            Self::Interrupted => 130,
        }
    }
}

impl From<ExitStatus> for ExitCode {
    fn from(status: ExitStatus) -> Self {
        Self::from(status.code())
    }
}
