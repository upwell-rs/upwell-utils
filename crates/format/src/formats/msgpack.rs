//! MessagePack through `rmp-serde`.

// Temporary: the Encode and Decode impls that replace this stub use the crate.
use crate::{Format, FormatId, IntRange, Limits};
use rmp_serde as _;

/// MessagePack, a compact binary format: `.msgpack` and the `application/msgpack`,
/// `application/vnd.msgpack` and `application/x-msgpack` media types.
///
/// Structs are written as maps keyed by field name, so a reader that does not know the
/// field order can still read them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MessagePack;

impl Format for MessagePack {
    const ID: FormatId = FormatId::new("msgpack");
    const EXTENSIONS: &'static [&'static str] = &["msgpack"];
    const MEDIA_TYPES: &'static [&'static str] = &[
        "application/msgpack",
        "application/vnd.msgpack",
        "application/x-msgpack",
    ];
    /// MessagePack integers span `i64` and `u64`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}
