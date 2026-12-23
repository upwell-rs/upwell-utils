//! Opening a document: what reads as RON opens, and what does not is the reader's error.

use crate::edit::{Document, Edit};
use crate::{FormatErrorKind, Location, Ron};

#[test]
fn a_document_that_does_not_parse_is_a_syntax_error() {
    for text in [
        "(a: \"unclosed)",
        "(a: 1",
        "(a: 1) trailing",
        "#![enable(nonsense)] (a: 1)",
    ] {
        let Err(error) = Ron::open(text) else {
            panic!("{text} is not RON");
        };

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{text}");
        assert!(std::error::Error::source(&error).is_none(), "{text}");
    }
}

#[test]
fn a_document_without_a_value_opens_empty() {
    for text in [
        "",
        " \n",
        "// only a comment",
        "/* a */ #![enable(implicit_some)]",
    ] {
        let document = Ron::open(text).expect("an empty document");

        assert_eq!(document.finish().expect("the text"), text);
    }
}

#[test]
fn a_syntax_error_beside_unit_variant_keys_is_where_ron_finds_it() {
    for (text, column) in [("{Fast: 1, Slow: \"abc}", 17), ("{Fast: 1, Slow 2}", 16)] {
        let Err(error) = Ron::open(text) else {
            panic!("{text} is not RON");
        };

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{text}");
        assert_eq!(error.location(), Location::new(1, column), "{text}");
    }
}

#[test]
fn different_keys_that_read_as_the_same_string_are_a_data_error() {
    for (text, column) in [
        ("{1.0: 1, 1: 2}", None),
        ("{A: 1, \"A\": 2, B: 3}", Some(8)),
        ("{\"A\": 1, B: 3, A: 2}", Some(16)),
        ("{r#A: 1, r#\"A\"#: 2}", Some(10)),
        ("{A: 1, \"\\u{41}\": 2}", Some(8)),
        ("{Some(A): 1, Some(\"A\"): 2}", Some(19)),
        ("{Some(A): 1, \"A\": 2}", None),
        ("(m: [{\"k\": {A: 1, /* */ \"A\": 2}}])", Some(25)),
    ] {
        let Err(error) = Ron::open(text) else {
            panic!("a path cannot tell the keys of {text} apart");
        };

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text}");
        assert_eq!(
            error.reason(),
            Some("two different keys of a map read as the same string"),
            "{text}"
        );

        if let Some(column) = column {
            assert_eq!(error.location(), Location::new(1, column), "{text}");
        }
    }
}

#[test]
fn a_repeat_of_a_key_and_the_same_name_elsewhere_open() {
    for text in [
        "{A: 1, A: 2}",
        "{A: 1, r#A: 2}",
        "{\"A\": 1, \"A\": 2}",
        "{A: 1, B: \"A\"}",
        "{A: {\"A\": 1}, B: {A: 1}}",
        "[{A: 1}, {\"A\": 1}]",
        "{A: \"B\", B: [\"A\", \"B\"]}",
    ] {
        assert!(Ron::open(text).is_ok(), "{text}");
    }
}
