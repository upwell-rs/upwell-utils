//! Tests for Secret: redaction, access, serde and zeroize.

use super::*;

#[test]
fn debug_prints_redacted() {
    assert_eq!(format!("{:?}", Secret::new("pw")), "Secret(..)");
}

#[test]
fn into_exposed_returns_value() {
    assert_eq!(Secret::new("pw".to_string()).into_exposed(), "pw");
    assert_eq!(Secret::from(7_u16).into_exposed(), 7);
}

#[test]
fn clone_keeps_value() {
    let secret = Secret::new("pw".to_string());

    let copy = secret.clone();

    assert_eq!(copy.expose(), "pw");
    assert_eq!(secret.expose(), "pw");
}

#[cfg(feature = "serde")]
#[test]
fn deserializes_like_inner() {
    let secret = serde_json::from_str::<Secret<String>>("\"pw\"").expect("deserializes");

    assert_eq!(secret.expose(), "pw");
}

#[cfg(feature = "zeroize")]
#[test]
fn zeroize_wipes_in_place() {
    use ::zeroize::Zeroize;

    let mut secret = Secret::new("hunter2".to_string());

    secret.zeroize();

    assert_eq!(secret.expose(), "");
}

#[cfg(feature = "zeroize")]
#[test]
fn zeroizing_inner_is_zeroize_on_drop() {
    use ::zeroize::{ZeroizeOnDrop, Zeroizing};

    fn assert_zod<T: ZeroizeOnDrop>() {}

    assert_zod::<Secret<Zeroizing<String>>>();
}
