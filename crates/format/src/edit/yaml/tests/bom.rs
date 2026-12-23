//! A text that starts with a byte order mark is edited as one without it, and keeps the mark.

use crate::edit::testing::{Op, applied, string};
use crate::edit::{Edit, Value};
use crate::{FormatErrorKind, Location, Yaml};

#[test]
fn a_text_with_a_byte_order_mark_is_edited_and_keeps_it() {
    for text in [
        "a: 1\nb: 2\n",
        "a: 1\r\nb: 2\r\n",
        "a: 1\n",
        "---\na: 1\n",
        "%YAML 1.2\n---\na: 1\n",
        "# c\na: 1 # one\n",
        "{a: 1, b: 2}\n",
        "a: &k 1\nb: *k\n",
    ] {
        let marked = format!("\u{feff}{text}");
        let edits = [
            vec![Op::Set("c.d", string("new"))],
            vec![
                Op::Set("c", Value::Int(3)),
                Op::Set("c", Value::Int(4)),
                Op::Remove("c"),
            ],
        ];

        for ops in edits {
            assert_eq!(
                applied::<Yaml>(&marked, &ops),
                format!("\u{feff}{}", applied::<Yaml>(text, &ops))
            );
        }
    }

    let nine = [Op::Set("a", Value::Int(9))];

    assert_eq!(
        applied::<Yaml>("\u{feff}a: 1\nb: 2\n", &nine),
        "\u{feff}a: 9\nb: 2\n"
    );
}

#[test]
fn an_empty_text_with_a_byte_order_mark_is_a_new_mapping() {
    let written = applied::<Yaml>("\u{feff}", &[Op::Set("a", Value::Int(9))]);

    assert_eq!(written, "\u{feff}\na: 9\n");
}

#[test]
fn an_undefined_alias_after_a_byte_order_mark_is_located_as_without_it() {
    for text in ["a: *x\n", "\u{feff}a: *x\n"] {
        let Err(error) = Yaml::open(text) else {
            panic!("{text:?} has an undefined alias");
        };

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{text:?}");
        assert_eq!(error.location(), Location::new(1, 4), "{text:?}");
    }
}
