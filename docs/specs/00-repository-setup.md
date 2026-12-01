# 00 · Repository setup

## Goal
In a fresh git repository, `cargo build`, `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` all pass.

## Depends on
Nothing.

## Scope
- `git init`, a `.gitignore` for Rust (`/target`), and an initial commit
- A Cargo package named `duality` with edition 2024 and `license = "GPL-3.0-or-later"`
- `src/main.rs` (binary) and `src/lib.rs` (core library, empty for now with one trivial test)
- `LICENSE` with the full GPL-3.0 text
- A skeleton `README.md` with the name, a one-line description, a "work in progress" note and a link to `docs/spec.md`
- `rust-toolchain.toml` pinned to `stable` with the `rustfmt` and `clippy` components
- System build dependencies listed in the README: `build-essential`, `pkg-config`, `libgtk-4-dev`, `libadwaita-1-dev`

## Out of scope
- CI (GitHub Actions), not for now
- Any GTK code (stage 01)

## Design notes
- One package with a lib target and a bin target. Core logic goes in the lib so that tests and the CLI can use it without GTK widgets.
- Formatting and lint settings: default `rustfmt`, plus `[lints.clippy] pedantic = "warn"` in `Cargo.toml`, relaxed where it gets noisy.

## Tasks
- [x] `git init` and `cargo init --name duality`
- [x] Add `src/lib.rs` with `pub fn version() -> &'static str` and a test
- [x] Add `LICENSE`, `.gitignore`, `rust-toolchain.toml` and the skeleton `README.md`
- [x] Fill in the Cargo metadata: description, license, authors (`repository` is left out until the remote URL is known)
- [x] Initial commit

## Acceptance criteria
```sh
cargo build && cargo fmt --check && cargo clippy -- -D warnings && cargo test
git log --oneline   # shows the initial commit
```

## Decisions
1. **Single binary:** `duality` opens the GUI with no arguments and acts as the CLI with a subcommand (`duality list`).
2. **No CI for now:** checks run locally only. GitHub Actions may be added later.
