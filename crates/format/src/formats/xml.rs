//! XML through `quick-xml`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::data_from;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// XML: `.xml`, `application/xml` and `text/xml`.
///
/// A document has one root element, so the root must be a map or a struct, and XML has no null.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Xml;

impl Format for Xml {
    const ID: FormatId = FormatId::new("xml");
    const EXTENSIONS: &'static [&'static str] = &["xml"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/xml", "text/xml"];
    /// XML writes values as text, read back as `i64` or `u64`, under one root element.
    const LIMITS: Limits = Limits::ANY
        .with_null(false)
        .with_ints(IntRange::I64OrU64)
        .with_root_map(true);
}

impl<T: Serialize + ?Sized> Encode<T> for Xml {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        quick_xml::se::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Xml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        quick_xml::de::from_reader(bytes).map_err(|e| data_from(Self::ID, e))
    }
}
