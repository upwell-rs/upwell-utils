#![doc = include_str!("../README.md")]

#[cfg(feature = "edit")]
pub mod edit;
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
#[cfg(feature = "serde")]
pub mod wire;

pub use enabled::Enabled;
pub use encode_with::{EncodeWith, EncodeWithSet};
pub use error::{FormatError, FormatErrorKind, Location};
pub use format::{Decode, Encode, Format};
pub use id::FormatId;
pub use key::{Key, media_type_essence, media_type_matches};
pub use limits::{IntRange, Limits};
pub use negotiate::negotiate;
pub use set::{Cons, DecodeSet, EncodeSet, FormatSet, Nil};

#[cfg(feature = "cbor")]
pub use formats::Cbor;
#[cfg(feature = "form")]
pub use formats::Form;
#[cfg(feature = "json")]
pub use formats::Json;
#[cfg(feature = "json5")]
pub use formats::Json5;
#[cfg(feature = "msgpack")]
pub use formats::MessagePack;
#[cfg(feature = "postcard")]
pub use formats::Postcard;
pub use formats::Pretty;
#[cfg(feature = "ron")]
pub use formats::Ron;
#[cfg(feature = "sonic-rs")]
pub use formats::SonicJson;
#[cfg(feature = "toml")]
pub use formats::Toml;
#[cfg(feature = "xml")]
pub use formats::Xml;
#[cfg(feature = "yaml")]
pub use formats::Yaml;
