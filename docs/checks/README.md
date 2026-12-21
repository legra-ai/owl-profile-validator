---
title: The checks
nav_order: 3
has_children: true
permalink: /checks/
---

# The checks

`MembershipScan` runs all of these for you: pick a target and it applies
every check that belongs to it in one pass (see
[Getting started](../getting-started.md)). The individual checks stay public
for when you want one rule only.

Local checks are `async` functions named `check_…` that judge one axiom.
Global checks are types such as `EntityDeclarationCoverage` that implement
`ClosureCheck` and stream the whole closure. They are grouped here by topic.
Each page explains the rule in plain words first, then lists the checks.

| Topic | What it is about | Scope |
| --- | --- | --- |
| [Profile grammar](profile-grammar.md) | Which axioms and expressions EL, QL and RL allow | Local, per axiom |
| [Datatypes and literals](datatypes.md) | Which value types are allowed and how custom datatypes are defined | Local and global |
| [Individuals](individuals.md) | Where anonymous (unnamed) individuals may appear | Local and global |
| [Properties](properties.md) | Restricted properties, simple properties and property chains | Local and global |
| [Declarations and reserved names](declarations.md) | Every name declared once, in one role, and not stolen from OWL itself | Global |

## Which checks apply to which profile

This table is the library's own list (`CheckKind` in the code). The scan
derives what it runs from that list, and a test keeps this table equal to it,
so a check cannot be added without appearing here.

| Check | Looks at | EL | QL | RL | OWL 2 DL |
| --- | --- | :-: | :-: | :-: | :-: |
| `check_axiom_form` | one axiom | ✓ | ✓ | ✓ | – |
| `check_el_class_expressions` | one axiom | ✓ | – | – | – |
| `check_el_axiom_object_properties` | one axiom | ✓ | – | – | – |
| `ElChainRanges` | whole closure | ✓ | – | – | – |
| `check_ql_class_positions` | one axiom | – | ✓ | – | – |
| `check_rl_class_positions` | one axiom | – | – | ✓ | – |
| `check_rl_predefined_properties` | one axiom | – | – | ✓ | – |
| `check_data_range` | one operand | via `check_axiom_data_ranges` | via `check_axiom_data_ranges` | via `check_axiom_data_ranges` | – |
| `check_axiom_data_ranges` | one axiom | ✓ | ✓ | ✓ | – |
| `check_datatype_declaration` | one axiom | ✓ | ✓ | ✓ | – |
| `check_axiom_literal_datatypes` | one axiom | ✓ | ✓ | ✓ | – |
| `check_ontology_annotation_literal_datatypes` | ontology annotation | ✓ | ✓ | ✓ | – |
| `check_assertion_individuals` | one axiom | ✓ | ✓ | – | – |
| `check_annotation_anonymous_individuals` | one axiom | ✓ | ✓ | – | – |
| `check_ontology_annotation_anonymous_individuals` | ontology annotation | ✓ | ✓ | – | – |
| `check_axiom_literal_lexical_forms` | one axiom | ✓ | ✓ | ✓ | ✓ |
| `check_ontology_annotation_literal_lexical_forms` | ontology annotation | ✓ | ✓ | ✓ | ✓ |
| `check_ontology_annotation_datatype_admission` | ontology annotation | ✓ | ✓ | ✓ | ✓ |
| `check_ontology_annotation_reserved_properties` | ontology annotation | ✓ | ✓ | ✓ | ✓ |
| `check_top_data_property_usage` | one axiom | ✓ | ✓ | ✓ | ✓ |
| `check_reserved_ontology_iri` | ontology header | ✓ | ✓ | ✓ | ✓ |
| `check_reserved_entity` | one operand | via `ReservedDeclarations` | via `ReservedDeclarations` | via `ReservedDeclarations` | via `ReservedDeclarations` |
| `ReservedDeclarations` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `DeclarationDisjointness` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `EntityDeclarationCoverage` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `AnnotationPropertyDeclarationCoverage` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `DatatypeAdmission` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `DatatypeDefinitions` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `DatatypeDefinitionOrder` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `DefinedDatatypeUses` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `SimpleObjectProperties` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `PropertyHierarchyRegularity` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `AnonymousOperands` | whole closure | ✓ | ✓ | ✓ | ✓ |
| `AnonymousIndividualForest` | whole closure | via `AnonymousIndividualGraph` | via `AnonymousIndividualGraph` | via `AnonymousIndividualGraph` | via `AnonymousIndividualGraph` |
| `AnonymousIndividualGraph` | whole closure | ✓ | ✓ | ✓ | ✓ |

- **✓** — the scan runs the check for this target.
- **via …** — the scan does not call this check, because the named check
  applies the same rule everywhere this one could be used.
- **–** — the rule is not part of this target.

The profiles are restrictions *on top of* OWL 2 DL, so the OWL 2 DL rules apply
to every profile.

When you ask about [several targets at once](../getting-started.md#check-all-profiles-at-once),
a check with a ✓ in the OWL 2 DL column runs once and its result counts for
every target you asked about. A check without one is a profile's own rule: it
runs once for each profile you asked about that has a ✓, and its result
counts for that profile only.

## What "no result" means

A check that returns nothing found no violation **of its own rule**. Profile
membership also needs the other rules, including the global restrictions across
the ontology and its imports. `MembershipScan` gives the combined answer, and
says "undecided" instead of "member" when any check could not finish.
