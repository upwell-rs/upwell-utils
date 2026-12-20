//! CBOR through `ciborium`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use ciborium as _;

/// CBOR, a compact binary format: `.cbor`, `application/cbor`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cbor;

impl Format for Cbor {
    const ID: FormatId = FormatId::new("cbor");
    const EXTENSIONS: &'static [&'static str] = &["cbor"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/cbor"];
    /// CBOR integers span `i64` and `u64`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}
