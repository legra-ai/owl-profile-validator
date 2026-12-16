---
title: Properties
parent: The checks
nav_order: 4
permalink: /checks/properties/
---

# Properties

A **property** links things. A **property chain** says "if *x hasParent y* and
*y hasBrother z*, then *x hasUncle z*". Chains and transitive properties are
powerful but can make reasoning undecidable, so OWL restricts how they combine
with other features.

## EL named properties — `check_el_axiom_object_properties`

**Rule:** EL does not allow inverse properties ("*isManagerOf* is the inverse of
*hasManager*").

Checks direct object-property operands of an axiom, including chain members and
key properties, and returns the offending inverse expression and its axiom.
Properties nested inside class expressions are checked by
`check_el_class_expressions`.

## Property expressions per profile

**Rule:** QL ([Profiles §3.2.2](https://www.w3.org/TR/owl2-profiles/#Property_Expressions_2))
and RL use OWL's normal property expressions, so inverse properties are allowed
anywhere. EL allows named object properties only. Data properties are always
plain names, so they need no rule of their own.

No extra function is needed: the existing checks cover every property
production, and `tests/profile_property_grammars.rs` pins that coverage.

| Production | Checked by |
| --- | --- |
| EL named object properties | `check_el_axiom_object_properties`, `check_el_class_expressions` |
| Allowed object-property, data-property and assertion axiom kinds | `check_axiom_form` |
| Domain and range class positions (QL §3.2.5, RL §4.2.5) | `check_ql_class_positions`, `check_rl_class_positions` |
| Data property ranges | `check_axiom_data_ranges` |

## EL chain ranges — `ElChainRanges` (global)

**Rule:** if a chain implies a property that has a range, the chain's last
property must already guarantee that range.

Stream the complete closure, including imports, under a work budget. The
validator follows explicit simple sub-property paths and reports the positions
of the chain and of the range axiom its final member fails to satisfy. It keeps
the property hierarchy, one entry per distinct chain shape, and each distinct
range class expression once — never the axioms. Running out of budget is an
error.

## RL predefined properties — `check_rl_predefined_properties`

**Rule:** RL excludes four built-in properties: `owl:topObjectProperty`,
`owl:bottomObjectProperty`, `owl:topDataProperty` and `owl:bottomDataProperty`.

Detects them in declarations, direct axiom operands and nested class
restrictions. The diagnostic names the property IRI, its entity kind and the
axiom.

## Built-in classes and properties per profile

EL and QL allow every built-in class and property. RL excludes the four top and
bottom properties (below) and limits where `owl:Thing` may appear through its
class grammar (`check_rl_class_positions`). OWL 2 DL itself restricts only
`owl:topDataProperty`; the top and bottom object properties are handled by the
simple-property check.

## `owl:topDataProperty` — `check_top_data_property_usage`

**Rule (OWL 2 DL):** the "everything-to-every-value" data property may only
appear as the *super*-property of `SubDataPropertyOf`. Checked per axiom. (RL
excludes even that use, via the predefined-property check above.)

## Simple properties — `SimpleObjectProperties` (global)

**Rule ([§11.1](https://www.w3.org/TR/owl2-syntax/#Property_Hierarchy_and_Simple_Object_Property_Expressions)):**
a property defined by a chain or transitivity is *composite*. Composite
properties — and every property they reach through sub-property, equivalence,
inverse or symmetry axioms — are *non-simple*. `owl:topObjectProperty` and
`owl:bottomObjectProperty` count as composite in either direction, so they, and
every property they reach, are non-simple too. Non-simple properties may not be
used in
cardinality restrictions, self restrictions, or functional, inverse-functional,
irreflexive, asymmetric or disjoint-property axioms.

Stream the closure including imports. Simplicity depends on the whole closure,
so the check notes the first restricted use of each property and, when the
stream ends, reports the position of the earliest one that is non-simple, the
property, and the kind of restriction.

## Regular property hierarchy — `PropertyHierarchyRegularity` (global)

**Rule (§11.1):** there must be a strict ordering of properties under which
every property chain is admissible — informally, chains may not define a
property in terms of itself in a circular way.

The check derives the order each chain requires, including transitivity and the
inverse rule. A sub-property is never greater than its super-property, as in the
regular orders of Horrocks, Kutz and Sattler (KR 2006) and OWLAPI's
`OWLObjectPropertyManager`. Any cycle of order and dependency edges that
contains an order edge is rejected, however the two kinds alternate. The
diagnostic gives the position of the chain axiom and the member on an order
edge in that cycle. State is indexed by the property vocabulary.

Both §11.1 checks take a work budget, return an error when it runs out, and
keep state sized by the number of properties, not the number of axioms.

## Keys — `HasKey` (nothing global to check)

**Rule:** [§11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure)
says nothing about keys, and `HasKey` is not one of the axioms that need simple
properties, so a key may use a transitive or chain-defined property. The only
structural condition is §9.5, which §3 requires of every ontology: a key names
at least one property. The shared model's `KeyProperties` enforces it when a
key is built or deserialized, so no input to this library can break it. The
profile rules on keys are checked elsewhere: QL forbids `HasKey`
(`check_axiom_form`), EL allows only named key properties
(`check_el_axiom_object_properties`), and RL requires a subclass-position key
class (`check_rl_class_positions`). `tests/has_key.rs` pins all of these.
