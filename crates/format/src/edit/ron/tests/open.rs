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
