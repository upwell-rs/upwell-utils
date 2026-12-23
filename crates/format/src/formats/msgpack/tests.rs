//! Tests for `MessagePack`.

use serde::{Deserialize, Serialize};

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, Encode, Format, FormatError, FormatErrorKind, Location, MessagePack};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Record {
    name: String,
    count: i64,
}

fn decode_error(input: &[u8]) -> FormatError {
    <MessagePack as Decode<Record>>::decode(input)
        .expect_err("the input does not decode to a record")
}

#[test]
fn msgpack_round_trips() {
    let record = Record {
        name: "widget".to_owned(),
        count: -7,
    };

    let bytes = <MessagePack as Encode<Record>>::encode(&record).expect("a record encodes");
    let decoded =
        <MessagePack as Decode<Record>>::decode(&bytes).expect("the encoded record decodes");

    assert_eq!(decoded, record);
}

#[test]
fn msgpack_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<MessagePack>(&[]);
}

#[test]
fn msgpack_garbage_is_an_error_with_its_id() {
    let error = decode_error(&[0xc1]);

    assert_eq!(error.format(), MessagePack::ID);
}

/// An expression nested through enum variants, which `rmp-serde` does not count toward its
/// depth limit.
#[derive(Deserialize, Debug)]
#[allow(dead_code, reason = "the variants are only decoded")]
enum Expr {
    Neg(Box<Expr>),
    Lit(i64),
}

/// `levels` nested one-element arrays around the integer 1.
fn nested_arrays(levels: usize) -> Vec<u8> {
    let mut bytes = vec![0x91; levels];
    bytes.push(0x01);
    bytes
}

/// `levels` nested `Neg` variants around a `Lit(1)`.
fn nested_negations(levels: usize) -> Vec<u8> {
    let mut bytes = b"\x81\xa3Neg".repeat(levels);
    bytes.extend_from_slice(b"\x81\xa3Lit\x01");
    bytes
}

/// Runs `decode` on a thread with the 2 MiB stack of a tokio worker.
fn on_small_stack<R: Send + 'static>(decode: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(decode)
        .expect("the thread starts")
        .join()
        .expect("the decode does not panic")
}

#[test]
fn msgpack_rejects_deep_arrays_on_a_small_stack() {
    let error = on_small_stack(|| {
        <MessagePack as Decode<serde_json::Value>>::decode(&nested_arrays(700))
            .expect_err("700 levels is past the limit")
    });

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 129));
}

#[test]
fn msgpack_rejects_deep_enums_on_a_small_stack() {
    let error = on_small_stack(|| {
        <MessagePack as Decode<Expr>>::decode(&nested_negations(100_000))
            .expect_err("100 000 levels is past the limit")
    });

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
}

#[test]
fn msgpack_reads_nesting_at_the_limit() {
    let arrays =
        on_small_stack(|| <MessagePack as Decode<serde_json::Value>>::decode(&nested_arrays(128)));
    let negations =
        on_small_stack(|| <MessagePack as Decode<Expr>>::decode(&nested_negations(127)));

    assert!(arrays.is_ok());
    assert!(negations.is_ok());
    assert_eq!(
        <MessagePack as Decode<serde_json::Value>>::decode(&nested_arrays(129))
            .expect_err("129 levels is past the limit")
            .kind(),
        FormatErrorKind::Syntax
    );
}

#[test]
fn msgpack_malformed_input_is_syntax() {
    assert_eq!(decode_error(&[]).kind(), FormatErrorKind::Syntax);
    assert_eq!(decode_error(&[0xc1]).kind(), FormatErrorKind::Syntax);
}

#[test]
fn msgpack_missing_field_is_data() {
    let bytes = <MessagePack as Encode<_>>::encode(&serde_json::json!({"name": "widget"}))
        .expect("a map encodes");

    assert_eq!(decode_error(&bytes).kind(), FormatErrorKind::Data);
}

#[test]
fn msgpack_rejects_trailing_input() {
    let record = Record {
        name: "widget".to_owned(),
        count: 10,
    };
    let mut bytes = <MessagePack as Encode<Record>>::encode(&record).expect("a record encodes");
    assert_eq!(bytes.len(), 20);
    assert!(bytes.contains(&0x0a));
    bytes.extend_from_slice(b"garbage");

    let error = decode_error(&bytes);

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 21));
}

#[test]
fn msgpack_reads_an_extension_at_the_depth_limit() {
    let mut bytes = vec![0x91; 128];
    bytes.extend_from_slice(&[0xd4, 0x01, 0x00]);

    let decoded =
        on_small_stack(move || <MessagePack as Decode<serde::de::IgnoredAny>>::decode(&bytes));

    assert!(decoded.is_ok());
}

#[test]
fn msgpack_locates_trailing_input_after_binary_by_byte() {
    let bytes = [0x81, 0xa1, b'v', 0xc4, 2, 0x0a, 0xbf, 3];

    let error = <MessagePack as Decode<serde::de::IgnoredAny>>::decode(&bytes)
        .expect_err("a byte follows the map");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 8));
}

#[test]
fn msgpack_locates_deep_nesting_after_a_line_feed_by_byte() {
    let mut bytes = vec![0x92, 0x0a];
    bytes.extend(nested_arrays(128));

    let error = <MessagePack as Decode<serde_json::Value>>::decode(&bytes)
        .expect_err("129 levels is past the limit");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 130));
}
