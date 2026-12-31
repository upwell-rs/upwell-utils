//! Types that state how they are written, once, and then work wherever a serde type does.
//!
//! A hand-written `impl Encode<Money> for Json` covers `Money` as a whole body only: Rust does not
//! allow this crate to add `Vec<Money>`, `Option<Money>` or a struct field to it. A type that
//! implements [`Wire`] instead names another type it is written [as](Wire::As), and
//! [`wire!`](crate::wire!) gives it serde's `Serialize` and `Deserialize` from that. It then works
//! in every format, inside lists, maps, options, structs and enums.
//!
//! ```
//! use upwell_format::wire::{Binary, Text, Wire};
//!
//! #[derive(Debug, PartialEq)]
//! struct Money {
//!     cents: i64,
//!     currency: String,
//! }
//!
//! // `1250 SEK` in the text formats.
//! impl Wire<Text> for Money {
//!     type As = String;
//!     type Error = &'static str;
//!
//!     fn to_wire(&self) -> String {
//!         format!("{} {}", self.cents, self.currency)
//!     }
//!
//!     fn from_wire(text: String) -> Result<Self, Self::Error> {
//!         let (cents, currency) = text.split_once(' ').ok_or("no currency")?;
//!
//!         Ok(Self {
//!             cents: cents.parse().map_err(|_| "the amount is not a number")?,
//!             currency: currency.to_owned(),
//!         })
//!     }
//! }
//!
//! // A pair in the binary ones.
//! impl Wire<Binary> for Money {
//!     type As = (i64, String);
//!     type Error = std::convert::Infallible;
//!
//!     fn to_wire(&self) -> Self::As {
//!         (self.cents, self.currency.clone())
//!     }
//!
//!     fn from_wire((cents, currency): Self::As) -> Result<Self, Self::Error> {
//!         Ok(Self { cents, currency })
//!     }
//! }
//!
//! upwell_format::wire!(Money: Text, Binary);
//!
//! # #[cfg(feature = "json")] {
//! use upwell_format::{Decode, Encode, Json};
//!
//! let prices = vec![Money { cents: 1250, currency: "SEK".into() }];
//! let bytes = Json::encode(&prices).expect("a list of money encodes");
//!
//! assert_eq!(bytes, br#"["1250 SEK"]"#);
//! assert_eq!(<Json as Decode<Vec<Money>>>::decode(&bytes).expect("it reads back"), prices);
//! # }
//! ```
//!
//! # Rules
//!
//! A [`Rule`] says which formats a conversion is for: [`Any`], [`Text`], [`Binary`], a format such
//! as `Yaml`, or a [`FormatSet`](crate::FormatSet) such as `(Yaml, Toml)`. `wire!` tries the rules
//! in the order they are listed and uses the first that applies, so list the narrow ones first:
//! `wire!(Flag: Yaml, Any)`. When none applies, encoding and decoding fail with a data error whose
//! source names the type and the format. `Postcard`, `to_value` and `Edits::set` drop that message.
//!
//! What a format cannot read of any type, it cannot read of these either: `Postcard` has no
//! flattened fields and no tagged or untagged enums, and `Xml` reads no text inside them.
//!
//! # Which format is running
//!
//! The formats of this crate say which one is running for the length of each call, and the rules
//! read that. They do not ask serde's `is_human_readable`, because serde answers "text" while it
//! buffers a flattened field or a tagged or untagged enum, whatever the format is.
//!
//! Outside such a call, as when `serde_json::to_string` is called directly, no format is known.
//! [`Text`] and [`Binary`] then go by `is_human_readable`, and a rule that names a format never
//! applies. The same holds for the `edit` feature's `to_value` and `Edits::set`, which write a
//! value before its format is known: a type with rules for named formats only fails there, and the
//! error does not say that a rule is missing. [`within`] names the format for such a call, and for
//! a format that drives a serde library itself.
//!
//! A serde library called directly while a format runs, as by a field that holds JSON text inside a
//! CBOR document, gets the rules of that outer format. Wrap such a call in `within`, or go through
//! `Json::encode` and `Json::decode`, so that the text can be read on its own.
//!
//! # Without the macro
//!
//! `wire!` only picks a rule and converts. An impl written by hand asks the same questions through
//! [`Target`] and [`Rule`]:
//!
//! ```
//! use serde::{Serialize, Serializer};
//! use upwell_format::wire::{Binary, Rule, Target};
//!
//! struct Id(u32);
//!
//! impl Serialize for Id {
//!     fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
//!         if Binary::applies(Target::of_serializer(&serializer)) {
//!             serializer.serialize_u32(self.0)
//!         } else {
//!             serializer.collect_str(&format_args!("id-{}", self.0))
//!         }
//!     }
//! }
//! ```

mod convert;
mod macros;
mod rule;
mod running;
#[cfg(test)]
mod tests;

pub use convert::Wire;
pub use rule::{Any, Binary, Rule, Target, Text};
pub(crate) use running::Running;
pub use running::within;

/// What the code [`wire!`](crate::wire!) writes needs. Not public API.
#[doc(hidden)]
pub mod __private {
    pub use serde;

    pub use super::convert::{no_rule, read, write};
}
