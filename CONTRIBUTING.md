# Contributing to termate

Thank you for considering contributing to `termate`. All contributors and maintainers are expected to abide by our [Code of Conduct](CODE_OF_CONDUCT.md).

## Development Setup

1. Install a recent stable Rust toolchain via [rustup](https://rustup.rs/).
2. On Debian/Ubuntu Linux, install the audio development headers needed by `termate-audio`:
   ```sh
   sudo apt-get update && sudo apt-get install -y libasound2-dev pkg-config
   ```
3. *(Optional)* Install `stockfish` on your `PATH` if you want to manually test external UCI engine integration (`sudo apt install stockfish`, `brew install stockfish`, or `winget install Stockfish.Stockfish`).
4. Clone your fork and build:
   ```sh
   git clone https://github.com/<your-username>/termate.git
   cd termate
   cargo build
   ```

## Workspace Layout

* `crates/termate-core` — Chess rulesets (Classic, Chess960, Eclipse, Atomic, Duck, Kung-Fu, Blindfold, Protocol Run), puzzles, GM games, and PGN/SVG/cast exports.
* `crates/termate-ai` — Built-in alpha-beta + quiescence engine, variant AI heuristics, and external Stockfish UCI client.
* `crates/termate-audio` — Procedural sound synthesis.
* `crates/termate-net` — Encrypted peer-to-peer multiplayer over QUIC (`iroh`).
* `crates/termate-tui` — Terminal UI (`ratatui` + `tachyonfx`), CLI, input handling, config, and self-update/uninstall tooling.

## Building, Testing, and Linting

Run the application locally:

```sh
cargo run --bin termate
```

Before opening a pull request, make sure all workspace tests and Clippy checks pass with zero warnings:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Reporting Bugs

Please open a GitHub issue with:

* Operating system and terminal emulator (e.g., Windows Terminal, Kitty, Alacritty, macOS Terminal)
* `termate --version` output
* Clear steps to reproduce the issue and expected vs. actual behavior

## Suggesting Features

Open an issue describing the feature, why it fits `termate`, and how it behaves across different game modes (for example, hidden-information modes like Eclipse and Blindfold).

## Submitting Pull Requests

1. Fork the repository and create a focused branch from `main`.
2. Keep changes minimal, well-scoped, and free of unrelated refactoring.
3. Add unit or UI render tests covering new behavior or bug fixes.
4. Verify `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.
5. Open a pull request explaining the problem, your changes, and what you tested.

## Licensing

By contributing, you agree that your source code contributions will be licensed under the [MIT License](LICENSE), and your documentation or visual asset contributions will be licensed under [CC-BY-4.0](LICENSE-CC-BY-4.0).
