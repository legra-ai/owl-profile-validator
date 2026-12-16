---
title: RDF/XML
parent: File formats
nav_order: 2
permalink: /formats/rdf-xml/
---

# RDF/XML

[RDF/XML](https://www.w3.org/TR/rdf-syntax-grammar/) is the original RDF
format and the only format every OWL tool is *required* to support. Like
Turtle it stores triples, not axioms — but wrapped in XML.

## The example ontology

```xml example
<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#"
         xmlns:owl="http://www.w3.org/2002/07/owl#"
         xml:base="https://example.org/">
  <owl:Ontology rdf:about="https://example.org/hr"/>

  <owl:Class rdf:about="Person"/>
  <owl:ObjectProperty rdf:about="manages"/>

  <!-- 1. Employee is a kind of Person -->
  <owl:Class rdf:about="Employee">
    <rdfs:subClassOf rdf:resource="Person"/>
  </owl:Class>
  <!-- ... and its comment, as a separate reified axiom -->
  <owl:Axiom>
    <owl:annotatedSource rdf:resource="Employee"/>
    <owl:annotatedProperty rdf:resource="http://www.w3.org/2000/01/rdf-schema#subClassOf"/>
    <owl:annotatedTarget rdf:resource="Person"/>
    <rdfs:comment>Every employee is a person.</rdfs:comment>
  </owl:Axiom>

  <!-- 2. Manager = Employee and (manages some Employee) -->
  <owl:Class rdf:about="Manager">
    <owl:equivalentClass>
      <owl:Class>
        <owl:intersectionOf rdf:parseType="Collection">
          <rdf:Description rdf:about="Employee"/>
          <owl:Restriction>
            <owl:onProperty rdf:resource="manages"/>
            <owl:someValuesFrom rdf:resource="Employee"/>
          </owl:Restriction>
        </owl:intersectionOf>
      </owl:Class>
    </owl:equivalentClass>
  </owl:Class>

  <!-- 3. hasManager points to a Person -->
  <owl:ObjectProperty rdf:about="hasManager">
    <rdfs:range rdf:resource="Person"/>
  </owl:ObjectProperty>
</rdf:RDF>
```

## Pros

- **Universal support.** Every OWL tool, old or new, reads and writes it. It is
  the safe choice when you do not know what the receiver runs.
- **XML tooling** (validation of well-formedness, XSLT, signing) works on it.

## Cons

- **All the problems of [Turtle](turtle.md)**: axioms become scattered
  triples, axiom annotations need a reified copy, and valid RDF/XML can still
  be invalid OWL.
- **Many ways to write the same triples.** Nesting, `rdf:about` vs.
  `rdf:Description`, attributes vs. elements — two tools produce very
  different files for the same ontology, which makes diffs nearly useless.
- **Hard to read and write by hand.** The XML noise hides the logic, and
  mistakes such as a missing `rdf:parseType="Collection"` change the meaning
  without any error.
- **Some IRIs cannot be written** as XML element names, which forces awkward
  workarounds.

## When to use it

Only as an exchange format for a tool that accepts nothing else. Do not edit it
by hand and do not keep it as the source of truth in version control.
