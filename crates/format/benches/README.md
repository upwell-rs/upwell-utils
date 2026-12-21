# upwell-format benches

Benchmarks with [Divan](https://github.com/nvzqz/divan). Run them with

```sh
just bench                                  # every format
cargo bench -p upwell-format --all-features -- json   # a filter on the bench path
cargo bench -p upwell-format --features json,toml     # only some formats
```

Each format sits behind its own feature, so the benches build with any feature set. CI builds
them (`cargo bench --no-run`) and never gates on timings.

## What is measured

- `codecs::<format>`: per format a group with `decode_small`, `decode_large`, `encode_small` and
  `encode_large`. The small document is a handful of fields, the large one a nested config with
  a list of 300 users. `Form` holds flat documents only, so it gets a flat struct and a map of
  300 strings. `Xml` and the other formats use the typed documents.
- `pretty::pretty_*` groups: `Pretty<F>` encode, for the formats it applies to.
- `families::json_family`: `Json`, `SonicJson` and `Json5` decoding the same plain JSON
  (`decode_small` and `decode_large`, one line per format). No direct twins.
- `families::json5_syntax`: `Json5` decoding JSON5-only syntax (comments, unquoted keys, single quotes,
  trailing commas, hex).
- `negotiate` (its own bench target, no twins): a typical browser `Accept` header, a long one and no header.

## The overhead pairs

Every bench in `codecs::*`, `pretty::*` and `families::json5_syntax` has a `_direct` twin that does the same work straight on the crate the format wraps
(`serde_json`, `sonic-rs`, `json5`, `toml`, `serde_yaml_ng`, `ron`, `postcard`,
`serde_urlencoded`, `ciborium`, `rmp-serde`, `quick-xml`), with the call upwell-format makes
inside. Read `decode_large` against `decode_large_direct`: the difference is what upwell-format
adds, such as depth scans, the trailing-bytes check, error mapping and the `Json5` value tree. It
is zero within noise for most encodes; the success path never runs the error mapping.

The direct call matches the format's exactly except for:

- `Json5` decode: direct is `json5::from_str`, which reads the text into the target. upwell-format
  scans the depth and parses into its own value tree first, so this gap is the cost of its
  depth guard and tree.
- `MessagePack` decode: direct sets the same decoder depth (130) but skips the depth scan and
  the trailing-bytes check.
- `Cbor` decode: direct is `ciborium::from_reader` on the slice, without the trailing-bytes check.
- `Pretty<Yaml>` is the same call as `Yaml`; `Json5` has no pretty encoder.

Numbers depend on the machine; compare within one run.
