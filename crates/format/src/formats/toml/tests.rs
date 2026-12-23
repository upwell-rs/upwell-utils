//! Tests for `Toml`.

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::formats::testing::{Point, decode_failure};
use crate::{FormatErrorKind, Toml};

#[test]
fn syntax_error_has_a_location_and_a_fixed_reason() {
    let error = decode_failure::<Toml, Point>(b"[a");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location().map(|l| l.line), Some(1));
    assert!(
        super::reason::known(error.reason().expect("a reason")).is_some(),
        "reason is from the table"
    );
}

#[test]
fn data_error_has_no_reason() {
    let error = decode_failure::<Toml, Point>(b"x = \"a\"\n");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.reason(), None);
}

#[test]
fn toml_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Toml>(&[]);
}
