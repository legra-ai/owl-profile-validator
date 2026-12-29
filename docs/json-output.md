---
title: JSON output
nav_order: 4
permalink: /command-line/json/
---

# JSON output

```sh
owl-profile-validator my-ontology.ttl --format json
```

Every line is one JSON object, and its `type` says what it is. Violations are
written when they are found, so a program can read them while the check is
still running. If it reads slowly, the check waits for it.

```json
{"type":"violation","check":"check_axiom_form","targets":["el"],"title":"Kinds of statement the profile does not have","reason":"OWL 2 EL has no FunctionalObjectProperty statements.","spec":"https://www.w3.org/TR/owl2-profiles/#Axioms","statement":"FunctionalObjectProperty(<http://example.org/pets#hasOwner>)","part":"axiom","file":"pets.ttl","ontology":"http://example.org/pets","certain":true}
{"type":"verdict","target":"el","outcome":"does-not-fit","because":[],"violations":1,"checks":[{"check":"check_axiom_form","violations":1,"first_only":false}]}
{"type":"summary","inputs":["pets.ttl"],"required":["el"],"documents":1,"axioms":2,"missing_imports":0,"unreadable_statements":0,"elapsed_ms":4,"version":"0.0.31","exit_code":1}
```

For example, count the violations of each rule of OWL 2 EL with
[jq](https://jqlang.org):

```sh
owl-profile-validator my-ontology.ttl --target el --format json |
  jq -r 'select(.type == "violation") | .title' | sort | uniq -c
```

The lines come in the order of the sections below. New fields and new types
may be added; what is here keeps its name and meaning. Ignore what you do not
know.

## violation

One per statement and rule. A rule of OWL 2 DL is reported once, for every
profile you asked about; a rule of one profile names that profile only.

| Field | Value |
| --- | --- |
| `check` | The name of the check, as in [The checks](checks/README.md). |
| `targets` | The profiles this counts against: `dl`, `el`, `ql`, `rl`. |
| `title` | The rule, in a few words. |
| `reason` | Why the statement is not allowed, in one sentence. |
| `term` | The name or value at fault. Left out when there is none. |
| `spec` | A link to the rule in the W3C standard. |
| `statement` | The statement in OWL functional syntax, with full IRIs; `null` when it cannot be shown. |
| `statement_omitted` | Why it cannot be shown, for example because it is longer than 64 KB. Left out otherwise. |
| `part` | `axiom`, `ontology-annotation` or `header`. |
| `file` | The file it is in. |
| `ontology` | The IRI of that ontology; `null` when it has none. |
| `certain` | `false` when an import that is missing, or a statement that could not be read, may mend it. Such a violation does not make the outcome `does-not-fit`. |

## missing-import

| Field | Value |
| --- | --- |
| `import` | The IRI of the imported ontology. |
| `imported_by` | A file that imports it. |
| `hint` | What you can do about it, and where the importing document says that a copy is. |

## unreadable

Statements that are not OWL 2, one line for each `kind`.

| Field | Value |
| --- | --- |
| `kind` | `property-declaration`, `class-declaration`, `datatype-declaration`, `left-over`, `annotated-statement-absent`, `ambiguous` or `malformed`. |
| `reason`, `spec` | What that means, and the W3C standard on it. |
| `count` | How many there are. |
| `examples` | Up to three of them, each with `statement`, `file` and, for the first three kinds, `term`: the name that is not declared. |

## note

Something worth knowing that changes no answer, in `message`. For example, two
files that both claim to be the same ontology, or a JSON-LD file with statements
in named graphs, which are not part of the ontology.

## verdict

One for each profile.

| Field | Value |
| --- | --- |
| `target` | `dl`, `el`, `ql` or `rl`. |
| `outcome` | `fits`, `does-not-fit` or `undecided`. |
| `because` | Why it is undecided: `missing-import`, `unreadable-statements`, `incomplete-check`. Empty otherwise. |
| `violations` | How many violations were written for this profile. |
| `checks` | The checks that did not pass. `check` and `violations`; `first_only` is `true` when the check stops at the first violation; `undecided` says why a check could not finish. |

## summary

The last line of a run that reached an answer.

| Field | Value |
| --- | --- |
| `inputs` | The files checked. |
| `required` | The profiles the exit code answers for. |
| `documents`, `axioms` | How many ontologies and statements were checked, imports included. |
| `missing_imports`, `unreadable_statements` | How many. |
| `elapsed_ms` | How long it took. |
| `version` | The version of the tool. |
| `exit_code` | The [exit code](exit-codes.md). |

## error

The last line of a run that failed: `message` and `exit_code`. The same
message goes to standard error.
