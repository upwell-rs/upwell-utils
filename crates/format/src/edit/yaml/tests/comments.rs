//! The comments around a value that spans lines stay when a set replaces it, on the line of the
//! new value, and those inside it go.

use crate::Yaml;
use crate::edit::Value;
use crate::edit::testing::{Op, applied, map, string};

/// Checks that setting `path` of `source` to 9 gives `expected`, with either line break.
fn assert_nine(source: &str, path: &str, expected: &str) {
    let nine = [Op::Set(path, Value::Int(9))];

    assert_eq!(applied::<Yaml>(source, &nine), expected);
    assert_eq!(
        applied::<Yaml>(&source.replace('\n', "\r\n"), &nine),
        expected.replace('\n', "\r\n")
    );
}

#[test]
fn the_comment_after_a_value_that_spans_lines_stays() {
    for value in [
        "[1,\n  2]",
        "plain\n  more",
        "\"x\n  y\"",
        "'x\n\n  # y'",
        "{x: 1, # in\n  y: 2}",
        "[ # in\n  1 ]",
        "!t [1,\n  2]",
        "\n  [1, 2]",
        "\n  x",
        "\n  !t x",
    ] {
        assert_nine(
            &format!("a: {value} # keep\nb: 1\n"),
            "a",
            "a: 9 # keep\nb: 1\n",
        );
        assert_nine(
            &format!("? a # key\n: {value}   # keep\n# more\nb: 1\n"),
            "a",
            "? a # key\n: 9   # keep\n# more\nb: 1\n",
        );
    }

    assert_nine(
        "m:\n  a: [1,\n   2] # keep\n  b: 1\n",
        "m.a",
        "m:\n  a: 9 # keep\n  b: 1\n",
    );
}

#[test]
fn a_comment_right_after_a_value_that_spans_lines_stays() {
    assert_nine("a: \"x\n  y\"#see\nb: 1\n", "a", "a: 9 #see\nb: 1\n");
    assert_nine("a: [1,\n  2]# see\nb: 1\n", "a", "a: 9 # see\nb: 1\n");
}

#[test]
fn the_comments_before_a_value_join_the_one_after_it() {
    let cases = [
        (
            "a: # own\n  [1,\n  2] # keep\nb: 1\n",
            "a: 9 # own # keep\nb: 1\n",
        ),
        (
            "a: # own\n  # why\n  x # keep\nb: 1\n",
            "a: 9 # own # why # keep\nb: 1\n",
        ),
        (
            "a: !t # own\n  x # keep\nb: 1\n",
            "a: 9 # own # keep\nb: 1\n",
        ),
        ("a:\n  # why\n  x\nb: 1\n", "a: 9 # why\nb: 1\n"),
        (
            "a: # own\n  # why\n  | # keep\n  x\n  # y\nb: 1\n",
            "a: 9 # own # why # keep\nb: 1\n",
        ),
        ("a:\n  >- # keep\n  x\n", "a: 9 # keep\n"),
        (
            "{a: # own\n  [1, # in\n  2], b: 1}\n",
            "{a: 9 # own\n, b: 1}\n",
        ),
        (
            "{a: # own\n  [1] # keep\n  , b: 1}\n",
            "{a: 9 # own # keep\n  , b: 1}\n",
        ),
    ];

    for (source, expected) in cases {
        assert_nine(source, "a", expected);
    }
}

#[test]
fn a_comment_inside_a_replaced_value_goes_with_it() {
    assert_nine("a: [1, # in\n  2]\nb: 1\n", "a", "a: 9\nb: 1\n");
    assert_nine(
        "a: # own\n  # first\n  - 1 # in\nb: 1\n",
        "a",
        "a: 9 # own\nb: 1\n",
    );
}

#[test]
fn a_value_that_spans_lines_keeps_the_comment_of_the_one_it_replaces() {
    let set = |value| applied::<Yaml>("a: [1,\n  2] # keep\nb: 1\n", &[Op::Set("a", value)]);

    assert_eq!(
        set(map(vec![("p", Value::Int(1))])),
        "a: # keep\n  p: 1\nb: 1\n"
    );
    assert_eq!(
        set(string("two\nlines")),
        "a: |- # keep\n  two\n  lines\nb: 1\n"
    );
}

/// The last line of the text has no line break.
#[test]
fn the_comment_that_ends_the_text_stays() {
    assert_eq!(
        applied::<Yaml>("a: [1,\n  2] # keep", &[Op::Set("a", Value::Int(9))]),
        "a: 9 # keep"
    );
}
