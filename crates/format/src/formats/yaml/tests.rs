//! Tests for `Yaml`.

use crate::Yaml;
use crate::formats::float_sweep::assert_floats_round_trip;

#[test]
fn yaml_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Yaml>(&[]);
}
