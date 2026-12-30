---
title: Use it from the command line
nav_order: 1
permalink: /command-line/
---

# Use it from the command line

You have an ontology file and want to know which OWL 2 profiles it fits. You
do not need to program. [Install the tool](install.md), then give it your
file:

```sh
owl-profile-validator my-ontology.ttl
```

Say `pets.ttl` states that a dog is an animal, that a dog has at most one
owner, and when a dog was born. This is the answer:

```text
Checked pets.ttl and 1 imported ontology: 10 statements.

  Profile   Result        Violations
  OWL 2 DL  fits          none found
  OWL 2 EL  does not fit  3
  OWL 2 QL  does not fit  3
  OWL 2 RL  fits          none found

Rules of OWL 2 EL

  Kinds of statement the profile does not have (1)
  https://www.w3.org/TR/owl2-profiles/#Axioms
    OWL 2 EL has no FunctionalObjectProperty statements.
      FunctionalObjectProperty(hasOwner)
        in pets.ttl

  Class expressions the profile does not allow here (1)
  https://www.w3.org/TR/owl2-profiles/#Class_Expressions
    OWL 2 EL has no ObjectMaxCardinality class expressions.
      SubClassOf(Dog ObjectMaxCardinality(1 hasOwner))
        in pets.ttl
...
The ontology fits OWL 2 DL.
```

First the table: one line per profile. Then, for every profile that does not
fit, the statements that break its rules. Each one comes with the file it is
in, one sentence on what is wrong, and a link to the rule in the W3C
standard. New to these words? Read
[OWL concepts in plain language](concepts.md).

Statements are shown in OWL's functional syntax, whatever syntax your file
uses, and with short names: `Dog` instead of `<http://example.org/pets#Dog>`.

## What you can check

- **One file.** The tool recognises the syntax by itself, also in a file called
  `.owl`; see [the file formats it reads](#file-formats).
- **Several files, or a directory** with all its subdirectories. They are
  checked together, as one ontology. HTML pages in a directory are not read,
  because most pages are documentation: name a page to have it checked.
- **Standard input**: write `-` instead of a file name.

```sh
owl-profile-validator pets.ttl people.ttl
owl-profile-validator ontologies/
curl -s https://example.org/pets.ttl | owl-profile-validator -
```

An RDF file has to say that it is an ontology, with a statement such as
`<http://example.org/pets> a owl:Ontology .`

### File formats

| Format | Files | Good to know |
| --- | --- | --- |
| Turtle, N-Triples | `.ttl`, `.nt` | |
| RDF/XML | `.rdf`, `.rdfs`, `.owl`, `.xml` | |
| JSON-LD | `.jsonld` | A context has to be in the file: the tool never uses the network. Only the default graph is the ontology. A note says how many statements of named graphs were not read, and how many members have no meaning because the context does not map them. |
| Notation3 | `.n3` | A file with formulas, rules or variables is refused: OWL 2 gives them no meaning. |
| RDFa | `.html`, `.htm`, `.xhtml` | Only when you name the page. JSON-LD inside the page is not read, and a note says so. |
| OWL functional syntax | `.ofn`, `.fss` | |
| OWL/XML | `.owx`, `.owl`, `.xml` | |
| Manchester syntax | `.omn` | Also the forms outside the standard's grammar that Protégé and ROBOT write. A property has to be declared in the file or in an import that is found. |
| OWL/JSON | `.owj`, `.owjl` | |

A file with another extension, or `.owl`, is recognised by its first bytes.
Notation3 is not: its files look like Turtle, so call them `.n3`.

## Imported ontologies

An ontology and everything it imports are judged together, so the tool needs
the imported ontologies too. It **never downloads anything**. It looks for
them on your computer, in this order:

1. An XML catalog you name with `--catalog`.
2. `catalog-v001.xml`, the catalog Protégé writes, next to your file. In a Git
   repository, the catalog of a parent directory counts too.
3. The files you named and the other ontology files next to them.
4. Every directory you name with `--search`, with its subdirectories.

```sh
owl-profile-validator my-ontology.ttl --search ~/ontologies
```

When an import is not found, the tool names it, says which file asked for it,
and still checks the rest. It then never says that a profile fits, because the
missing part could break a rule. It still says "does not fit" when a statement
breaks a rule that no import can mend.

An OWL/JSON file can state where copies of its imports are. The tool names those
places when an import is not found, and doesn't open them.

## What the results mean

| Result | Meaning |
| --- | --- |
| **fits** | Every rule was checked, on everything, and holds. |
| **does not fit** | At least one statement breaks a rule. |
| **undecided** | Something could not be checked, and nothing that was checked settles the answer: an import is missing, some statements are not OWL 2, or a rule gave up at the `--work-limit`. |

"At least 3" means that there may be more. Some rules look at the whole
ontology, such as "every name is declared". They stop at the first statement
that breaks them: repair it and check again.

"Statements that are not OWL 2" are RDF statements that the standard gives no
OWL meaning. The usual cause is a property or class that is used but never
declared.

## Options

| Option | What it does |
| --- | --- |
| `--target dl`, `el`, `ql` or `rl` | Require this profile. Repeat it for several. See [Exit codes](exit-codes.md). |
| `--all` | Show every violation, as soon as it is found. Without it you see the first few for each rule, and how many there are. |
| `--format json` | Write [JSON](json-output.md) for other programs. |
| `--catalog FILE` | Use this XML catalog. Repeatable. |
| `--search DIRECTORY` | Look for imports here. Repeatable. |
| `--memory SIZE` | Memory for ontologies, such as `512M`. One half keeps them loaded, the other half is the most that one RDF axiom may take while it is read. By default an eighth of what your computer or container has, at most 256 MB. |
| `--work-limit STEPS` | Give up on a whole-ontology rule after this many steps. |
| `--help`, `--version` | |

Colours appear on a terminal only. Set `NO_COLOR=1` to turn them off.

## Large ontologies

Statements are read, checked and forgotten one by one, so an ontology does not
have to fit in memory. What is kept grows with the number of *names* in the
ontology, not with the number of statements. The exception is RDF: one file's
statements are held together while that file is read. The production part of
[FIBO](https://github.com/edmcouncil/fibo), 156 files with 70,000 statements,
takes about 3 seconds and 70 MB of memory.

The names come out of the half of `--memory` that keeps ontologies. When they alone
take more than that, the check goes on and gives the same answers, but it uses more
memory than you allowed. A note at the end says so, and which size is enough.

## Standard input

`-` reads one ontology from standard input, in any of the syntaxes:

```sh
curl -s https://example.org/shop.ttl | owl-profile-validator -
```

An ontology is read more than once and a pipe only once, so an input of 256 KiB
or more is copied to the directory for temporary files. The copy is encrypted
with a key that exists only in the memory of the tool, and is removed when the
check ends, also after Ctrl-C. When the tool is killed, the encrypted copy can
stay behind; it can be deleted.
