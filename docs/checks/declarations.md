---
title: Declarations and reserved names
parent: The checks
nav_order: 5
permalink: /checks/declarations/
---

# Declarations and reserved names

In OWL 2 DL every name must be **declared** with its role ("*Person* is a
class", "*hasAge* is a data property"), the roles must not clash, and nobody may
reuse OWL's own vocabulary for something else. All checks here are global:
stream the complete imports closure through them and give each a budget. Each
keeps state per declared or used name, never the axioms themselves, and
reports an `AxiomPosition` — the ordinal of the offending axiom in your stream.

## Every used name is declared

`EntityDeclarationCoverage` indexes declarations and uses in one scan, for classes, datatypes, object properties, data properties and annotation
properties. It looks at direct axiom operands, property chains and keys, nested
class restrictions, data ranges, literals, datatype definition heads and axiom
annotations. A declaration may come after the use it covers, so the verdict
is the earliest uncovered use once the stream ends. Nested work counts against
the same budget. Built-in names (like `owl:Thing`) are implicitly declared.

- With your own literal type, use `EntityDeclarationCoverage::with_literal_datatype`
  and pass a function returning each literal's OWL datatype IRI.
- For the shared literal model, ordinary language tags map to
  `rdf:PlainLiteral`; directional language tags keep their own datatype.

`AnnotationPropertyDeclarationCoverage` checks annotation properties only:
annotation assertions, sub-properties, domains, ranges and nested axiom
annotations. The report names the axiom position and, where applicable, the
`AnnotationOrdinal` of the nested annotation (depth first, each annotation
before its own annotations). Its budget counts axiom visits and nested
annotation visits.

Not covered by these checks: datatype admission, literal validity and
datatype definitions. See
[§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL).

## Annotations on the ontology itself

An ontology can carry annotations of its own: a title, a licence, a version
note. They sit on the ontology header, not on an axiom. Do the names in them
have to be declared? The standard settles it:

| Question | Answer | Where the standard says so |
| --- | --- | --- |
| Must the annotation property be declared? | **No.** | [§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL) asks for a declaration "if an annotation property with an IRI I occurs in some axiom", and requires that of the *axiom closure*. An ontology annotation is not an axiom ([§3](https://www.w3.org/TR/owl2-syntax/#Ontologies): "Apart from axioms, ontologies can also contain ontology annotations"). §5.8.1 ends: "All other declarations are optional." |
| May the annotation property be any IRI? | **No.** It may not be one of OWL's own reserved names, apart from the built-in annotation properties such as `rdfs:label` and `owl:versionInfo`. | [§5.5](https://www.w3.org/TR/owl2-syntax/#Annotation_Properties): "IRIs from the reserved vocabulary other than the ones listed above MUST NOT be used to identify annotation properties in an OWL 2 DL ontology." |
| Must an IRI used as the annotation's *value* satisfy anything? | **No.** | [§3.5](https://www.w3.org/TR/owl2-syntax/#Ontology_Annotations): the annotation value "can be a literal, an IRI, or an anonymous individual" ([§10.1](https://www.w3.org/TR/owl2-syntax/#Annotations_of_Ontologies.2C_Axioms.2C_and_other_Annotations): `AnnotationValue := AnonymousIndividual | IRI | Literal`). An IRI value names no class, property or individual, so no declaration and no reserved-name rule applies to it. |
| Must the datatype of a literal value be declared? | **No**, but it must be one of the built-in datatypes. | See [Datatypes](datatypes.md#literals-in-ontology-annotations). |

So `EntityDeclarationCoverage` and `AnnotationPropertyDeclarationCoverage`
deliberately do not look at ontology annotations: an undeclared annotation
property there is allowed. Nested annotations (annotations on an ontology
annotation) follow the same rules.

`check_ontology_annotation_reserved_properties` applies the one rule there
is: it reports the first ontology annotation, nested ones included, whose
property is a reserved IRI that is not a built-in annotation property — for
example `rdf:value` or `owl:Thing`. The diagnostic,
`ReservedOntologyAnnotationProperty`, points at the exact annotation.

One practical note. If your ontology is written in RDF (Turtle, RDF/XML,
JSON-LD), your *parser* may still need the declaration to recognise the
triple as an annotation in the first place. That is a rule for reading the
file ([OWL 2 Mapping to RDF Graphs](https://www.w3.org/TR/owl2-mapping-to-rdf/)),
not a rule on the ontology this library checks.

## One role per name — `DeclarationDisjointness`

**Rule ([§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL)):**
a name cannot be both an object property and a data property (or annotation
property), and cannot be both a class and a datatype.

Includes the implicit built-in declarations of Table 5. "Punning" — the same
IRI used as, say, a class and an individual — is allowed, as OWL 2 allows it.
The check stops pulling input at the first conflict and reports both
declarations as a position and the declared `Entity`.

## Reserved vocabulary

OWL reserves IRIs in namespaces such as `owl:`, `rdf:`, `rdfs:` and `xsd:`
([§§2.4, 3.1, 5.1–5.6](https://www.w3.org/TR/owl2-syntax/#IRIs)).

| Check | Checks |
| --- | --- |
| `ReservedDeclarations` | The first explicit declaration that uses a reserved IRI in a role it may not have. The matching built-in role (e.g. declaring `owl:Thing` as a class) stays allowed. |
| `check_reserved_entity` | One typed entity operand, for when you walk other positions yourself. |
| `check_reserved_ontology_iri` | Ontology and version IRIs, where reserved IRIs are excluded even for built-in terms. |
| `check_ontology_annotation_reserved_properties` | The annotation properties of ontology annotations, which need no declaration and so are not seen by `ReservedDeclarations` (see [above](#annotations-on-the-ontology-itself)). |
