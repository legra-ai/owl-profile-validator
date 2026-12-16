---
title: Standards and limits
nav_order: 4
permalink: /standards/
---

# Standards and limits

## Specifications followed

- [OWL 2 Web Ontology Language Profiles (Second Edition)](https://www.w3.org/TR/owl2-profiles/) — EL, QL, RL grammars.
- [OWL 2 Structural Specification](https://www.w3.org/TR/owl2-syntax/) — OWL 2 DL global restrictions (§5.8.1, §11.1, §11.2) and reserved vocabulary.

## What this library does not do

- **Read files or follow imports.** You supply the axioms and the imports closure.
- **Reason.** It checks structure, not what a reasoner would conclude. Inference
  conformance has separate acceptance tests.
- **Validate literal text** against its datatype.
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
| [owl-structural-model](https://github.com/legra-ai/owl-structural-model) | The axiom model this library checks |
| [owl-functional-codec](https://github.com/legra-ai/owl-functional-codec) | OWL functional syntax |
| [owl-xml-codec](https://github.com/legra-ai/owl-xml-codec) | OWL/XML |
| [owl-manchester-codec](https://github.com/legra-ai/owl-manchester-codec) | Manchester syntax |
| [owl-rdf-mapping](https://github.com/legra-ai/owl-rdf-mapping) | OWL ↔ RDF graphs |
| [rdf-line-codec](https://github.com/legra-ai/rdf-line-codec) | N-Triples / N-Quads |
| [rdf-turtle-codec](https://github.com/legra-ai/rdf-turtle-codec) | Turtle / TriG |
| [rdf-xml-codec](https://github.com/legra-ai/rdf-xml-codec) | RDF/XML |
| [rdf-jsonld-codec](https://github.com/legra-ai/rdf-jsonld-codec) | JSON-LD |
| [rdf-rdfa-codec](https://github.com/legra-ai/rdf-rdfa-codec) | RDFa |

See the [OWL ecosystem map](https://github.com/legra-ai/owl-structural-model/blob/main/ECOSYSTEM.md).
