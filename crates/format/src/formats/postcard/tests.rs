//! Tests for `Postcard`.

use crate::Postcard;
use crate::formats::float_sweep::assert_floats_round_trip;

#[test]
fn postcard_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Postcard>(&[]);
}
