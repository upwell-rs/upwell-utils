//! A map set onto a table, an array of tables or an inline table merges into it key by key.

use super::support::edited;
use crate::edit::Value;
use crate::edit::testing::{Op, map};

#[test]
fn a_table_set_to_a_map_merges_into_it_and_keeps_the_comments_of_what_it_keeps() {
    let written = edited(
        "[a]\nx=1  # port\ny=2\n",
        vec![Op::Set("a", map(vec![("x", Value::Int(2))]))],
    );

    assert_eq!(written, "[a]\nx=2  # port\n");
}

#[test]
fn a_table_set_to_a_map_merges_into_its_sub_tables_too() {
    let source = "[a]\nx = 1\n\n# about b\n[a.b]\ny = 1  # y\nz = 2\n\n# about c\n[a.c]\nw = 1\n";
    let a = map(vec![
        ("x", Value::Int(1)),
        ("b", map(vec![("y", Value::Int(3)), ("n", Value::Int(4))])),
    ]);

    let written = edited(source, vec![Op::Set("a", a)]);

    assert_eq!(
        written,
        "[a]\nx = 1\n\n# about b\n[a.b]\ny = 3  # y\nn = 4\n"
    );
}

#[test]
fn a_dotted_table_set_to_a_map_merges_into_it() {
    let b = map(vec![("c", Value::Int(3)), ("e", Value::Int(4))]);

    let written = edited("b.c = 1  # c\nb.d = 2\n", vec![Op::Set("b", b)]);

    assert_eq!(written, "b.c = 3  # c\nb.e = 4\n");
}

/// An array of tables whose tables both have comments of their own.
const SERVERS: &str =
    "# servers\n[[s]]\nu = 1  # one\nv = 1\n\n# two\n[[s]]\nu = 2  # second\n[t]\n";

#[test]
fn an_array_of_tables_set_to_fewer_tables_merges_the_ones_it_keeps() {
    let servers = Value::Seq(vec![map(vec![("u", Value::Int(5))])]);

    let written = edited(SERVERS, vec![Op::Set("s", servers)]);

    assert_eq!(written, "# servers\n[[s]]\nu = 5  # one\n[t]\n");
}

#[test]
fn an_array_of_tables_set_to_more_tables_merges_the_ones_it_has_and_adds_the_rest() {
    let servers = Value::Seq(vec![
        map(vec![("u", Value::Int(1)), ("v", Value::Int(1))]),
        map(vec![("u", Value::Int(7))]),
        map(vec![("u", Value::Int(3))]),
    ]);

    let written = edited(SERVERS, vec![Op::Set("s", servers)]);

    assert_eq!(
        written,
        "# servers\n[[s]]\nu = 1  # one\nv = 1\n\n# two\n[[s]]\nu = 7  # second\n\n[[s]]\nu = 3\n[t]\n"
    );
}

#[test]
fn an_inline_table_set_to_a_map_merges_into_it() {
    let written = edited(
        "t = { a = 1, b = 2 }\n",
        vec![Op::Set("t", map(vec![("a", Value::Int(3))]))],
    );

    assert_eq!(written, "t = { a = 3 }\n");
}

#[test]
fn a_map_that_empties_a_dotted_inline_key_writes_it_as_an_empty_table() {
    let emptied = || map(vec![("a", map(vec![]))]);
    let both = map(vec![("a", map(vec![])), ("c", Value::Int(2))]);
    let deep = map(vec![(
        "x",
        map(vec![
            ("a", map(vec![("b", map(vec![]))])),
            ("d", Value::Int(1)),
        ]),
    )]);

    assert_eq!(
        edited("x = { a.b = 1, c = 2 }\n", vec![Op::Set("x", both)]),
        "x = { a = {}, c = 2 }\n"
    );
    assert_eq!(
        edited("x = { a.b = 1 }\n", vec![Op::Set("x", emptied())]),
        "x = { a = {} }\n"
    );
    assert_eq!(
        edited("[t]\nx = { a.b.c = 1, d = 1 }\n", vec![Op::Set("t", deep)]),
        "[t]\nx = { a.b = {}, d = 1 }\n"
    );
}

#[test]
fn removing_the_last_key_of_a_dotted_inline_table_writes_it_as_an_empty_table() {
    let written = edited("x = { a.b = 1, c = 2 }\n", vec![Op::Remove("x.a.b")]);

    assert_eq!(written, "x = { a = {}, c = 2 }\n");
}
