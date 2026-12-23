# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/upwell-rs/upwell-utils/compare/upwell-format-v0.1.0...upwell-format-v0.2.0) - 2026-12-23

### Added

- *(format)* RonDocument, the layout-keeping RON editor (upwell-rs/upwell#523) ([#16](https://github.com/upwell-rs/upwell-utils/pull/16))
- *(format)* edit feature with layout-keeping TOML, JSON/JSON5 and YAML editors (upwell-rs/upwell#523) ([#14](https://github.com/upwell-rs/upwell-utils/pull/14))
- *(format)* Form, Cbor, MessagePack and Xml formats, and a full feature ([#523](https://github.com/upwell-rs/upwell-utils/pull/523)) ([#13](https://github.com/upwell-rs/upwell-utils/pull/13))
- *(format)* [**breaking**] Json5, Ron and SonicJson formats, Pretty output, and a feature matrix ([#523](https://github.com/upwell-rs/upwell-utils/pull/523)) ([#10](https://github.com/upwell-rs/upwell-utils/pull/10))
- *(format)* [**breaking**] limits, lenient read/write lookups, Accept negotiation and EncodeWith ([#5](https://github.com/upwell-rs/upwell-utils/pull/5)) ([#9](https://github.com/upwell-rs/upwell-utils/pull/9))

### Fixed

- *(format)* keep comments and keys intact when editing documents ([#523](https://github.com/upwell-rs/upwell-utils/pull/523)) ([#20](https://github.com/upwell-rs/upwell-utils/pull/20))

### Other

- *(format)* Divan benches for every format and for negotiation ([#12](https://github.com/upwell-rs/upwell-utils/pull/12)) ([#17](https://github.com/upwell-rs/upwell-utils/pull/17))
- *(format)* tidying pass of the format stack (upwell-rs/upwell#523) ([#15](https://github.com/upwell-rs/upwell-utils/pull/15))

## [0.1.0](https://github.com/upwell-rs/upwell-utils/releases/tag/upwell-format-v0.1.0) - 2026-12-20

### Added

- *(format)* add upwell-format, the format contract with JSON, TOML, YAML and postcard ([#3](https://github.com/upwell-rs/upwell-utils/pull/3))
