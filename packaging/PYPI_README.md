# owl-profile-validator

Find out which OWL 2 profiles (DL, EL, QL, RL) an ontology fits, and which
statements break them.

```sh
uvx owl-profile-validator my-ontology.ttl
```

Or install the command:

```sh
uv tool install owl-profile-validator
```

The package holds the program itself. It needs no Python packages and
downloads nothing when it runs. It works on Linux (glibc 2.28 or newer) and
Windows, both on x86-64 and ARM64, and on macOS 11 or newer on Apple silicon.

[How to use it](https://legra-ai.github.io/owl-profile-validator/command-line/)
