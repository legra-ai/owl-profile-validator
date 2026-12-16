---
title: The checks
nav_order: 3
has_children: true
permalink: /checks/
---

# The checks

Local checks are `async` functions named `check_…` that judge one axiom. Global checks
are types such as `EntityDeclarationCoverage` that implement `ClosureCheck` and
stream the whole closure (see [Getting started](../getting-started.md)). They
are grouped here by topic. Each page explains the rule in plain words first,
then lists the checks.

| Topic | What it is about | Scope |
| --- | --- | --- |
| [Profile grammar](profile-grammar.md) | Which axioms and expressions EL, QL and RL allow | Local, per axiom |
| [Datatypes and literals](datatypes.md) | Which value types are allowed and how custom datatypes are defined | Local and global |
| [Individuals](individuals.md) | Where anonymous (unnamed) individuals may appear | Local and global |
| [Properties](properties.md) | Restricted properties, simple properties and property chains | Local and global |
| [Declarations and reserved names](declarations.md) | Every name declared once, in one role, and not stolen from OWL itself | Global |

## Which checks apply to which profile

| Check | EL | QL | RL | OWL 2 DL |
| --- | :-: | :-: | :-: | :-: |
| `check_axiom_form` | ✓ | ✓ | ✓ | |
| `check_el_class_expressions`, `check_el_axiom_object_properties`, `ElChainRanges` | ✓ | | | |
| `check_ql_class_positions` | | ✓ | | |
| `check_rl_class_positions`, `check_rl_predefined_properties` | | | ✓ | |
| `check_datatype_declaration` | ✓ | ✓ | ✓ | |
| `check_data_range`, `check_axiom_data_ranges`, `check_axiom_literal_datatypes`, `check_ontology_annotation_literal_datatypes` | ✓ | ✓ | ✓ | |
| `check_assertion_individuals`, `check_annotation_anonymous_individuals`, `check_ontology_annotation_anonymous_individuals` | ✓ | ✓ | (never reports) | |
| `check_axiom_literal_lexical_forms`, `check_ontology_annotation_literal_lexical_forms` | ✓ | ✓ | ✓ | ✓ |
| All global OWL 2 DL checks (declarations, datatype admission and definitions, anonymous graph, simple properties, regularity, `owl:topDataProperty`) | ✓ | ✓ | ✓ | ✓ |

The profiles are restrictions *on top of* OWL 2 DL, so the OWL 2 DL rules apply
to every profile.

## What "no result" means

A check that returns nothing found no violation **of its own rule**. Profile
membership also needs the other rules, including the global restrictions across
the ontology and its imports.
