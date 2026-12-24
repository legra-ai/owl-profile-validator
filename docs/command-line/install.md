---
title: Install the tool
parent: Use it from the command line
nav_order: 1
permalink: /command-line/install/
---

# Install the tool

`owl-profile-validator` is one program file. It needs nothing else.

## Homebrew (macOS and Linux)

```sh
brew install legra-ai/tap/owl-profile-validator
```

Upgrade with `brew upgrade owl-profile-validator`.

## Download the program

1. Get the ZIP file for your computer from the
   [latest release](https://github.com/legra-ai/owl-profile-validator/releases/latest).

   | Your computer | File |
   | --- | --- |
   | Mac with Apple silicon | `owl-profile-validator-aarch64-apple-darwin.zip` |
   | Windows | `owl-profile-validator-x86_64-pc-windows-msvc.zip` |
   | Windows on ARM | `owl-profile-validator-aarch64-pc-windows-msvc.zip` |
   | Linux on Intel or AMD | `owl-profile-validator-x86_64-unknown-linux-gnu.zip` |
   | Linux on ARM | `owl-profile-validator-aarch64-unknown-linux-gnu.zip` |

2. Unpack it, and put `owl-profile-validator` (`owl-profile-validator.exe` on
   Windows) in a directory on your `PATH`.

Next to every ZIP is a `.sha256` file with its checksum. Linux needs glibc
2.28 or newer, macOS version 11 or newer. On a Mac with an Intel processor,
use Cargo.

## Cargo

If you have [cargo-binstall](https://github.com/cargo-bins/cargo-binstall),
this downloads the same program:

```sh
cargo binstall owl-profile-validator
```

This compiles it on your computer:

```sh
cargo install owl-profile-validator --locked --features cli
```

The crate is also a Rust library. The tool is a separate feature, `cli`, so
that programs using the library do not compile what only the tool needs.

## Check that it works

```sh
owl-profile-validator --version
```
