---
title: Datatypes and literals
parent: The checks
nav_order: 2
permalink: /checks/datatypes/
---

# Datatypes and literals

A **datatype** is a kind of value, such as `xsd:integer`. Each profile supports
only a fixed list of built-in datatypes. An ontology can also define its own
named datatypes ("an *Age* is an integer between 0 and 150"); OWL 2 DL puts
global rules on those definitions.

## Profile datatypes and data ranges

`check_data_range` applies the EL, QL or RL grammar and the profile's list of
predefined datatypes to one data range you supply. It follows nested
intersections and reports the first offending range, including an EL
enumeration with the wrong number of values.

`check_axiom_data_ranges` finds those ranges throughout a complete axiom,
including ranges inside nested class expressions. Imports-closure constraints
require the separate global checks below.

## Declared datatypes — `check_datatype_declaration`

**Rule ([Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities)):**
each profile supports only part of OWL's built-in datatypes, so declaring an
excluded one is a violation — for example `xsd:double` in EL and QL, or
`owl:rational` in RL.

`check_datatype_declaration(profile, axiom)` checks one declaration axiom and
reports an `ExcludedDatatypeDeclaration`.

## Literal datatypes

`check_axiom_literal_datatypes` checks that every literal in an axiom uses a
datatype the profile admits — including literals in nested class expressions,
data ranges and annotations. Ordinary language-tagged strings (`"chat"@fr`)
count as OWL 2 `rdf:PlainLiteral`.

`check_ontology_annotation_literal_datatypes` does the same for
ontology-level annotations, including nested annotations.

## Literal text is valid for its type (OWL 2 DL)

**Rule ([§5.7](https://www.w3.org/TR/owl2-syntax/#Literals)):** a literal's
text must be a valid spelling for its datatype — `"42"^^xsd:integer` is fine,
`"abc"^^xsd:integer` is not. Every profile inherits this rule from OWL 2 DL.

| Function | Looks at |
| --- | --- |
| `check_axiom_literal_lexical_forms` | Every literal in an axiom: assertions, nested class expressions, data ranges and annotations. Reports an `IllTypedLiteral`. |
| `check_ontology_annotation_literal_lexical_forms` | Ontology-level annotations. Reports an `IllTypedAnnotationLiteral`. |

`LexicalSpace` names the datatypes checked — the OWL 2 datatype map:

- the XML Schema datatypes (validated through `rdf-reasoning`'s XSD mappers);
- `owl:real` (has no literal spellings at all);
- `owl:rational`, written `numerator/denominator`;
- `rdf:PlainLiteral`, written `text@tag` with a BCP 47 language tag or an empty tag;
- `rdf:XMLLiteral`.

Datatypes outside the map — including `rdfs:Literal`, which has no spellings of
its own — are left to the datatype admission rules. If a literal is too large
or exceeds a validator limit, the check returns an `UndecidedLiteral` error
instead of guessing: that means "unknown", not "valid".

## Custom datatype definitions (OWL 2 DL, global)

These checks stream the whole imports closure (see
[Getting started](../getting-started.md)) under a work budget. A definition may
come after the uses it governs, so the verdict is known when the stream ends;
the diagnostics own their evidence and name axioms by `AxiomPosition`.

| Check | Rule in plain words |
| --- | --- |
| `DatatypeDefinitions` | You may not redefine a built-in datatype, and each custom datatype has at most one (structurally distinct) definition. Identical repeated rows count once. The budget limits axiom visits. To compare definitions structurally it keeps the first definition of each defined datatype. |
| `DatatypeDefinitionOrder` | Datatype definitions may not depend on themselves, directly or in a cycle — including through nested data ranges or typed literals. Returns an error when the budget runs out. |
| `DatatypeAdmission` | Every datatype that occurs — in a declaration, a data range, a literal or an axiom annotation — is `rdfs:Literal`, a member of the OWL 2 datatype map, or defined by a `DatatypeDefinition` in the closure ([§11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure)). Reports an `UndefinedDatatype`; for example `xsd:date`, which is not in the map, is reported. |
| `DefinedDatatypeUses` | A defined datatype may be used as a plain named range, but not inside a datatype restriction or as a literal's type. Finds such uses, including inside class expressions, data ranges and axiom annotations; the diagnostic gives the position of the first such use, the operand kind, and the position of the datatype's definition. |

Declaration of datatypes is covered in [Declarations](declarations.md).
