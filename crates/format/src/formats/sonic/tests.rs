//! Tests for `SonicJson`.

use super::SonicJson;
use crate::formats::float_sweep::assert_floats_round_trip;
use crate::formats::testing::{Point, decode_error, round_trip};
use crate::{Decode, FormatErrorKind};

#[test]
fn sonic_json_round_trips() {
    round_trip::<SonicJson, Point>(&Point { x: 3, y: -4 });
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
    let error = decode_error::<SonicJson, Point>(b"{", FormatErrorKind::Syntax);

    assert!(error.location().is_some());
}

#[test]
fn sonic_json_invalid_utf8_is_a_syntax_error() {
    let _ = decode_error::<SonicJson, Point>(b"\xff", FormatErrorKind::Syntax);
}

#[test]
fn sonic_json_wrong_type_is_a_data_error() {
    let _ = decode_error::<SonicJson, Point>(b"true", FormatErrorKind::Data);
}

#[cfg(feature = "json")]
#[test]
fn sonic_json_locates_a_syntax_error_where_json_does() {
    use crate::formats::testing::decode_failure;

    let input = b"{\"a\": 1,\n  x}";

    let sonic = decode_error::<SonicJson, Point>(input, FormatErrorKind::Syntax);
    let json = decode_failure::<crate::Json, Point>(input);

    assert_eq!(sonic.location(), json.location());
}
