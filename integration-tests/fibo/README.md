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
/usr/bin/time -l cargo test --release --locked -- --ignored --nocapture   # macOS
/usr/bin/time -v cargo test --release --locked -- --ignored --nocapture   # Linux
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
   as unresolved. The `rdf:type` triples of named entities are kept as the
   closure's typing context, bounded by its vocabulary.
3. **Decode and check** in one pass: each document's graph is loaded
   (one document at a time) and every candidate main triple is reversed with
   `owl_rdf_mapping::read_axiom`, reading the document over the typing
   context. Each decoded axiom is handed, as a `ScopedAxiom`, to every
   `ClosureCheck` through `observe` and to every per-axiom check for EL, QL
   and RL, then dropped. The closure is never buffered.

## Known gaps

- `rdf-xml-codec` 0.0.4 refuses any DTD, and every FIBO file declares its
  namespaces as internal entities. The harness expands plain quoted
  internal entities itself (`src/dtd.rs`) and reports how many documents
  needed it.
- `rdf-xml-codec` 0.0.4 does not compile against `iri-namespace` 0.2.26;
  `Cargo.lock` pins 0.2.25, so run with `--locked`.
- `owl-rdf-mapping` has no ontology-loading phase that selects main triples
  and no reverse mapping of ontology headers or ontology annotations. The
  harness offers every named-subject triple and every n-ary blank-node
  `rdf:type` triple as a candidate and reports refusals by kind.
- The mapper requires declarations even for the built-in annotation
  properties `rdfs:label`, `rdfs:seeAlso` and `rdfs:isDefinedBy`, so
  those annotation assertions are refused.
- The OMG Commons, LCC and MVF ontologies that FIBO imports are not in the
  FIBO repository or its catalog. They remain unresolved, which leaves their
  entities undeclared and their properties untyped.
- The validator's checks do not expose how much of their work budget they
  used; the report gives the budget and whether it sufficed.
