---
title: Turtle
parent: File formats
nav_order: 1
permalink: /formats/turtle/
---

# Turtle

[Turtle](https://www.w3.org/TR/rdf12-turtle/) is the most popular text format
for RDF. It is compact and pleasant to read **for data**. For OWL axioms it is
less pleasant, because every axiom must be spelled out as triples.

## The example ontology

```turtle example
@prefix ex:   <https://example.org/> .
@prefix owl:  <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

<https://example.org/hr> a owl:Ontology .

ex:Person   a owl:Class .
ex:Employee a owl:Class .
ex:Manager  a owl:Class .
ex:manages    a owl:ObjectProperty .
ex:hasManager a owl:ObjectProperty .

# 1. Employee is a kind of Person ...
ex:Employee rdfs:subClassOf ex:Person .
# ... and the comment on that axiom needs a separate "reified" node
[] a owl:Axiom ;
   owl:annotatedSource   ex:Employee ;
   owl:annotatedProperty rdfs:subClassOf ;
   owl:annotatedTarget   ex:Person ;
   rdfs:comment "Every employee is a person." .

# 2. Manager = Employee and (manages some Employee)
ex:Manager owl:equivalentClass [
    a owl:Class ;
    owl:intersectionOf ( ex:Employee
                         [ a owl:Restriction ;
                           owl:onProperty ex:manages ;
                           owl:someValuesFrom ex:Employee ] )
] .

# 3. hasManager points to a Person
ex:hasManager rdfs:range ex:Person .
```

## Pros

- **Readable for simple statements.** Declarations, subclasses, labels and
  ranges read almost like sentences.
- **The common language of RDF.** Every triple store and RDF tool reads it, and
  you can mix ontology and instance data in one file.
- **Prefixes and lists** keep files short.

## Cons

- **Axioms are scattered.** One axiom such as rule 2 becomes many triples with
  blank nodes (`[ ]`). Nothing marks where one axiom ends and the next begins.
- **Annotating an axiom is clumsy.** The comment on rule 1 needs a separate
  `owl:Axiom` node that repeats the source, property and target. If someone
  edits the subclass triple and forgets the copy, the annotation silently
  detaches.
- **Valid Turtle is not valid OWL.** A missing `owl:onProperty` or a forgotten
  `a owl:Class` is still valid Turtle. The error only shows up when a tool
  tries to rebuild the axioms, often far from the line that caused it.
- **Unstable diffs.** Serializers reorder triples and rename blank nodes, so a
  one-word change can produce a large diff.
- **Ambiguity.** Some triple patterns can be read as more than one axiom, and
  tools may resolve them differently.

## Keeping Turtle diffs small

Large diffs usually come from unstable ordering, not from real changes. Many
serializers, notably Java ones, write sets in whatever order the program
happens to hold them (hash or iteration order). Sets include the triples of a
subject and sets of strings or literals. Re-saving an unchanged ontology can
then reorder lines, and unlabelled blank nodes get new names each time.

The fix is to sort every set deterministically and to label blank nodes in a
stable way. Tools such as the EDM Council
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) do this: they rewrite
Turtle in a fixed, sorted layout, so a change to an ontology shows up as a
small, readable git diff. Run one before each commit.

Legra's own writers do not sort yet. Each one is deterministic in a narrower
sense: the same statements in the same order always give the same bytes. But
they keep the order they are given, and they write blank-node labels as
supplied, so the output is only as stable as the input. Until that changes,
run a tool such as rdf-toolkit before each commit.

A sorted, diff-friendly canonical form for all our writers is proposed in the
[deterministic serialization design](https://github.com/legra-ai/rdf-turtle-codec/pull/48),
which is under review.

## When to use it

Use Turtle for data, SKOS vocabularies and lightweight RDFS schemas, and for
publishing an ontology to RDF tooling. For the logical content of an ontology,
where the exact axioms matter, see [OWL functional syntax](owl-functional.md).
