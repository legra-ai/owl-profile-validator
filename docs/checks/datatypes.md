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

`LexicalSpace` names the datatypes checked — the OWL 2 datatype map and
`rdfs:Literal`:

- the XML Schema datatypes (validated through `rdf-reasoning`'s XSD mappers);
- `owl:real` (has no literal spellings at all);
- `owl:rational`, written `numerator/denominator`;
- `rdf:PlainLiteral`, written `text@tag` with a BCP 47 language tag or an empty tag;
- `rdf:XMLLiteral`;
- `rdfs:Literal` (has no literal spellings at all, see below).

Any other datatype is left to the datatype admission rules. If a literal is too large
or exceeds a validator limit, the check returns an `UndecidedLiteral` error
instead of guessing: that means "unknown", not "valid".

### `rdfs:Literal` cannot be the type of a literal

`rdfs:Literal` means "any data value". That makes it useful as a range: "the
value of *note* can be anything". It says nothing about how a value is
written, so `"x"^^rdfs:Literal` does not say which value is meant. No text is
valid for it, and `check_axiom_literal_lexical_forms` and
`check_ontology_annotation_literal_lexical_forms` report every such literal,
in OWL 2 DL and in each profile.

The standard has no sentence that names this case. It follows from these:

| Where | What it says |
| --- | --- |
| [Syntax §5.7](https://www.w3.org/TR/owl2-syntax/#Literals) | "The lexical form of each literal occurring in an OWL 2 DL ontology MUST belong to the lexical space of the literal's datatype." |
| [Syntax §4](https://www.w3.org/TR/owl2-syntax/#Datatype_Maps) | Defines the lexical space of each datatype in the OWL 2 datatype map. `rdfs:Literal` is not among them, and [§5.2](https://www.w3.org/TR/owl2-syntax/#Datatypes) lists it apart from the map. |
| [Direct Semantics §2.1](https://www.w3.org/TR/owl2-direct-semantics/#Vocabulary) | A datatype map holds "a set of datatypes … that does not contain the datatype rdfs:Literal", and only datatypes in the map have a lexical space and form literals. A literal of type `rdfs:Literal` therefore has no meaning. |

Two rules that do admit `rdfs:Literal` speak about datatypes, not about the
text of literals: [§11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure)
allows it to occur in the axioms, and the
[EL, QL and RL lists](https://www.w3.org/TR/owl2-profiles/#Entities) include it.
Using it as a data range or declaring it stays allowed.

## Literals in ontology annotations

An annotation on the ontology itself (its title, its release date) is not an
axiom, so the global datatype rules below, which the standard states for the
axioms of the closure, do not cover it. Its literals still have rules:

- **The text must be valid for the type** — `check_ontology_annotation_literal_lexical_forms`, above.
- **The type must be a built-in one** — `check_ontology_annotation_datatype_admission`.
  The datatype of every literal in an ontology annotation, nested annotations
  included, must be in the OWL 2 datatype map (or be `rdfs:Literal`). It
  reports an `UndefinedAnnotationDatatype` naming the exact annotation and
  literal. Three cases, with the sentence of the standard for each:

  | The literal's datatype is… | Verdict | Why |
  | --- | --- | --- |
  | a reserved name outside the map, like `xsd:date` | not allowed | [§5.2](https://www.w3.org/TR/owl2-syntax/#Datatypes): "An IRI used to identify a datatype in an OWL 2 DL ontology MUST be rdfs:Literal, or identify a datatype in the OWL 2 datatype map, or not be in the reserved vocabulary". |
  | your own datatype with a `DatatypeDefinition` | not allowed | [§9.4](https://www.w3.org/TR/owl2-syntax/#Datatype_Definitions): such datatypes "have empty lexical spaces and therefore they MUST NOT occur in literals". |
  | your own datatype without a definition | not allowed | The standard is not explicit here. [§11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) demands a definition only for datatypes "occurring in" the axioms. But §5.2 sums up that the rules "require each datatype in an OWL 2 DL ontology" to be `rdfs:Literal`, in the map or defined; [§4](https://www.w3.org/TR/owl2-syntax/#Datatype_Maps) says the map "lists the datatypes that can be used in OWL 2 ontologies"; and [§5.7](https://www.w3.org/TR/owl2-syntax/#Literals) requires every literal's text to be valid for its datatype, which a datatype nobody defined cannot offer. The library follows those three. |

  Because all three cases end the same way, the check needs no knowledge of
  the rest of the closure and judges one annotation at a time.
- **No declaration is needed.** Declarations are required for what occurs in
  an axiom ([§5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL)),
  and the built-in datatypes are declared by OWL itself.
- **Profiles** narrow the list further: `check_ontology_annotation_literal_datatypes`,
  above, applies the EL, QL or RL list.

## Custom datatype definitions (OWL 2 DL, global)

These checks stream the whole imports closure (see
[Getting started](../getting-started.md)) under a work budget. A definition may
come after the uses it governs, so the verdict is known when the stream ends;
the diagnostics own their evidence and name axioms by `AxiomPosition`.

| Check | Rule in plain words |
| --- | --- |
| `DatatypeDefinitions` | You may not redefine a built-in datatype, and each custom datatype has at most one (structurally distinct) definition. Identical repeated rows count once. The budget limits axiom visits. To compare definitions structurally it keeps the first definition of each defined datatype. |
| `DatatypeDefinitionOrder` | Datatype definitions may not depend on themselves, directly or in a cycle — including through nested data ranges or typed literals. Returns an error when the budget runs out. |
| `DatatypeAdmission` | Every datatype that occurs in an axiom — in a declaration, a data range, a literal or an axiom annotation — is `rdfs:Literal`, a member of the OWL 2 datatype map, or defined by a `DatatypeDefinition` in the closure ([§11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure)). Reports an `UndefinedDatatype`; for example `xsd:date`, which is not in the map, is reported. |
| `DefinedDatatypeUses` | A defined datatype may be used as a plain named range, but not inside a datatype restriction or as a literal's type. Finds such uses, including inside class expressions, data ranges and axiom annotations; the diagnostic gives the position of the first such use, the operand kind, and the position of the datatype's definition. |

Declaration of datatypes is covered in [Declarations](declarations.md).
