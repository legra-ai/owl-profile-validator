//! The copy of standard input that the tool keeps while it checks it.

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::{io::AsyncWriteExt, process::Child};

use crate::support::Workspace;

/// A name that every statement of [`large`] has.
const NAME: &str = "a-name-to-look-for";
/// Larger than what the tool keeps in memory.
const STATEMENTS: usize = 12_000;

/// An ontology of about a megabyte, in functional syntax.
fn large() -> String {
    let mut text = String::from(
        "Prefix(:=<http://example.org/large#>)\nOntology(<http://example.org/large>\nDeclaration(ObjectProperty(:p))\nTransitiveObjectProperty(:p)\n",
    );
    for number in 0..STATEMENTS {
        writeln!(
            text,
            "Declaration(Class(<http://example.org/{NAME}/{number}>))"
        )
        .unwrap();
    }
    text.push(')');
    text
}

/// The same, in Turtle, which is read by another codec.
fn large_turtle() -> String {
    let mut text = String::from(
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://example.org/large> a owl:Ontology .\n<http://example.org/large#p> a owl:ObjectProperty , owl:TransitiveProperty .\n",
    );
    for number in 0..STATEMENTS {
        writeln!(text, "<http://example.org/{NAME}/{number}> a owl:Class .").unwrap();
    }
    text
}

/// The tool, started in `place` with a temporary directory of its own.
fn start(place: &Workspace) -> (Child, PathBuf) {
    let temporary = place.path().join("temporary");
    std::fs::create_dir(&temporary).unwrap();
    let child = place
        .command(&["-", "--format", "json"])
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    (child, temporary)
}

