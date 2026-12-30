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
  index that `FormatSet::find_reader` or `FormatSet::find_writer` returned.

## Features

Requires Rust 1.88 (`json5` uses let chains).

| Feature    | Format     | Id         | Extensions    | Media type               |
|------------|------------|------------|---------------|--------------------------|
| `json`     | `Json`     | `json`     | `json`        | `application/json`       |
| `toml`     | `Toml`     | `toml`     | `toml`        | `application/toml`       |
| `yaml`     | `Yaml`     | `yaml`     | `yaml`, `yml` | `application/yaml`       |
| `postcard` | `Postcard` | `postcard` | none          | `application/x-postcard` |
| `json5`    | `Json5`    | `json5`    | `json5`, `json` | `application/json5`, `application/json` |
| `ron`      | `Ron`      | `ron`      | `ron`         | none                     |
| `sonic-rs` | `SonicJson` | `sonic-json` | `json`      | `application/json`       |
| `form`     | `Form`     | `form`     | none          | `application/x-www-form-urlencoded` |
| `cbor`     | `Cbor`     | `cbor`     | `cbor`        | `application/cbor`       |
| `msgpack`  | `MessagePack` | `msgpack` | `msgpack`   | `application/msgpack`, `application/vnd.msgpack`, `application/x-msgpack` |
| `xml`      | `Xml`      | `xml`      | `xml`         | `application/xml`, `text/xml` |

The formats are serde formats behind these features, and each format feature implies `serde`.
`serde` alone turns on no format, and `full` turns on every format and `edit`, but not
`float_roundtrip`. `Pretty<F>` is a format with `F`'s identity that writes `F`'s pretty form; it
needs no feature of its own, and it encodes only for `Json`, `SonicJson`, `Ron`, `Toml` and `Yaml`.

The `float_roundtrip` feature is off by default and adds no format. It turns on the exact-float mode
of every enabled parser that has one, today only `serde_json`'s `float_roundtrip`, for `Json`.
Without it, `Json` may read a float slightly off, usually by one bit, mostly one with 16 or 17
significant digits or a large exponent. With it, every float decodes to the nearest `f64`, so an
encoded finite `f64` reads back unchanged, and parsing floats is slower. It does not turn on `json`,
and cargo shares `serde_json`'s feature with every other user of `serde_json` in the build.

`Json5`, `Ron`, `Toml`, `Yaml`, `Postcard`, `SonicJson`, `Form`, `Cbor`, `MessagePack` and `Xml`
need no feature: a finite `f64` they write reads back unchanged into an `f64`. `SonicJson` is the
exception for `-0.0`, which it reads as `0.0`. `Json5` and `Xml` write `1.0` as `1`, so only a float
target gets it back as a float. `Json` and `SonicJson` write NaN and the infinities as `null`.
`Form`, `Cbor`, `MessagePack` and `Xml` read them back into an `f64`; `Form` and `Xml` write them as
`NaN`, `inf` and `-inf`, so a NaN loses its sign there.

`Json5` reads everything JSON does, so it is lenient and also claims `json` and
`application/json`: with the `json5` feature on, a `.json` file reads through `Json5`, so
comments, trailing commas and unquoted keys are accepted. `Json5` writes a `.json` file only
when no strict JSON format (`SonicJson`, `Json`) is enabled, so JSON5-only syntax is not written
where JSON is expected while a strict format can write it.

`Enabled` is the set of the formats whose feature is on, in the order `SonicJson`, `Json`,
`Json5`, `Toml`, `Yaml`, `Ron`, `Postcard`, `Form`, `Cbor`, `MessagePack`, `Xml`, as a `Cons` list
ending in `Nil`. With no format feature on, it is `Nil`. `SonicJson` comes before `Json`, so turning
on `sonic-rs` takes over plain JSON in both directions.

```rust
use upwell_format::{Enabled, FormatSet, Key};

#[cfg(feature = "yaml")]
assert!(<Enabled as FormatSet>::find_reader(Key::Extension("yml")).is_some());
#[cfg(feature = "toml")]
assert!(<Enabled as FormatSet>::find_reader(Key::MediaType("application/toml")).is_some());
#[cfg(not(feature = "postcard"))]
assert_eq!(<Enabled as FormatSet>::find_reader(Key::Id("postcard")), None);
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

## Limits

`Format::LIMITS` says what a format's writer can hold, as `Limits`: whether it writes null, which
integers (`IntRange`), non-finite floats, floats with no fraction as floats, and whether the root
must be a map. A caller checks a value against it before writing. The default is `Limits::ANY`, and
`FormatSet::limits` reads the limits of the format at an index. `Limits` is `#[non_exhaustive]`, so
build one from `Limits::ANY` with the `with_*` builders, such as `Limits::ANY.with_null(false)`.

