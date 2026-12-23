//! Which entry a path segment names: the key as `Value` reads it, whatever its type and style.

use crate::edit::testing::{Op, applied, assert_refused, segments, string};
use crate::edit::{Document, Edit, Value};
use crate::{Decode, Yaml};

const REPEATED: &str = "a key on the path occurs more than once in its map";

const ALIAS_KEY: &str = "a map on the path has an alias as a key";

/// `text` with the node at `path` set to `gone`.
fn gone(text: &str, path: &str) -> String {
    applied::<Yaml>(text, &[Op::Set(path, string("gone"))])
}

#[test]
fn a_key_that_is_not_a_string_is_edited_in_place() {
    let cases = [
        (
            "responses:\n  404: missing\n  500: broken\n",
            "responses.404",
            "responses:\n  404: gone\n  500: broken\n",
        ),
        ("404: {a: 1}\n", "404.a", "404: {a: gone}\n"),
        ("404:\n  a: 1 # one\n", "404.a", "404:\n  a: gone # one\n"),
        ("true: a\nb: 1\n", "true", "true: gone\nb: 1\n"),
        ("0x1: a\nb: 1\n", "1", "0x1: gone\nb: 1\n"),
        ("{404: a, b: 1}\n", "404", "{404: gone, b: 1}\n"),
        ("404: a\r\nb: 1\r\n", "404", "404: gone\r\nb: 1\r\n"),
        ("? 404\n: a\nb: 1\n", "404", "? 404\n: gone\nb: 1\n"),
        ("\"\\x61\": 1\nb: 1\n", "a", "\"\\x61\": gone\nb: 1\n"),
    ];

    for (source, path, expected) in cases {
        let written = gone(source, path);

        assert_eq!(written, expected);
        assert!(<Yaml as Decode<Value>>::decode(written.as_bytes()).is_ok());
    }
}

#[test]
fn a_float_key_is_named_as_value_reads_it() {
    let source = "1.0: a\nb: 1\n";
    let Value::Map(entries) = Yaml::decode(source.as_bytes()).expect("the text is YAML") else {
        panic!("the root is a map");
    };
    let mut document = Yaml::open(source).expect("the fixture opens");

    document
        .set(&[entries[0].0.as_str()], &string("gone"))
        .expect("the set applies");

    assert_eq!(
        document.finish().expect("the document writes"),
        "1.0: gone\nb: 1\n"
    );
}

#[test]
fn a_key_that_is_not_a_string_is_removed() {
    for source in ["1: a\nb: 1\n", "0x1: a\nb: 1\n", "'1': a\nb: 1\n"] {
        assert_eq!(applied::<Yaml>(source, &[Op::Remove("1")]), "b: 1\n");
    }

    assert_eq!(
        applied::<Yaml>("m:\n  404: a # x\n  b: 1\n", &[Op::Remove("m.404")]),
        "m:\n  b: 1\n"
    );
}

#[test]
fn keys_of_different_types_that_read_alike_are_repeated() {
    for source in ["1: a\n'1': b\n", "1: a\n0x1: b\n", "{1: a, \"1\": b}\n"] {
        assert_refused::<Yaml>(source, "1", REPEATED);
        assert_refused::<Yaml>(source, "1.x", REPEATED);
    }
}

#[test]
fn a_map_with_an_alias_key_is_not_edited_and_the_rest_is() {
    let source = "x: &k a\nm:\n  a: 1\n  *k : 2\nz: 1\n";

    assert_refused::<Yaml>("x: &k a\na: 1\n*k : 2\n", "a", ALIAS_KEY);
    assert_refused::<Yaml>("x: &k a\na: 1\n*k : 2\n", "new.y", ALIAS_KEY);
    assert_refused::<Yaml>(source, "m.a", ALIAS_KEY);

    assert_eq!(gone(source, "z"), source.replace("z: 1", "z: gone"));
}

/// A block scalar on the line below its key, whose first line looks like an alias.
#[test]
fn a_block_scalar_line_that_looks_like_an_alias_opens() {
    for (source, path) in [
        ("a:\n  |\n  * item\n  * two\nb: 1\n", "b"),
        ("a:\n  >-\n  * item\n  *two\nb: 1\n", "b"),
        ("a: &n\n  |\n  * i\nb: 1\n", "b"),
        ("a: &n\n  |\n  * i\n", "b"),
    ] {
        let mut document = Yaml::open(source).expect("valid YAML");

        document
            .set(&segments(path), &Value::Int(2))
            .expect("the set applies");

        assert_eq!(
            document.finish().expect("the document writes"),
            format!("{}b: 2\n", source.trim_end_matches("b: 1\n"))
        );
    }
}
