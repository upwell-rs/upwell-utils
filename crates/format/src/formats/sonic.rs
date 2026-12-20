//! JSON through `sonic-rs`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use sonic_rs as _;

/// JSON through `sonic-rs`: `.json`, `application/json`.
///
/// It is ahead of `Json` in [`Enabled`](crate::Enabled), so turning on
/// `sonic-rs` takes over plain JSON in both directions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SonicJson;

impl Format for SonicJson {
    const ID: FormatId = FormatId::new("sonic-json");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
    /// JSON reads integers as `i64` or `u64` and has no infinite or NaN number.
    const LIMITS: Limits = Limits::ANY
        .with_ints(IntRange::I64OrU64)
        .with_non_finite(false);
}
