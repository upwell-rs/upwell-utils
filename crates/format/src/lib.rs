#![doc = include_str!("../README.md")]

mod enabled;
mod encode_with;
mod error;
mod format;
mod formats;
mod id;
mod key;
mod limits;
mod negotiate;
mod set;

pub use enabled::Enabled;
pub use encode_with::{EncodeWith, EncodeWithSet};
pub use error::{FormatError, FormatErrorKind, Location};
pub use format::{Decode, Encode, Format};
pub use id::FormatId;
pub use key::{Key, media_type_essence, media_type_matches};
pub use limits::{IntRange, Limits};
pub use negotiate::negotiate;
pub use set::{Cons, DecodeSet, EncodeSet, FormatSet, Nil};

#[cfg(feature = "json")]
pub use formats::Json;
#[cfg(feature = "postcard")]
pub use formats::Postcard;
#[cfg(feature = "toml")]
pub use formats::Toml;
#[cfg(feature = "yaml")]
pub use formats::Yaml;
