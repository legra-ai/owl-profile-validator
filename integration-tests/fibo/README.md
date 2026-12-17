# FIBO closure measurement

Runs `owl-profile-validator` over the imports closure of the
[Financial Industry Business Ontology](https://github.com/edmcouncil/fibo)
and prints time and peak memory per stage and per check. This is a
measurement and regression harness, not a conformance test: it asserts only
that the closure decodes and that every check reaches a verdict with a
generous work budget. Which profiles FIBO fits is reported, not asserted.

The crate is a standalone Cargo workspace. The published validator crate,
its package contents and its CI test job do not build it.

## Run

```sh
cd integration-tests/fibo
/usr/bin/time -l cargo test --release -- --ignored --nocapture   # macOS
/usr/bin/time -v cargo test --release -- --ignored --nocapture   # Linux
```

The first run downloads the pinned FIBO commit (about 65 MB) into
Cargo's integration-test scratch directory (`CARGO_TARGET_TMPDIR`). Set
`FIBO_DIR` to use an existing FIBO tree instead, and `FIBO_ROOT` to start
from a different document of that tree (default `AboutFIBOProd.rdf`). The
test itself also prints the process's peak resident set size, read with
`getrusage`.

## Pipeline

1. **Acquire** FIBO `master_2026Q3`
   (`2d73435a4419b66b7c9f44cb9763e35fe8ac7890`) with `curl` and `tar`.
2. **Discover** the closure from the root document: each document is
   streamed through `rdf-xml-codec`, its `owl:imports` are resolved through
   `catalog-v001.xml`, and import IRIs without a catalog entry are reported
   as unresolved. Entity declarations are indexed as one small kind set per
   declared IRI, bounded by the closure's vocabulary.
3. **Decode and check** in one pass: each document's graph is loaded
   (one document at a time) and reverse-mapped with
   `owl_rdf_mapping::DocumentReader`. The reader selects every main triple
   itself and yields the ontology header, imports, ontology annotations and
   axioms one at a time. Declarations made in other documents come from the
   declaration index through the mapper's async `DeclarationLookup`. Each
   axiom is handed, as a `ScopedAxiom`, to every `ClosureCheck` and every
   per-axiom check for EL, QL and RL, then dropped. Every check is awaited
   on a multi-threaded Tokio runtime and timed until it completes. The
   closure is never buffered.

## Known gaps

- Refused main triples are reported by kind with the IRIs that lack typing.
  `skos:*` and `dct:*` annotation properties are never declared in the
  closure, so their annotations are refused as OWL 2 requires.
- The OMG Commons, LCC and MVF ontologies that FIBO imports are not in the
  FIBO repository or its catalog. They remain unresolved, which leaves their
  entities undeclared and their properties untyped.
- The validator's checks do not expose how much of their work budget they
  used; the report gives the budget and whether it sufficed.
