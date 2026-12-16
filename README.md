# owl-profile-validator

**Find out whether an OWL ontology stays inside a simpler, faster subset of OWL — and if not, exactly which statement breaks the rule.**

OWL is a language for writing down knowledge: "every *Employee* is a *Person*",
"*hasManager* links an employee to a person". Full OWL is very expressive, which
makes reasoning over it slow, sometimes impossibly so. The W3C therefore defines
three restricted **profiles** — **EL**, **QL** and **RL** — that give up some
expressiveness in exchange for fast, predictable reasoning. Full OWL 2 DL
itself also has a few global rules every ontology must follow.

This Rust library checks an ontology against those rules. Every check points at
the exact statement (an *axiom*) and, where useful, the exact part of it that
breaks the rule, so you can fix it or decide which profile fits your data.

## Where to start

| If you want to… | Read |
| --- | --- |
| Understand the terms (ontology, axiom, profile, imports closure) | [OWL concepts in plain language](docs/concepts.md) |
| Call the library from Rust | [Getting started](docs/getting-started.md) |
| See what is checked and which function to use | [The checks](docs/checks/README.md) |
| Know which standards this follows and what it does *not* promise | [Standards and limits](docs/standards.md) |

## In one paragraph

Each check is a plain function. You hand it the axioms (and, for global rules,
the whole set of axioms including imported ones, plus a work budget). It
returns nothing when it finds no problem, or a diagnostic that borrows the
offending axiom. **An empty result from one check does not mean the ontology
fits a profile**: profile membership needs every check to pass. The library
never reads files or follows imports itself — that is your code's job.

## Specification audit

Each OWL 2 DL and profile restriction, the function that checks it, and the
test file in `tests/` that pins it.

| Specification | Check | Tests |
| --- | --- | --- |
| [Syntax §§2.4, 3.1, 5.1–5.6](https://www.w3.org/TR/owl2-syntax/#IRIs) reserved vocabulary | `check_reserved_declarations`, `check_reserved_entity`, `check_reserved_ontology_iri` | `reserved_vocabulary.rs` |
| [Syntax §5.6.2](https://www.w3.org/TR/owl2-syntax/#Anonymous_Individuals) node IDs local to a document | `OntologyDocument` / `ScopedAnonymous` in the anonymous-individual checks | `anonymous_document_scope.rs` |
| [Syntax §5.7](https://www.w3.org/TR/owl2-syntax/#Literals) lexical form in the lexical space | `check_axiom_literal_lexical_forms`, `check_ontology_annotation_literal_lexical_forms` | `literal_lexical_forms.rs` |
| [Syntax §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL) declaration disjointness | `check_declaration_disjointness` | `declaration_disjointness.rs` |
| [Syntax §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL) declaration coverage | `check_entity_declarations`, `check_entity_declarations_with_literal_datatype`, `check_annotation_property_declarations` | `entity_declaration_coverage.rs`, `datatype_declaration_coverage.rs`, `annotation_declaration_coverage.rs` |
| [Syntax §9.4](https://www.w3.org/TR/owl2-syntax/#Datatype_Definitions) defined datatypes: no facets, no literals | `check_defined_datatype_uses` | `defined_datatype_uses.rs` |
| [Syntax §9.5](https://www.w3.org/TR/owl2-syntax/#Keys) a key names at least one property | enforced by `owl_structural_model::KeyProperties` | `has_key.rs` |
| [Syntax §11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions) simple properties (top/bottom composite) | `check_simple_object_properties` | `simple_properties.rs` |
| [Syntax §11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions) regular property hierarchy | `check_property_hierarchy_regularity` | `property_regularity.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) `owl:topDataProperty` | `check_top_data_property_usage` | `top_data_property.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: in the map, `rdfs:Literal` or defined | `check_datatype_admission` | `datatype_admission.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: one definition, no built-in redefinition | `check_datatype_definitions` | `datatype_definitions.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: acyclic definitions | `check_datatype_definition_order` | `datatype_cycles.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) simple roles / property hierarchy | `check_simple_object_properties`, `check_property_hierarchy_regularity` | `simple_properties.rs`, `property_regularity.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) anonymous operands | `check_dl_anonymous_operands` | `anonymous_operands.rs`, `anonymous_document_scope.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) anonymous graph: forest, one assertion per edge, named attachments | `check_anonymous_individual_forest`, `check_anonymous_individual_graph` | `anonymous_forest.rs`, `anonymous_closure.rs`, `anonymous_document_scope.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) `HasKey` | none: §11.2 places no restriction on keys | `has_key.rs` |
| [Profiles §§2.2.5, 3.2.5, 4.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms) axiom forms per profile | `check_axiom_form` | `axiom_forms.rs`, `profile_property_grammars.rs` |
| [Profiles §2.2.2](https://www.w3.org/TR/owl2-profiles/#Property_Expressions) EL named object properties | `check_el_axiom_object_properties`, `check_el_class_expressions` | `el_properties.rs`, `el_classes.rs`, `profile_property_grammars.rs` |
| [Profiles §2.2.3](https://www.w3.org/TR/owl2-profiles/#Class_Expressions) EL class expressions | `check_el_class_expressions` | `el_classes.rs` |
| [Profiles §2.2.6](https://www.w3.org/TR/owl2-profiles/#Global_Restrictions) EL chain ranges | `check_el_chain_ranges` | `el_chain_ranges.rs` |
| [Profiles §§3.2.2, 3.2.3, 3.2.5](https://www.w3.org/TR/owl2-profiles/#Class_Expressions_2) QL property expressions, class positions, domain and range | `check_ql_class_positions`, `check_axiom_form` | `ql_classes.rs`, `profile_property_grammars.rs` |
| [Profiles §§4.2.3, 4.2.5](https://www.w3.org/TR/owl2-profiles/#Class_Expressions_3) RL class positions, domain, range and keys | `check_rl_class_positions` | `rl_classes.rs`, `profile_property_grammars.rs`, `has_key.rs` |
| [Profiles §§2.2.4, 3.2.4, 4.2.4](https://www.w3.org/TR/owl2-profiles/#Data_Ranges) data ranges | `check_data_range`, `check_axiom_data_ranges` | `data_ranges.rs`, `axiom_data_ranges.rs` |
| [Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) datatype lists: literals | `check_axiom_literal_datatypes`, `check_ontology_annotation_literal_datatypes` | `literal_datatypes.rs`, `ontology_annotation_datatypes.rs` |
| [Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) datatype lists: declarations | `check_datatype_declaration` | `datatype_declarations.rs` |
| [Profiles §§2.2.1, 3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) no anonymous individuals in EL and QL | `check_assertion_individuals`, `check_annotation_anonymous_individuals`, `check_ontology_annotation_anonymous_individuals`, `check_el_class_expressions` | `assertion_individuals.rs`, `annotation_anonymous_individuals.rs` |
| [Profiles §4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities_3) RL top and bottom properties | `check_rl_predefined_properties` | `rl_properties.rs`, `top_data_property.rs` |

Known abstention: OWL 2 QL irreflexivity, because the
[feature overview](https://www.w3.org/TR/owl2-profiles/#Feature_Overview_2)
includes it and the [axiom grammar](https://www.w3.org/TR/owl2-profiles/#Axioms_2)
omits it.

## Related projects

This library belongs to a family of RDF and OWL crates; see the
[OWL ecosystem map](https://github.com/legra-ai/owl-structural-model/blob/main/ECOSYSTEM.md)
and the list in [Standards and limits](docs/standards.md#related-projects).

