---
title: OWL/XML
parent: File formats
nav_order: 5
permalink: /formats/owl-xml/
---

# OWL/XML

[OWL/XML](https://www.w3.org/TR/owl2-xml-serialization/) is an XML format for
OWL. Unlike [RDF/XML](rdf-xml.md) it does not store triples: like
[OWL functional syntax](owl-functional.md) it writes **axioms directly**, one
XML element per axiom.

## The example ontology

```xml example
<?xml version="1.0"?>
<Ontology xmlns="http://www.w3.org/2002/07/owl#"
          ontologyIRI="https://example.org/hr">
  <Prefix name="ex" IRI="https://example.org/"/>
  <Prefix name="rdfs" IRI="http://www.w3.org/2000/01/rdf-schema#"/>

  <Declaration><Class abbreviatedIRI="ex:Person"/></Declaration>
  <Declaration><Class abbreviatedIRI="ex:Employee"/></Declaration>
  <Declaration><Class abbreviatedIRI="ex:Manager"/></Declaration>
  <Declaration><ObjectProperty abbreviatedIRI="ex:manages"/></Declaration>
  <Declaration><ObjectProperty abbreviatedIRI="ex:hasManager"/></Declaration>

  <!-- 1. Employee is a kind of Person, with its comment attached -->
  <SubClassOf>
    <Annotation>
      <AnnotationProperty abbreviatedIRI="rdfs:comment"/>
      <Literal>Every employee is a person.</Literal>
    </Annotation>
    <Class abbreviatedIRI="ex:Employee"/>
    <Class abbreviatedIRI="ex:Person"/>
  </SubClassOf>

  <!-- 2. Manager = Employee and (manages some Employee) -->
  <EquivalentClasses>
    <Class abbreviatedIRI="ex:Manager"/>
    <ObjectIntersectionOf>
      <Class abbreviatedIRI="ex:Employee"/>
      <ObjectSomeValuesFrom>
        <ObjectProperty abbreviatedIRI="ex:manages"/>
        <Class abbreviatedIRI="ex:Employee"/>
      </ObjectSomeValuesFrom>
    </ObjectIntersectionOf>
  </EquivalentClasses>

  <!-- 3. hasManager points to a Person -->
  <ObjectPropertyRange>
    <ObjectProperty abbreviatedIRI="ex:hasManager"/>
    <Class abbreviatedIRI="ex:Person"/>
  </ObjectPropertyRange>
</Ontology>
```

## Pros

- **One element per axiom.** Rule 2 is a single `<EquivalentClasses>` element;
  you can see where each axiom starts and ends.
- **Annotations stay attached.** The comment on rule 1 lives inside the
  `<SubClassOf>` element.
- **Schema checking.** An official XML Schema exists, so standard XML
  validators catch malformed axioms before any OWL tool sees them.
- **XML tooling** (XSLT, XPath, signing) works on it.

## Cons

- **Very verbose.** Every class and property reference is a full element, so
  files are several times longer than functional syntax.
- **Not RDF.** Triple stores and SPARQL endpoints cannot load it directly.
- **Less widely supported** in tools than RDF/XML and functional syntax.
- **XML noise in diffs.** Opening and closing tags make changes harder to read.

## When to use it

Use it for exchange where XML infrastructure is mandated. Otherwise prefer
[OWL functional syntax](owl-functional.md): same axioms, far less noise.
