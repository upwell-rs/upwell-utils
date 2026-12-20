# Contributing

Use stable Rust with `rustfmt` and `clippy`, just 1.42.4, cargo-nextest 0.9.140 and cargo-deny.
The workspace default minimum supported Rust version is 1.85, the floor for edition 2024. A crate
may raise its own: `upwell-format` needs 1.88 for `json5`.

```sh
rustup component add rustfmt clippy
cargo install --locked just --version 1.42.4
cargo install --locked cargo-nextest --version 0.9.140
cargo install --locked cargo-deny
just setup   # once per clone: worktree hook, mise trust/install
just check
just test-config
just test
```

`just check` runs formatting, `cargo lint` (the exact CI Clippy command, aliased in
`.cargo/config.toml`), builds, `cargo deny check` and documentation. `just test` runs nextest and
then doctests, which nextest does not execute. In CI, tests run on Linux (x86 and ARM) and Windows,
and on macOS after merging to `master`; the rest runs on Linux only. Run `just msrv` after
`rustup toolchain install 1.85.0 1.88.0`.

## Rules for the crates

- One concept per crate, with near-zero dependencies; optional ones go behind features.
- Code moves here only when at least two projects need it.
- `unsafe_code = "forbid"` and `missing_docs = "warn"` come from `[workspace.lints]`; every crate
  opts in with `[lints] workspace = true`.
- Every crate has a README, crate docs with an example, and its own `rust-version`.
- Tests live in separate files (`tests.rs` or `tests/`), never inline in an implementation file.
- Ask before adding a dependency, and keep `cargo deny check` passing.

Use Conventional Commits. Merge pull requests by squash (or rebase), never with a merge commit.
Pull requests stay around 500 to 1000 changed code lines.

## Releases

Releases run through [release-flow](https://github.com/retrokiller543/release-flow)
(`.github/workflows/release.yml`). Each crate is released independently, with its own version and
its own tag `<package>-v<version>` (for example `upwell-secret-v0.1.0`). To release: run the
*Release* workflow, pick the package, and merge the release PR. release-flow's `package` input
derives the crate's manifest, changelog and tag prefix, and the root `release-plz.toml` holds the
shared settings. A new crate starts at `0.0.0`, which release-flow treats as never released; its
first release passes `version` to *Release*. Adding a crate means adding it to `release.yml`'s
`package` choice and `publish` matrix, and to CI's build matrix. Publishing to crates.io waits for
the `CARGO_REGISTRY_TOKEN` secret, which the owner adds once the API is stable.

- **Generated changelogs.** release-plz writes each crate's `CHANGELOG.md` from Conventional Commits;
  don't edit it. The workflow runs only for pushes to `master` or a `release/**` branch that change
  a crate's `Cargo.toml` or `CHANGELOG.md`.
- **Secrets.** `CARGO_REGISTRY_TOKEN` (crates.io, publish-new and publish-update) and
  `RELEASE_PLZ_TOKEN` (an upwell-rs organization secret: fine-grained, Contents and Pull requests
  read and write, so release PRs trigger CI).

The owner runs *Release* and merges release PRs.
