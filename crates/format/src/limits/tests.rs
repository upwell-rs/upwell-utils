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
