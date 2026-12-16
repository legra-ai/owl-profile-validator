---
title: Individuals
parent: The checks
nav_order: 3
permalink: /checks/individuals/
---

# Individuals and anonymous individuals

An **individual** is one specific thing. A **named** individual has an IRI; an
**anonymous** individual (a blank node) does not — it just says "something
exists". Anonymous individuals are convenient but make reasoning harder, so
both the profiles and OWL 2 DL limit how they may be used.

## Profile rules (EL and QL)

EL and QL exclude anonymous individuals
([Profiles §2.2.1, §3.2.1](https://www.w3.org/TR/owl2-profiles/#Entities)). RL
admits them, so these checks never report for RL.

| Function | Looks at |
| --- | --- |
| `check_assertion_individuals` | Direct operands of class, property and identity assertions. Returns the exact operand and its axiom. |
| `check_annotation_anonymous_individuals` | Subjects and values of annotation assertions, and nested axiom annotations. |
| `check_ontology_annotation_anonymous_individuals` | Ontology-level annotations. |

Anonymous individuals inside class expressions are covered by the
[profile grammar checks](profile-grammar.md).

## OWL 2 DL rules (global)

[Structural Specification §11.2](https://www.w3.org/TR/owl2-syntax/#The_Restrictions_on_the_Axiom_Closure)
says, in short: if you draw anonymous individuals as dots and positive object
property assertions between them as lines, the drawing must be a forest — no
loops, each pair linked by at most one assertion, and each tree attached to
named individuals in a limited way.

### Stream `ScopedAxiom`s, one document after another

A blank-node ID such as `_:b1` only means something inside the file that
contains it ([§5.6.2](https://www.w3.org/TR/owl2-syntax/#Anonymous_Individuals)):
`_:b1` in one imported ontology and `_:b1` in another are different
individuals. So these three checks stream the imports closure as
`ScopedAxiom`s — each axiom paired with the `DocumentId` you assign to its
ontology — instead of bare axioms:

```rust
use owl_profile_validator::{DocumentId, ScopedAxiom};

let scoped = ScopedAxiom::new(DocumentId::new(0), axiom);
```

Stream each document's axioms together, one document after another: the
forest and graph checks judge a document and drop its state when the stream
moves on, and report `DocumentScanError::Reopened` if a document comes back
later. Each anonymous individual is a `ScopedAnonymous` — the `DocumentId`
paired with the node ID — and every diagnostic names its document and the
`AxiomPosition` of the offending axiom.

Unlike the other global checks, these cannot keep their state bounded by the
vocabulary: anonymous individuals grow with the data. Their state is bounded
by the anonymous individuals of the *current* document instead.

### `AnonymousIndividualForest`

Checks only the "no cycles" clause. Assertions between anonymous individuals
are undirected edges; it reports the first self-loop or cycle and stops pulling
input. Work counts axiom visits and component lookups. The other two clauses
are not checked here.

### `AnonymousIndividualGraph`

Checks all three §11.2 graph clauses in one pass, judging each document's
named attachments when the stream leaves it:

- Parallel edges require distinct structural assertions. Annotation sets are
  compared unordered and iteratively, and repeated equivalent axioms count once.
  To do this the check keeps the first assertion of each edge of the current
  document.
- For an over-attached tree it reports the first member's two distinct
  named-individual attachments and how many members the tree has.
- Work counts source, annotation, component-parent and final vertex visits.
- Individual and literal equality follow the supplied structural model.

### `AnonymousOperands`

Checks the two §11.2 rules on *where* anonymous individuals may appear:
identity axioms (same / different individuals), negative property assertions,
and nested `ObjectOneOf` and `ObjectHasValue` expressions. The prohibition also
covers anonymous values in annotations on the four listed axiom forms. Each
axiom is judged on its own, so this check keeps no state. It returns the axiom
position and the kind of position, and counts axiom, expression, individual and
annotation visits. Subjects and endpoints of *positive* assertions may be
anonymous; those are governed by the graph check above.
