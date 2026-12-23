//! A deterministic sweep of finite floats for the JSON formats' tests.

use std::iter::from_fn;

use crate::{Decode, Encode};

/// How many floats of each kind the sweep generates.
const SAMPLES: usize = 20_000;

/// The next value of the SplitMix64 sequence that `state` walks.
fn split_mix(state: &mut u64) -> u64 {
    let mut z;

    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

    z ^ (z >> 31)
}

/// Finite floats from random bit patterns, then finite floats in `0..1000`.
fn floats() -> impl Iterator<Item = f64> {
    let mut bits_state = 1;
    let mut range_state = 2;

    let any = from_fn(move || Some(f64::from_bits(split_mix(&mut bits_state))))
        .filter(|float| float.is_finite())
        .take(SAMPLES);
    let small = from_fn(move || {
        let unit = (split_mix(&mut range_state) >> 11) as f64 / (1_u64 << 53) as f64;

        Some(unit * 1000.0)
    })
    .take(SAMPLES);

    any.chain(small)
}

/// Asserts that every swept float decodes from `F`'s encoding with the same bits.
pub(super) fn assert_floats_round_trip<F: Encode<f64> + Decode<f64>>() {
    let inexact: Vec<(f64, f64)> = floats()
        .filter_map(|float| {
            let bytes = F::encode(&float).expect("a finite float encodes");
            let decoded = F::decode(&bytes).expect("an encoded float decodes");

            (decoded.to_bits() != float.to_bits()).then_some((float, decoded))
        })
        .collect();

    assert!(
        inexact.is_empty(),
        "{} of {} floats changed, first (written, read): {:?}",
        inexact.len(),
        2 * SAMPLES,
        &inexact[..inexact.len().min(5)]
    );
}
