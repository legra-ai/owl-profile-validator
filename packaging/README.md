# How the command-line tool is packaged

The tool is the `cli` feature of the crate, off by default: a program that uses
the library compiles and resolves nothing that only the tool needs.

For every pull request and release, CI builds one Python wheel per platform,
on that platform, with [maturin](https://www.maturin.rs). It installs the wheel
and packs the executable it finds there as a ZIP and as an npm package, so
every channel carries the same file. It then runs the program from the ZIP and
from npm, offline, and runs the end-to-end tests.

| Script | What it does |
| --- | --- |
| `native_packages.py` | ZIP, checksum, manifest and npm packages |
| `smoke_native.py` | Runs the program from the ZIP and from npm |
| `homebrew_formula.py` | The formula that `legra-ai/homebrew-tap` copies |
| `publish_npm.py` | Publishes the npm packages, the platforms first |

```sh
python3 -m unittest discover -s packaging/tests -v
node --test npm/tests/launcher.test.cjs
```

A release attaches the ZIPs, checksums, manifests and the formula to the GitHub
release and publishes the crate. The Homebrew tap looks for a new release every
hour.

## PyPI and npm: not set up yet

Until an owner has done the steps below, the release skips these registries and
says so on the run's page.

### PyPI

1. On <https://pypi.org/manage/account/publishing/>, add a pending publisher:
   project `owl-profile-validator`, owner `legra-ai`, repository
   `owl-profile-validator`, workflow `ci.yml`, environment `pypi`.
2. In this repository's settings, create the environment `pypi`, limited to the
   branch `main`.
3. Set the repository variable `PYPI_PUBLISHING` to `true`.

The next release publishes the wheels. PyPI creates the project then.

### npm

npm accepts a trusted publisher only for a package that exists, so the first
version is published by hand.

1. Make sure you own the npm organisation `legra-ai`.
2. Download the six `npm-*` artifacts of the latest release run and unpack them
   into one directory. Log in with `npm login`, then publish with
   `npm publish --access public FILE`, the five platform packages first:
   - `@legra-ai/owl-profile-validator-linux-x64`
   - `@legra-ai/owl-profile-validator-linux-arm64`
   - `@legra-ai/owl-profile-validator-darwin-arm64`
   - `@legra-ai/owl-profile-validator-win32-x64`
   - `@legra-ai/owl-profile-validator-win32-arm64`
   - `@legra-ai/owl-profile-validator`
3. In the settings of each of the six packages on npmjs.com, add a trusted
   publisher: GitHub Actions, organisation `legra-ai`, repository
   `owl-profile-validator`, workflow `ci.yml`, environment `npm`.
4. In this repository's settings, create the environment `npm`, limited to the
   branch `main`.
5. Set the repository variable `NPM_PUBLISHING` to `true`.

The next release publishes with a provenance statement and without a stored
token.
