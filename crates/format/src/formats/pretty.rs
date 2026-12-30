//! `Pretty<F>`, a format that writes `F` in its pretty form.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "ron",
    feature = "sonic-rs"
))]
use serde::Serialize;

#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "ron",
    feature = "sonic-rs"
))]
use crate::Encode;
#[cfg(feature = "json")]
use crate::Json;
#[cfg(feature = "ron")]
use crate::Ron;
#[cfg(feature = "sonic-rs")]
use crate::SonicJson;
#[cfg(feature = "toml")]
use crate::Toml;
#[cfg(feature = "yaml")]
use crate::Yaml;
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "ron",
    feature = "sonic-rs"
))]
use crate::formats::support::data_from;
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "ron",
    feature = "sonic-rs"
))]
use crate::wire::Running;
use crate::{Decode, Format, FormatError, FormatId, Limits};

#[cfg(test)]
mod tests;

/// A format with `F`'s identity that writes `F`'s pretty form and reads as `F` does.
///
/// It encodes only for `Json`, `SonicJson`, `Ron`, `Toml` and `Yaml`, the formats with a pretty
/// form.
pub struct Pretty<F>(PhantomData<fn() -> F>);

impl<F> Pretty<F> {
    /// Creates the marker value.
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<F: Format> Format for Pretty<F> {
    const ID: FormatId = F::ID;
    const EXTENSIONS: &'static [&'static str] = F::EXTENSIONS;
    const MEDIA_TYPES: &'static [&'static str] = F::MEDIA_TYPES;
    const LIMITS: Limits = F::LIMITS;
    const LENIENT: bool = F::LENIENT;
    const BINARY: bool = F::BINARY;
}

impl<F> Clone for Pretty<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for Pretty<F> {}

impl<F> Default for Pretty<F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F> PartialEq for Pretty<F> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<F> Eq for Pretty<F> {}

impl<F> Hash for Pretty<F> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl<F> fmt::Debug for Pretty<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pretty")
    }
}

impl<T, F: Decode<T>> Decode<T> for Pretty<F> {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        F::decode(bytes)
    }
}

#[cfg(feature = "json")]
impl<T: Serialize + ?Sized> Encode<T> for Pretty<Json> {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        serde_json::to_vec_pretty(value).map_err(|e| data_from(Self::ID, e))
    }
}

#[cfg(feature = "sonic-rs")]
impl<T: Serialize + ?Sized> Encode<T> for Pretty<SonicJson> {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        sonic_rs::to_vec_pretty(value).map_err(|e| data_from(Self::ID, e))
    }
}

#[cfg(feature = "ron")]
impl<T: Serialize + ?Sized> Encode<T> for Pretty<Ron> {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

#[cfg(feature = "toml")]
impl<T: Serialize + ?Sized> Encode<T> for Pretty<Toml> {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        toml::to_string_pretty(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

#[cfg(feature = "yaml")]
impl<T: Serialize + ?Sized> Encode<T> for Pretty<Yaml> {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        Yaml::encode(value)
    }
}
