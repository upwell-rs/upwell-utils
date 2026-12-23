//! Adding a key to an inline table and removing it again: every comment that was there stays,
//! since the new key goes above the free ones and never owns them.

use super::support::{edited, tree, value_at};
use crate::edit::Value;
use crate::edit::testing::{Op, segments};

/// What a gap of a generated table holds: nothing, spaces, line breaks, and comments (`#`) on
/// the line before the gap, on lines of their own, and around blank lines.
const GAPS: [&str; 8] = [
    "",
    " ",
    "\n  ",
    " #\n  ",
    "\n  #\n  ",
    "\n\n  #\n  #\n\n  ",
    " #\n\n  #\n  ",
    "\n  #\n\n\n  #\n",
];

/// The tables the gaps (`_`) are filled in: none, one or more entries, dotted and nested ones,
/// with and without a trailing comma. Each names the tables a key is added to.
const TABLES: [(&str, &[&str]); 6] = [
    ("x = {_}\n", &["x"]),
    ("x = {_a = 1_}\n", &["x"]),
    ("x = {_a = 1_,_}\n", &["x"]),
    ("x = {_a.b = 1_,_c = 2_,_a.d = 3_}\n", &["x", "x.a"]),
    ("x = {_a.b = 1_,_c = {_}_,_}\n", &["x", "x.a", "x.c"]),
    (
        "x = {_a = {_b.c = 1_,_d = [ # in\n 1 ]_}_}\n",
        &["x", "x.a", "x.a.b"],
    ),
];

/// The comments of `text`, in their order.
fn comments(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.split_once('#'))
        .map(|(_, comment)| comment)
        .collect()
}

/// `table` with its gaps filled from [`GAPS`] as `seed` picks them, and its comments numbered.
fn filled(table: &str, seed: &mut u64) -> String {
    let mut text = String::new();
    let mut count = 0;

    for part in table.split_inclusive('_') {
        text.push_str(part.trim_end_matches('_'));

        if part.ends_with('_') {
            *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);

            for piece in GAPS[(*seed >> 61) as usize].split_inclusive('#') {
                text.push_str(piece);

                if piece.ends_with('#') {
                    count += 1;
                    text.push_str(&count.to_string());
                }
            }
        }
    }

    text
}

#[test]
fn a_key_added_and_removed_leaves_the_table_as_it_was() {
    let cases = [
        (
            "x = {\n  a = 1\n  # free\n}\n",
            "x.b",
            "x = {\n  a = 1,\n  b = 2\n  # free\n}\n",
        ),
        (
            "x = {\n  a = 1 # one\n\n  # f1\n\n  # f2\n}\n",
            "x.b",
            "x = {\n  a = 1, # one\n  b = 2\n\n  # f1\n\n  # f2\n}\n",
        ),
        (
            "x = {\n  a = 1\n  # f1\n  , # one\n  # f2\n}\n",
            "x.b",
            "x = {\n  a = 1\n  # f1\n  , # one\n  b = 2,\n  # f2\n}\n",
        ),
        (
            "x = {\n  a.b = 1\n  # free\n}\n",
            "x.a.c",
            "x = {\n  a.b = 1,\n  a.c = 2\n  # free\n}\n",
        ),
        (
            "x = {\n  # free\n}\n",
            "x.b",
            "x = {\n  b = 2\n  # free\n}\n",
        ),
        (
            "x = { # head\n\n  # free\n}\n",
            "x.b",
            "x = { # head\n  b = 2\n\n  # free\n}\n",
        ),
    ];

    for (source, path, expected) in cases {
        for line_break in ["\n", "\r\n"] {
            let source = source.replace('\n', line_break);
            let added = edited(&source, vec![Op::Set(path, Value::Int(2))]);

            assert_eq!(added, expected.replace('\n', line_break));
            assert_eq!(edited(&added, vec![Op::Remove(path)]), source);
        }
    }
}

#[test]
fn a_key_a_merge_adds_does_not_take_a_comment_with_it() {
    let source = "x = {\n  a = 1\n  # free\n}\n";
    let new = Value::Map(vec![("b".to_string(), Value::Int(2))]);

    assert_eq!(
        edited(source, vec![Op::Set("x", new.clone())]),
        "x = {\n  b = 2\n  # free\n}\n"
    );
    assert_eq!(
        edited(source, vec![Op::Set("x", new), Op::Remove("x.b")]),
        "x = {\n  # free\n}\n"
    );
}

/// Every generated table, with a key added to each of its tables by a set of the key or of the
/// whole table, and the key removed again.
#[test]
fn adding_and_removing_a_key_keeps_every_comment() {
    let mut seed = 523;

    for (table, parents) in TABLES {
        for round in 0..200 {
            let source = filled(table, &mut seed);
            let source = match round % 2 {
                0 => source,
                _ => source.replace('\n', "\r\n"),
            };

            for parent in parents {
                let path = format!("{parent}.new");
                let Value::Map(mut merged) = value_at(&source, &segments(parent)) else {
                    panic!("{parent} is a table");
                };

                merged.push(("new".to_string(), Value::Int(2)));

                for set in [
                    Op::Set(&path, Value::Int(2)),
                    Op::Set(parent, Value::Map(merged)),
                ] {
                    let added = edited(&source, vec![set]);
                    let removed = edited(&added, vec![Op::Remove(&path)]);

                    assert_eq!(comments(&added), comments(&source), "{source}\n{added}");
                    assert_eq!(comments(&removed), comments(&source), "{source}\n{added}");
                    assert_eq!(tree(&removed), tree(&source), "{source}\n{added}");
                }
            }
        }
    }
}
