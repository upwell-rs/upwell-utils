//! Typed reads: what read a field as its type before an edit reads the edited text too, for
//! options, unit variants, characters and maps with keys that are not strings.

use std::collections::BTreeMap;
use std::fmt::Debug;

use ron::extensions::Extensions;
use ron::ser::PrettyConfig;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::support::{Rng, int};
use crate::Ron;
use crate::edit::testing::{Op, applied, string};
use crate::edit::{Value, to_value};

/// A unit-only enum, as a config's mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Mode {
    Fast,
    Slow,
    Off,
}

/// A struct with every field kind whose RON text a plain value would not read back as.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Settings {
    port: Option<u16>,
    mode: Mode,
    level: Option<Mode>,
    c: char,
    ports: BTreeMap<u16, String>,
    speeds: BTreeMap<Mode, u8>,
    maybe: BTreeMap<Option<u16>, String>,
}

/// A struct of one field, `value`.
#[derive(Debug, PartialEq, Deserialize)]
pub(super) struct Field<T> {
    pub(super) value: T,
}

/// A unit-only enum whose variants' names are a keyword or need a raw identifier, or cannot be
/// one at all.
#[derive(Debug, PartialEq, Deserialize)]
pub(super) enum Odd {
    Fast,
    #[serde(rename = "a-b")]
    Dashed,
    None,
    #[serde(rename = "inf")]
    Inf,
}

/// `text` with `path` set to `value`, after checking that it reads as `T`, `expected`.
pub(super) fn set_typed<T: DeserializeOwned + PartialEq + Debug>(
    text: &str,
    path: &str,
    value: Value,
    expected: &T,
) -> String {
    let written = applied::<Ron>(text, &[Op::Set(path, value)]);
    let read: T = ron::from_str(&written).expect("the edited text reads as its type");

    assert_eq!(&read, expected, "{written}");

    written
}

/// The field `value` of `text` set to `value`, after checking that it reads back as a
/// [`Field`] holding `expected`.
fn field<T: DeserializeOwned + PartialEq + Debug>(text: &str, value: Value, expected: T) -> String {
    set_typed(text, "value", value, &Field { value: expected })
}

#[test]
fn a_value_inside_some_is_replaced_inside_it() {
    assert_eq!(
        field("(value: Some(8080))", int(9090), Some(9090_u16)),
        "(value: Some(9090))"
    );
    assert_eq!(
        field("(value: Some(Some(1)))", int(2), Some(Some(2_u8))),
        "(value: Some(Some(2)))"
    );
    assert_eq!(
        field("(value: Some(8080))", int(8080), Some(8080_u16)),
        "(value: Some(8080))"
    );
    assert_eq!(
        field("(value: Some(8080))", Value::Null, None::<u16>),
        "(value: None)"
    );
}

#[test]
fn a_trailing_comma_inside_some_is_not_part_of_the_value() {
    let slow = to_value(&Mode::Slow).expect("a unit variant is a value");

    assert_eq!(
        field("(value: Some(Fast,))", slow, Some(Mode::Slow)),
        "(value: Some(Slow,))"
    );
    assert_eq!(
        field("(value: Some(8080,))", int(9090), Some(9090_u16)),
        "(value: Some(9090,))"
    );
}

#[test]
fn a_value_over_some_none_keeps_both_somes() {
    assert_eq!(
        field("(value: Some(None))", int(5), Some(Some(5_u8))),
        "(value: Some(Some(5)))"
    );
    assert_eq!(
        field("(value: Some(None,))", int(5), Some(Some(5_u8))),
        "(value: Some(Some(5),))"
    );
}

#[test]
fn a_null_over_some_none_is_none() {
    assert_eq!(
        field("(value: Some(None))", Value::Null, None::<Option<u8>>),
        "(value: None)"
    );
    assert_eq!(
        field("(value: Some(()))", Value::Null, None::<Option<()>>),
        "(value: None)"
    );
}

#[test]
fn a_value_over_none_is_written_as_some() {
    assert_eq!(
        field("(value: None)", int(9090), Some(9090_u16)),
        "(value: Some(9090))"
    );
    assert_eq!(
        field("(value: None)", string("x"), Some("x".to_string())),
        "(value: Some(\"x\"))"
    );
}

#[test]
fn a_value_over_none_stays_bare_under_implicit_some() {
    let text = "#![enable(implicit_some)]\n(value: None)";

    assert_eq!(
        field(text, int(9090), Some(9090_u16)),
        "#![enable(implicit_some)]\n(value: 9090)"
    );
}

#[test]
fn a_unit_variant_set_to_its_own_name_keeps_its_text() {
    let fast = to_value(&Mode::Fast).expect("a unit variant is a value");

    assert_eq!(field("(value: Fast)", fast, Mode::Fast), "(value: Fast)");
}

#[test]
fn a_unit_variant_set_to_another_name_is_written_bare() {
    let slow = to_value(&Mode::Slow).expect("a unit variant is a value");

    assert_eq!(
        field("(value: Fast)", slow.clone(), Mode::Slow),
        "(value: Slow)"
    );
    assert_eq!(
        field("(value: Some(Fast))", slow, Some(Mode::Slow)),
        "(value: Some(Slow))"
    );
}

