---
title: Getting started with the library
nav_order: 6
permalink: /getting-started/
---

# Getting started with the library

## Add the dependency

The crate is published on [crates.io](https://crates.io/crates/owl-profile-validator):

```sh
cargo add owl-profile-validator owl-structural-model
```

Axioms are values of `owl_structural_model::Axiom`. Obtain them from one of
the parsers listed in [Standards and limits](standards.md#related-projects), or
build them in code.

## Is my ontology in a profile?

One type answers the whole question: `MembershipScan`. You tell it what to
validate against, hand it the ontology together with everything it imports,
and it returns a verdict.

```rust
use futures_core::Stream;
use owl_profile_validator::{
    CheckBudget, ClosureItem, DiscardViolations, MembershipScan, Profile, Target, Verdict,
};

async fn is_it_el<E: std::fmt::Display + Send>(
    closure: impl Stream<Item = Result<ClosureItem, E>> + Send,
) {
    let scan = MembershipScan::new(Target::Profile(Profile::El), CheckBudget::new(10_000_000));
    match scan.scan(closure, &mut DiscardViolations).await {
        Ok(Verdict::Member(_)) => println!("in OWL 2 EL"),
        Ok(Verdict::NonMember(report)) => {
            for (check, count) in report.violated() {
                println!("not in OWL 2 EL: {} reported {count} violation(s)", check.name());
            }
        }
        Ok(Verdict::Undecided(report)) => {
            for (check, reason) in report.undecided() {
                println!("no answer: {} {reason}", check.name());
            }
        }
        Err(error) => println!("the scan could not run: {error}"),
    }
}
```

The scan runs **every** check that belongs to the target, in a single pass. You
cannot forget one: the list of checks per target lives in the library (see
[The checks](checks/README.md)).

### What you can validate against

| `Target` | The question it answers |
| --- | --- |
| `Target::Profile(Profile::El)` | Is this an OWL 2 EL ontology? |
| `Target::Profile(Profile::Ql)` | Is this an OWL 2 QL ontology? |
| `Target::Profile(Profile::Rl)` | Is this an OWL 2 RL ontology? |
| `Target::OwlDl` | Does it follow the global rules of OWL 2 DL? |

A profile is OWL 2 DL with extra restrictions. The standard says so for each
profile ([EL §2.2.6](https://www.w3.org/TR/owl2-profiles/#Global_Restrictions),
[QL §3.2](https://www.w3.org/TR/owl2-profiles/#Profile_Specification_2),
[RL §4.2](https://www.w3.org/TR/owl2-profiles/#Profile_Specification_3)), so a
profile target always includes every OWL 2 DL check. There is no target for
"the EL grammar only". If you want that narrower view, read it from the
report: it lists the outcome of each check, and `CheckKind::scope` says
whether a check is an OWL 2 DL rule or a profile rule.

### The three answers

| `Verdict` | Meaning |
| --- | --- |
| `Member` | Every check of the target saw the whole closure and passed. |
| `NonMember` | At least one check reported a violation. |
| `Undecided` | No violation was found, but at least one check could not finish. |

`Undecided` is never a quiet "yes". It happens when a check runs out of its
work budget (`CheckBudget`), or when a value is too large for the library to
judge. Raise the budget and scan again, or treat the answer as unknown.

Each verdict carries a `MembershipReport` with one `CheckOutcome` per check:
passed, violated (with a count), undecided (with the reason), not applicable
to this target, or covered by another check.

### Check all profiles at once

Often the question is not "is it in EL?" but "which of them is it in?". Ask
for several targets in one go by passing a `TargetSet` instead of a single
`Target`. The scan still reads your ontology **once** and gives you one
verdict per target:

```rust
use futures_core::Stream;
use owl_profile_validator::{
    CheckBudget, ClosureItem, DiscardViolations, MembershipScan, TargetSet, Verdict,
};

async fn which_profiles<E: std::fmt::Display + Send>(
    closure: impl Stream<Item = Result<ClosureItem, E>> + Send,
) {
    let scan = MembershipScan::new(TargetSet::ALL, CheckBudget::new(10_000_000));
    let verdicts = match scan.scan(closure, &mut DiscardViolations).await {
        Ok(verdicts) => verdicts,
        Err(error) => return println!("the scan could not run: {error}"),
    };
    for verdict in &verdicts {
        let target = verdict.target();
        match verdict {
            Verdict::Member(_) => println!("{target}: yes"),
            Verdict::NonMember(report) => {
                println!("{target}: no, {} check(s) reported", report.violated().count());
            }
            Verdict::Undecided(_) => println!("{target}: no answer"),
        }
    }
}
```

`TargetSet::ALL` is OWL 2 DL plus the three profiles. To pick your own, join
targets with `|`, for example
`Target::OwlDl | Target::Profile(Profile::El)`; `TargetSet::PROFILES` is the
three profiles. A set holds each target once and is never empty.

What you get back is `Verdicts`:

| Call | Gives you |
| --- | --- |
| `verdicts.verdict(target)` | The verdict for one target, or `None` if you did not ask about it. |
| `verdicts.is_member(target)` | `true` only for a `Member` verdict. |
| `verdicts.members()` | The targets your ontology is in. |
| `for verdict in &verdicts` | Every verdict; `verdict.target()` says which target it is for. |

Each verdict has its own full report, exactly the one a scan for that target
alone would give.

**Why not just run four scans?** Because most of the work is the same. Every
profile includes the OWL 2 DL rules, so four separate scans check those rules
four times, keep four copies of what they remember about your ontology, and
read your ontology four times. One scan over a set of targets runs every rule
once: the OWL 2 DL rules are shared, and only the few extra rules of each
profile are added. On the FIBO ontologies that is 49 MiB of memory instead of
118 MiB, and one pass over the files instead of four
([measurements](https://github.com/legra-ai/owl-profile-validator/tree/main/integration-tests/fibo#results)).

A single `Target` is simply the set with one target in it; the same scan
runs, and it hands you the one `Verdict` directly.

### What you hand in: the closure, one document at a time

An ontology usually imports other ontologies. The ontology plus everything it
imports, directly or indirectly, is its **imports closure**; the rules apply
to all of it. The library itself does not read files or follow imports. Your
code does that and streams the result as `ClosureItem`s, one ontology
document after another (or let a registry do it: see
[Validating ontologies loaded from files](#validating-ontologies-loaded-from-files)):

| `ClosureItem` | When |
| --- | --- |
| `ClosureItem::ontology(document, id)` | First, once per document: its ontology IRI and version IRI. |
| `ClosureItem::ontology_annotation(document, annotation)` | Each annotation on the ontology itself. |
| `ClosureItem::axiom(document, axiom)` | Each axiom of the document. |

`document` is a `DocumentId`: a number you choose per document, such as its
position in the closure. The scan needs the document boundaries because some
rules are per document — an unnamed ("anonymous") individual `_:b1` in one
file is a different thing from `_:b1` in another — and because the ontology
IRI and the ontology's own annotations have rules too. A document's items
must arrive together; a document that shows up again later is an error.
After the header, a document's annotations and axioms may come in any order,
mixed: the scan checks each one where it arrives.

```rust
use std::convert::Infallible;

use futures_core::Stream;
use owl_profile_validator::{ClosureItem, DocumentId};
use owl_structural_model::{Axiom, OntologyId};

/// A closure of one document that is already in memory.
fn one_document(
    id: OntologyId,
    axioms: Vec<Axiom>,
) -> impl Stream<Item = Result<ClosureItem, Infallible>> + Send {
    let document = DocumentId::new(0);
    let header = std::iter::once(ClosureItem::ontology(document, id));
    let axioms = axioms
        .into_iter()
        .map(move |axiom| ClosureItem::axiom(document, axiom));
    futures_util::stream::iter(header.chain(axioms).map(Ok))
}
```

The closure is never held in memory. The scan asks for the next item only
after it has finished with the previous one and dropped it, so a slow reader
is never flooded and a huge closure costs no more memory than a small one.

If your code produces the items in a loop instead of a stream, call
`scan.observe(&item, &mut sink).await` for each one and
`scan.finish(&mut sink).await` at the end.

### Validating ontologies loaded from files

This library does not open files. Two companion crates do, and the scan can
read straight from them:

- [`owl-ontology-pool`](https://crates.io/crates/owl-ontology-pool) finds an
  ontology's file, finds the files of everything it imports, and reads them.
  You choose the codecs for the file formats you want and pass them in as
  [formats](https://legra-ai.github.io/owl-ontology-pool/formats/); that page has
  one to copy for each kind of codec.
- A **registry** works out which files belong to the imports closure. A
  **pool** holds what has been read, within a memory budget you set. When the
  budget is full, the pool drops an ontology it is not using and reads it
  again later if needed.

```sh
cargo add owl-ontology-pool
```

```rust
use owl_ontology_pool::{InProcessPool, LocalLoader, MemoryBudget, SessionRegistry};
use owl_profile_validator::{
    CheckBudget, DiscardViolations, MembershipScan, Profile, Target, Verdict,
};
use owl_structural_model::{ImportIri, OntologyFormat, OntologyRegistry};

/// Is the ontology named `root`, found under `directory`, in OWL 2 EL?
/// `formats` is one format, or several as a tuple.
async fn is_it_el<F: OntologyFormat + Clone + 'static>(
    directory: &std::path::Path,
    root: ImportIri,
    formats: F,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    // One pool for the program; at most 256 MiB of ontologies in memory.
    let pool = InProcessPool::new(MemoryBudget::mebibytes(256));
    let loader = LocalLoader::reading(formats).directory(directory).build();
    let registry = SessionRegistry::builder(pool, loader).build();

    // Find the root's file and the files of everything it imports.
    let resolution = registry.resolve(&root).await?;

    // Read them one at a time, imported ontologies first, and check them.
    let scan = MembershipScan::new(Target::Profile(Profile::El), CheckBudget::UNLIMITED);
    let verdict = scan
        .scan_resolution(&registry, &resolution, &mut DiscardViolations)
        .await?;
    Ok(matches!(verdict, Verdict::Member(_)))
}
```

Pass a `TargetSet` instead of a single target, such as `TargetSet::ALL`, and
the same call answers
[all profiles at once](#check-all-profiles-at-once): `scan_resolution` then
returns `Verdicts`, and every file is still read only once.

`scan_resolution` does what the previous section describes, for you: for each
document it sends the ontology header and then the ontology's own
annotations and the axioms, in whatever order the registry yields them, into
the scan, then lets the pool drop the document. Only one
document needs to be in memory at a time, so a closure far larger than the
budget can be validated.

If a file cannot be read, has changed since `resolve`, or an import is
missing, you get an error, never a verdict. The same holds when the pool has
to load the same ontology over and over (`RegistryError::Thrashing`): the
error says how often, in how much time, what the memory budget is and whether
that one ontology is simply larger than the budget. `scan_resolution` works
with any registry that implements the `OntologyRegistry` trait of
`owl-structural-model`, whether its ontologies are files or graphs in a
database; `owl-ontology-pool` is the ready-made one for files. The site of
a violation names its document by position: `DocumentId::new(n)` is the
`n`-th ontology of `resolution.graph().components_in_dependency_order()`.

### Where the violations go: a sink

A large ontology that is outside a profile can break a rule in most of its
axioms, so the list of violations does not fit in memory either. The scan
therefore keeps none. It hands each violation to a **sink** you supply and
waits until the sink has dealt with it:

```rust
use std::convert::Infallible;

use owl_profile_validator::{SinkFlow, Violation, ViolationSink};

/// Print the first ten violations, then stop the scan.
struct FirstTen {
    seen: usize,
}

impl ViolationSink for FirstTen {
    type Error = Infallible;

    async fn report(&mut self, violation: Violation<'_>) -> Result<SinkFlow, Self::Error> {
        println!("{} at {}: {:?}", violation.check().name(), violation.site, violation.evidence);
        self.seen += 1;
        Ok(if self.seen < 10 { SinkFlow::Continue } else { SinkFlow::Stop })
    }
}
```

- A `Violation` names the check, the `Site` (which document, and which axiom,
  ontology annotation or ontology header) and the check's own evidence. The
  evidence of a per-axiom check points into the axiom, which is dropped as
  soon as your sink returns: copy what you want to keep.
- `violation.targets` says which targets the violation counts against. When
  you check several targets at once, a broken OWL 2 DL rule counts against
  all of them and is reported once; a broken EL rule counts against EL only.
- A sink that writes to a file or a channel slows the scan down while it is
  busy. Nothing piles up.
- Return `SinkFlow::Stop` when you have seen enough. The scan stops reading.
  A target with a reported violation is `NonMember`. A target without one
  is `Undecided`, because the scan did not see the rest of the ontology for
  it. Stopping never turns into a "yes".
- When you check several targets, return
  `SinkFlow::StopFor(violation.targets)` to stop only the targets this
  violation settles. The scan goes on for the others, skips the rules that
  only the stopped targets needed, and ends by itself once no target is
  left.
- Two sinks are built in: `DiscardViolations` (you only want the verdicts and
  the per-check counts) and `StopAtFirstViolation`, which stops each target
  at its first violation: the fastest way to a plain yes or no per target.

A per-axiom check reports its first violation in each axiom. A check over the
whole closure reports the first violation it finds and then stops looking.

### Running it

The scan is `async` and its future is `Send`, so it can run on any executor,
including a multi-threaded one such as [Tokio](https://tokio.rs). The library
brings no runtime of its own. A long scan pauses now and then by itself so
other work on the same executor is not held up.

Pick a `CheckBudget` that grows with the closure: a few times its axiom count
is a reasonable start. `CheckBudget::UNLIMITED` never gives up.

## Running one check yourself

You only need this section when you want a single rule instead of a whole
verdict. There are two kinds of check:

| Kind | Looks at | Shape |
| --- | --- | --- |
| **Local** | One axiom | `check_…(profile, &axiom).await` |
| **Closure** | Every axiom of the imports closure | A type implementing `ClosureCheck`, pulling a `Stream` |

**Every check is `async`.** A real workload can be hundreds of ontologies that
import one another, far more than fits in memory at once. Parts of it are
dropped from memory and loaded again when needed, so no check may assume its
input is already there: any step may have to wait for data to come back. An
`async` check can wait without blocking the program. Long checks also pause
now and then on their own, so one very large axiom or a fast stream cannot
hold up other work running next to it.

The library brings no async runtime of its own. Use the one your program
already has, such as [Tokio](https://tokio.rs).

Local checks look at one axiom. Call them on each axiom as you read it.

Closure checks must see every axiom. They never take the whole closure at
once: they **pull axioms one at a time from an async stream**, keep only small
per-name state (for example, which names are declared), and stop pulling as
soon as the answer is known.

## Local checks: one axiom at a time

```rust
use owl_profile_validator::{Profile, check_axiom_form};
use owl_structural_model::Axiom;

async fn report(axiom: &Axiom) {
    if let Some(violation) = check_axiom_form(Profile::El, axiom).await {
        println!("not allowed in EL: {:?}", violation.condition);
    }
}
```

`None` means *this* check found nothing wrong with *this* axiom. It does not
mean the axiom, or the ontology, belongs to the profile. A local diagnostic
borrows the axiom you passed in.

## Closure checks: stream the imports closure

Create the check with a work budget, then `scan` a stream of
`Result<Axiom, E>`, where `E` is your reader's error type:

```rust
use futures_core::Stream;
use owl_profile_validator::{ClosureCheck, EntityDeclarationCoverage, ScanError};
use owl_structural_model::Axiom;

async fn declarations<E: std::fmt::Display + Send>(
    closure: impl Stream<Item = Result<Axiom, E>> + Send,
) {
    match EntityDeclarationCoverage::new(1_000_000).scan(closure).await {
        Ok(None) => println!("every used entity is declared"),
        Ok(Some(missing)) => println!("undeclared entity: {missing:?}"),
        Err(ScanError::Source(error)) => println!("reading the ontology failed: {error}"),
        Err(ScanError::Check(limit)) => println!("gave up: {limit}"),
    }
}
```

- `Ok(None)` — no violation found.
- `Ok(Some(v))` — the first violation. Because the axioms are not kept, `v`
  names the offending axiom by its `AxiomPosition` (its 0-based place in the
  stream); map that back to a file and line in your reader.
- `Err(ScanError::Source(e))` — your stream returned an error.
- `Err(ScanError::Check(limit))` — the work budget ran out. Raise it, or treat
  the result as unknown. It never means "valid".

The next axiom is requested only after the previous one has been processed,
so a slow source is never flooded. If your axioms are already in a `Vec`, wrap
them with `futures_util::stream::iter`.

Every future a `ClosureCheck` returns (`observe`, `finish`, `scan`) is `Send`,
so a scan can be handed to `tokio::spawn` or any multi-threaded executor. The
stream, its error type, the check and the axiom's literal and blank-node types
must be `Send` (and the axiom `Sync`) for that to compile; the built-in checks
also need those types to be `'static`.

The anonymous-individual checks stream `ScopedAxiom`s instead — each axiom
with the `DocumentId` of its ontology, one document after another — because
blank-node IDs are local to each file. See
[Individuals](checks/individuals.md#stream-scopedaxioms-one-document-after-another).

Pick a budget that grows with the closure size; a few times the axiom count is
a reasonable start. Each check documents what one unit of work counts.

## What is outside this library

Inference behavior (what a reasoner concludes) is outside this library and is
covered by separate acceptance tests.
