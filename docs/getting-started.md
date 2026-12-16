---
title: Getting started
nav_order: 2
permalink: /getting-started/
---

# Getting started

## Add the dependency

The crate is not published on crates.io; depend on the Git repository:

```toml
[dependencies]
owl-profile-validator = { git = "https://github.com/legra-ai/owl-profile-validator" }
owl-structural-model = "2.3.29"
```

Axioms are values of `owl_structural_model::Axiom`. Obtain them from one of
the parsers listed in [Standards and limits](standards.md#related-projects), or
build them in code.

## Local checks: one axiom at a time

Pick a profile and check each axiom:

```rust
use owl_profile_validator::{Profile, check_axiom_form};
use owl_structural_model::Axiom;

fn report(axioms: &[Axiom]) {
    for axiom in axioms {
        if let Some(violation) = check_axiom_form(Profile::El, axiom) {
            println!("not allowed in EL: {:?}", violation.condition);
        }
    }
}
```

`None` means *this* check found nothing wrong with *this* axiom. It does not
mean the axiom, or the ontology, belongs to the profile.

## Global checks stream the closure under a budget

A global check is a value implementing `ClosureCheck`. It pulls the axioms of
the whole imports closure from any asynchronous `Stream` of
`Result<Axiom, E>`, one at a time: the next axiom is requested only after the
previous one has been examined and dropped, and pulling stops as soon as the
verdict is known. The check keeps state per name (entity, datatype, property),
never the axioms themselves, so the closure never has to fit in memory. Feed
it straight from your parser:

```rust
use futures_core::Stream;
use owl_profile_validator::{ClosureCheck, EntityDeclarationCoverage, ScanError};
use owl_structural_model::Axiom;

async fn declarations<E: std::fmt::Display>(closure: impl Stream<Item = Result<Axiom, E>>) {
    match EntityDeclarationCoverage::new(1_000_000).scan(closure).await {
        Ok(None) => println!("every used entity is declared"),
        Ok(Some(missing)) => println!("undeclared {} at {}", missing.iri, missing.position),
        Err(ScanError::Check(limit)) => println!("gave up: {limit}"),
        Err(ScanError::Source(error)) => println!("could not read the closure: {error}"),
    }
}
```

- `Ok(None)` — no violation found within the budget.
- `Ok(Some(v))` — the first violation. It owns its evidence and names the
  offending axiom by its `AxiomPosition`, the ordinal in your stream.
- `Err(ScanError::Check(limit))` — the budget ran out. Raise it, or treat the
  result as unknown. It never means "valid".
- `Err(ScanError::Source(error))` — your stream failed.

The anonymous-individual graph checks are the exception: they take one
`OntologyDocument` per ontology instead of a flat slice, because blank-node IDs
are local to each file. See [Individuals](checks/individuals.md#pass-one-ontologydocument-per-ontology).

Pick a budget that grows with the closure size; a few times the axiom count is
a reasonable start. Each check documents what one unit of work counts.

## Reading a diagnostic

Per-axiom diagnostics *borrow* from the axiom you passed, so you can locate the
exact nested expression (for example with `std::ptr::eq`). Streaming
diagnostics own their evidence and give the `AxiomPosition`, which you map
back to your parser's source location. Most diagnostics also name the profile, the reason
(a `…Condition` enum), and the exact nested expression, literal or individual.

## Checking a whole profile

To decide whether an ontology is in a profile, run every check that applies to
it — see [The checks](checks/README.md) for the full list per profile — over
the whole imports closure. Inference behavior (what a reasoner concludes) is
outside this library and is covered by separate acceptance tests.
