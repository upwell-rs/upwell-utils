//! Edits inside inline tables: only the entry an edit names changes, whatever the order of the
//! dotted keys, and no comment of another entry is lost.

use super::support::{edited, tree, value_at};
use crate::edit::testing::{Op, map};
use crate::edit::{Document, Edit, Value};
use crate::{Decode, Toml};

/// Inline tables whose every comment names the entry it is about (`#a.b`), or `#free`:
/// interleaved and deep dotted keys, nested tables, commas on their own line, comments before and
/// after commas, blank lines, trailing commas, empty tables and quoted keys.
const TAGGED: [&str; 8] = [
    "x = {\n  a.b = 1, #a.b\n  c = 2, #c\n  a.d = 3 #a.d\n}\n",
    "x = {\n  a.b = 1 #a.b\n  , c = 2 #c\n  , a.d = 3,\n  #free end\n}\n",
    "x = { #free head\n\n  #a about\n  a = 1,\n  #free\n\n  #b.c.d about\n  b.c.d = { m = 1, n.o = 2 }, #b.c.d\n  #free\n\n  b.e = {}, c = [ #c\n    1, #c\n  ], #c\n}\n",
    "x = {\n  a = {\n    #a.b about\n    b.c = 1, #a.b.c\n\n    #a free\n\n    d = 2, #a.d\n  }, #a\n  b = \"# , }\", #b\n}\n",
    "x = { a.b.c = 1, d = 2, a.e = 3, a.b.f = 4 }\n",
    "x = {a . \"p q\"=1,b=2 , a.c = {}, }\n",
    "x = {\n  #free\n\n  a.b = 1, #a.b\n  a.c = 2, #a.c\n  d = 3, #d\n}\n",
    "x = {\n  a.b = 1 #a.b\n  #free 1\n  , c = 2\n\n  #free 2\n  #free 3\n  , #c\n  a.d = 3 #a.d\n  #free 4\n ,\n}\n",
];

/// The comments of `text` that are about no node at or below `path`.
fn others(text: &str, path: &[String]) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.rsplit_once('#'))
        .map(|(_, comment)| comment.trim_end().to_string())
        .filter(|comment| {
            let keys: Vec<&str> = comment
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .split('.')
                .collect();

            !comment.ends_with('}')
                && !keys.starts_with(&path.iter().map(String::as_str).collect::<Vec<_>>())
        })
        .collect()
}

/// The path of every node below `value`, parents first.
fn paths(value: &Value, at: &[String]) -> Vec<Vec<String>> {
    let Value::Map(entries) = value else {
        return Vec::new();
    };

    entries
        .iter()
        .flat_map(|(key, value)| {
            let path: Vec<String> = at.iter().cloned().chain([key.clone()]).collect();
            let below = paths(value, &path);

            [path].into_iter().chain(below)
        })
        .collect()
}

/// `text` as the plain tree its reader gives.
fn read(text: &str) -> Value {
    Toml::decode(text.as_bytes()).expect("the text is TOML")
}

/// `text` read, with the node at `path` set to `value`, or removed.
fn expected(text: &str, path: &[&str], value: Option<&Value>) -> ::toml::Table {
    let mut value_tree = read(text);

    match value {
        Some(value) => {
            crate::edit::tree::set(&mut value_tree, path, value.clone()).expect("a map holds it");
        }
        None => assert!(crate::edit::tree::remove(&mut value_tree, path)),
    }

    ::toml::Table::try_from(&value_tree).expect("the tree is a table")
}

