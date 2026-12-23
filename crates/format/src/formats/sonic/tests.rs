//! Tests for `SonicJson`.

use serde::{Deserialize, Serialize};

use super::SonicJson;
use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, Encode, FormatError, FormatErrorKind};

/// A two-field record the `sonic-rs` tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

fn decode_error(input: &[u8], kind: FormatErrorKind) -> FormatError {
    let error = <SonicJson as Decode<Point>>::decode(input).expect_err("the input does not decode");

    assert_eq!(error.kind(), kind);

    error
}

#[test]
fn sonic_json_round_trips() {
    let point = Point { x: 3, y: -4 };

    let bytes = <SonicJson as Encode<Point>>::encode(&point).expect("a point encodes");
    let decoded = <SonicJson as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[test]
fn sonic_json_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<SonicJson>(&[-0.0]);
}

#[test]
fn sonic_json_reads_negative_zero_as_zero() {
    let decoded = <SonicJson as Decode<f64>>::decode(b"-0.0").expect("a float decodes");

    assert_eq!(decoded.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn sonic_json_unterminated_input_is_a_located_syntax_error() {
    let error = decode_error(b"{", FormatErrorKind::Syntax);

    assert!(error.location().is_some());
}

#[test]
fn sonic_json_invalid_utf8_is_a_syntax_error() {
    let _ = decode_error(b"\xff", FormatErrorKind::Syntax);
}

#[test]
fn sonic_json_wrong_type_is_a_data_error() {
    let _ = decode_error(b"true", FormatErrorKind::Data);
}

#[cfg(feature = "json")]
#[test]
fn sonic_json_locates_a_syntax_error_where_json_does() {
    let input = b"{\"a\": 1,\n  x}";

    let sonic = decode_error(input, FormatErrorKind::Syntax);
    let json =
        <crate::Json as Decode<Point>>::decode(input).expect_err("the input does not decode");

    assert_eq!(sonic.location(), json.location());
}
