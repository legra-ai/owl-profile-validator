---
title: Profile grammar
parent: The checks
nav_order: 1
permalink: /checks/profile-grammar/
---

# Profile grammar (EL, QL, RL)

Each profile allows only certain kinds of axioms, and only certain class
expressions in certain positions. A useful mental model: in
*SubClassOf(A B)* — "every A is a B" — the left side is the **subclass
position** and the right side the **superclass position**. Profiles often allow
different things on each side.

These checks look at one axiom at a time. They never read files or keep axioms.

## Allowed axiom kinds — `check_axiom_form`

**Rule:** some axiom kinds are simply not part of a profile. EL, for example,
has no disjoint unions or asymmetric properties; QL does not allow property
chains in sub-property axioms.

`check_axiom_form(profile, axiom)` screens the outer axiom productions of EL,
QL and RL ([Profiles §2.2.5, §3.2.5, §4.2.5](https://www.w3.org/TR/owl2-profiles/)),
including the QL restriction on object-property chains. A violation borrows the
offending axiom (with its annotations) and names the profile and the failed
condition.

### Irreflexive properties are not in QL

**Rule:** an axiom saying a property is irreflexive ("nothing is related to
itself by this property", `IrreflexiveObjectProperty`) is reported for QL, as
it is for EL. RL allows it.

The Profiles document says two different things about this axiom:

- its [feature overview for QL (§3.1)](https://www.w3.org/TR/owl2-profiles/#Feature_Overview_2),
  a summary in prose, lists "irreflexive properties
  (IrreflexiveObjectProperty)" among the supported axioms;
- its [grammar for QL (§3.2.5)](https://www.w3.org/TR/owl2-profiles/#Axioms_2),
  the formal list of what a QL ontology may contain, leaves it out of the
  `ObjectPropertyAxiom` rule. The complete QL grammar in
  [§6.2](https://www.w3.org/TR/owl2-profiles/#OWL_2_QL_2) leaves it out too.

The grammar wins. The document's introduction says a profile is defined "by
modifying the grammar"; the overview only summarises it. The
[OWL 2 errata list](https://www.w3.org/2007/OWL/Errata) has no correction for
either section. The approved W3C test case
`New-Feature-IrreflexiveProperty-001` agrees with the grammar: it is labelled
"not QL".

Earlier versions of this library gave no verdict here.

## EL class expressions — `check_el_class_expressions`

**Rule:** EL allows "and", "some", "has value", "has self", single-value
enumerations and named classes — not "or", "not", "only" or cardinalities.

The check covers singleton object enumerations, and named individuals and
object properties inside class expressions. It returns the exact offending
expression and its axiom. Nested expressions are walked iteratively (no
recursion limit), with a cursor per open expression.

## QL class positions — `check_ql_class_positions`

**Rule:** QL allows different expressions on the subclass side, the superclass
side, and in class assertions.

Checks the QL subclass, superclass and class-assertion grammars and reports the
offending source expression and its axiom. Nested superclass intersections use
a cursor per open intersection. Data ranges and individuals are covered by
other checks.

## RL class positions — `check_rl_class_positions`

**Rule:** RL is designed for rule engines, so the subclass side and the
superclass side accept different expressions.

Checks the RL subclass, superclass and equivalence grammars. It reports the
offending expression and axiom, including `owl:Thing` outside its allowed filler
positions and maximum cardinalities other than zero or one. Data ranges and
entity restrictions inside class expressions are separate checks.

## Related

- Data ranges and literals inside these expressions: [Datatypes and literals](datatypes.md).
- Named-property rules for EL and RL: [Properties](properties.md).
