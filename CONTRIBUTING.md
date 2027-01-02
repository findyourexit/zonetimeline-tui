# Contributing to zonetimeline-tui

Thanks for your interest in contributing! Here's how to get started.

## Getting Started

1. Fork and clone the repository.
2. Install [Rust 1.88 or newer](https://rustup.rs/).
3. Run the test suite to confirm everything works:
   ```bash
   cargo test
   ```

## Development Workflow

Before submitting a pull request, please make sure all checks pass locally:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

CI runs these checks on every pull request, plus tests on Rust 1.88, the size of the package, dependency auditing, coverage collection, macOS and Windows tests, and generated map-data drift detection.

## Pull Requests

- Keep changes focused. One logical change per PR.
- Add tests for new functionality where practical.
- Make sure existing tests still pass.
- Follow the existing code style (`cargo fmt` enforces formatting).
- Update the page in [`docs/`](docs) when you change what users see. [Development](docs/development.md) explains how to preview the website and record the demos.

## Raising the Minimum Rust Version

Renovate leaves this version alone, so raise it by hand. Change all of these in the same pull request:

- `Cargo.toml`: `rust-version`.
- `clippy.toml`: `msrv`.
- `.github/workflows/ci.yml`: the `toolchain` of the `package` job.
- `README.md`: the Cargo install comment.
- `docs/getting-started.md`: both notes on installing with Cargo.
- `CONTRIBUTING.md`: [Getting Started](#getting-started) and [Development Workflow](#development-workflow).
- `.github/ISSUE_TEMPLATE/bug_report.yml`: the example Rust version.

Add the change to `CHANGELOG.md` under `[Unreleased]`, and leave older entries as they are. Then search for the old version to check that nothing was missed:

```bash
git grep -nwF "OLD_VERSION" -- ":!CHANGELOG.md" ":!Cargo.lock" ":!src" ":!*.svg"
```

## Reporting Issues

Open an issue on GitHub. Please include:

- What you expected to happen.
- What actually happened.
- Steps to reproduce, if applicable.
- Your OS, terminal emulator, and Rust version.

## License

By contributing, you agree that your contributions will be licensed under the
[MIT License](LICENSE).
