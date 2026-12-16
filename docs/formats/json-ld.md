---
title: JSON-LD
parent: File formats
nav_order: 4
permalink: /formats/json-ld/
---

# JSON-LD

[JSON-LD](https://www.w3.org/TR/json-ld11/) is RDF written as JSON. People love
JSON, so "can I keep my ontology in JSON?" comes up often. You can, but JSON-LD
is just another RDF format: every OWL axiom still becomes triples, with blank
nodes, an `@list` for the intersection, and a reified `owl:Axiom` node for the
annotated axiom — exactly as in [Turtle](turtle.md).

## The example ontology

```json example
{
  "@context": {
    "ex": "https://example.org/",
    "owl": "http://www.w3.org/2002/07/owl#",
    "rdfs": "http://www.w3.org/2000/01/rdf-schema#",
    "subClassOf": { "@id": "rdfs:subClassOf", "@type": "@id" },
    "range": { "@id": "rdfs:range", "@type": "@id" },
    "equivalentClass": { "@id": "owl:equivalentClass", "@type": "@id" },
    "intersectionOf": { "@id": "owl:intersectionOf", "@type": "@id", "@container": "@list" },
    "onProperty": { "@id": "owl:onProperty", "@type": "@id" },
    "someValuesFrom": { "@id": "owl:someValuesFrom", "@type": "@id" },
    "annotatedSource": { "@id": "owl:annotatedSource", "@type": "@id" },
    "annotatedProperty": { "@id": "owl:annotatedProperty", "@type": "@id" },
    "annotatedTarget": { "@id": "owl:annotatedTarget", "@type": "@id" },
    "comment": "rdfs:comment"
  },
  "@graph": [
    { "@id": "https://example.org/hr", "@type": "owl:Ontology" },

    { "@id": "ex:Person", "@type": "owl:Class" },
    { "@id": "ex:manages", "@type": "owl:ObjectProperty" },

    { "@id": "ex:Employee", "@type": "owl:Class",
      "subClassOf": "ex:Person" },
    { "@type": "owl:Axiom",
      "annotatedSource": "ex:Employee",
      "annotatedProperty": "rdfs:subClassOf",
      "annotatedTarget": "ex:Person",
      "comment": "Every employee is a person." },

    { "@id": "ex:Manager", "@type": "owl:Class",
      "equivalentClass": {
        "@type": "owl:Class",
        "intersectionOf": [
          "ex:Employee",
          { "@type": "owl:Restriction",
            "onProperty": "ex:manages",
            "someValuesFrom": "ex:Employee" }
        ]
      } },

    { "@id": "ex:hasManager", "@type": "owl:ObjectProperty",
      "range": "ex:Person" }
  ]
}
```

JSON has no comments, so the three rules are not labelled: rule 1 is the
`subClassOf` entry plus the `owl:Axiom` object, rule 2 is `equivalentClass`,
rule 3 is `range`. The `@context` maps short names such as `subClassOf` to
full IRIs. The file holds the same 23 triples as the Turtle example.

## Pros

- **Any JSON tool can load it.** Every language has a JSON parser, and web
  developers already know the format.
- **Made for the web.** It works well in web APIs and can be embedded in web
  pages (`<script type="application/ld+json">`).
- **Short names.** The `@context` maps plain keys like `subClassOf` to full
  IRIs, so the data looks like ordinary JSON.

## Cons

- **All the problems of [Turtle](turtle.md)**: axioms become scattered
  triples, axiom annotations need a reified copy, and valid JSON-LD can still
  be invalid OWL.
- **Many shapes for the same data.** Expanded, compacted, flattened and framed
  JSON-LD all mean the same triples but look completely different, so diffs
  are unstable.
- **The meaning is not in the file.** What a key means depends on the
  `@context`, which is often fetched from a remote URL. Without it, you cannot
  tell what the file says.
- **Key order is not fixed.** JSON objects are unordered, so serializers
  reorder keys and re-saving can produce a large diff.
- **Verbose for OWL.** Restrictions, lists and reified axioms need a lot of
  nesting and a long `@context`.

## When to use it

Use it to publish data to web developers and APIs. Do not use it as the source
of truth for ontology logic; keep that in
[OWL functional syntax](owl-functional.md) and generate JSON-LD from it.
