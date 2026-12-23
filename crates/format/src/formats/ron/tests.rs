//! Tests for `Ron`.

use serde::{Deserialize, Serialize};

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, Encode, FormatError, FormatErrorKind, Ron};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

fn decode_error(input: &[u8]) -> FormatError {
    <Ron as Decode<Point>>::decode(input).expect_err("the input does not decode to a point")
}

#[test]
fn ron_round_trips() {
    let point = Point { x: 3, y: -4 };

    let bytes = <Ron as Encode<Point>>::encode(&point).expect("a point encodes");
    let decoded = <Ron as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[test]
fn ron_locates_a_syntax_error() {
    let error = decode_error(b"{");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
}

#[test]
fn ron_invalid_utf8_is_a_syntax_error() {
    let error = decode_error(b"\xff");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn ron_wrong_type_is_a_data_error() {
    let error = decode_error(b"Point(x: \"a\", y: 2)");

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[test]
fn ron_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Ron>(&[]);
}
