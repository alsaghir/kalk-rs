# kalk-rs

A simple calculator built with Rust and [Kirigami](https://develop.kde.org/frameworks/kirigami/), inspired by KDE's [Kalk](https://invent.kde.org/utilities/kalk) and [KCalc](https://invent.kde.org/utilities/kcalc).

Early development: the maths engine exists, the user interface does not yet.

## Layout

- `crates/kalk-engine`: expression parser and exact arithmetic, with no Qt dependency

## Development

With [Nix](https://nixos.org/) (flakes enabled), one command provides the pinned Rust toolchain, Qt 6, Kirigami and the check tools:

```sh
nix develop
```

With [direnv](https://direnv.net/) and nix-direnv, run `direnv allow` once and the shell loads whenever you enter the directory. Put machine-specific settings, such as `CARGO_BUILD_JOBS`, in `.envrc.local`, which git ignores.

```sh
cargo test             # quick test run
nix flake check -L     # formatting, clippy, tests, licences
```

Nix only sees files known to git, so run `git add` on new files first.

The engine has no Qt dependency, so `cargo test` also works without Nix.

## Licence

GPL-3.0-or-later
