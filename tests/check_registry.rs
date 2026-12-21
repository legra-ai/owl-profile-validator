//! `CheckKind` is the one registry of the crate's checks. These tests fail
//! when a public check exists that the registry does not list — and that the
//! entry point therefore neither runs nor names as not applicable — and when
//! the table in `docs/checks/README.md` drifts from the registry.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use owl_profile_validator::{Applicability, CheckKind, CheckScope, CheckSubject, Profile, Target};

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn identifier(text: &str) -> &str {
    let end = text
        .find(|character: char| !character.is_alphanumeric() && character != '_')
        .unwrap_or(text.len());
    &text[..end]
}

/// The public `check_…` functions declared in `source`.
fn check_functions(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter_map(|line| {
        let declaration = line
            .strip_prefix("pub async fn ")
            .or_else(|| line.strip_prefix("pub fn "))?;
        declaration
            .starts_with("check_")
            .then(|| identifier(declaration))
    })
}

/// The types `source` implements `ClosureCheck` for: every
/// `ClosureCheck<…> for Name` in an `impl` header.
fn closure_checks(source: &str) -> Vec<&str> {
    const TRAIT: &str = "ClosureCheck<";
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find(TRAIT) {
        rest = &rest[start + TRAIT.len()..];
        let mut depth = 1usize;
        let Some(end) = rest.find(|character| {
            match character {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            depth == 0
        }) else {
            break;
        };
        if let Some(implementor) = rest[end + 1..].trim_start().strip_prefix("for ") {
            found.push(identifier(implementor.trim_start()));
        }
    }
    found
}

fn manifest_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn every_public_check_is_in_the_registry_and_nothing_else_is() {
    let mut files = Vec::new();
    sources(&manifest_directory().join("src"), &mut files);
    let mut declared = BTreeSet::new();
    for file in &files {
        let source = fs::read_to_string(file).unwrap();
        declared.extend(check_functions(&source).map(str::to_owned));
        declared.extend(closure_checks(&source).into_iter().map(str::to_owned));
    }
    let registered: BTreeSet<String> = CheckKind::ALL
        .into_iter()
        .map(|check| check.name().to_owned())
        .collect();
    let unregistered: Vec<_> = declared.difference(&registered).collect();
    assert!(
        unregistered.is_empty(),
        "public checks missing from CheckKind, so the entry point would skip them silently: \
         {unregistered:?}"
    );
    let stale: Vec<_> = registered.difference(&declared).collect();
    assert!(
        stale.is_empty(),
        "CheckKind names no public check: {stale:?}"
    );
}

#[test]
fn the_registry_lists_each_check_once_in_order() {
    let names: BTreeSet<_> = CheckKind::ALL.into_iter().map(CheckKind::name).collect();
    assert_eq!(names.len(), CheckKind::COUNT);
    for (index, check) in CheckKind::ALL.into_iter().enumerate() {
        assert_eq!(check as usize, index, "{check:?} is out of order in ALL");
    }
}

#[test]
fn a_covering_check_runs_and_no_target_is_empty() {
    for target in Target::ALL {
        for check in CheckKind::ALL {
            if let Applicability::CoveredBy(other) = check.applicability(target) {
                assert!(other.runs_for(target), "{check:?} is covered by {other:?}");
            }
            // Only checks a caller applies to an operand it extracted itself
            // may be left to another check.
            if check.subject() == CheckSubject::Operand {
                assert!(!check.runs_for(target), "{check:?}");
            }
        }
        assert!(
            CheckKind::ALL
                .into_iter()
                .any(|check| check.runs_for(target))
        );
    }
}

/// A scan over several targets executes an OWL 2 DL check once for all of
/// them and a profile rule once per profile. That is only sound while an
/// OWL 2 DL check applies to every target alike and no profile rule is part
/// of the OWL 2 DL target.
#[test]
fn an_owl_dl_check_applies_to_every_target_alike_and_a_profile_rule_never_to_owl_dl() {
    for check in CheckKind::ALL {
        let for_dl = check.applicability(Target::OwlDl);
        match check.scope() {
            CheckScope::OwlDl => {
                assert_ne!(for_dl, Applicability::NotApplicable, "{check:?}");
                for target in Target::ALL {
                    assert_eq!(check.applicability(target), for_dl, "{check:?}, {target}");
                }
            }
            CheckScope::ProfileGrammar => {
                assert_eq!(for_dl, Applicability::NotApplicable, "{check:?}");
            }
        }
    }
}

fn cell(check: CheckKind, target: Target) -> String {
    match check.applicability(target) {
        Applicability::Runs => "✓".to_owned(),
        Applicability::CoveredBy(other) => format!("via `{}`", other.name()),
        Applicability::NotApplicable => "–".to_owned(),
    }
}

/// The per-check table of `docs/checks/README.md`, derived from the registry.
fn table() -> String {
    let mut table = String::from(
        "| Check | Looks at | EL | QL | RL | OWL 2 DL |\n| --- | --- | :-: | :-: | :-: | :-: |\n",
    );
    for check in CheckKind::ALL {
        let subject = match check.subject() {
            CheckSubject::OntologyHeader => "ontology header",
            CheckSubject::OntologyAnnotation => "ontology annotation",
            CheckSubject::Axiom => "one axiom",
            CheckSubject::Closure => "whole closure",
            CheckSubject::Operand => "one operand",
        };
        let [el, ql, rl] = [Profile::El, Profile::Ql, Profile::Rl]
            .map(|profile| cell(check, Target::Profile(profile)));
        let dl = cell(check, Target::OwlDl);
        table.push_str(&format!(
            "| `{}` | {subject} | {el} | {ql} | {rl} | {dl} |\n",
            check.name()
        ));
    }
    table
}

#[test]
fn the_documented_table_is_the_registry() {
    let path = manifest_directory().join("docs/checks/README.md");
    let page = fs::read_to_string(&path).unwrap();
    let expected = table();
    assert!(
        page.contains(&expected),
        "{} does not contain the table derived from CheckKind; replace its per-check table \
         with:\n\n{expected}",
        path.display()
    );
}
