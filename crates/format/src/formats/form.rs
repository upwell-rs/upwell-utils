//! URL-encoded forms through `serde_urlencoded`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use serde_urlencoded as _;

/// URL-encoded form data: no extension, `application/x-www-form-urlencoded`.
///
/// A form is a flat map of text pairs, so the root must be a map and there is no null.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Form;

impl Format for Form {
    const ID: FormatId = FormatId::new("form");
    const MEDIA_TYPES: &'static [&'static str] = &["application/x-www-form-urlencoded"];
    /// A form holds text pairs under a map, and reads integers as `i64` or `u64`.
    const LIMITS: Limits = Limits::ANY
        .with_null(false)
        .with_ints(IntRange::I64OrU64)
        .with_root_map(true);
}
