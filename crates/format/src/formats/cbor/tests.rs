use serde::{Deserialize, Serialize};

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
fn cbor_garbage_is_an_error_with_its_id() {
    let error = <Cbor as Decode<Point>>::decode(&[0xff, 0xff, 0xff])
        .expect_err("the bytes are not a point");

    assert_eq!(error.format(), Cbor::ID);
}

fn encoded_point() -> Vec<u8> {
    <Cbor as Encode<Point>>::encode(&Point { x: 3, y: -4 }).expect("a point encodes")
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

    assert_eq!(
        error.location(),
        Some(Location::of_offset(truncated, truncated.len()))
    );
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
    let encoded = encoded_point();
    let mut bytes = encoded.clone();
    bytes.extend_from_slice(b"garbage");

    let error = <Cbor as Decode<Point>>::decode(&bytes).expect_err("garbage follows the point");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(
        error.location(),
        Some(Location::of_offset(&bytes, encoded.len()))
    );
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
