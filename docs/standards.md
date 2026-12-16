---
title: Standards and limits
nav_order: 5
permalink: /standards/
---

# Standards and limits

## Specifications followed

- [OWL 2 Web Ontology Language Profiles (Second Edition)](https://www.w3.org/TR/owl2-profiles/) — EL, QL, RL grammars.
- [OWL 2 Structural Specification](https://www.w3.org/TR/owl2-syntax/) — OWL 2 DL global restrictions (§5.7, §5.8.1, §11.1, §11.2) and reserved vocabulary.

## What this library does not do

- **Read files or follow imports.** You supply the axioms and the imports closure.
- **Reason.** It checks structure, not what a reasoner would conclude. Inference
  conformance has separate acceptance tests.
- **Promise profile membership from one check.** Run all applicable checks;
  see [The checks](checks/README.md).

## Conformance targets

The shared RDF stack targets full [RDF 1.1](https://www.w3.org/TR/rdf11-concepts/)
and [RDF 1.2](https://www.w3.org/TR/rdf12-concepts/) support. Each RDF codec
tracks applicable syntax, processing and round-trip evidence separately by
revision, against pinned specification snapshots and official test suites, with
draft revisions and unsupported cases recorded explicitly. OWL codecs and
validators follow their OWL 2 specifications. The mapper owns conversion between
OWL structural values and RDF graphs.

These are implementation targets; conformance is reported with test evidence.

## Related projects

| Crate | Purpose |
| --- | --- |
| [owl-structural-model](https://legra-ai.github.io/owl-structural-model/) | The axiom model this library checks |
| [owl-functional-codec](https://legra-ai.github.io/owl-functional-codec/) | OWL functional syntax |
| [owl-xml-codec](https://legra-ai.github.io/owl-xml-codec/) | OWL/XML |
| [owl-manchester-codec](https://legra-ai.github.io/owl-manchester-codec/) | Manchester syntax |
| [owl-rdf-mapping](https://legra-ai.github.io/owl-rdf-mapping/) | OWL ↔ RDF graphs |
| [rdf-line-codec](https://legra-ai.github.io/rdf-line-codec/) | N-Triples / N-Quads |
| [rdf-turtle-codec](https://legra-ai.github.io/rdf-turtle-codec/) | Turtle / TriG |
| [rdf-xml-codec](https://legra-ai.github.io/rdf-xml-codec/) | RDF/XML |
| [rdf-jsonld-codec](https://legra-ai.github.io/rdf-jsonld-codec/) | JSON-LD |
| [rdf-rdfa-codec](https://legra-ai.github.io/rdf-rdfa-codec/) | RDFa |

See the [OWL ecosystem map](https://legra-ai.github.io/owl-structural-model/ECOSYSTEM/).
