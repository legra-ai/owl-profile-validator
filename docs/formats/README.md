---
title: File formats
nav_order: 4
has_children: true
permalink: /formats/
---

# File formats for ontologies

The same ontology can be saved in several file formats. They do **not** all work
the same way, and that causes a lot of confusion:

- **Turtle** and **RDF/XML** are formats for *RDF graphs* (sets of
  subject–predicate–object triples). An OWL axiom has to be **translated into
  triples** first, using the W3C
  [OWL 2 to RDF mapping](https://www.w3.org/TR/owl2-mapping-to-rdf/). A tool
  reading the file has to put the triples back together into axioms.
- **OWL functional syntax** writes **axioms directly**, one per line. No
  translation step is needed.

So "is this a valid ontology?" means something different per format: a Turtle
file can be perfectly valid RDF and still not describe a valid OWL ontology.

## One ontology, three files

Every format page shows the same small HR ontology:

1. *Employee* is a kind of *Person*, with a comment explaining the rule.
2. A *Manager* is exactly an *Employee* who manages at least one *Employee*.
3. *hasManager* always points to a *Person*.

| Format | Writes | Best for |
| --- | --- | --- |
| [Turtle](turtle.md) | RDF triples | Data and simple vocabularies, reading by humans |
| [RDF/XML](rdf-xml.md) | RDF triples | Exchange with older tools that only accept it |
| [OWL functional syntax](owl-functional.md) | OWL axioms | Ontologies whose logic matters: diffs, review, validation |

## Other formats

[Manchester syntax](https://www.w3.org/TR/owl2-manchester-syntax/) (used by
Protégé's editor) and [OWL/XML](https://www.w3.org/TR/owl2-xml-serialization/)
also write axioms directly. Parsers for all of these exist in the
[related crates](../standards.md#related-projects).
