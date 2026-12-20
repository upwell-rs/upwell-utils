//! JSON5 through `json5`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use json5 as _;

/// JSON5: `.json5` and `.json`, `application/json5` and `application/json`.
///
/// JSON5 reads everything JSON does, so `Json5` is [`LENIENT`](Format::LENIENT) and claims the
/// JSON names too. It is chosen to read them and is never chosen to write them while a strict
/// JSON format is in the set.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Json5;

impl Format for Json5 {
    const ID: FormatId = FormatId::new("json5");
    const EXTENSIONS: &'static [&'static str] = &["json5", "json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json5", "application/json"];
    /// JSON5 reads integers as `i64` or `u64`, and writes null, `Infinity` and `NaN`. The
    /// `json5` writer prints a float with no fraction as an integer, so such a float cannot
    /// round-trip.
    const LIMITS: Limits = Limits::ANY
        .with_ints(IntRange::I64OrU64)
        .with_integral_floats(false);
    const LENIENT: bool = true;
}
