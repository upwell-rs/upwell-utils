//! XML through `quick-xml`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use quick_xml as _;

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
