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

## Global checks need the closure and a budget

Global checks take a slice with every axiom of the imports closure and a work
budget. They return `Result<Option<Violation>, WorkLimit>`:

```rust
use owl_profile_validator::check_entity_declarations;
use owl_structural_model::Axiom;

fn declarations(closure: &[Axiom]) {
    match check_entity_declarations(closure, 1_000_000) {
        Ok(None) => println!("every used entity is declared"),
        Ok(Some(missing)) => println!("undeclared entity: {missing:?}"),
        Err(limit) => println!("gave up: {limit}"),
    }
}
```

- `Ok(None)` — no violation found within the budget.
- `Ok(Some(v))` — the first violation; `v` borrows the offending axiom.
- `Err(limit)` — the budget ran out. Raise it, or treat the result as unknown.
  It never means "valid".

The anonymous-individual graph checks are the exception: they take one
`OntologyDocument` per ontology instead of a flat slice, because blank-node IDs
are local to each file. See [Individuals](checks/individuals.md#pass-one-ontologydocument-per-ontology).

Pick a budget that grows with the closure size; a few times the axiom count is
a reasonable start. Each check documents what one unit of work counts.

## Reading a diagnostic

Diagnostics *borrow* from your input instead of copying it, so you can locate
the exact axiom (for example with `std::ptr::eq`) and report its source
position from your parser. Most diagnostics also name the profile, the reason
(a `…Condition` enum), and the exact nested expression, literal or individual.

## Checking a whole profile

To decide whether an ontology is in a profile, run every check that applies to
it — see [The checks](checks/README.md) for the full list per profile — over
the whole imports closure. Inference behavior (what a reasoner concludes) is
outside this library and is covered by separate acceptance tests.
