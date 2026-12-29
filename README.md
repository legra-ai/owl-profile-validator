# owl-profile-validator

**Find out whether an OWL ontology stays inside a simpler, faster subset of OWL — and if not, exactly which statement breaks the rule.**

OWL is a language for writing down knowledge: "every *Employee* is a *Person*",
"*hasManager* links an employee to a person". Full OWL is very expressive, which
makes reasoning over it slow, sometimes impossibly so. The W3C therefore defines
three restricted **profiles** — **EL**, **QL** and **RL** — that give up some
expressiveness in exchange for fast, predictable reasoning. Full OWL 2 DL
itself also has a few global rules every ontology must follow.

This project checks an ontology against those rules, as a command-line tool and
as a Rust library. Every check points at the exact statement (an *axiom*) that
breaks the rule, so you can fix it or decide which profile fits your data.

## Check an ontology from the command line

```sh
brew install legra-ai/tap/owl-profile-validator
owl-profile-validator my-ontology.ttl
```

```text
Checked my-ontology.ttl and 1 imported ontology: 10 statements.

  Profile   Result        Violations
  OWL 2 DL  fits          none found
  OWL 2 EL  does not fit  3
  OWL 2 QL  does not fit  3
  OWL 2 RL  fits          none found
```

Below the table it lists the statements that break each rule, with the file,
the reason in one sentence and a link to the standard. It reads Turtle,
RDF/XML, JSON-LD, Notation3, RDFa in HTML, OWL functional syntax, OWL/XML,
Manchester syntax and OWL/JSON, and finds imported ontologies on your computer.
No programming needed:
[Use it from the command line](https://legra-ai.github.io/owl-profile-validator/command-line/) ·
[Install](https://legra-ai.github.io/owl-profile-validator/command-line/install/) ·
[Exit codes and CI](https://legra-ai.github.io/owl-profile-validator/command-line/exit-codes/) ·
[JSON output](https://legra-ai.github.io/owl-profile-validator/command-line/json/)

## Where to start

| If you want to… | Read |
| --- | --- |
| Check an ontology file without programming | [Use it from the command line](https://legra-ai.github.io/owl-profile-validator/command-line/) |
| Understand the terms (ontology, axiom, profile, imports closure) | [OWL concepts in plain language](docs/concepts.md) |
| Ask "is this ontology in EL, QL or RL?" from Rust | [Getting started](docs/getting-started.md) — one type, `MembershipScan`, runs every check and returns the verdict |
| See what is checked, and run a single check yourself | [The checks](docs/checks/README.md) |
| Know which standards this follows and what it does *not* promise | [Standards and limits](docs/standards.md) |

## The library in one paragraph

`MembershipScan` answers the whole question. Give it a target (EL, QL, RL or
OWL 2 DL) and the ontology together with everything it imports, as an
asynchronous stream, one ontology document after another. It runs every check
of that target in a single pass and returns one of three verdicts: **member**,
**not a member**, or **undecided** when a check could not finish — never a
quiet "yes". Give it several targets (`TargetSet::ALL` for all four) and the
same single pass returns one verdict per target, running the rules they share
once. The ontologies being checked may not fit in memory, so nothing is
kept: each axiom is checked and dropped, and each violation is handed to a
sink you supply, which names the check, the document and the axiom. Every
check is also public on its own: a local check is an `async` function over one
axiom, a global rule is a check value with a work budget that streams the
closure. **An empty result from one check does not mean the ontology fits a
profile**; the scan's verdict does. The library never reads files or follows
imports itself. Your code does that, or a registry does:
`MembershipScan::scan_resolution` validates a closure that
[`owl-ontology-pool`](https://crates.io/crates/owl-ontology-pool) loaded from
files ([how](docs/getting-started.md#validating-ontologies-loaded-from-files)).

## Specification audit

Each OWL 2 DL and profile restriction, the function that checks it, and the
test file in `tests/` that pins it.

| Specification | Check | Tests |
| --- | --- | --- |
| [Syntax §§2.4, 3.1, 5.1–5.6](https://www.w3.org/TR/owl2-syntax/#IRIs) reserved vocabulary | `ReservedDeclarations`, `check_reserved_entity`, `check_reserved_ontology_iri` | `reserved_vocabulary.rs` |
| [Syntax §5.6.2](https://www.w3.org/TR/owl2-syntax/#Anonymous_Individuals) node IDs local to a document | `ScopedAxiom` / `ScopedAnonymous` in the anonymous-individual checks | `anonymous_document_scope.rs` |
| [Syntax §5.7](https://www.w3.org/TR/owl2-syntax/#Literals) lexical form in the lexical space | `check_axiom_literal_lexical_forms`, `check_ontology_annotation_literal_lexical_forms` | `literal_lexical_forms.rs`, `rdfs_literal_literals.rs` |
| [Syntax §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL) declaration disjointness | `DeclarationDisjointness` | `declaration_disjointness.rs` |
| [Syntax §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL) declaration coverage | `EntityDeclarationCoverage`, `EntityDeclarationCoverage::with_literal_datatype`, `AnnotationPropertyDeclarationCoverage` | `entity_declaration_coverage.rs`, `datatype_declaration_coverage.rs`, `annotation_declaration_coverage.rs` |
| [Syntax §9.4](https://www.w3.org/TR/owl2-syntax/#Datatype_Definitions) defined datatypes: no facets, no literals | `DefinedDatatypeUses` | `defined_datatype_uses.rs` |
| [Syntax §9.5](https://www.w3.org/TR/owl2-syntax/#Keys) a key names at least one property | enforced by `owl_structural_model::KeyProperties` | `has_key.rs` |
| [Syntax §11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions) simple properties (top/bottom composite) | `SimpleObjectProperties` | `simple_properties.rs` |
| [Syntax §11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions) regular property hierarchy | `PropertyHierarchyRegularity` | `property_regularity.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) `owl:topDataProperty` | `check_top_data_property_usage` | `top_data_property.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: in the map, `rdfs:Literal` or defined | `DatatypeAdmission` | `datatype_admission.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: one definition, no built-in redefinition | `DatatypeDefinitions` | `datatype_definitions.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) datatypes: acyclic definitions | `DatatypeDefinitionOrder` | `datatype_cycles.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) simple roles / property hierarchy | `SimpleObjectProperties`, `PropertyHierarchyRegularity` | `simple_properties.rs`, `property_regularity.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) anonymous operands | `AnonymousOperands` | `anonymous_operands.rs`, `anonymous_document_scope.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) anonymous graph: forest, one assertion per edge, named attachments | `AnonymousIndividualForest`, `AnonymousIndividualGraph` | `anonymous_forest.rs`, `anonymous_closure.rs`, `anonymous_document_scope.rs` |
| [Syntax §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure) `HasKey` | none: §11.2 places no restriction on keys | `has_key.rs` |
| [Profiles §§2.2.5, 3.2.5, 4.2.5](https://www.w3.org/TR/owl2-profiles/#Axioms) axiom forms per profile | `check_axiom_form` | `axiom_forms.rs`, `profile_property_grammars.rs` |
| [Profiles §2.2.2](https://www.w3.org/TR/owl2-profiles/#Property_Expressions) EL named object properties | `check_el_axiom_object_properties`, `check_el_class_expressions` | `el_properties.rs`, `el_classes.rs`, `profile_property_grammars.rs` |
| [Profiles §2.2.3](https://www.w3.org/TR/owl2-profiles/#Class_Expressions) EL class expressions | `check_el_class_expressions` | `el_classes.rs` |
| [Profiles §2.2.6](https://www.w3.org/TR/owl2-profiles/#Global_Restrictions) EL chain ranges | `ElChainRanges` | `el_chain_ranges.rs` |
| [Profiles §§3.2.2, 3.2.3, 3.2.5](https://www.w3.org/TR/owl2-profiles/#Class_Expressions_2) QL property expressions, class positions, domain and range | `check_ql_class_positions`, `check_axiom_form` | `ql_classes.rs`, `profile_property_grammars.rs` |
| [Profiles §§4.2.3, 4.2.5](https://www.w3.org/TR/owl2-profiles/#Class_Expressions_3) RL class positions, domain, range and keys | `check_rl_class_positions` | `rl_classes.rs`, `profile_property_grammars.rs`, `has_key.rs` |
| [Profiles §§2.2.4, 3.2.4, 4.2.4](https://www.w3.org/TR/owl2-profiles/#Data_Ranges) data ranges | `check_data_range`, `check_axiom_data_ranges` | `data_ranges.rs`, `axiom_data_ranges.rs` |
| [Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) datatype lists: literals | `check_axiom_literal_datatypes`, `check_ontology_annotation_literal_datatypes` | `literal_datatypes.rs`, `ontology_annotation_datatypes.rs` |
| [Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) datatype lists: declarations | `check_datatype_declaration` | `datatype_declarations.rs` |
| [Profiles §§2.2.1, 3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities) no anonymous individuals in EL and QL | `check_assertion_individuals`, `check_annotation_anonymous_individuals`, `check_ontology_annotation_anonymous_individuals`, `check_el_class_expressions` | `assertion_individuals.rs`, `annotation_anonymous_individuals.rs` |
| [Profiles §4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities_3) RL top and bottom properties | `check_rl_predefined_properties` | `rl_properties.rs`, `top_data_property.rs` |

OWL 2 QL irreflexivity: the
[feature overview](https://www.w3.org/TR/owl2-profiles/#Feature_Overview_2)
includes it and the [axiom grammar](https://www.w3.org/TR/owl2-profiles/#Axioms_2)
omits it. The grammar defines the profile, so `check_axiom_form` reports
`IrreflexiveObjectProperty` for QL. Approved W3C test cases whose profile
labels disagree with the grammar are listed in
[Standards and limits](docs/standards.md#w3c-test-cases-with-a-wrong-profile-label).

## Related projects

This library belongs to a family of RDF and OWL crates; see the
[OWL ecosystem map](https://legra-ai.github.io/owl-structural-model/ECOSYSTEM/)
and the list in [Standards and limits](docs/standards.md#related-projects).