## Lenient formats

`Format::LENIENT` marks a format that reads a superset of what other formats sharing its names read,
as JSON5 does over JSON. `FormatSet::find_reader` prefers the
first lenient format claiming a key, so a file is read leniently; `FormatSet::find_writer` prefers
the first strict one, so output is written strictly. Without a lenient format both pick the first
claimant.

```rust
use upwell_format::{Format, FormatId, FormatSet, Key};

struct Strict;
struct Loose;

impl Format for Strict {
    const ID: FormatId = FormatId::new("strict");
    const EXTENSIONS: &'static [&'static str] = &["cfg"];
}

impl Format for Loose {
    const ID: FormatId = FormatId::new("loose");
    const EXTENSIONS: &'static [&'static str] = &["cfg"];
    const LENIENT: bool = true;
}

type Set = (Strict, Loose);

assert_eq!(<Set as FormatSet>::find_reader(Key::Extension("cfg")), Some(1));
assert_eq!(<Set as FormatSet>::find_writer(Key::Extension("cfg")), Some(0));
```

## Accept negotiation

`FormatSet::negotiate` picks the format to write for an `Accept` header: `q` weights count, `*/*`
and `type/*` rank below an exact match, `q=0` excludes a type, and a strict format beats a lenient
one of the same weight. A lenient format is offered only for the first of its media types, so
`application/json` is never answered with JSON5. The free `negotiate` does the same for any list of offers. A missing header
picks the first offer for the free `negotiate` and the first strict format for
`FormatSet::negotiate`, and `None` means nothing fits.

```rust
use upwell_format::negotiate;

let offers: [&[&str]; 2] = [&["application/json"], &["application/toml"]];
let accept = "application/toml, application/json;q=0.5";

assert_eq!(negotiate(Some(accept), offers.len(), |i| offers[i]), Some(1));
assert_eq!(negotiate(None, offers.len(), |i| offers[i]), Some(0));
assert_eq!(negotiate(Some("text/html"), offers.len(), |i| offers[i]), None);
```

## Encoding with a context

`EncodeWith<T, C>` is `Encode<T>` plus a per-call context `C`, such as the request parts an HTTP
framework has at hand. Every `Encode<T>` format implements it and ignores the context.
`EncodeWithSet` encodes with the format at an index. A format that reads the context implements
`EncodeWith` instead of `Encode`, since the two impls would overlap.

```rust
use upwell_format::{Encode, EncodeWith, Format, FormatError, FormatId};

struct Shout;

impl Format for Shout {
    const ID: FormatId = FormatId::new("shout");
}

impl EncodeWith<str, bool> for Shout {
    fn encode_with(value: &str, loud: &bool) -> Result<Vec<u8>, FormatError> {
        let text = if *loud { value.to_uppercase() } else { value.to_owned() };

        Ok(text.into_bytes())
    }
}

assert_eq!(<Shout as EncodeWith<str, bool>>::encode_with("hi", &true).expect("encodes"), b"HI");
```

## Types with their own form

A type that is written as something other than its fields implements `wire::Wire`: it names the type
it is written as, and `wire!` gives it serde's traits from that. It then works in every format, as a
whole body and inside lists, maps, options, structs and enums, wherever the type it is written as
does. A hand-written `impl Encode<Money> for Json` covers the whole body only, since Rust allows
nobody to add `Vec<Money>` to it.

Rules say which formats a conversion is for: `Any`, `Text`, `Binary`, a format, or a tuple of
formats. The first listed rule that applies is used, and a format with no rule is a data error. A
rule for a format also covers the formats that share its id, an extension or a media type, so `Json`,
`SonicJson` and `Json5` always use the same one, and a `.json` file reads back whichever of them
wrote it.
Needs the `serde` feature, which every format feature turns on.

```rust
# #[cfg(all(feature = "json", feature = "yaml"))]
# fn main() -> Result<(), upwell_format::FormatError> {
use std::convert::Infallible;

use upwell_format::wire::{Any, Wire};
use upwell_format::{Encode, Json, Yaml};

/// `on` or `off` in YAML, a bool elsewhere.
struct Flag(bool);

impl Wire<Yaml> for Flag {
    type As = String;
    type Error = &'static str;

    fn to_wire(&self) -> String {
        if self.0 { "on" } else { "off" }.to_owned()
    }

    fn from_wire(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "on" => Ok(Flag(true)),
            "off" => Ok(Flag(false)),
            _ => Err("neither on nor off"),
        }
    }
}

impl Wire<Any> for Flag {
    type As = bool;
    type Error = Infallible;

    fn to_wire(&self) -> bool {
        self.0
    }

    fn from_wire(on: bool) -> Result<Self, Infallible> {
        Ok(Flag(on))
    }
}

upwell_format::wire!(Flag: Yaml, Any);

assert_eq!(Json::encode(&vec![Flag(true)])?, b"[true]");
assert_eq!(Yaml::encode(&vec![Flag(true)])?, b"- on\n");
# Ok(())
# }
# #[cfg(not(all(feature = "json", feature = "yaml")))]
# fn main() {}
```

