//! YAML through `serde_yaml_ng`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::syntax_at;
use crate::{Decode, Encode, Format, FormatError, FormatId};

/// YAML: `.yaml`, `.yml`, `application/yaml`.
///
/// A decode error that points into the input is a syntax error with a location. One without a
/// position is a data error.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Yaml;

impl Format for Yaml {
    const ID: FormatId = FormatId::new("yaml");
    const EXTENSIONS: &'static [&'static str] = &["yaml", "yml"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/yaml"];
}

impl<T: Serialize + ?Sized> Encode<T> for Yaml {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        serde_yaml_ng::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| FormatError::data(Self::ID).with_source(e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Yaml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        serde_yaml_ng::from_slice(bytes).map_err(|e| match e.location() {
            Some(at) => syntax_at(Self::ID, Some((at.line(), at.column())), e),
            None => FormatError::data(Self::ID).with_source(e),
        })
    }
}
