# owl-profile-validator

Find out which OWL 2 profiles (DL, EL, QL, RL) an ontology fits, and which
statements break them.

```sh
npm install --save-dev @legra-ai/owl-profile-validator
npx owl-profile-validator my-ontology.ttl
```

Needs Node.js 20 or newer. Keep optional dependencies enabled: they hold the
program for your system. Nothing is downloaded or compiled at install time.

Works on Linux with glibc 2.28 or newer and on Windows, both on x64 and
ARM64, and on macOS 11 or newer on Apple silicon.

[How to use it](https://legra-ai.github.io/owl-profile-validator/command-line/)
