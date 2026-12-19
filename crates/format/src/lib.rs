//! A format core: name a data format by id, extension or media type, and encode and decode
//! through one pair of traits.
//!
//! - [`Format`] names a format: its [`FormatId`], file extensions and media types.
//! - [`Encode`] and [`Decode`] write and read a type in that format.
//! - [`Key`] looks a format up by id, extension or media type; a media type matches on its
//!   essence, ignoring case and parameters.
//! - [`FormatError`] reports a failure with its format, a [`FormatErrorKind`] and a [`Location`].
//!   Its `Display` never prints the payload.
//! - [`FormatSet`] is an ordered list of formats, such as a tuple, [`Cons`] or [`Nil`]; it finds
//!   the first format that claims a [`Key`], and [`EncodeSet`] and [`DecodeSet`] encode or
//!   decode with the format found by index.
//! - [`Enabled`] is the set of the formats whose feature is on, in a fixed order.
//!
//! ```
//! use upwell_format::{Decode, Encode, Format, FormatError, FormatId, Key};
//!
//! struct Hex;
//!
//! impl Format for Hex {
//!     const ID: FormatId = FormatId::new("hex");
//!     const EXTENSIONS: &'static [&'static str] = &["hex"];
//!     const MEDIA_TYPES: &'static [&'static str] = &["text/x-hex"];
//! }
//!
//! impl Encode<[u8]> for Hex {
//!     fn encode(value: &[u8]) -> Result<Vec<u8>, FormatError> {
//!         Ok(value.iter().flat_map(|b| format!("{b:02x}").into_bytes()).collect())
//!     }
//! }
//!
//! impl Decode<Vec<u8>> for Hex {
//!     fn decode(bytes: &[u8]) -> Result<Vec<u8>, FormatError> {
//!         bytes
//!             .chunks(2)
//!             .map(|pair| {
//!                 std::str::from_utf8(pair)
//!                     .ok()
//!                     .and_then(|digits| u8::from_str_radix(digits, 16).ok())
//!                     .ok_or_else(|| FormatError::syntax(Hex::ID))
//!             })
//!             .collect()
//!     }
//! }
//!
//! assert!(Key::MediaType("Text/X-Hex; charset=utf-8").matches::<Hex>());
//!
//! let encoded = <Hex as Encode<[u8]>>::encode(&[1, 255]).unwrap();
//!
//! assert_eq!(encoded, b"01ff");
//! assert_eq!(<Hex as Decode<Vec<u8>>>::decode(&encoded).unwrap(), [1, 255]);
//! assert_eq!(
//!     <Hex as Decode<Vec<u8>>>::decode(b"zz").unwrap_err().to_string(),
//!     "hex: syntax error"
//! );
//! ```
//!
//! # Features
//!
//! The four serde formats sit behind features of the same name; each implies `serde`.
//!
//! | Feature    | Format     | Id         | Extensions    | Media type               |
//! |------------|------------|------------|---------------|--------------------------|
//! | `json`     | `Json`     | `json`     | `json`        | `application/json`       |
//! | `toml`     | `Toml`     | `toml`     | `toml`        | `application/toml`       |
//! | `yaml`     | `Yaml`     | `yaml`     | `yaml`, `yml` | `application/yaml`      |
//! | `postcard` | `Postcard` | `postcard` | none          | `application/x-postcard` |
//!
//! [`Enabled`] holds the formats whose feature is on, in the order `Json`, `Toml`, `Yaml`,
//! `Postcard`. Its length follows the features of the build:
//!
//! ```
//! use upwell_format::{Enabled, FormatSet, Key};
//!
//! #[cfg(feature = "json")]
//! assert_eq!(<Enabled as FormatSet>::find(Key::Extension("json")), Some(0));
//! #[cfg(all(feature = "json", feature = "toml"))]
//! assert_eq!(<Enabled as FormatSet>::find(Key::MediaType("application/toml")), Some(1));
//! ```

mod enabled;
mod error;
mod format;
mod formats;
mod id;
mod key;
mod set;

pub use enabled::Enabled;
pub use error::{FormatError, FormatErrorKind, Location};
pub use format::{Decode, Encode, Format};
pub use id::FormatId;
pub use key::{Key, media_type_essence, media_type_matches};
pub use set::{Cons, DecodeSet, EncodeSet, FormatSet, Nil};

#[cfg(feature = "json")]
pub use formats::Json;
#[cfg(feature = "postcard")]
pub use formats::Postcard;
#[cfg(feature = "toml")]
pub use formats::Toml;
#[cfg(feature = "yaml")]
pub use formats::Yaml;
