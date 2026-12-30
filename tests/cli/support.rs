//! A directory of ontologies and the tool run in it.

use std::{path::Path, process::Stdio};

use serde_json::Value;
use tempfile::TempDir;
use tokio::{io::AsyncWriteExt, process::Command};

/// An ontology in all four profiles.
pub const PLAIN: &str = "Prefix(:=<http://example.org/plain#>)
Ontology(<http://example.org/plain>
Declaration(Class(:Dog)) Declaration(Class(:Animal))
SubClassOf(:Dog :Animal))
";

/// How one run ended.
pub struct Run {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// The JSON records.
    pub fn records(&self) -> Vec<Value> {
        self.stdout
            .lines()
            .map(|line| serde_json::from_str(line).expect("every line is one JSON object"))
            .collect()
    }

    pub fn of_type(&self, kind: &str) -> Vec<Value> {
        self.records()
            .into_iter()
            .filter(|record| record["type"] == kind)
            .collect()
    }

    /// The outcome of `target`.
    pub fn outcome(&self, target: &str) -> String {
        self.of_type("verdict")
            .into_iter()
            .find(|verdict| verdict["target"] == target)
            .and_then(|verdict| verdict["outcome"].as_str().map(str::to_owned))
            .expect("a verdict for the target")
    }
}

/// A directory of ontologies.
pub struct Workspace(TempDir);

impl Workspace {
    pub fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub async fn write(&self, name: &str, text: &str) -> &Self {
        self.write_bytes(name, text.as_bytes()).await
    }

    pub async fn write_bytes(&self, name: &str, bytes: &[u8]) -> &Self {
        let path = self.path().join(name);
        tokio::fs::create_dir_all(path.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(path, bytes).await.unwrap();
        self
    }

    /// The tool, to be run in this directory.
    pub fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Self::program();
        command
            .args(arguments)
            .current_dir(self.path())
            .env_remove("NO_COLOR")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }

    /// The program, with the stack that Windows gives a main thread: 1 MiB.
    #[cfg(unix)]
    fn program() -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", r#"ulimit -S -s 1024 && exec "$0" "$@""#]);
        command.arg(env!("CARGO_BIN_EXE_owl-profile-validator"));
        command
    }

    #[cfg(not(unix))]
    fn program() -> Command {
        Command::new(env!("CARGO_BIN_EXE_owl-profile-validator"))
    }

    pub async fn run(&self, arguments: &[&str]) -> Run {
        Self::ended(self.command(arguments).output().await.unwrap())
    }

    /// Run with `input` on standard input.
    pub async fn run_with_input(&self, arguments: &[&str], input: &str) -> Run {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).await.unwrap();
        drop(stdin);
        Self::ended(child.wait_with_output().await.unwrap())
    }

    pub fn ended(output: std::process::Output) -> Run {
        Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}
