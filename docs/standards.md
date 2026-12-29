---
title: Standards and limits
nav_order: 9
permalink: /standards/
---

# Standards and limits

## Specifications followed

- [OWL 2 Web Ontology Language Profiles (Second Edition)](https://www.w3.org/TR/owl2-profiles/) — EL, QL, RL grammars.
- [OWL 2 Structural Specification](https://www.w3.org/TR/owl2-syntax/) — OWL 2 DL global restrictions (§5.7, §5.8.1, §11.1, §11.2) and reserved vocabulary.

## What this library does not do

- **Read files or follow imports itself.** The library has no file or network
  code. `MembershipScan::scan_resolution` reads a closure through the registry
  and pool contracts of `owl-structural-model`; the
  [`owl-ontology-pool`](https://crates.io/crates/owl-ontology-pool) crate
  implements them for local files and resolves imports. See
  [Validating ontologies loaded from files](getting-started.md#validating-ontologies-loaded-from-files).
  Without a registry, you supply the ontology annotations, the axioms and the
  imports closure yourself.
- **Reason.** It checks structure, not what a reasoner would conclude. Inference
  conformance has separate acceptance tests.
- **Promise profile membership from one check.** A single check judges a
  single rule. `MembershipScan` runs every check of a profile and gives the
  combined verdict; see [Getting started](getting-started.md).

## W3C test cases with a wrong profile label

The [approved OWL 2 test cases](https://www.w3.org/TR/owl2-conformance/#Test_Cases)
say for each case whether its ontologies are in EL, QL and RL. A label covers
every ontology of the case, not only the first one
([Conformance §3.1.1.1](https://www.w3.org/TR/owl2-conformance/#Profile_and_Species_Identification_Tests)).
For the cases below the label and the grammar of the Profiles document
disagree. This library follows the grammar, and `tests/w3c_profile_labels.rs`
with the files under `tests/w3c_profile_labels/` pins each verdict.

The [owl2-conformance](https://ekgf.org/owl2-conformance/) harness
runs every approved case against this library; its
[errata page](https://ekgf.org/owl2-conformance/errata/#profile-labels-that-contradict-the-profiles-grammar)
lists these label errors with the rest of the test-case errata.

| Test case | Label | This library | Why |
| --- | --- | --- | --- |
| `WebOnt-backwardCompatibleWith-002` | EL, QL | not EL, not QL | The ontology is one annotation whose subject is an anonymous individual (a blank node). EL and QL have no anonymous individuals ([§2.2.1](https://www.w3.org/TR/owl2-profiles/#Entities), [§3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities_2)); their complete grammars (§6.1, §6.2) have no `AnonymousIndividual := nodeID` rule. See [Individuals](checks/individuals.md#why-annotations-are-included). |
| `WebOnt-I5.26-001`, `WebOnt-I5.26-002` | EL, QL | not EL, not QL | The ontology says a blank node belongs to a class (`_:x rdf:type _:B`). A class assertion takes an `Individual`, which EL and QL define as `Individual := NamedIndividual` (§2.2.1, §3.2.1). |
| `WebOnt-description-logic-104` | QL | not QL | The ontology ends with a blank node typed with a named class (`ClassAssertion( :Unsatisfiable _:x )`). QL has no anonymous individuals ([§3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities_2)); its complete grammar (§6.2) has `Individual := NamedIndividual`. The label "RL" is not affected: the RL grammar (§6.3) keeps `AnonymousIndividual`. |
| `New-Feature-ReflexiveProperty-001` | RL | not RL | The ontology says `ReflexiveObjectProperty( :knows )`. The list of object property axioms RL allows ([§4.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms_3), repeated in the complete grammar §6.3) has `IrreflexiveObjectProperty` but not `ReflexiveObjectProperty`. The labels "EL" and "QL" are right: both grammars list it (§6.1, §6.2). |
| `bnode2somevaluesfrom`, `somevaluesfrom2bnode`, `WebOnt-someValuesFrom-003` | EL | not EL | One ontology of each case says a property links an individual to a blank node (`ObjectPropertyAssertion( :p :a _:x )`): the premise of the first case, the conclusion of the other two. EL has no anonymous individuals (§2.2.1). These labels are in [W3C's archive of the approved cases](https://www.w3.org/2009/11/owl-test/approved/all.rdf). |
| `WebOnt-Nothing-001` | EL, QL | not EL, not QL | The ontology is `_:x rdf:type owl:Nothing`: a class assertion about a blank node (§2.2.1, §3.2.1). The label "RL" is right. This label is in W3C's archive too. |
| `WebOnt-I4.6-004` | not EL | EL | The two ontologies are `EquivalentClasses( :C1 :C2 )` and `SameIndividual( :C1 :C2 )`. EL keeps all assertions of the full language ([§2.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms)); its complete grammar (§6.1) lists `SameIndividual`. The label "not QL" is right. |
| `Consistent-integer-filler` | not RL | RL | The ontology says an individual belongs to the classes `DataAllValuesFrom( :dp xsd:integer )` and `:A`, and that every `:A` has the value `"18"^^xsd:integer`. RL lets a class assertion use any class expression allowed on the right of a subclass axiom ([§4.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms_3)), and that list has both `DataAllValuesFrom` and `DataHasValue` ([§4.2.3](https://www.w3.org/TR/owl2-profiles/#Class_Expressions_3)). `xsd:integer` is an RL datatype ([§4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities_3)). The labels "not EL" and "not QL" are right. |
| `Inconsistent-integer-filler` | not RL | RL | The ontology uses `DataHasValue( :hasAge "18"^^xsd:integer )` on the left of a subclass axiom and in a class assertion, and asserts `ObjectComplementOf( :Eighteen )`. RL allows `DataHasValue` on both sides and the complement of a named class on the right (§4.2.3: `superObjectComplementOf := 'ObjectComplementOf' '(' subClassExpression ')'`), and class assertions take the right-hand forms (§4.2.5). The labels "not EL" and "not QL" are right. |
| `Functionality-clash` | not EL | EL | The ontology is `FunctionalDataProperty( :hasAge )` and two class assertions with `DataHasValue( :hasAge … )` on `xsd:integer` values. EL has `DataHasValue` ([§2.2.3](https://www.w3.org/TR/owl2-profiles/#Class_Expressions)), `FunctionalDataProperty` ([§2.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms)) and `xsd:integer` ([§2.2.1](https://www.w3.org/TR/owl2-profiles/#Entities)). The labels "RL" and "not QL" are right. |
| `Plus-minus-0-plus-disjointness` | EL | not EL | The ontology gives an individual the values `"+0.0"^^xsd:float` and `"-0.0"^^xsd:float`. §2.2.1: "the following datatypes MUST NOT be used in OWL 2 EL: xsd:double, xsd:float, […]". See [Datatypes and literals](checks/datatypes.md#literal-datatypes). The labels "RL" and "not QL" are right. |

One disputed case has a correct label: `New-Feature-IrreflexiveProperty-001`
is labelled "not QL", and
[the QL grammar agrees](checks/profile-grammar.md#irreflexive-properties-are-not-in-ql).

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
| [owl-ontology-pool](https://crates.io/crates/owl-ontology-pool) | Loads ontologies and their imports from files, within a memory budget |
| [owl-functional-codec](https://legra-ai.github.io/owl-functional-codec/) | OWL functional syntax |
| [owl-xml-codec](https://legra-ai.github.io/owl-xml-codec/) | OWL/XML |
| [owl-manchester-codec](https://legra-ai.github.io/owl-manchester-codec/) | Manchester syntax |
| [owl-json-codec](https://legra-ai.github.io/owl-json-codec/) | OWL/JSON |
| [owl-rdf-mapping](https://legra-ai.github.io/owl-rdf-mapping/) | OWL ↔ RDF graphs |
| [rdf-line-codec](https://legra-ai.github.io/rdf-line-codec/) | N-Triples / N-Quads |
| [rdf-turtle-codec](https://legra-ai.github.io/rdf-turtle-codec/) | Turtle / TriG |
| [rdf-xml-codec](https://legra-ai.github.io/rdf-xml-codec/) | RDF/XML |
| [rdf-jsonld-codec](https://legra-ai.github.io/rdf-jsonld-codec/) | JSON-LD |
| [rdf-n3-codec](https://legra-ai.github.io/rdf-n3-codec/) | Notation3 |
| [rdf-rdfa-codec](https://legra-ai.github.io/rdf-rdfa-codec/) | RDFa |

See the [OWL ecosystem map](https://legra-ai.github.io/owl-structural-model/ECOSYSTEM/).
