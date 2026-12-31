---
title: ":anchor: Install"
date: 2024-06-10
---

## :beer: Homebrew

`btmeister` supports installation via [Homebrew](https://brew.sh/).

![Homebrew](https://img.shields.io/badge/Homebrew-tamada/tap/btmeister-blue?logo=homebrew)

```sh
brew install tamada/tap/btmeister
```

## :crab: Cargo

[![crates.io](https://img.shields.io/crates/v/btmeister-cli?logo=rust)](https://crates.io/crates/btmeister-cli)

The name of the crate is `btmeister-cli`, and that of the command is `btmeister`.

```sh
cargo install --locked btmeister-cli
```

The library is available as [`btmeister`](https://crates.io/crates/btmeister).

## :muscle: Install yourself

Clone the project from GitHub and compile it as follows. It needs [Rust](https://www.rust-lang.org/tools/install).

```sh
$ git clone https://github.com/tamada/btmeister.git
$ cd btmeister
$ cargo build --release --locked
```

The executable is `target/release/btmeister`.