`Text` and `Binary` go by `Format::BINARY`, which `Postcard`, `Cbor` and `MessagePack` set. A format
of your own that drives a serde library itself sets it when it is binary, and wraps its calls in
`wire::within`, so the rules know which format is running.

## Features gate dependencies, not concepts

A feature gates a dependency, not a concept. Names such as extensions and media types are never
feature-gated, because unused consts cost nothing; only the code that needs a parser crate sits
behind its feature. `float_roundtrip` is the exception: it only turns on a feature of a dependency.

## Claiming an extension

A unit type can wrap a format to claim its own extension. `Conf` below claims `conf` with its own
id, delegates `Encode` and `Decode` to `Toml`, and copies `Toml::LIMITS`.

```rust
# #[cfg(feature = "toml")]
# fn main() {
use upwell_format::{Decode, Encode, Format, FormatError, FormatId, Key, Toml};

struct Conf;

impl Format for Conf {
    const ID: FormatId = FormatId::new("conf");
    const EXTENSIONS: &'static [&'static str] = &["conf"];
    const LIMITS: upwell_format::Limits = Toml::LIMITS;
}

impl<T: serde::Serialize + ?Sized> Encode<T> for Conf {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        Toml::encode(value)
    }
}

impl<T: serde::de::DeserializeOwned> Decode<T> for Conf {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        Toml::decode(bytes)
    }
}

assert!(Key::Extension("conf").matches::<Conf>());

let value = std::collections::BTreeMap::from([("name", "demo")]);
let bytes = <Conf as Encode<_>>::encode(&value).expect("a map encodes as TOML");

assert_eq!(bytes, b"name = \"demo\"\n");
assert_eq!(Conf::LIMITS, Toml::LIMITS);
# }
# #[cfg(not(feature = "toml"))]
# fn main() {}
```

No dependencies without features; each format feature adds its serde crate.

## Editing

The `edit` feature adds the module `edit`, which writes changes back into a document of a format:

- `Value` is the self-describing tree an edit writes; `to_value` turns any `Serialize` value
  into one.
- `Edits` records sets and removes by key path, and `Edits::apply::<F>` replays them onto a
  document of a format `F` that implements `Edit`, whose `Document` sets and removes nodes and
  writes the text back.
- `EditSet` applies `Edits` with the format at an index of a `FormatSet`, like `EncodeSet`.
- `Rewrite<F, W = Pretty<F>>` is the document of a format with no layout-keeping editor: it
  decodes the text, applies the edits, and writes it again with the writer `W`, `Pretty<F>` by
  default, losing comments and layout. A format outside the crate names its own writer.
- `TomlDocument`, `JsonDocument` (for `Json`, `SonicJson` and `Json5`), `YamlDocument` and
  `RonDocument` are the layout-keeping editors: each keeps comments, key order and layout, and
  changes only the text of the node an edit names. They need `edit` and their format's feature.
  `RonDocument` is hand-written, with no editing library. A map set onto a RON table replaces the
  table's text; the TOML editor merges it key by key instead.

Every editor error is a `FormatError` with the key path, a fixed reason and no source, so it never
quotes the document. A value a format cannot hold, by its `LIMITS`, is refused before it is
written, and so is one nested deeper than one of the crate's own formats reads (for TOML, deeper
than 80 levels, the path included, which is less than its reader takes in some shapes). The depth
of a `Format` from outside the crate is not checked. `YamlDocument` refuses to edit a document
whose aliases read as far more than its text. `JsonDocument` and `YamlDocument`
refuse to edit through or onto a key that occurs more than once in its map, and `YamlDocument` a
map with an alias as a key; the rest of such a document can be edited. `RonDocument` and `Rewrite`
do not open a document with two different keys that read as the same string.

```rust
# #[cfg(all(feature = "edit", feature = "json"))]
# fn main() -> Result<(), upwell_format::FormatError> {
use upwell_format::Json;
use upwell_format::edit::{Document, Rewrite, to_value};

let mut document = Rewrite::<Json>::open(r#"{"server": {"port": 80}}"#)?;

document.set(&["server", "port"], &to_value(&8080)?)?;

assert_eq!(document.finish()?, "{\n  \"server\": {\n    \"port\": 8080\n  }\n}");
# Ok(())
# }
# #[cfg(not(all(feature = "edit", feature = "json")))]
# fn main() {}
```

## License

MIT OR Apache-2.0
