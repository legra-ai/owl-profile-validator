//! A reader that is slow or leaves early.

use std::{path::Path, time::Duration};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, BufWriter},
    process::{Child, ChildStdout},
};

use crate::support::Workspace;

/// Statements that break a rule of OWL 2 EL, QL and RL each.
const STATEMENTS: usize = 60_000;

/// An ontology with four names and very many violating statements, so that
/// its violations are large and its vocabulary is not.
async fn write_large(path: &Path) {
    let mut file = BufWriter::new(tokio::fs::File::create(path).await.unwrap());
    let head = "Prefix(:=<http://example.org/large#>)\nOntology(<http://example.org/large>\n\
                Declaration(Class(:A)) Declaration(Class(:B)) Declaration(ObjectProperty(:p))\n";
    file.write_all(head.as_bytes()).await.unwrap();
    for number in 0..STATEMENTS {
        let line = format!("SubClassOf(:A ObjectMinCardinality({number} :p :B))\n");
        file.write_all(line.as_bytes()).await.unwrap();
    }
    file.write_all(b")").await.unwrap();
    file.flush().await.unwrap();
}

async fn start(place: &Workspace) -> (Child, BufReader<ChildStdout>) {
    write_large(&place.path().join("large.ofn")).await;
    let mut child = place
        .command(&["large.ofn", "--format", "json", "--memory", "8M"])
        .spawn()
        .unwrap();
    let reader = BufReader::new(child.stdout.take().unwrap());
    (child, reader)
}

#[tokio::test]
async fn a_closed_pipe_ends_the_scan_quietly() {
    let place = Workspace::new();
    let (mut child, mut reader) = start(&place).await;
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    assert!(line.contains("\"violation\""));
    drop(reader);
    let status = tokio::time::timeout(Duration::from_secs(60), child.wait())
        .await
        .expect("the tool notices that nobody reads")
        .unwrap();
    assert_eq!(status.code(), Some(5));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .await
        .unwrap();
    assert_eq!(stderr, "");
}

#[tokio::test]
async fn a_slow_reader_slows_the_scan_and_memory_stays_bounded() {
    let place = Workspace::new();
    let (mut child, mut reader) = start(&place).await;
    let mut line = String::new();
    let mut violations = 0;
    let mut bytes = 0;
    let mut largest = 0;
    while reader.read_line(&mut line).await.unwrap() > 0 {
        bytes += line.len();
        violations += usize::from(line.starts_with("{\"type\":\"violation\""));
        line.clear();
        // Stop reading now and then: long enough for a tool that does not
        // wait to have run ahead.
        if violations % 30_000 == 1 {
            tokio::time::sleep(Duration::from_millis(700)).await;
            assert!(
                child.try_wait().unwrap().is_none(),
                "the tool finished although nobody read its output"
            );
            largest = largest.max(resident_bytes(&child).await);
        }
    }
    assert_eq!(violations, 3 * STATEMENTS);
    assert_eq!(child.wait().await.unwrap().code(), Some(0));
    // Holding the violations would take more than all this output.
    assert!(bytes > 80 << 20, "{bytes}");
    assert!(largest < 48 << 20, "{largest} bytes resident");
}

/// The memory a running child occupies.
#[cfg(unix)]
async fn resident_bytes(child: &Child) -> u64 {
    let output = tokio::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &child.id().unwrap().to_string()])
        .output()
        .await
        .unwrap();
    let kibibytes: u64 = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    kibibytes * 1024
}

/// Windows has no command for it that is quick enough; there the test
/// checks that the scan waits.
#[cfg(not(unix))]
async fn resident_bytes(_child: &Child) -> u64 {
    0
}
