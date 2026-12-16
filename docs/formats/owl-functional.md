---
title: OWL functional syntax
parent: File formats
nav_order: 3
permalink: /formats/owl-functional/
---

# OWL functional syntax

[OWL functional syntax](https://www.w3.org/TR/owl2-syntax/) is the notation the
OWL 2 specification itself is written in. It writes **one axiom per
expression**, exactly as the standard defines it. This library's model,
[`owl-structural-model`](https://legra-ai.github.io/owl-structural-model/),
follows the same structure.

## The example ontology

```text example
Prefix(ex:=<https://example.org/>)
Prefix(rdfs:=<http://www.w3.org/2000/01/rdf-schema#>)

Ontology(<https://example.org/hr>
  Declaration(Class(ex:Person))
  Declaration(Class(ex:Employee))
  Declaration(Class(ex:Manager))
  Declaration(ObjectProperty(ex:manages))
  Declaration(ObjectProperty(ex:hasManager))

  # 1. Employee is a kind of Person, with its comment attached
  SubClassOf(Annotation(rdfs:comment "Every employee is a person.")
             ex:Employee ex:Person)

  # 2. Manager = Employee and (manages some Employee)
  EquivalentClasses(ex:Manager
    ObjectIntersectionOf(ex:Employee ObjectSomeValuesFrom(ex:manages ex:Employee)))

  # 3. hasManager points to a Person
  ObjectPropertyRange(ex:hasManager ex:Person)
)
```

## Pros

- **One axiom, one expression.** Rule 2 is a single, self-contained statement.
  You can see where each axiom starts and ends.
- **Annotations stay attached.** The comment on rule 1 lives *inside* the
  axiom; it cannot drift away from it.
- **What you read is what the validator checks.** The axiom names
  (`SubClassOf`, `ObjectSomeValuesFrom`) are the names used in the OWL 2 and
  profile specifications and in this library's diagnostics.
- **Errors are caught early.** A malformed axiom is a syntax error on its own
  line, not a pile of triples that fail to reassemble later.
- **Clean diffs.** One axiom per line, sorted, gives small and meaningful diffs
  in version control and in code review.

## Cons

- **Not RDF.** Triple stores and SPARQL endpoints cannot load it directly; you
  convert it with an [OWL ↔ RDF mapper](https://legra-ai.github.io/owl-rdf-mapping/)
  when publishing.
- **Verbose names.** `ObjectSomeValuesFrom` is longer than Manchester syntax's
  `some`.
- **Less familiar.** Fewer people have seen it than Turtle, and fewer editors
  highlight it.
- **Only OWL.** It holds the ontology, not instance data at scale.

## When to use it

Use it as the source of truth for any ontology whose logic matters: to review
changes, to validate against a profile, and to keep axioms and their
annotations together. Publish Turtle or RDF/XML generated from it when RDF
tools need to consume the ontology.
