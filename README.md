# owl-profile-validator

Check EL, QL, and RL structural restrictions from [OWL 2 Profiles, Second Edition](https://www.w3.org/TR/owl2-profiles/). Callers select and traverse the imports closure. Inference conformance has separate acceptance tests.

`check_axiom_form` screens the outer axiom productions of EL, QL, and RL,
including the QL restriction on object-property chains. A violation borrows the
offending `owl-structural-model` axiom and identifies the requested profile and
failed condition. The function does not perform ontology I/O or retain axioms.

`check_ql_class_positions` checks the QL subclass, superclass, and class
assertion grammars. It reports the offending source expression as well as its
axiom. Nested superclass intersections use a cursor per open intersection.
Data range operands and individual forms have separate rules and remain outside
this check.

`check_el_class_expressions` checks EL class-expression forms, including
singleton object enumerations and named individuals and object properties
inside class expressions. It returns the exact offending expression and axiom.
It checks nested values iteratively with a cursor per open expression.

`check_rl_class_positions` checks the RL subclass, superclass, and
equivalence grammars. It reports the offending expression and axiom,
including `owl:Thing` outside its allowed filler positions and maximum
cardinalities other than zero or one. Data ranges and entity restrictions
inside class expressions are separate checks.

An empty result means the selected screen found no violation. Profile
admission still requires the remaining expression-position rules, entity and
datatype checks, and global restrictions across the ontology and its imports. The screen abstains on QL
irreflexivity because the [feature overview](https://www.w3.org/TR/owl2-profiles/#Feature_Overview_2)
includes that form and the [axiom grammar](https://www.w3.org/TR/owl2-profiles/#Axioms_2)
omits it.

## Standards and conformance targets

The shared RDF stack targets full [RDF 1.1](https://www.w3.org/TR/rdf11-concepts/) and
[RDF 1.2](https://www.w3.org/TR/rdf12-concepts/) support. Each RDF codec will
track applicable syntax, processing and round-trip evidence separately by
revision. Use pinned specification snapshots and official test suites, and
record draft revisions and unsupported cases explicitly. OWL codecs and
validators follow their OWL 2 specifications. The mapper owns conversion
between OWL structural values and RDF graphs.

These are implementation targets. Conformance will be reported with test evidence.

## Related projects

- [rdf-line-codec](https://github.com/legra-ai/rdf-line-codec)
- [rdf-turtle-codec](https://github.com/legra-ai/rdf-turtle-codec)
- [rdf-xml-codec](https://github.com/legra-ai/rdf-xml-codec)
- [rdf-jsonld-codec](https://github.com/legra-ai/rdf-jsonld-codec)
- [rdf-rdfa-codec](https://github.com/legra-ai/rdf-rdfa-codec)
- [owl-functional-codec](https://github.com/legra-ai/owl-functional-codec)
- [owl-xml-codec](https://github.com/legra-ai/owl-xml-codec)
- [owl-manchester-codec](https://github.com/legra-ai/owl-manchester-codec)
- [owl-rdf-mapping](https://github.com/legra-ai/owl-rdf-mapping)

See the [OWL ecosystem map](https://github.com/legra-ai/owl-structural-model/blob/main/ECOSYSTEM.md).

`check_data_range` applies the EL, QL, or RL grammar and predefined datatype
list to a caller-supplied range. It follows nested intersections and reports
the first offending range, including an invalid EL enumeration size. Use
`check_axiom_data_ranges` to find those ranges throughout a complete axiom,
including ranges inside nested class expressions.
Imports-closure constraints require separate checks.

`check_assertion_individuals` identifies the first anonymous individual in a
direct class, property, or identity assertion operand in EL or QL. It returns
the exact operand and enclosing axiom. Axiom-form and nested class-expression
rules are checked independently.

`check_axiom_literal_datatypes` checks literal datatype admission throughout
an axiom, including nested class expressions, data ranges and annotations.
It interprets the shared model's ordinary language-tagged strings as OWL 2
`rdf:PlainLiteral`. Use
`check_ontology_annotation_literal_datatypes` for ontology-level annotations,
including nested annotations. Lexical validity is checked by
`check_axiom_literal_lexical_forms`.

`check_el_axiom_object_properties` checks direct object property operands
against the EL named-property grammar, including property-chain members and
key properties. It returns the offending inverse expression and enclosing
axiom. Use `check_el_class_expressions` for properties nested inside classes.

`check_rl_predefined_properties` detects OWL 2 RL's four excluded predefined
object and data properties in declarations, direct axiom operands, and
nested class restrictions. The diagnostic records the property IRI, its
entity kind, and the enclosing axiom.

`check_el_chain_ranges` checks the EL global restriction on ranges imposed
on a property chain's superproperty. The caller supplies the complete axiom
closure, including imports, and a work budget. The validator follows explicit
simple subproperty paths and reports the chain and the range axiom that its
final member fails to satisfy. Work exhaustion yields an error.

`check_top_data_property_usage` applies the OWL 2 DL restriction on
`owl:topDataProperty` to each axiom. The only permitted data-property
position is the superproperty of `SubDataPropertyOf`. The separate RL
predefined-property check also excludes that operand.

`check_datatype_definition_order` checks the OWL 2 DL global ordering
constraint on datatype definitions in a caller-supplied axiom closure. It
reports cyclic dependencies, including ones through nested data ranges or
typed literals, and returns an error if its work budget is exhausted.
Definition uniqueness and datatype admission are separate constraints.

`check_datatype_definitions` checks that the caller-supplied axiom closure
contains no definition of a built-in datatype and at most one structurally
distinct definition per custom datatype. Repeated identical closure rows
count once for uniqueness. The caller supplies an axiom-visit limit.

`check_defined_datatype_uses` finds datatype restrictions and literals
that use an ontology-defined datatype, including uses nested in class
expressions, data ranges, or axiom annotations. The diagnostic borrows the
operand, its enclosing axiom, and the datatype definition from the supplied
axiom closure. A plain named range can refer to a defined datatype.


`check_declaration_disjointness` checks the OWL 2 DL declaration conflicts
specified in [Structural Specification §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL).
Supply the complete axiom closure, including imports, and an axiom-visit budget.
Object, data, and annotation property declarations must be pairwise disjoint.
Class and datatype declarations must be disjoint. The check includes implicit
built-in declarations from Table 5 and allows punning across these families.
Declaration coverage of entity uses and reserved vocabulary require separate
checks.

`check_reserved_declarations` returns the first explicit declaration that
uses an OWL 2 reserved IRI in a disallowed entity role. It takes a caller
axiom closure and visit budget. Use `check_reserved_entity` when traversing
other typed entity operands. The matching built-in role remains permitted.
`check_reserved_ontology_iri` checks ontology and version IRIs, where reserved
IRIs are excluded even for built-in terms. The namespace and role rules are
defined in [OWL 2 Structural Specification §§2.4, 3.1 and 5.1–5.6](https://www.w3.org/TR/owl2-syntax/#IRIs).

`check_annotation_property_declarations` checks OWL 2 DL declaration
coverage for annotation properties in the supplied axiom closure. It handles
annotation assertions, subproperties, domains, ranges, and nested axiom
annotations. Built-in annotation properties have implicit declarations. The
first missing property reports its axiom and, when applicable, its exact
annotation. The work budget counts axiom visits in both passes and visits to
nested annotations. Ontology-level annotations and other entity roles are
outside this axiom-closure check. See
[OWL 2 Structural Specification §5.8.1](https://www.w3.org/TR/owl2-syntax/#Typing_Constraints_of_OWL_2_DL).

`check_entity_declarations` applies one declaration index and one use scan
to classes, datatypes, object properties, data properties, and annotation properties.
It checks direct axiom operands, property chains and keys, nested class
restrictions, data ranges, literals, datatype definition heads, and axiom
annotations. It reports the first missing declaration
from the complete caller-supplied closure and counts nested work against
the same budget. Built-in declarations are implicit. The annotation-only
entry point keeps its existing scope and budget. With custom literal types,
use `check_entity_declarations_with_literal_datatype` and supply their OWL
datatype accessor. For the shared literal model, ordinary language tags map
to OWL 2 `rdf:PlainLiteral` and directional tags retain their own datatype.
Datatype admission, lexical validity, definition checks, and ontology-level
annotations remain separate.

`check_anonymous_individual_forest` checks the anonymous-individual forest
clause of [OWL 2 Structural Specification §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure).
Supply the imports closure as one `OntologyDocument` per ontology. Node IDs
are scoped per document as §5.6.2 requires: a `ScopedAnonymous` pairs the
`DocumentId` with the node ID, so equal IDs from two documents are distinct
individuals, and every anonymous-individual diagnostic names its document.
Positive object property assertions between anonymous individuals create
undirected edges. The check reports the first self-loop or cycle and meters
axiom visits and component lookups. The separate limits on assertions per
edge and on attachments from components to named individuals remain outside
this checker.

`check_anonymous_individual_graph` checks all three §11.2 graph clauses in
a single traversal of the axiom closure and a component finalization pass.
Parallel edges require distinct structural assertions. The checker compares
unordered annotation sets iteratively and counts repeated equivalent axioms
once. For an over-attached tree, it reports two distinct named-individual
attachments for each member. Work includes source, annotation, component
parent, and final vertex visits. Individual and literal equality use the
supplied structural model. The separate anonymous-operand restrictions
remain outside this graph check.

`check_dl_anonymous_operands` checks the two OWL 2 DL §11.2 restrictions
on anonymous individuals in source positions. It covers identity axioms,
negative property assertions, and nested `ObjectOneOf` and
`ObjectHasValue` expressions. The axiom-wide prohibition also covers
anonymous values in annotations on the four listed axiom forms. The
checker returns the exact source position and meters axiom, expression,
individual and annotation visits. Positive assertion subjects and endpoints
may be anonymous. The anonymous graph rules use the graph checker.

`check_annotation_anonymous_individuals` applies the EL and QL exclusion of
anonymous individuals ([Profiles §2.2.1, §3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities))
to annotation assertion subjects and values and to nested axiom annotations.
`check_ontology_annotation_anonymous_individuals` covers ontology annotations.
RL admits anonymous individuals, so neither check reports for RL. Logical
operands are covered by `check_assertion_individuals` and the class checks.

`check_simple_object_properties` applies the OWL 2 DL simple-property
restriction of [Structural Specification §11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions)
to a caller-supplied axiom closure, including imports. Transitive properties
and chain superproperties, and their inverses, are composite; every property
they reach through subproperty, equivalence, inverse, or symmetry axioms is
non-simple. `owl:topObjectProperty` and `owl:bottomObjectProperty` are
composite in either polarity, so they and every property they reach are
non-simple. The diagnostic borrows the first cardinality or self restriction,
or functional, inverse-functional, irreflexive, asymmetric, or disjoint
property axiom that uses a non-simple property, and names its position.

`check_property_hierarchy_regularity` checks the §11.1 restriction on the
property hierarchy: a strict order must exist under which every property
chain axiom is admissible. It derives the order each chain requires,
including transitivity and the inverse rule. A sub-property is never greater
than its superproperty, as in the regular orders of Horrocks, Kutz and
Sattler (KR 2006) and OWLAPI's `OWLObjectPropertyManager`, so any cycle of
order and dependency edges that contains an order edge is rejected, however
often the two kinds alternate. The diagnostic names the chain axiom and member
of an order edge in that cycle. Both checks take a work budget, return an error on exhaustion, and
keep state indexed by the property vocabulary rather than the axiom count.

`check_axiom_literal_lexical_forms` applies the OWL 2 DL requirement of
[Structural Specification §5.7](https://www.w3.org/TR/owl2-syntax/#Literals)
that each literal's lexical form belongs to its datatype's lexical space. It
covers literals in assertions, nested class expressions, data ranges and
annotations; `check_ontology_annotation_literal_lexical_forms` covers
ontology annotations. `LexicalSpace` names the datatype-map members checked:
the XML Schema datatypes of §4 (through `rdf-reasoning`'s XSD mappers),
`owl:real` (no lexical forms), `owl:rational` (`numerator/denominator`),
`rdf:PlainLiteral` (`text@tag`, BCP 47 tag or empty) and `rdf:XMLLiteral`.
Datatypes outside the map, including `rdfs:Literal`, which has no lexical
space of its own, are left to the §11.2 datatype restriction. A literal that
exceeds a mapper's representation or size limit yields `UndecidedLiteral`
instead of a verdict. EL, QL and RL inherit the requirement from OWL 2 DL.

The property productions of the three profiles are covered by the existing
checks and pinned by `tests/profile_property_grammars.rs`. QL
([Profiles §3.2.2](https://www.w3.org/TR/owl2-profiles/#Property_Expressions_2))
and RL use the structural specification's property expressions, so inverse
operands are admitted everywhere; EL admits named object properties only
(`check_el_axiom_object_properties`, `check_el_class_expressions`). The
permitted object-property, data-property and assertion axiom forms are
screened by `check_axiom_form`. Domain and range class positions (§3.2.5,
§4.2.5) are screened by `check_ql_class_positions` and
`check_rl_class_positions`, and data ranges by `check_axiom_data_ranges`.
Data property expressions are IRIs in every profile, so their positions add
no separate rule beyond these.
`check_datatype_declaration` reports a `Declaration(Datatype(DT))` of an OWL
2 datatype-map member that the profile excludes
([Profiles §§2.2.1, 3.2.1, 4.2.1](https://www.w3.org/TR/owl2-profiles/#Entities)),
such as `xsd:double` in EL and QL or `owl:rational` in RL. EL and QL admit
every predefined class and property. RL excludes the four top and bottom
properties (`check_rl_predefined_properties`) and limits `owl:Thing` through
its class grammar (`check_rl_class_positions`). OWL 2 DL restricts only
`owl:topDataProperty` (`check_top_data_property_usage`); the top and bottom
object properties are composite for the simple-property check.
