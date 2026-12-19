# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Live<T, M>`, a lock-free read handle onto a hot-reload cell, with `get` (a `LiveGuard`), `snapshot`, `generation` and `current`.
- `Publisher<T, M>`, the cell's write half: `replace` stores at the next generation, and `publish` stores a `Published` record only when its generation is newer, so a cell's generation never goes backwards.
- `WeakPublisher<T, M>`, a publisher that does not keep the cell alive.
- `T` may be unsized (`Live<dyn Trait>`), and metadata `M` is published with the value in one step.
