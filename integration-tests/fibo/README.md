# FIBO closure measurement

Runs `owl-profile-validator` over the
[Financial Industry Business Ontology](https://github.com/edmcouncil/fibo)
and prints time and peak memory per stage and per check. This is a
measurement and regression harness, not a conformance test: it asserts only
that the input decodes and that every check reaches a verdict with a
generous work budget. Which profiles FIBO fits is reported, not asserted.

There are two runs, each an ignored test:

| Test | Input |
| --- | --- |
| `fibo_closure_streams_through_every_check` | The imports closure of `AboutFIBOProd.rdf` in the FIBO repository at `master_2026Q3`: 156 RDF/XML documents. The ontologies FIBO imports from OMG are not in that repository. |
| `fibo_quickstart_streams_through_every_check` | EDM Council's published [FIBO Quickstart](https://spec.edmcouncil.org/fibo/ontology/master/latest/prod.fibo-quickstart.ttl): one Turtle document that merges the production FIBO ontologies with the ontologies they import. |

The crate is a standalone Cargo workspace. The published validator crate,
its package contents and its CI test job do not build it.

## Run

```sh
cd integration-tests/fibo
/usr/bin/time -l cargo test --release -- --ignored --nocapture   # macOS
/usr/bin/time -v cargo test --release -- --ignored --nocapture   # Linux
```

Add a test name after `--nocapture` to run one of the two. Each test prints
the process's peak resident set size, read with `getrusage`; run them one
at a time when that number matters, because both share one process
otherwise.

The first run downloads its input into Cargo's integration-test scratch
directory (`CARGO_TARGET_TMPDIR`); nothing is added to the repository.

- The repository run downloads the pinned FIBO commit (about 65 MB). Set
  `FIBO_DIR` to use an existing FIBO tree instead, and `FIBO_ROOT` to start
  from a different document of that tree (default `AboutFIBOProd.rdf`).
- The Quickstart run downloads the file (about 8.5 MB) to
  `fibo-quickstart/prod.fibo-quickstart.ttl` and reuses it afterwards;
  delete it to fetch the current one. Set `FIBO_QUICKSTART_FILE` to use an
  existing file instead.

The Quickstart address is `latest`, so it is not pinned and the run is not
reproducible byte for byte: the publisher can replace the file at any time.
The report therefore prints the file's size and SHA-256 digest. The numbers
below were measured on 2026-12-18 with a file of 8,484,452 bytes and digest
`8e51c4908e4ef67c107dc9bbde6921db0cb522530e5721098eb8c91eae7b888f`.

## Pipeline

1. **Acquire** FIBO `master_2026Q3`
   (`2d73435a4419b66b7c9f44cb9763e35fe8ac7890`) with `curl` and `tar`, or
   the Quickstart file with `curl`.
2. **Discover** the closure from the root document: each document is
   streamed through `rdf-xml-codec` (`.ttl` documents through
   `rdf-turtle-codec`), its `owl:imports` are resolved through
   `catalog-v001.xml`, and import IRIs without a catalog entry are reported
   as unresolved. The Quickstart file has no imports and needs no catalog:
   it is a closure of one document. Entity declarations are indexed as one small kind set per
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

## Results

Measured on 2026-12-18 on macOS with an Apple M3 Max, release build, each
test in its own process.

| | Repository closure | Quickstart file |
| --- | ---: | ---: |
| Documents | 156 | 1 |
| Triples | 120,084 | 135,569 |
| Declared entities | 14,920 | 18,612 |
| Unresolved imports | 27 | 0 |
| Axioms | 70,350 | 124,160 |
| Refused main triples | 36,662 | 2 |
| Total time | 4.1 s | 3.2 s |
| Peak memory after the checks | 47 MiB | 65 MiB |

Refused main triples by kind:

| Kind | Repository closure | Quickstart file |
| --- | ---: | ---: |
| Property declaration required or conflicting | 35,840 | 0 |
| Class declaration required or conflicting | 435 | 0 |
| Datatype declaration required or conflicting | 44 | 0 |
| Triple left over: no OWL 2 DL structure consumes it | 339 | 2 |
| Ambiguous RDF mapping | 2 | 0 |
| Conflicting cardinality fields | 2 | 0 |

The repository run holds one document graph at a time (the largest has
57,440 triples); the Quickstart run holds its single graph of 135,569
triples, which is why it peaks higher.

## What the refusals are

A refused main triple is an RDF statement that the
[OWL 2 mapping from RDF graphs](https://www.w3.org/TR/owl2-mapping-to-rdf/)
cannot turn into an axiom. The mapping decides what a statement means from
the declared kind of the terms in it: `ex:s ex:p "text"` is an annotation
if `ex:p` is declared an annotation property, a data property assertion if
it is declared a data property, and not an axiom at all if `ex:p` is
declared nowhere in the imports closure. The reverse mapper refuses such a
statement instead of guessing.

### In the repository closure

36,319 of the 36,662 refusals (99.1 %) are of that kind. They name 171
distinct terms, none of them a FIBO term:

| Vocabulary of the undeclared term | Refusals |
| --- | ---: |
| OMG Commons (`https://www.omg.org/spec/Commons/`) | 26,768 |
| SKOS (`skos:definition`, `skos:changeNote`, `skos:note`, ...) | 8,728 |
| Dublin Core terms (`dct:description`, `dct:license`, ...) | 786 |
| OMG MVF (`https://www.omg.org/spec/MVF/`) | 34 |
| OMG LCC (`https://www.omg.org/spec/LCC/`) | 3 |

The 27 OMG ontologies that the repository's documents import (Commons, LCC
and MVF) are not in the repository or its catalog, so the run reports them
as unresolved and their terms stay undeclared. The Quickstart file declares
all 171 terms, each with a kind that fits the refused use. For SKOS and
Dublin Core the merged file shows that the declarations exist but, being
one ontology, not which imported ontology supplies them.

What the Quickstart run supports, and what it does not:

- 32,779 refusals (89.4 % of all) are statements that occur unchanged in
  the Quickstart file, where the mapper turns them into axioms. For these
  the missing imports are the demonstrated cause.
- 2,351 refusals (6.4 %) are statements the Quickstart file does not carry,
  nearly all of them annotations on the 156 ontology headers: 1,675
  `skos:changeNote` values and metadata such as copyright, licence and
  abstract. The term in each is declared in the Quickstart file, so the
  same cause is expected, but the statement itself is not there to show it.
- 1,189 refusals (3.2 %) have a blank node as subject or object, such as a
  restriction on a Commons property, and cannot be matched statement by
  statement between two files. All their undeclared terms are declared in
  the Quickstart file.
- The 339 left-over triples (0.9 %) are pieces of class expressions, such
  as `_:r owl:onProperty cmns-col:isMemberOf`, whose enclosing axiom was
  refused. 75 of the 91 left-over `owl:onProperty` triples name a Commons
  property; the others were not traced one by one. Two such triples remain
  in the Quickstart run.
- 4 refusals are defects in FIBO itself and have nothing to do with
  imports:
  - `fibo-fnd-utl-alx:KeyPerformanceIndicator` has two restrictions that
    carry both `owl:minQualifiedCardinality 0` and `owl:someValuesFrom`
    (conflicting cardinality fields, twice).
  - `fibo-fbc-dae-cre:InterestObligationInLightOfDefault` has a restriction
    with two `owl:someValuesFrom` values.
  - `fibo-fbc-fct-cafse:CanadianCreditUnion` has a restriction with two
    `owl:onClass` values.

### In the Quickstart file

Two refusals remain, both the same defect of the published file. Its last
statements are two blank nodes that carry a cardinality and nothing else:

```turtle
[]
	owl:minQualifiedCardinality "0"^^xsd:nonNegativeInteger ;
	.
```

They are what is left of the two `KeyPerformanceIndicator` restrictions
above: in the Quickstart file those restrictions keep `owl:someValuesFrom`
and the cardinality has been detached. The other two FIBO defects do not
appear in the Quickstart file, where each of those restrictions has a single
value. No refusal in either run points to a fault in the mapper or in the
codecs; `rdflib` reads the same 120,084 and 135,569 triples.

## Scope of the two inputs

Both inputs cover the production (released maturity) ontologies. They are
not the same statements:

- The repository run is pinned to `master_2026Q3`; the Quickstart file is
  whatever `master/latest` served on the day.
- The Quickstart file is one `owl:Ontology` with no `owl:imports`. It drops
  the 156 ontology headers with their annotations, `skos:changeNote`
  included, and adds the imported ontologies: 382 Commons, 2,289
  LCC and 27 MVF subjects against 28, 74 and 0 mentioned in the repository
  closure.
- Of the 14,880 FIBO subjects in the repository closure, all are in the
  Quickstart file except the 156 ontology IRIs and one individual whose IRI
  differs in letter case (`L-imsida`, `L-Imsida`). Of 107,041 statements
  without blank nodes in the repository closure, 5,458 are absent from the
  Quickstart file: 5,372 about the ontology headers and 86 others, 63 of
  them `owl:disjointWith`.

## Known gaps

- The OMG Commons, LCC and MVF ontologies are not fetched for the
  repository run (`www.omg.org` refuses automated clients), so that run
  cannot decode FIBO completely. The Quickstart run is the evidence for
  what it would decode with them.
- The Quickstart file declares `rdf:langString` as a datatype, which the
  `ReservedDeclarations` and `DatatypeAdmission` checks report. Every other
  OWL 2 DL closure check is clean on it, `EntityDeclarationCoverage`
  included.
- The validator's checks do not expose how much of their work budget they
  used; the report gives the budget and whether it sufficed.