#[test]
fn a_keyword_or_a_raw_name_over_a_unit_variant_is_a_raw_identifier() {
    assert_eq!(
        field("(value: Fast)", string("a-b"), Odd::Dashed),
        "(value: r#a-b)"
    );
    assert_eq!(
        field("(value: Fast)", string("None"), Odd::None),
        "(value: r#None)"
    );
    assert_eq!(
        field("(value: Fast)", string("inf"), Odd::Inf),
        "(value: r#inf)"
    );
    assert_eq!(
        field("(value: r#a-b)", string("a-b"), Odd::Dashed),
        "(value: r#a-b)"
    );
    assert_eq!(
        field("(value: r#None)", string("Fast"), Odd::Fast),
        "(value: Fast)"
    );
}

#[test]
fn a_name_no_identifier_can_hold_over_a_unit_variant_is_quoted() {
    for (name, written) in [("a b", "(value: \"a b\")"), ("", "(value: \"\")")] {
        assert_eq!(
            applied::<Ron>("(value: Fast)", &[Op::Set("value", string(name))]),
            written
        );
    }
}

#[test]
fn a_null_over_a_unit_variant_is_none() {
    assert_eq!(
        field("(value: Fast)", Value::Null, None::<Mode>),
        "(value: None)"
    );
}

#[test]
fn a_new_key_of_a_map_of_scalar_keys_is_one_more_of_them() {
    let ints = Field {
        value: BTreeMap::from([(1_u16, "a".to_string()), (3, "b".to_string())]),
    };
    let bools = Field {
        value: BTreeMap::from([(true, 1_u8), (false, 2)]),
    };
    let chars = Field {
        value: BTreeMap::from([('a', 1_u8), ('\'', 2)]),
    };

    assert_eq!(
        set_typed("(value: {1: \"a\"})", "value.3", string("b"), &ints),
        "(value: {1: \"a\", 3: \"b\"})"
    );
    assert_eq!(
        set_typed("(value: {true: 1})", "value.false", int(2), &bools),
        "(value: {true: 1, false: 2})"
    );
    assert_eq!(
        set_typed("(value: {'a': 1})", "value.'", int(2), &chars),
        "(value: {'a': 1, '\\'': 2})"
    );
}

#[test]
fn a_one_character_string_over_a_character_is_a_character() {
    assert_eq!(field("(value: 'a')", string("b"), 'b'), "(value: 'b')");
    assert_eq!(field("(value: 'a')", string("'"), '\''), "(value: '\\'')");
    assert_eq!(field("(value: 'a')", string("a"), 'a'), "(value: 'a')");
}

/// A random edit of one field of `settings`, made to `settings` too: its path and its value.
fn random_edit(rng: &mut Rng, settings: &mut Settings) -> (String, Value) {
    const MODES: [Mode; 3] = [Mode::Fast, Mode::Slow, Mode::Off];
    const CHARS: [char; 4] = ['x', '\'', '\\', 'é'];

    let mode = MODES[rng.below(MODES.len())];
    let number = u16::try_from(rng.below(9000)).expect("a small number");
    let (path, value) = match rng.below(7) {
        0 => {
            settings.port = (!rng.chance(3)).then_some(number);
            ("port".to_string(), to_value(&settings.port))
        }
        1 => {
            settings.mode = mode;
            ("mode".to_string(), to_value(&settings.mode))
        }
        2 => {
            settings.level = Some(mode);
            ("level".to_string(), to_value(&settings.level))
        }
        3 => {
            settings.c = CHARS[rng.below(CHARS.len())];
            ("c".to_string(), to_value(&settings.c))
        }
        4 => {
            let key = number % 5;

            settings.ports.insert(key, format!("p{key}"));
            (format!("ports.{key}"), Ok(string(&format!("p{key}"))))
        }
        5 => {
            let speed = u8::try_from(number % 200).expect("a small number");

            settings.speeds.insert(mode, speed);
            (
                format!("speeds.{mode:?}"),
                Ok(Value::Int(i128::from(speed))),
            )
        }
        _ => {
            let key = number % 5;

            settings.maybe.insert(Some(key), format!("m{key}"));
            (format!("maybe.{key}"), Ok(string(&format!("m{key}"))))
        }
    };

    (path, value.expect("a field is a value"))
}

#[test]
fn random_edits_of_typed_fields_read_back_as_their_type() {
    let mut rng = Rng(0x0DDB_A11C_AFE5_F00D);

    for _ in 0..200 {
        let config = match rng.chance(2) {
            true => PrettyConfig::default().extensions(Extensions::IMPLICIT_SOME),
            false => PrettyConfig::default(),
        };
        let mut settings = Settings {
            port: Some(8080),
            mode: Mode::Fast,
            level: Some(Mode::Off),
            c: 'a',
            ports: BTreeMap::from([(1, "a".to_string())]),
            speeds: BTreeMap::from([(Mode::Off, 0)]),
            maybe: BTreeMap::from([(Some(1), "m1".to_string())]),
        };
        let mut text = ron::ser::to_string_pretty(&settings, config).expect("settings write");

        for _ in 0..4 {
            let (path, value) = random_edit(&mut rng, &mut settings);

            text = set_typed(&text, &path, value, &settings);
        }
    }
}
