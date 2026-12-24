---
title: Exit codes and CI
parent: Use it from the command line
nav_order: 2
permalink: /command-line/exit-codes/
---

# Exit codes and CI

A program ends with a number, its exit code. A script or a CI job uses it to
decide whether to go on.

| Code | Meaning |
| ---: | --- |
| 0 | The ontology fits. |
| 1 | The ontology does not fit. |
| 2 | The command line is wrong. |
| 3 | An input cannot be read as an ontology, or some of its statements are not OWL 2. |
| 4 | Undecided: an imported ontology is missing, or a rule gave up at the `--work-limit`. |
| 5 | A file cannot be opened, or the result cannot be written. |

## What "fits" refers to

**With `--target`**, the code answers for the profiles you name. It is 0 when
the ontology fits all of them, and 1 when it does not fit at least one.

```sh
owl-profile-validator my-ontology.ttl --target el
```

**Without `--target`**, the code answers for OWL 2 DL. The table still shows
all four profiles. Few ontologies fit all four, and few need to, so a 1 for
"not all of them" would tell you nothing. OWL 2 DL is different: its rules are
part of every profile. So 0 means that this is a valid OWL 2 DL ontology, and 1
means that it fits none of the four.

If you depend on a profile, name it.

## When several codes apply

A violation that nothing can mend settles the answer, so 1 comes before 3 and
4. A missing import comes before unreadable statements, because it is often
their cause: that is a 4.

When the program that reads the output stops reading, as `head` does, the tool
stops too, without a message and with code 5. If you interrupt it with Ctrl-C
while it reads standard input, the code is 130.

## GitHub Actions

Check on every push that an ontology stays in OWL 2 EL:

```yaml
name: Ontology
on: [push, pull_request]
jobs:
  profile:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - name: Install owl-profile-validator
        run: |
          file=owl-profile-validator-x86_64-unknown-linux-gnu.zip
          curl -sSfLO "https://github.com/legra-ai/owl-profile-validator/releases/latest/download/$file"
          unzip -q "$file" owl-profile-validator -d "$HOME/.local/bin"
      - run: owl-profile-validator ontology/my-ontology.ttl --target el
```

To pin a version, replace `latest/download` with `download/v0.0.30`, for
example.
