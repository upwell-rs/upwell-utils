use super::*;

#[test]
fn any_allows_everything() {
    let any = Limits::ANY;

    assert_eq!(
        (
            any.null,
            any.ints,
            any.non_finite,
            any.integral_floats,
            any.root_map
        ),
        (true, IntRange::I128, true, true, false)
    );
}

#[test]
fn builders_change_one_field_each() {
    const LIMITS: Limits = Limits::ANY
        .with_null(false)
        .with_ints(IntRange::I64)
        .with_non_finite(false)
        .with_integral_floats(false)
        .with_root_map(true);

    assert_eq!(
        (
            LIMITS.null,
            LIMITS.ints,
            LIMITS.non_finite,
            LIMITS.integral_floats,
            LIMITS.root_map
        ),
        (false, IntRange::I64, false, false, true)
    );
    assert_eq!(Limits::ANY.with_null(true), Limits::ANY);
}

#[cfg(feature = "toml")]
#[test]
fn toml_limits_need_a_map_root_and_no_null() {
    use crate::{Format, Toml};

    let limits = Toml::LIMITS;

    assert_eq!(
        (limits.null, limits.ints, limits.root_map),
        (false, IntRange::I64, true)
    );
}

#[cfg(feature = "json")]
#[test]
fn json_limits_have_no_non_finite() {
    use crate::{Format, Json};

    let limits = Json::LIMITS;

    assert_eq!(
        (limits.non_finite, limits.ints),
        (false, IntRange::I64OrU64)
    );
}
