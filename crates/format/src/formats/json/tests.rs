//! Tests for exact float decoding in `Json`.

use super::Json;
use crate::Decode;
use crate::formats::float_sweep::assert_floats_round_trip;

#[test]
fn json_decodes_a_float_to_the_nearest_f64() {
    let cases: [(&[u8], f64); 3] = [
        (b"0.9073038322028689", 0.9073038322028689),
        (b"907.3038322028689", 907.3038322028689),
        (b"6.934698245112694e276", 6.934698245112694e276),
    ];

    for (input, expected) in cases {
        let decoded = <Json as Decode<f64>>::decode(input).expect("a float decodes");

        assert_eq!(
            decoded.to_bits(),
            expected.to_bits(),
            "read {decoded:?} for {expected:?}"
        );
    }
}

#[test]
fn json_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Json>(&[]);
}
