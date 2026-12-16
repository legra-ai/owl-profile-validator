---
title: Declarations and reserved names
parent: The checks
nav_order: 5
permalink: /checks/declarations/
---

# Declarations and reserved names

In OWL 2 DL every name must be **declared** with its role ("*Person* is a
class", "*hasAge* is a data property"), the roles must not clash, and nobody may
reuse OWL's own vocabulary for something else. All checks here are global: pass
the complete imports closure and a budget.

## Every used name is declared

`check_entity_declarations` builds one declaration index and makes one scan of
uses for classes, datatypes, object properties, data properties and annotation
properties. It looks at direct axiom operands, property chains and keys, nested
class restrictions, data ranges, literals, datatype definition heads and axiom
annotations, and reports the first missing declaration. Nested work counts
against the same budget. Built-in names (like `owl:Thing`) are implicitly
declared.

- With your own literal type, use `check_entity_declarations_with_literal_datatype`
  and pass a function returning each literal's OWL datatype IRI.
- For the shared literal model, ordinary language tags map to
  `rdf:PlainLiteral`; directional language tags keep their own datatype.

`check_annotation_property_declarations` checks annotation properties only:
annotation assertions, sub-properties, domains, ranges and nested axiom
annotations. The report names the axiom and, where applicable, the exact
annotation. Its budget counts axiom visits in both passes and nested annotation
visits.

Not covered by these checks: ontology-level annotations, datatype admission,
literal validity and datatype definitions. See
[§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL).

## One role per name — `check_declaration_disjointness`

**Rule ([§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL)):**
a name cannot be both an object property and a data property (or annotation
property), and cannot be both a class and a datatype.

Includes the implicit built-in declarations of Table 5. "Punning" — the same
IRI used as, say, a class and an individual — is allowed, as OWL 2 allows it.

## Reserved vocabulary

OWL reserves IRIs in namespaces such as `owl:`, `rdf:`, `rdfs:` and `xsd:`
([§§2.4, 3.1, 5.1–5.6](https://www.w3.org/TR/owl2-syntax/#IRIs)).

| Function | Checks |
| --- | --- |
| `check_reserved_declarations` | The first explicit declaration that uses a reserved IRI in a role it may not have. The matching built-in role (e.g. declaring `owl:Thing` as a class) stays allowed. |
| `check_reserved_entity` | One typed entity operand, for when you walk other positions yourself. |
| `check_reserved_ontology_iri` | Ontology and version IRIs, where reserved IRIs are excluded even for built-in terms. |
