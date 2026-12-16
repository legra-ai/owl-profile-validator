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

## Related projects

This library belongs to a family of RDF and OWL crates; see the
[OWL ecosystem map](https://github.com/legra-ai/owl-structural-model/blob/main/ECOSYSTEM.md)
and the list in [Standards and limits](docs/standards.md#related-projects).

