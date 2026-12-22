use super::*;
use crate::{FormatErrorKind, FormatId};

/// The context a test format reads.
struct Lang(&'static str);

/// The context the dispatch tests pass.
const SV: Lang = Lang("sv");

/// A format that implements only `EncodeWith<str, Lang>`, reading the context.
struct Shout;

impl Format for Shout {
    const ID: FormatId = FormatId::new("shout");
}

impl EncodeWith<str, Lang> for Shout {
    fn encode_with(value: &str, context: &Lang) -> Result<Vec<u8>, FormatError> {
        Ok(format!("{}:{}", context.0, value.to_uppercase()).into_bytes())
    }
}

/// A format that implements `Encode<str>` and so ignores any context.
struct Plain;

impl Format for Plain {
    const ID: FormatId = FormatId::new("plain");
}

impl Encode<str> for Plain {
    fn encode(value: &str) -> Result<Vec<u8>, FormatError> {
        Ok(value.as_bytes().to_vec())
    }
}

/// A tuple set of both test formats.
type Both = (Plain, Shout);

/// A [`Cons`] list of both test formats.
type List = Cons<Plain, Cons<Shout, Nil>>;

#[test]
fn encode_format_ignores_the_context() {
    let with = <Plain as EncodeWith<str, Lang>>::encode_with("hi", &Lang("en"));

    assert_eq!(
        with.expect("the plain format encodes"),
        Plain::encode("hi").expect("the plain format encodes")
    );
}

#[cfg(feature = "json")]
#[test]
fn json_through_encode_with_unit_equals_encode() {
    use crate::Json;

    let value = vec![1, 2, 3];

    let with = <Json as EncodeWith<Vec<i32>, ()>>::encode_with(&value, &());

    assert_eq!(
        with.expect("JSON encodes the list"),
        Json::encode(&value).expect("JSON encodes the list")
    );
}

#[test]
fn context_reaching_format_reads_it() {
    let bytes = <Shout as EncodeWith<str, Lang>>::encode_with("hi", &SV);

    assert_eq!(bytes.expect("the shout format encodes"), b"sv:HI");
}

#[test]
fn set_dispatches_by_index() {
    let first = <Both as EncodeWithSet<str, Lang>>::encode_with(0, "hi", &SV);
    let second = <Both as EncodeWithSet<str, Lang>>::encode_with(1, "hi", &SV);

    assert_eq!(first.expect("index 0 encodes"), b"hi");
    assert_eq!(second.expect("index 1 encodes"), b"sv:HI");
}

#[test]
fn cons_and_single_sets_dispatch_by_index() {
    let listed = <List as EncodeWithSet<str, Lang>>::encode_with(1, "hi", &SV);
    let single = <Shout as EncodeWithSet<str, Lang>>::encode_with(0, "hi", &SV);

    assert_eq!(listed.expect("the list encodes"), b"sv:HI");
    assert_eq!(single.expect("the single set encodes"), b"sv:HI");
}

#[test]
fn out_of_range_index_names_the_first_format() {
    let tuple = <Both as EncodeWithSet<str, Lang>>::encode_with(2, "hi", &SV);
    let list = <List as EncodeWithSet<str, Lang>>::encode_with(2, "hi", &SV);
    let single = <Shout as EncodeWithSet<str, Lang>>::encode_with(1, "hi", &SV);
    let empty = <Nil as EncodeWithSet<str, Lang>>::encode_with(0, "hi", &SV);

    for error in [tuple, list].map(|result| result.expect_err("index 2 is out of range")) {
        assert!(matches!(error.kind(), FormatErrorKind::Unsupported));
        assert_eq!(error.format(), Plain::ID);
    }

    assert_eq!(
        single.expect_err("index 1 is out of range").format(),
        Shout::ID
    );
    assert_eq!(
        empty.expect_err("the empty set has no format").format(),
        FormatId::new("unknown")
    );
}
