# upwell-utils

Small, independent building blocks that several Upwell projects need without pulling in a
framework. Each crate does one thing, is released on its own, and can be used outside Upwell.

| Crate | What it is |
|---|---|
| [`upwell-secret`](crates/secret) | `Secret<T>`: a value that redacts itself in `Debug` and exposes it only on request. |
| [`upwell-live`](crates/live) | `Live<T, M>`: a lock-free hot-reload cell whose generation never goes backwards. |
| [`upwell-format`](crates/format) | `Format`, `Encode`, `Decode`: name a data format by id, extension or media type and encode through one pair of traits. |

The crates are added under `crates/` one at a time; see each crate's README.

## Principles

- **One concept per crate.** A crate that needs a second idea becomes two crates.
- **Near-zero dependencies.** Format and serialization libraries sit behind features, off by default.
- **Two-consumer rule.** Code moves here only once at least two projects need it.
- **Stable public types.** Public types are the contract; changes are checked with
  cargo-semver-checks and each crate is versioned on its own.
- **No unsafe.** Every crate sets `unsafe_code = "forbid"`.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md). The workspace's minimum supported Rust version is 1.85, and `upwell-format` needs 1.88.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.
