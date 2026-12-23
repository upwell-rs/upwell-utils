//! Fixtures the format tests share: a record to write and read, and the round-trip and
//! decode-failure checks.
#![allow(
    dead_code,
    reason = "each feature combination uses a different part of the fixtures"
)]

use std::fmt::Debug;

use serde::{Deserialize, Serialize};

use crate::{Decode, Encode, FormatError, FormatErrorKind};

/// A two-field record of integers the format tests write and read.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub(super) struct Point {
    pub(super) x: i32,
    pub(super) y: i32,
}

/// A two-field record of a text and an integer the format tests write and read.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub(super) struct Record {
    pub(super) name: String,
    pub(super) count: i64,
}

/// Asserts that format `F` decodes what it encodes from `value` back to `value`.
pub(super) fn round_trip<F, T>(value: &T)
where
    F: Encode<T> + Decode<T>,
    T: PartialEq + Debug,
{
    let bytes = F::encode(value).expect("the value encodes");
    let decoded = <F as Decode<T>>::decode(&bytes).expect("the encoded value decodes");

    assert_eq!(&decoded, value);
}

/// The error format `F` returns when it decodes `input` as a `T`.
///
/// # Panics
///
/// Panics when `input` decodes.
pub(super) fn decode_failure<F: Decode<T>, T>(input: &[u8]) -> FormatError {
    match F::decode(input) {
        Ok(_) => panic!("the input does not decode"),
        Err(error) => error,
    }
}

/// [`decode_failure`], asserting that the error is of `kind`.
pub(super) fn decode_error<F: Decode<T>, T>(input: &[u8], kind: FormatErrorKind) -> FormatError {
    let error = decode_failure::<F, T>(input);

    assert_eq!(error.kind(), kind);

    error
}

/// Runs `check` on a thread with a stack of `bytes`: a small one shows that a reader stops in
/// time, and a large one holds a parser that recurses in an unoptimized build.
pub(crate) fn on_stack<R: Send + 'static>(
    bytes: usize,
    check: impl FnOnce() -> R + Send + 'static,
) -> R {
    std::thread::Builder::new()
        .stack_size(bytes)
        .spawn(check)
        .expect("the thread starts")
        .join()
        .expect("the check does not panic")
}
