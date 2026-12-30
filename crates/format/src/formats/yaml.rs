//! YAML through `serde_yaml_ng`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_at, data_from, syntax_at};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// The UTF-8 byte order mark.
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// YAML: `.yaml`, `.yml`, `application/yaml`.
///
/// Input that is not valid YAML is a syntax error with a location. Valid YAML that does not fit
/// the target type is a data error, located when the error has a position. A UTF-8 byte order mark
/// before the first line is not part of it, and takes no column.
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
        let _running = Running::enter::<Self>();

        serde_yaml_ng::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Yaml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        Self::read(bytes).map_err(|e| {
            let location = Self::location(&e);

            match Self::read::<serde_yaml_ng::Value>(bytes) {
                Err(_) => syntax_at(Self::ID, location, e),
                Ok(_) => data_at(Self::ID, location, e),
            }
        })
    }
}

impl Yaml {
    /// `bytes` as the parser reads them without the byte order mark they may start with, which
    /// the parser takes for a column of the first line. Locations do not count the mark.
    pub(crate) fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, serde_yaml_ng::Error> {
        T::deserialize(Self::reader(bytes))
    }

    /// The parser over `bytes`, as [`read`](Self::read) reads them.
    pub(crate) fn reader(bytes: &[u8]) -> serde_yaml_ng::Deserializer<'_> {
        serde_yaml_ng::Deserializer::from_slice(
            bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes),
        )
    }

    /// The location of `error`, when it has one.
    pub(crate) fn location(error: &serde_yaml_ng::Error) -> Option<Location> {
        error.location().map(|at| Location {
            line: at.line(),
            column: at.column(),
        })
    }
}

#[cfg(test)]
mod tests;
