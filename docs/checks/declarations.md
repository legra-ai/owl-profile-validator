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

Not covered by these checks: ontology-level annotations, datatype admission,
literal validity and datatype definitions. See
[§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL).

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
