//! Tests for `Cbor`.

use serde::{Deserialize, Serialize};

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Cbor, Decode, Encode, Format, FormatErrorKind, Location};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

#[test]
fn cbor_round_trips() {
    let point = Point { x: 3, y: -4 };

    let bytes = <Cbor as Encode<Point>>::encode(&point).expect("a point encodes");
    let decoded = <Cbor as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[test]
fn cbor_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Cbor>(&[]);
}

#[test]
fn cbor_garbage_is_an_error_with_its_id() {
    let error = <Cbor as Decode<Point>>::decode(&[0xff, 0xff, 0xff])
        .expect_err("the bytes are not a point");

    assert_eq!(error.format(), Cbor::ID);
}

/// The 7 bytes `a2 61 78 0a 61 79 23` of `Point { x: 10, y: -4 }`, which hold a line feed and
/// bytes a text count would take for UTF-8 continuation bytes.
fn encoded_point() -> Vec<u8> {
    let bytes = <Cbor as Encode<Point>>::encode(&Point { x: 10, y: -4 }).expect("a point encodes");
    assert_eq!(bytes, [0xa2, 0x61, b'x', 0x0a, 0x61, b'y', 0x23]);
    bytes
}

#[test]
fn cbor_malformed_input_is_syntax() {
    let error = <Cbor as Decode<Point>>::decode(&[0x1c]).expect_err("0x1c is a reserved header");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn cbor_truncated_input_is_syntax() {
    let bytes = encoded_point();

    let error = <Cbor as Decode<Point>>::decode(&bytes[..bytes.len() - 1])
        .expect_err("the point is cut short");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn cbor_truncated_input_is_syntax_with_location() {
    let bytes = encoded_point();
    let truncated = &bytes[..bytes.len() - 1];

    let error = <Cbor as Decode<Point>>::decode(truncated).expect_err("the point is cut short");

    assert_eq!(error.location(), Location::new(1, 7));
}

#[test]
fn cbor_wrong_type_is_data() {
    let bytes = <Cbor as Encode<_>>::encode(&serde_json::json!({"x": "three", "y": 4}))
        .expect("a map encodes");

    let error = <Cbor as Decode<Point>>::decode(&bytes).expect_err("x is not an integer");

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[test]
fn cbor_rejects_trailing_input() {
    let mut bytes = encoded_point();
    bytes.extend_from_slice(b"garbage");

    let error = <Cbor as Decode<Point>>::decode(&bytes).expect_err("garbage follows the point");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 8));
}

#[test]
fn cbor_deep_nesting_is_syntax() {
    let mut bytes = vec![0x81; 300];
    bytes.push(0x01);

    let error = <Cbor as Decode<serde_json::Value>>::decode(&bytes)
        .expect_err("300 levels is past ciborium's limit");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.reason(), Some("nesting is too deep"));
}

#[test]
fn cbor_locates_a_malformed_header_by_byte() {
    let error = <Cbor as Decode<Vec<u8>>>::decode(&[0x83, 0x0a, 0x18, 0xa0, 0x1c])
        .expect_err("0x1c is a reserved header");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location(), Location::new(1, 5));
}
