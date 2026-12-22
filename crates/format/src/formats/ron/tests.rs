//! Tests for `Ron`.

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::formats::testing::{Point, decode_failure, round_trip};
use crate::{FormatErrorKind, Ron};

#[test]
fn ron_round_trips() {
    round_trip::<Ron, Point>(&Point { x: 3, y: -4 });
}

#[test]
fn ron_locates_a_syntax_error() {
    let error = decode_failure::<Ron, Point>(b"{");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
}

#[test]
fn ron_invalid_utf8_is_a_syntax_error() {
    let error = decode_failure::<Ron, Point>(b"\xff");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn ron_wrong_type_is_a_data_error() {
    let error = decode_failure::<Ron, Point>(b"Point(x: \"a\", y: 2)");

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[test]
fn ron_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Ron>(&[]);
}
