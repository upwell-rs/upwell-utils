//! A deterministic sweep of finite floats for the formats' tests.

use std::iter::from_fn;

use serde::{Deserialize, Serialize};

use crate::{Decode, Encode};

/// How many floats of each random kind the sweep generates.
const SAMPLES: usize = 20_000;

/// The finite floats at the edges of the type, which random bits rarely hit.
const BOUNDARIES: [f64; 7] = [
    0.0,
    -0.0,
    f64::MIN_POSITIVE,
    f64::from_bits(1),
    f64::MAX,
    f64::MIN,
    f64::EPSILON,
];

/// A one-field record around a float, since TOML needs a table at the root.
#[derive(Serialize, Deserialize)]
pub(super) struct Sample {
    value: f64,
}

/// The next value of the SplitMix64 sequence that `state` walks.
fn split_mix(state: &mut u64) -> u64 {
    let mut z = state.wrapping_add(0x9e37_79b9_7f4a_7c15);

    *state = z;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

    z ^ (z >> 31)
}

/// The boundary floats, finite floats from random bit patterns, then finite floats in `0..1000`.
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

    BOUNDARIES.into_iter().chain(any).chain(small)
}

/// The float `F` reads from its own encoding of `float`.
fn read_back<F: Encode<Sample> + Decode<Sample>>(float: f64) -> f64 {
    let bytes = F::encode(&Sample { value: float }).expect("a finite float encodes");
    let sample = <F as Decode<Sample>>::decode(&bytes).expect("an encoded float decodes");

    sample.value
}

/// Asserts that every swept float, other than those in `lossy`, reads back from `F` with the same
/// bits.
pub(super) fn assert_floats_round_trip<F: Encode<Sample> + Decode<Sample>>(lossy: &[f64]) {
    let mut swept = 0;

    let inexact: Vec<(f64, f64)> = floats()
        .filter(|float| lossy.iter().all(|skip| skip.to_bits() != float.to_bits()))
        .inspect(|_| swept += 1)
        .filter_map(|float| {
            let read = read_back::<F>(float);

            (read.to_bits() != float.to_bits()).then_some((float, read))
        })
        .collect();

    assert!(
        inexact.is_empty(),
        "{} of {swept} floats changed, first (written, read): {:?}",
        inexact.len(),
        &inexact[..inexact.len().min(5)]
    );
}
