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
| `yaml`     | `Yaml`     | `yaml`     | `yaml`, `yml` | `application/yaml`       |
| `postcard` | `Postcard` | `postcard` | none          | `application/x-postcard` |

The four formats are serde formats behind these features, and each feature implies `serde`.
`serde` alone turns on no format.

`Enabled` is the set of the formats whose feature is on, in the order `Json`, `Toml`, `Yaml`,
`Postcard`, as a `Cons` list ending in `Nil`. With no format feature on, it is `Nil`.

```rust
use upwell_format::{Enabled, FormatSet, Key};

#[cfg(feature = "json")]
assert_eq!(<Enabled as FormatSet>::find_reader(Key::Extension("json")), Some(0));
#[cfg(all(feature = "json", feature = "toml"))]
assert_eq!(<Enabled as FormatSet>::find_reader(Key::MediaType("application/toml")), Some(1));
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

A format that encodes and decodes: `Hex` writes bytes as hex digits and reads them back.

```rust
use upwell_format::{Decode, Encode, Format, FormatError, FormatId, Key};

struct Hex;

impl Format for Hex {
    const ID: FormatId = FormatId::new("hex");
    const EXTENSIONS: &'static [&'static str] = &["hex"];
    const MEDIA_TYPES: &'static [&'static str] = &["text/x-hex"];
}

impl Encode<[u8]> for Hex {
    fn encode(value: &[u8]) -> Result<Vec<u8>, FormatError> {
        Ok(value.iter().flat_map(|b| format!("{b:02x}").into_bytes()).collect())
    }
}

impl Decode<Vec<u8>> for Hex {
    fn decode(bytes: &[u8]) -> Result<Vec<u8>, FormatError> {
        bytes
            .chunks(2)
            .map(|pair| {
                std::str::from_utf8(pair)
                    .ok()
                    .and_then(|digits| u8::from_str_radix(digits, 16).ok())
                    .ok_or_else(|| FormatError::syntax(Hex::ID))
            })
            .collect()
    }
}

assert!(Key::MediaType("Text/X-Hex; charset=utf-8").matches::<Hex>());

let encoded = <Hex as Encode<[u8]>>::encode(&[1, 255]).expect("bytes encode as hex");

assert_eq!(encoded, b"01ff");
assert_eq!(<Hex as Decode<Vec<u8>>>::decode(&encoded).expect("hex decodes"), [1, 255]);
assert_eq!(
    <Hex as Decode<Vec<u8>>>::decode(b"zz")
        .expect_err("zz is not hex")
        .to_string(),
    "hex: syntax error"
);
```

No dependencies without features; each format feature adds its serde crate.

## License

MIT OR Apache-2.0
