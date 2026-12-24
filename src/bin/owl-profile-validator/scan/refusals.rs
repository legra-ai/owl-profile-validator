//! Statements of RDF files that are not OWL 2.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use owl_ontology_pool::{RefusalKind, RefusalObserver, RefusedStatement};
use rdf_structural_model::{Subject, Term, Triple};

use crate::place::FileName;

/// Counts the refused statements and keeps the first few of each kind.
#[derive(Debug, Default)]
pub struct Refusals {
    paused: AtomicBool,
    // bounded: one group per refusal kind, a fixed set.
    groups: Mutex<BTreeMap<RefusalKind, RefusalGroup>>,
}

/// The refused statements of one kind.
#[derive(Debug, Clone, Default)]
pub struct RefusalGroup {
    pub count: u64,
    // bounded: `RefusalGroup::EXAMPLES`.
    pub examples: Vec<RefusalExample>,
}

/// One refused statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalExample {
    pub file: FileName,
    /// The triple, in Turtle notation with full IRIs.
    pub statement: String,
    /// The name whose declaration is missing or conflicting.
    pub term: Option<String>,
}

impl RefusalGroup {
    const EXAMPLES: usize = 3;
    const STATEMENT_CHARACTERS: usize = 2000;

    /// Count `refusal`; keep it as an example when it is an early one and
    /// not about a name that already has an example.
    fn add(&mut self, refusal: &RefusedStatement<'_>) {
        self.count += 1;
        let repeated = refusal.undeclared().is_some_and(|term| {
            self.examples
                .iter()
                .any(|example| example.term.as_deref() == Some(term))
        });
        if self.examples.len() < Self::EXAMPLES && !repeated {
            self.examples.push(RefusalExample {
                file: FileName::at(refusal.location()),
                statement: Self::render(refusal.statement()),
                term: refusal.undeclared().map(str::to_owned),
            });
        }
    }

    fn render(triple: &Triple) -> String {
        let subject = match triple.subject() {
            Subject::Iri(iri) => format!("<{iri}>"),
            Subject::BlankNode(_) => "[]".to_owned(),
            _ => "?".to_owned(),
        };
        let object = match triple.object() {
            Term::Iri(iri) => format!("<{iri}>"),
            Term::BlankNode(_) => "[]".to_owned(),
            Term::Literal(literal) => format!("{:?}", literal.lexical()),
            _ => "?".to_owned(),
        };
        let text = format!("{subject} <{}> {object}", triple.predicate());
        match text.char_indices().nth(Self::STATEMENT_CHARACTERS) {
            Some((end, _)) => format!("{}…", &text[..end]),
            None => text,
        }
    }
}

impl Refusals {
    /// Stop counting: what is read from now on has been read before.
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Relaxed);
    }

    /// The groups, by kind.
    pub fn groups(&self) -> BTreeMap<RefusalKind, RefusalGroup> {
        self.lock().clone()
    }

    /// Whether no statement was refused.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<RefusalKind, RefusalGroup>> {
        self.groups.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl RefusalObserver for Refusals {
    fn refused(&self, refusal: RefusedStatement<'_>) {
        if !self.paused.load(Ordering::Relaxed) {
            self.lock().entry(refusal.kind()).or_default().add(&refusal);
        }
    }
}
