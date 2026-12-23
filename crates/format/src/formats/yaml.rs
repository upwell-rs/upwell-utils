//! YAML through `serde_yaml_ng`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_at, data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// YAML: `.yaml`, `.yml`, `application/yaml`.
///
/// Input that is not valid YAML is a syntax error with a location. Valid YAML that does not fit
/// the target type is a data error, located when the error has a position.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Yaml;

impl Format for Yaml {
    const ID: FormatId = FormatId::new("yaml");
    const EXTENSIONS: &'static [&'static str] = &["yaml", "yml"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/yaml"];
    const LIMITS: Limits = Limits {
        null: true,
        ints: IntRange::I64OrU64,
        non_finite: true,
        integral_floats: true,
        root_map: false,
    };
}

impl<T: Serialize + ?Sized> Encode<T> for Yaml {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        serde_yaml_ng::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Yaml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        serde_yaml_ng::from_slice(bytes).map_err(|e| {
            let location = locate(&e);

            match serde_yaml_ng::from_slice::<serde_yaml_ng::Value>(bytes) {
                Err(_) => syntax_at(Self::ID, location, e),
                Ok(_) => data_at(Self::ID, location, e),
            }
        })
    }
}

/// The location of `error`, when it has one.
fn locate(error: &serde_yaml_ng::Error) -> Option<Location> {
    error.location().map(|at| Location {
        line: at.line(),
        column: at.column(),
    })
}

#[cfg(test)]
mod tests;