#[test]
fn removing_an_entry_keeps_the_comments_of_the_others() {
    let cases = [
        (
            "x = {\n  a.b = 1,\n  c = 2,\n  a.d = 3 # keep\n}\n",
            "x = {\n  a.b = 1,\n  a.d = 3 # keep\n}\n",
        ),
        (
            "x = {\n  a.b = 1 # one\n  , c = 2\n}\n",
            "x = {\n  a.b = 1 # one\n}\n",
        ),
        (
            "x = {\n  a = 1 # one\n  , c = 2\n}\n",
            "x = {\n  a = 1 # one\n}\n",
        ),
        (
            "x = {\n  a = 1, # one\n  c = 2, # two\n  b = 3, # three\n}\n",
            "x = {\n  a = 1, # one\n  b = 3, # three\n}\n",
        ),
        (
            "x = { a = 1, # one\n  c = 2, b = 3 }\n",
            "x = { a = 1, # one\n  b = 3 }\n",
        ),
    ];

    for (source, expected) in cases {
        let crlf = source.replace('\n', "\r\n");

        assert_eq!(edited(source, vec![Op::Remove("x.c")]), expected);
        assert_eq!(
            edited(&crlf, vec![Op::Remove("x.c")]),
            expected.replace('\n', "\r\n")
        );
    }
}

#[test]
fn interleaved_dotted_keys_keep_their_order_and_the_space_before_the_brace() {
    let source = "x = { a.b = 1, c = 2, a.d = 3 }\n";
    let nine = || Value::Int(9);

    assert_eq!(
        edited(source, vec![Op::Set("x.e", nine())]),
        "x = { a.b = 1, c = 2, a.d = 3, e = 9 }\n"
    );
    assert_eq!(
        edited(source, vec![Op::Remove("x.c")]),
        "x = { a.b = 1, a.d = 3 }\n"
    );
    assert_eq!(
        edited(source, vec![Op::Set("x.a", nine())]),
        "x = { a = 9, c = 2 }\n"
    );
    assert_eq!(
        edited(source, vec![Op::Set("x.a.e", nine())]),
        "x = { a.b = 1, c = 2, a.d = 3, a.e = 9 }\n"
    );
    assert_eq!(
        edited(source, vec![Op::Set("x.a", map(vec![("d", nine())]))]),
        "x = { c = 2, a.d = 9 }\n"
    );
}

#[test]
fn a_dotted_table_set_to_a_value_is_replaced_in_place() {
    let two = || vec![Op::Set("x.a", Value::Int(2))];

    assert_eq!(edited("x = { a.b = 1 }\n", two()), "x = { a = 2 }\n");
    assert_eq!(edited("x = {a.b.c=1,d=1}\n", two()), "x = {a=2,d=1}\n");
    assert_eq!(
        edited("x = {\n  a.b = 1, # one\n  c = 2,\n}\n", two()),
        "x = {\n  a = 2, # one\n  c = 2,\n}\n"
    );
}

#[test]
fn an_emptied_table_stays_a_table() {
    let cases = [
        ("x = { a = 1 }\n", "x.a", "x = {}\n"),
        ("x = { a = 1, }\n", "x.a", "x = {}\n"),
        (
            "x = { a.b = 1, c = 2 }\n",
            "x.a.b",
            "x = { a = {}, c = 2 }\n",
        ),
        ("x = { a.b.c = 1 }\n", "x.a.b.c", "x = { a.b = {} }\n"),
        ("x = { a = { b = 1 } }\n", "x.a.b", "x = { a = {} }\n"),
    ];

    for (source, path, expected) in cases {
        assert_eq!(edited(source, vec![Op::Remove(path)]), expected);
    }
}

#[test]
fn a_key_is_added_to_an_empty_table_and_after_the_last_line_of_another() {
    let two = |path| vec![Op::Set(path, Value::Int(2))];

    assert_eq!(edited("x = {}\n", two("x.a.b")), "x = { a = { b = 2 } }\n");
    assert_eq!(
        edited("x = {\n  a = 1 # one\n}\n", two("x.b")),
        "x = {\n  a = 1, # one\n  b = 2\n}\n"
    );
    assert_eq!(
        edited("x = {\n  a = 1, # one\n}\n", two("x.b")),
        "x = {\n  a = 1, # one\n  b = 2,\n}\n"
    );
}

