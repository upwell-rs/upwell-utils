# upwell-utils

Small, independent building blocks that several Upwell projects need without pulling in a
framework. Each crate does one thing, is released on its own, and can be used outside Upwell.

| Crate | What it is |
|---|---|
| [`upwell-secret`](crates/secret) | `Secret<T>`: a value that redacts itself in `Debug` and exposes it only on request. |
| [`upwell-live`](crates/live) | `Live<T, M>`: a lock-free hot-reload cell whose generation never goes backwards. |

The crates are added under `crates/` one at a time; see each crate's README and `CHANGELOG.md`.
`upwell-format` (the shared format core) is coming.

## Principles

- **One concept per crate.** A crate that needs a second idea becomes two crates.
- **Near-zero dependencies.** Format and serialization libraries sit behind features, off by default.
- **Two-consumer rule.** Code moves here only once at least two projects need it.
- **Stable public types.** Public types are the contract; changes are checked with
  cargo-semver-checks and each crate is versioned on its own.
- **No unsafe.** Every crate sets `unsafe_code = "forbid"`.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md). The minimum supported Rust version is 1.85.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.
