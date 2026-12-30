//! XML through `quick-xml`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use quick_xml::DeError;

use crate::formats::support::{data_from, syntax_at, too_deep};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// XML: `.xml`, `application/xml` and `text/xml`.
///
/// A document has one root element, so the root must be a map or a struct, and XML has no null.
/// The root element is written as `<root>`, and its name is ignored when read. Map keys become
/// element names, so they must be valid XML names.
///
/// `Xml` decodes into typed targets. A self-describing target such as `serde_json::Value` does
/// not round-trip: text content comes back wrapped in `$text` entries, and every scalar comes
/// back as text.
///
/// Input that is not well-formed XML, ends early or nests too deep is a syntax error, without
/// a location. Well-formed XML that does not fit the target type is a data error. Content after
/// the root element is ignored, so `<root>…</root><x/>` reads as the root alone.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Xml;

impl Format for Xml {
    const ID: FormatId = FormatId::new("xml");
    const EXTENSIONS: &'static [&'static str] = &["xml"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/xml", "text/xml"];
    /// XML writes values as text, read back as `i64` or `u64`, under one root element. A float
    /// with no fraction is written as an integer, so it cannot round-trip.
    const LIMITS: Limits = Limits::ANY
        .with_null(false)
        .with_ints(IntRange::I64OrU64)
        .with_root_map(true)
        .with_integral_floats(false);
}

/// The name of the root element `Xml` writes. Reading ignores the root's name.
const ROOT: &str = "root";

impl<T: Serialize + ?Sized> Encode<T> for Xml {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        quick_xml::se::to_string_with_root(ROOT, value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Xml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        quick_xml::de::from_reader(bytes).map_err(classify)
    }
}

/// The error for a failed decode: input that is not well-formed XML is a syntax error,
/// anything else a data error.
fn classify(error: DeError) -> FormatError {
    match error {
        DeError::InvalidXml(_) | DeError::UnexpectedEof => syntax_at(Xml::ID, None, error),
        DeError::TooDeeplyNested(_) => too_deep(Xml::ID, None),
        _ => data_from(Xml::ID, error),
    }
}
