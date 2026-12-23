//! The check of a value against a format's limits and the shape errors: each names its path and
//! a fixed reason, and none quotes a value.

#[cfg(any(
    feature = "json",
    feature = "sonic-rs",
    feature = "json5",
    feature = "yaml",
    feature = "ron",
    feature = "toml"
))]
mod depth;

use std::error::Error;

use super::{check_at, not_a_map, root_replaced};
use crate::edit::Value;
use crate::{FormatErrorKind, FormatId, IntRange, Limits};

const FORMAT: FormatId = FormatId::new("test");

const STRICT: Limits = Limits {
    null: false,
    ints: IntRange::I64,
    non_finite: false,
    integral_floats: false,
    root_map: true,
};

fn reason_at(value: Value) -> (Option<String>, Option<&'static str>) {
    let error = check_at(FORMAT, STRICT, &["a", "b"], &value).expect_err("the value is refused");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.format(), FORMAT);
    assert!(error.source().is_none());

    (error.path().map(str::to_string), error.reason())
}

#[test]
fn every_limit_is_checked_with_the_path() {
    let nested = Value::Map(vec![(
        "list".to_string(),
        Value::Seq(vec![Value::Int(1), Value::Null]),
    )]);

    assert_eq!(
        reason_at(nested),
        (
            Some("a.b.list[1]".to_string()),
            Some("the format has no null")
        )
    );
    assert_eq!(
        reason_at(Value::Int(i128::from(u64::MAX))).1,
        Some("the integer is outside the format's range (i64)")
    );
    assert_eq!(
        reason_at(Value::Float(f64::INFINITY)).1,
        Some("the format cannot write a non-finite float")
    );
    assert_eq!(
        reason_at(Value::Float(2.0)).1,
        Some("the format's writer turns a float with no fraction into an integer")
    );
}

#[test]
fn a_repeated_key_is_refused() {
    let repeated = Value::Map(vec![
        ("k".to_string(), Value::Int(1)),
        ("k".to_string(), Value::Int(2)),
    ]);

    assert_eq!(
        reason_at(repeated),
        (Some("a.b.k".to_string()), Some("the map repeats this key"))
    );
}

#[test]
fn values_within_the_limits_pass() {
    let value = Value::Seq(vec![Value::Int(i128::from(i64::MIN)), Value::Float(0.5)]);

    assert!(check_at(FORMAT, STRICT, &["a"], &value).is_ok());
    assert!(check_at(FORMAT, Limits::ANY, &["a"], &Value::Float(f64::NAN)).is_ok());
}

#[test]
fn the_shape_errors_name_the_path_and_reason() {
    let error = not_a_map(FORMAT, &["a", "b"]);

    assert_eq!(error.path(), Some("a.b"));
    assert_eq!(error.reason(), Some("a parent of the key is not a map"));
    assert_eq!(
        root_replaced(FORMAT).reason(),
        Some("the document root is not replaced")
    );
}
