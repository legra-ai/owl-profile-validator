---
title: Getting started
nav_order: 2
permalink: /getting-started/
---

# Getting started

## Add the dependency

The crate is published on [crates.io](https://crates.io/crates/owl-profile-validator):

```sh
cargo add owl-profile-validator owl-structural-model
```

Axioms are values of `owl_structural_model::Axiom`. Obtain them from one of
the parsers listed in [Standards and limits](standards.md#related-projects), or
build them in code.

## Two kinds of check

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

## Checking a whole profile

To decide whether an ontology is in a profile, run every check that applies to
it — see [The checks](checks/README.md) for the full list per profile — over
the whole imports closure. Inference behavior (what a reasoner concludes) is
outside this library and is covered by separate acceptance tests.
