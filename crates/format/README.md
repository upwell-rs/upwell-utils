# upwell-format

A format core. A `Format` names a data format by id, file extensions and media types, and
`Encode<T>` and `Decode<T>` write and read a type in it.

- `Key` looks a format up by id, extension or media type. An extension and an id match exactly; a
  media type matches on its essence, ignoring case and parameters, so
  `Application/JSON; charset=utf-8` matches `application/json`.
- `FormatError` carries the format, a `FormatErrorKind` (`Syntax`, `Data`, `Unsupported`,
  `Other`), the `Location` when the parser gives one, and the parser's own error as its source.
  `Display` never prints the payload; the source may quote it.
- The error has no status code. A protocol maps it to its own.
- `FormatSet` is an ordered list of formats: a tuple of one to six formats, `Cons<H, Tl>` ending in
  `Nil`, or a single format. `EncodeSet` and `DecodeSet` encode or decode with the format at an
  index that `FormatSet::find` returned.

## Features

| Feature    | Format     | Id         | Extensions    | Media type               |
|------------|------------|------------|---------------|--------------------------|
| `json`     | `Json`     | `json`     | `json`        | `application/json`       |
| `toml`     | `Toml`     | `toml`     | `toml`        | `application/toml`       |
| `yaml`     | `Yaml`     | `yaml`     | `yaml`, `yml` | `application/yaml`      |
| `postcard` | `Postcard` | `postcard` | none          | `application/x-postcard` |

The four formats are serde formats behind these features, and each feature implies `serde`.
`serde` alone turns on no format.

`Enabled` is the set of the formats whose feature is on, in the order `Json`, `Toml`, `Yaml`,
`Postcard`, as a `Cons` list ending in `Nil`. With no format feature on, it is `Nil`.

```rust
use upwell_format::{Enabled, FormatSet, Key};

#[cfg(feature = "json")]
assert_eq!(<Enabled as FormatSet>::find(Key::Extension("json")), Some(0));
```

## Example

```rust
use upwell_format::{Format, FormatId, Key};

struct Text;

impl Format for Text {
    const ID: FormatId = FormatId::new("text");
    const EXTENSIONS: &'static [&'static str] = &["txt"];
    const MEDIA_TYPES: &'static [&'static str] = &["text/plain"];
}

assert!(Key::Extension("txt").matches::<Text>());
assert!(Key::MediaType("TEXT/plain; charset=utf-8").matches::<Text>());
assert!(!Key::Id("json").matches::<Text>());
```

The crate has no dependencies.

## License

MIT OR Apache-2.0
