//! Tests for `Toml`.

use serde::Deserialize;

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, FormatErrorKind, Toml};

/// A record the TOML tests decode into.
#[derive(Deserialize, Debug)]
struct Point {
    #[allow(dead_code, reason = "only decoded to provoke data errors")]
    x: i32,
}

#[test]
fn syntax_error_has_a_location_and_a_fixed_reason() {
    let error = <Toml as Decode<Point>>::decode(b"[a").expect_err("unclosed table is invalid");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location().map(|l| l.line), Some(1));
    assert!(
        super::reason::known(error.reason().expect("a reason")).is_some(),
        "reason is from the table"
    );
}

#[test]
fn data_error_has_no_reason() {
    let error = <Toml as Decode<Point>>::decode(b"x = \"a\"\n").expect_err("wrong type");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.reason(), None);
}

#[test]
fn toml_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Toml>(&[]);
}
