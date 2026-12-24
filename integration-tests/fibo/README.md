# FIBO closure measurement

Runs `owl-profile-validator` over the
[Financial Industry Business Ontology](https://github.com/edmcouncil/fibo)
through the validator's entry point, `MembershipScan`, and prints the
verdict for OWL 2 DL, EL, QL and RL with time and peak memory. All four
verdicts come from one scan over `TargetSet::ALL`: one pass over the input,
each check executed once. This is a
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
   ontology header, ontology annotation and axiom is handed, as a
   `ClosureItem`, to one `MembershipScan` created for `TargetSet::ALL` —
   OWL 2 DL, EL, QL and RL — and then dropped. The harness lists no checks:
   the scan runs every check the library assigns to those targets, each
   once. Violations go to a sink that keeps, per target, the first one of
   each check as a line of text; the scan counts them. Everything is awaited on a multi-threaded Tokio runtime.
   The closure is never buffered.

## Results

Measured on macOS with an Apple M3 Max, release build, each test in its own
process, through `MembershipScan`. The input figures are from 2026-12-18;
the time and memory rows were measured again on 2026-12-21 for the change
from four scans to one (see [One scan for four targets](#one-scan-for-four-targets)).

| | Repository closure | Quickstart file |
| --- | ---: | ---: |
| Documents | 156 | 1 |
| Triples | 120,084 | 135,569 |
| Declared entities | 14,920 | 18,612 |
| Unresolved imports | 27 | 0 |
| Axioms | 70,350 | 124,160 |
| Refused main triples | 36,613 | 2 |
| Time inside the one scan, all four targets | 0.20 s | 0.42 s |
| Peak memory after the checks, all four targets | 49 MiB | 65 MiB |

Refused main triples by kind:

| Kind | Repository closure | Quickstart file |
| --- | ---: | ---: |
| Property declaration required or conflicting | 35,840 | 0 |
| Class declaration required or conflicting | 435 | 0 |
| Datatype declaration required or conflicting | 44 | 0 |
| Triple left over: no OWL 2 DL structure consumes it | 290 | 2 |
| Ambiguous RDF mapping | 2 | 0 |
| Conflicting cardinality fields | 2 | 0 |

The repository run holds one document graph at a time (the largest has
57,440 triples); the Quickstart run holds its single graph of 135,569
triples, which is why it peaks higher.

## Verdicts

Neither input is in OWL 2 DL, so neither is in a profile: every profile is
a restriction of OWL 2 DL, and a profile scan includes the OWL 2 DL checks.
The numbers count violations; a per-axiom check reports at most one per
axiom, a check over the whole closure stops at its first.

| Check | Target | Repository closure | Quickstart file |
| --- | --- | ---: | ---: |
| `EntityDeclarationCoverage` | all | 1 | clean |
| `ReservedDeclarations` | all | clean | 1 |
| `DatatypeAdmission` | all | clean | 1 |
| every other OWL 2 DL check | all | clean | clean |
| `check_axiom_form` | EL | 80 | 146 |
| `check_el_class_expressions` | EL | 740 | 1,406 |
| `ElChainRanges` | EL | clean | 1 |
| `check_axiom_form` | QL | 28 | 726 |
| `check_ql_class_positions` | QL | 825 | 1,734 |
| `check_axiom_data_ranges` | EL, QL | 87 | 165 |
| `check_axiom_literal_datatypes` | EL, QL | 117 | 374 |
| `check_axiom_form` | RL | clean | clean |
| `check_rl_class_positions` | RL | 1,172 | 2,360 |
| `check_axiom_data_ranges` | RL | 4 | 73 |
| every other profile check | EL, QL, RL | clean | clean |

The one missing declaration in the repository closure is a class of OMG
Commons, whose ontologies that run cannot fetch (see Known gaps).

### One scan for four targets

Until 0.0.20 the harness created four `MembershipScan`s, one per target, and
offered every item to each of them. It now creates one scan for
`TargetSet::ALL`. The verdicts, the per-check violation counts and the first
violation of every check are identical; the cost is not. Both columns were
measured on 2026-12-21 in the same session, best of three runs, on a machine
that was busy with other builds (which is why the "before" times are higher
than the 0.35 s and 0.59 s measured on an idle machine on 2026-12-18):

| | Four scans (before) | One scan, four targets (after) |
| --- | ---: | ---: |
| Repository closure: peak memory after the checks | 118 MiB | 49 MiB |
| Repository closure: time inside the scan(s) | 0.99 s | 0.20 s |
| Repository closure: decode and check pass | 2.59 s | 1.51 s |
| Quickstart file: peak memory after the checks | 138 MiB | 65 MiB |
| Quickstart file: time inside the scan(s) | 1.75 s | 0.42 s |
| Quickstart file: decode and check pass | 3.01 s | 1.19 s |

One scan for a single target (EL) peaked at 47 and 66 MiB before, so asking
about all four targets now costs about what asking about one did.

- **Why.** Every target includes the OWL 2 DL restrictions. Four scans ran
  those checks four times and kept four copies of their state (the declared
  names, the property hierarchy, the anonymous-individual graph). One scan
  runs them once and shares the state; only the profile rules are added per
  profile.
- **Passes over the input.** The harness already decoded each document once
  and offered each item to four scans, so its number of file reads did not
  change. A caller that ran four separate scans over a stream, or four
  `scan_resolution` calls over a registry, read the closure four times and
  now reads it once.

### What changed when the harness moved to the entry point

Until 0.0.16 the harness listed the checks itself and ran each once. It then
ran four `MembershipScan`s (now one, see above). The counts above are the
same as before; these things differ:

- **Verdicts.** The report states member, not a member or undecided per
  target, as the library decides it, instead of "first violation by".
- **More is checked.** The scans also judge the 156 ontology IRIs
  (`check_reserved_ontology_iri`) and the 315 ontology annotations (three
  checks), which the hand-written list left out. All are clean.
- **Memory.** Each scan keeps its own state for the OWL 2 DL closure
  checks, so four scans at once peaked at 118 and 138 MiB where the old
  single set of checks peaked at 47 and 65 MiB. One scan over all four
  targets is back at that level (49 and 65 MiB).
- **Time is per scan, not per check.** The scan does not time its checks.
- **`AnonymousIndividualForest` is not run.** The scans run
  `AnonymousIndividualGraph`, which applies the same rule and more; the
  report says "covered by".
- **Dependencies.** `owl-rdf-mapping` 0.0.26 replaces 0.0.23. The refused
  main triples of the repository closure went from 36,662 to 36,613 with
  it, all of them left-over triples (339 to 290; see
  [What the refusals are](#what-the-refusals-are)). The releases after
  0.0.24 changed no count here: they report a reification descriptor of a
  triple that is not in the graph, and refuse a document with two ontology
  headers as a whole, and FIBO has neither.

### The Quickstart file published on 2026-12-22

The publisher replaced the file on 2026-12-22 (7,406,374 bytes, digest
`906795841855cfd9050c16f0e236759dc76291775499d39e72dbf8bdcf09bbdc`). Every
Quickstart number elsewhere on this page is about the earlier file, which is
no longer served. Measured on 2026-12-24:

| | Earlier file | File of 2026-12-22 |
| --- | ---: | ---: |
| Triples | 135,569 | 116,089 |
| Declared entities | 18,612 | 16,623 |
| Axioms | 124,160 | 99,715 |
| Refused main triples | 2 | 6,260 |

- **The new file caused the difference, not the libraries.** The harness gave
  the same output for the new file, line by line except for time and memory,
  with the crate versions used before 2026-12-24 and with the current ones.
  The repository closure, whose input is pinned, also gave the same counts.
- **Why more statements are refused.** The new file uses 22 terms without
  declaring them, almost all from OMG Commons: 6,153 statements use an
  undeclared property, 3,339 of them `cmns-col:isMemberOf` alone, and 22 use
  the undeclared datatype `cmns-dt:CombinedDateTime`. The other 85 are
  left-over triples.
- **One more OWL 2 DL check reports.** The new file declares
  `fibo-actus-act:hasParameterName` as a data property and as an annotation
  property, which `DeclarationDisjointness` reports. `ReservedDeclarations`
  and `DatatypeAdmission` report one violation each, as before.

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

36,319 of the 36,613 refusals (99.2 %) are of that kind. They name 171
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

- 32,779 refusals (89.5 % of all) are statements that occur unchanged in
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
- The 290 left-over triples (0.8 %) are pieces of class expressions, such
  as `_:r owl:onProperty cmns-col:isMemberOf`, whose enclosing axiom was
  refused. 74 of the 75 left-over `owl:onProperty` triples name a Commons
  property; the remaining one was not traced. Two left-over triples remain
  in the Quickstart run. There were 339 with `owl-rdf-mapping` 0.0.23:
  since 0.0.24 the mapper translates a complete blank restriction that no
  axiom uses (Mapping §3.2.4, Table 13) instead of leaving its triples
  over, which accounts for the other 49.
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
  used; the report says whether it sufficed.
- A document without an `owl:Ontology` header cannot be scanned: the scan
  needs the header before the document's axioms, and the run stops with an
  error. Every FIBO document has one.