/// Every node of every table set, removed, and set to a new map: the text reads as the old tree
/// with that change, and every comment about another node stays, in its order.
#[test]
fn an_edit_changes_only_the_node_it_names() {
    let values = [
        Value::Int(7),
        map(vec![("new", Value::Int(1)), ("b", map(vec![]))]),
    ];

    for source in TAGGED
        .iter()
        .flat_map(|source| [source.to_string(), source.replace('\n', "\r\n")])
    {
        let table = value_at(&source, &["x"]);

        for path in paths(&table, &[]) {
            let full: Vec<&str> = ["x"]
                .into_iter()
                .chain(path.iter().map(String::as_str))
                .collect();
            let changes = [None].into_iter().chain(values.iter().map(Some));

            for change in changes {
                let mut document = Toml::open(&source).expect("the fixture opens");

                match change {
                    Some(value) => document.set(&full, value).expect("the set applies"),
                    None => assert!(document.remove(&full).expect("the remove applies")),
                }

                let written = document.finish().expect("the document writes");

                assert_eq!(
                    tree(&written),
                    expected(&source, &full, change),
                    "{full:?} of {source}:\n{written}"
                );
                assert_eq!(
                    others(&written, &path),
                    others(&source, &path),
                    "{full:?} of {source}:\n{written}"
                );
            }
        }
    }
}

/// A comment on a line of its own between an entry's value and its comma is not the entry's.
#[test]
fn removing_an_entry_keeps_the_comments_below_it_before_its_comma() {
    let cases = [
        (
            "x = {\n  b = 1,\n  a = 1 # one\n  # free\n  , c = 2\n}\n",
            "x = {\n  b = 1,\n  # free\n\n  c = 2\n}\n",
        ),
        (
            "x = {b=1 ,\n  a=1 # two\n  # three\n ,\n}\n",
            "x = {b=1 ,\n  # three\n}\n",
        ),
        (
            "x = {\n  a = 1\n  # f1 # x\n\n  # f2\n  , # about a\n  c = 2\n}\n",
            "x = {\n  # f1 # x\n\n  # f2\n\n  c = 2\n}\n",
        ),
        (
            "x = {\n  b = 1,\n\n  # about a\n  a = 1 # one\n  # free\n  , c = 2\n}\n",
            "x = {\n  b = 1,\n\n  # free\n\n  c = 2\n}\n",
        ),
        (
            "x = {\n  a = 1\n  # free\n\n  , # one\n  c = 2\n}\n",
            "x = {\n  # free\n\n  c = 2\n}\n",
        ),
        (
            "x = {\n  a = 1\n  # free\n\n  , c = 2\n}\n",
            "x = {\n  # free\n\n  c = 2\n}\n",
        ),
        ("x = { a = 1\n  # free\n  ,}\n", "x = {\n  # free\n  }\n"),
    ];

    for (source, expected) in cases {
        let crlf = source.replace('\n', "\r\n");

        assert_eq!(edited(source, vec![Op::Remove("x.a")]), expected);
        assert_eq!(
            edited(&crlf, vec![Op::Remove("x.a")]),
            expected.replace('\n', "\r\n")
        );
    }
}

#[test]
fn a_kept_comment_does_not_go_with_the_next_entry() {
    let source = "x = {\n  a = 1\n  # free\n  , b = 2, c = 3\n}\n";

    assert_eq!(
        edited(source, vec![Op::Remove("x.a"), Op::Remove("x.b")]),
        "x = {\n  # free\n\n  c = 3\n}\n"
    );
}

#[test]
fn a_set_that_removes_entries_keeps_the_comments_below_them() {
    let source = "x = {\n  a.b = 1,\n  a.c = 2 # two\n  # free\n  , d = 3\n}\n";
    let merged = map(vec![("b", Value::Int(1))]);

    assert_eq!(
        edited(source, vec![Op::Set("x.a", Value::Int(9))]),
        "x = {\n  a = 9,\n  # free\n\n  d = 3\n}\n"
    );
    assert_eq!(
        edited(source, vec![Op::Set("x.a", merged)]),
        "x = {\n  a.b = 1,\n  # free\n\n  d = 3\n}\n"
    );
}
