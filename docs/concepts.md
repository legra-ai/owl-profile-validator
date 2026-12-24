---
title: OWL concepts in plain language
nav_order: 2
permalink: /concepts/
---

# OWL concepts in plain language

You do not need a background in logic to use this library. These are the few
ideas the rest of the documentation relies on.

## Ontology and axiom

An **ontology** is a set of statements about a domain. Each statement is an
**axiom**. Examples written informally:

- *Employee* is a kind of *Person* — a subclass axiom.
- *hasManager* always points to a *Person* — a property range axiom.
- *alice* is an *Employee* — a class assertion about an individual.

Ontologies are often stored as [Turtle](formats/turtle.md), [RDF/XML](formats/rdf-xml.md),
[JSON-LD](formats/json-ld.md), [OWL functional syntax](formats/owl-functional.md)
or [OWL/XML](formats/owl-xml.md) files — see
[File formats](formats/README.md) for how they differ.
Sibling crates parse those formats into the in-memory model from
[`owl-structural-model`](https://legra-ai.github.io/owl-structural-model/) that
this library checks.

## The building blocks

| Term | Plain meaning | Example |
| --- | --- | --- |
| **Class** | A category of things | *Person*, *Invoice* |
| **Individual** | One particular thing | *alice*, *invoice-42* |
| **Anonymous individual** | A thing that exists but has no global name (a "blank node") | "some address of *alice*" |
| **Object property** | A link between two things | *hasManager* |
| **Data property** | A link from a thing to a value | *hasAge* → 42 |
| **Annotation property** | A note for humans that carries no logical meaning | *rdfs:label*, *rdfs:comment* |
| **Datatype** | A kind of value | `xsd:integer`, `xsd:string` |
| **Literal** | A value with its datatype | `"42"^^xsd:integer` |
| **Class expression** | A class built from other parts | "people who have some manager" |
| **Data range** | A set of values built from datatypes | "integers between 0 and 120" |
| **Declaration** | A statement that a name *is* a class, property, etc. | "*Person* is a class" |
| **IRI** | The global identifier (a web address) of a name | `https://example.org/Person` |

## Why profiles exist

Reasoning means a program works out facts you did not write down: if *alice* is
an *Employee* and every *Employee* is a *Person*, then *alice* is a *Person*.
With all of OWL available, this can take a very long time. The W3C
[OWL 2 Profiles](https://www.w3.org/TR/owl2-profiles/) specification defines
three subsets where reasoning stays fast:

| Profile | Good for | Gives up, for example |
| --- | --- | --- |
| **EL** | Very large vocabularies and taxonomies (medicine, biology) | "only", "or", "not", cardinality, inverse properties |
| **QL** | Answering queries over data in an existing database | Property chains, most rules on the right-hand side of "is a kind of" |
| **RL** | Rule engines and triple stores | Some forms on the "conclusion" side of statements, cardinalities above one |

Each profile is a grammar: it lists which axioms are allowed and which
expressions may appear in which position. This library checks those grammars.

## OWL 2 DL global rules

Even without a profile, an ontology must follow some rules that span all its
axioms to be valid **OWL 2 DL** (the decidable form of OWL). For example: a
name cannot be both an object property and a data property; anonymous
individuals cannot form cycles; property chains must be orderable. These rules
are in the [OWL 2 Structural Specification](https://www.w3.org/TR/owl2-syntax/).

## Local vs. global checks

- A **local** check looks at one axiom at a time. Example: "EL does not allow
  disjoint unions."
- A **global** check needs every axiom at once. Example: "every class used
  anywhere must be declared somewhere."

## The imports closure

An ontology can **import** other ontologies. The **imports closure** is the
ontology plus everything it imports, directly or indirectly. Global rules apply
to the whole closure. This library itself does not load files or follow
imports: you collect the closure and pass it in, or you let a registry load
it from files (see
[Getting started](getting-started.md#validating-ontologies-loaded-from-files)).

## Work budgets

Global checks can be expensive on huge ontologies. They take a work budget
(`max_work` or `max_visits`): a maximum number of steps. If the budget runs out
the check returns an error instead of running indefinitely. See
[Getting started](getting-started.md#closure-checks-stream-the-imports-closure).

Next: [Getting started](getting-started.md).