fn files(directory: &Path) -> Vec<PathBuf> {
    // bounded: the temporary files of one run.
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(self::files(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// The copy, once more than 600 KiB of it are on disk.
async fn copy_in(temporary: &Path) -> PathBuf {
    for _ in 0..600 {
        if let [file] = files(temporary).as_slice()
            && std::fs::metadata(file).is_ok_and(|file| file.len() > 2 * 256 * 1024)
        {
            return file.clone();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no copy of standard input in {:?}", files(temporary));
}

fn is_empty(directory: &Path) -> bool {
    std::fs::read_dir(directory).unwrap().next().is_none()
}

/// Give the tool all of `text` but its last bytes, let `meanwhile` look at
/// the copy, and give it the rest.
async fn run(text: &str, meanwhile: impl FnOnce(&Path)) -> (crate::support::Run, bool) {
    let place = Workspace::new();
    let (mut child, temporary) = start(&place);
    let mut stdin = child.stdin.take().unwrap();
    let (first, rest) = text.split_at(text.len() - 20);
    stdin.write_all(first.as_bytes()).await.unwrap();
    stdin.flush().await.unwrap();
    meanwhile(&copy_in(&temporary).await);
    stdin.write_all(rest.as_bytes()).await.unwrap();
    drop(stdin);
    let run = Workspace::ended(child.wait_with_output().await.unwrap());
    (run, is_empty(&temporary))
}

/// The copy shows nothing of the ontology, only its owner can reach it, and
/// it is gone when the tool has ended. The answer is that of the same file.
#[tokio::test]
async fn the_copy_shows_nothing_and_is_removed() {
    for (name, text) in [("large.ofn", large()), ("large.ttl", large_turtle())] {
        let (run, removed) = run(&text, |copy| {
            let bytes = std::fs::read(copy).unwrap();
            let shown = bytes.windows(8).any(|part| part == &NAME.as_bytes()[..8]);
            assert!(!shown, "{name}: the copy shows the ontology");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let directory = std::fs::metadata(copy.parent().unwrap()).unwrap();
                assert_eq!(directory.permissions().mode() & 0o777, 0o700, "{name}");
            }
        })
        .await;
        assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
        assert!(removed, "{name}: the copy is still there");

        let place = Workspace::new();
        place.write(name, &text).await;
        let file = place.run(&[name, "--format", "json"]).await;
        for target in ["dl", "el", "ql", "rl"] {
            assert_eq!(run.outcome(target), file.outcome(target), "{name} {target}");
        }
        assert_eq!(run.outcome("ql"), "does-not-fit", "{name}");
        assert_eq!(
            run.of_type("summary")[0]["axioms"],
            file.of_type("summary")[0]["axioms"],
            "{name}"
        );
    }
}

/// A copy that somebody changed is an error, not another ontology.
#[tokio::test]
async fn a_changed_copy_is_an_error() {
    let (run, removed) = run(&large(), |copy| {
        let mut bytes = std::fs::read(copy).unwrap();
        bytes[1000] ^= 1;
        std::fs::write(copy, bytes).unwrap();
    })
    .await;
    assert_eq!(run.code, Some(5), "{}{}", run.stdout, run.stderr);
    assert!(run.stderr.contains("standard input"), "{}", run.stderr);
    assert!(run.stderr.contains("changed"), "{}", run.stderr);
    assert!(removed, "the copy is still there");
}

/// Let nobody, or again its owner, remove files from `directory`.
#[cfg(unix)]
fn lock(directory: &Path, locked: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if locked { 0o500 } else { 0o700 };
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// What a tool says that ended with `code` and could not remove its copy.
#[cfg(unix)]
fn assert_says_what_stays(run: &crate::support::Run, code: i32, directory: &Path) {
    assert_eq!(run.code, Some(code), "{}{}", run.stdout, run.stderr);
    let lines: Vec<_> = run
        .stderr
        .lines()
        .filter(|line| line.contains("could not be removed"))
        .collect();
    let [line] = lines.as_slice() else {
        panic!("one line about the copy: {}", run.stderr);
    };
    assert!(line.contains(directory.to_str().unwrap()), "{line}");
    assert!(line.contains("ermission denied"), "{line}");
}

/// A copy that cannot be removed is told, and the run still ends with the
/// code of what went wrong first: here an ontology that cannot be read.
#[cfg(unix)]
#[tokio::test]
async fn a_copy_that_stays_after_an_error_is_told() {
    let place = Workspace::new();
    let (mut child, temporary) = start(&place);
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(large().as_bytes()).await.unwrap();
    stdin.flush().await.unwrap();
    let copy = copy_in(&temporary).await;
    let directory = copy.parent().unwrap();
    lock(directory, true);
    stdin.write_all(b" and more").await.unwrap();
    drop(stdin);
    let run = Workspace::ended(child.wait_with_output().await.unwrap());
    lock(directory, false);
    assert_says_what_stays(&run, 3, &temporary);
    assert!(run.stderr.contains("cannot be read"), "{}", run.stderr);
}

/// The same after Ctrl-C.
#[cfg(unix)]
#[tokio::test]
async fn a_copy_that_stays_after_an_interruption_is_told() {
    let place = Workspace::new();
    let (mut child, temporary) = start(&place);
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(large().as_bytes()).await.unwrap();
    stdin.flush().await.unwrap();
    let copy = copy_in(&temporary).await;
    let directory = copy.parent().unwrap();
    lock(directory, true);
    interrupt(&child).await;
    let run = Workspace::ended(child.wait_with_output().await.unwrap());
    lock(directory, false);
    assert_says_what_stays(&run, 130, &temporary);
    drop(stdin);
}

/// Send `child` what Ctrl-C sends.
#[cfg(unix)]
async fn interrupt(child: &Child) {
    let process = child.id().unwrap().to_string();
    let sent = tokio::process::Command::new("kill")
        .args(["-INT", &process])
        .status()
        .await
        .unwrap();
    assert!(sent.success());
}

/// Ctrl-C removes the copy too.
#[cfg(unix)]
#[tokio::test]
async fn an_interrupted_run_removes_the_copy() {
    let place = Workspace::new();
    let (mut child, temporary) = start(&place);
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(large().as_bytes()).await.unwrap();
    stdin.flush().await.unwrap();
    copy_in(&temporary).await;
    interrupt(&child).await;
    let ended = tokio::time::timeout(Duration::from_secs(60), child.wait()).await;
    assert!(!ended.expect("the tool ends").unwrap().success());
    assert!(is_empty(&temporary), "the copy is still there");
    drop(stdin);
}
