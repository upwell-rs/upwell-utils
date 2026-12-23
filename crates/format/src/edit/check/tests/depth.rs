//! How deep an edit of each text format may nest: as deep as its reader follows, and no deeper.

use crate::edit::{Document, Edit, Rewrite, Value};
use crate::formats::testing::on_stack;
use crate::{Decode, FormatErrorKind};

/// `levels` sequences, one inside the other, around an integer.
fn nested(levels: usize) -> Value {
    (0..levels).fold(Value::Int(1), |inner, _| Value::Seq(vec![inner]))
}

/// Checks that `open`'s editor writes what `F` reads down to `deepest` levels, through the path
/// and through the value, and refuses one level more and stays unchanged.
fn assert_depth<F, D>(deepest: usize, open: impl Fn() -> D)
where
    F: Decode<Value>,
    D: Document,
{
    let decodes = |document: D| {
        let text = document.finish().expect("the document writes");

        F::decode(text.as_bytes()).expect("the format reads the edited text")
    };

    for (keys, levels) in [(deepest, 0), (1, deepest - 1), (deepest - 9, 9)] {
        let mut document = open();

        document
            .set(&vec!["a"; keys], &nested(levels))
            .expect("the format reads this depth");
        decodes(document);
    }

    for (keys, levels) in [(deepest + 1, 0), (1, deepest), (deepest - 9, 10)] {
        let path = vec!["a"; keys];
        let mut document = open();

        document.set(&["kept"], &Value::Int(1)).expect("a key");

        let error = document
            .set(&path, &nested(levels))
            .expect_err("the format does not read this depth");
        let named = error.path().expect("the error names the path");

        assert_eq!(error.kind(), FormatErrorKind::Data);
        assert!(named.starts_with(&path.join(".")), "{named}");
        assert_eq!(
            error.reason(),
            Some("the edit is nested deeper than the format reads")
        );
        assert_eq!(
            decodes(document),
            Value::Map(vec![("kept".to_string(), Value::Int(1))])
        );
    }
}

/// [`assert_depth`] for the editor of `$format` and for its whole-document rewrite, behind
/// `$feature`. The parsers recurse, and an unoptimized build needs more stack than a test thread
/// has.
macro_rules! depth_tests {
    ($($name:ident: $feature:literal, $format:ty, $writer:ty, $deepest:literal;)+) => {
        $(
            #[cfg(feature = $feature)]
            #[test]
            fn $name() {
                let checks = || {
                    assert_depth::<$format, _>($deepest, || {
                        <$format>::open("").expect("an empty document")
                    });
                    assert_depth::<$format, _>($deepest, || {
                        Rewrite::<$format, $writer>::open("").expect("an empty document")
                    });
                };

                on_stack(32 << 20, checks);
            }
        )+
    };
}

depth_tests! {
    json_is_never_nested_deeper_than_it_reads:
        "json", crate::Json, crate::Pretty<crate::Json>, 127;
    sonic_json_is_never_nested_deeper_than_it_reads:
        "sonic-rs", crate::SonicJson, crate::Pretty<crate::SonicJson>, 254;
    json5_is_never_nested_deeper_than_it_reads: "json5", crate::Json5, crate::Json5, 128;
    yaml_is_never_nested_deeper_than_it_reads:
        "yaml", crate::Yaml, crate::Pretty<crate::Yaml>, 128;
    ron_is_never_nested_deeper_than_it_reads:
        "ron", crate::Ron, crate::Pretty<crate::Ron>, 64;
    toml_is_never_nested_deeper_than_it_reads:
        "toml", crate::Toml, crate::Pretty<crate::Toml>, 80;
}
