//! RON through `ron`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use ron as _;

/// RON: `.ron`, with no media type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ron;

impl Format for Ron {
    const ID: FormatId = FormatId::new("ron");
    const EXTENSIONS: &'static [&'static str] = &["ron"];
    /// RON reads integers as `i64` or `u64`, and writes `None`, `inf` and `NaN`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}
