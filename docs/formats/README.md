---
title: File formats
nav_order: 8
has_children: true
permalink: /formats/
---

# File formats for ontologies

The same ontology can be saved in several file formats. They do **not** all work
the same way, and that causes a lot of confusion:

- **Turtle**, **RDF/XML** and **JSON-LD** are formats for *RDF graphs* (sets of
  subject–predicate–object triples). An OWL axiom has to be **translated into
  triples** first, using the W3C
  [OWL 2 to RDF mapping](https://www.w3.org/TR/owl2-mapping-to-rdf/). A tool
  reading the file has to put the triples back together into axioms.
- **OWL functional syntax** and **OWL/XML** write **axioms directly**. No
  translation step is needed.

So "is this a valid ontology?" means something different per format: a Turtle
file can be perfectly valid RDF and still not describe a valid OWL ontology.

## One ontology, five files

Every format page shows the same small HR ontology:

1. *Employee* is a kind of *Person*, with a comment explaining the rule.
2. A *Manager* is exactly an *Employee* who manages at least one *Employee*.
3. *hasManager* always points to a *Person*.

| Format | Writes | Best for |
| --- | --- | --- |
| [Turtle](turtle.md) | RDF triples | Data and simple vocabularies, reading by humans |
| [RDF/XML](rdf-xml.md) | RDF triples | Exchange with older tools that only accept it |
| [JSON-LD](json-ld.md) | RDF triples | Publishing data to web developers and APIs |
| [OWL functional syntax](owl-functional.md) | OWL axioms | Ontologies whose logic matters: diffs, review, validation |
| [OWL/XML](owl-xml.md) | OWL axioms | Exchange where XML infrastructure is mandated |

## Other formats

[Manchester syntax](https://www.w3.org/TR/owl2-manchester-syntax/) (used by
Protégé's editor) also writes axioms directly, in a compact, English-like
form, and OWL/JSON does so for programs that read JSON. Notation3 and RDFa,
which puts statements into HTML pages, are formats for RDF graphs. The
[command-line tool](../command-line.md#file-formats) reads all of them. Parsers
exist in the
[related crates](../standards.md#related-projects).
