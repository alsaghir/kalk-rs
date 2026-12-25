# kalk-rs

A simple calculator built with Rust and [Kirigami](https://develop.kde.org/frameworks/kirigami/), inspired by KDE's [Kalk](https://invent.kde.org/utilities/kalk) and [KCalc](https://invent.kde.org/utilities/kcalc).

Early development: the maths engine and typing behavior work, the window is still a bare text field.

## Layout

- `crates/kalk-engine`: expression parser and exact arithmetic, with no Qt dependency
- `crates/kalk-input`: what each key does to the text, cursor and live result, also without Qt
- `crates/kalk-gui`: the application, a thin [CXX-Qt](https://github.com/KDAB/cxx-qt) bridge and the Kirigami window in QML

## Development

With [Nix](https://nixos.org/) (flakes enabled), one command provides the pinned Rust toolchain, Qt 6, Kirigami and the check tools:

```sh
nix develop
```

With [direnv](https://direnv.net/) and nix-direnv, run `direnv allow` once and the shell loads whenever you enter the directory. Put machine-specific settings, such as `CARGO_BUILD_JOBS`, in `.envrc.local`, which git ignores.

For RustRover and other IDEs, choose `.sdk/bin` as the Rust toolchain. Its `cargo` loads the development shell through direnv, so builds match the terminal.

```sh
cargo run              # open the calculator
cargo test             # quick test run
nix flake check -L     # formatting, clippy, tests, licences
```

Nix only sees files known to git, so run `git add` on new files first.

The application needs Qt and Kirigami, but the other crates do not: `cargo test -p kalk-engine -p kalk-input` also works without Nix.

## Licence

GPL-3.0-or-later
