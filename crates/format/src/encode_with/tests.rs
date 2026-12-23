use super::*;
use crate::{FormatErrorKind, FormatId};

/// The context a test format reads.
struct Lang(&'static str);

/// A format that implements only `EncodeWith<String, Lang>`, reading the context.
struct Shout;

impl Format for Shout {
    const ID: FormatId = FormatId::new("shout");
}

impl EncodeWith<String, Lang> for Shout {
    fn encode_with(value: &String, context: &Lang) -> Result<Vec<u8>, FormatError> {
        Ok(format!("{}:{}", context.0, value.to_uppercase()).into_bytes())
    }
}

/// A format that implements `Encode<String>` and so ignores any context.
struct Plain;

impl Format for Plain {
    const ID: FormatId = FormatId::new("plain");
}

impl Encode<String> for Plain {
    fn encode(value: &String) -> Result<Vec<u8>, FormatError> {
        Ok(value.clone().into_bytes())
    }
}

#[test]
fn encode_format_ignores_the_context() {
    let value = "hi".to_owned();

    let with = <Plain as EncodeWith<String, Lang>>::encode_with(&value, &Lang("en"));

    assert_eq!(with.unwrap(), Plain::encode(&value).unwrap());
}

#[cfg(feature = "json")]
#[test]
fn json_through_encode_with_unit_equals_encode() {
    use crate::Json;

    let value = vec![1, 2, 3];

    let with = <Json as EncodeWith<Vec<i32>, ()>>::encode_with(&value, &());

    assert_eq!(with.unwrap(), Json::encode(&value).unwrap());
}

#[test]
fn context_reaching_format_reads_it() {
    let bytes = <Shout as EncodeWith<String, Lang>>::encode_with(&"hi".to_owned(), &Lang("sv"));

    assert_eq!(bytes.unwrap(), b"sv:HI");
}

#[test]
fn set_dispatches_by_index() {
    type Both = (Plain, Shout);
    let value = "hi".to_owned();
    let context = Lang("sv");

    let first = <Both as EncodeWithSet<String, Lang>>::encode_with(0, &value, &context);
    let second = <Both as EncodeWithSet<String, Lang>>::encode_with(1, &value, &context);

    assert_eq!(first.unwrap(), b"hi");
    assert_eq!(second.unwrap(), b"sv:HI");
}

#[test]
fn cons_and_single_sets_dispatch_by_index() {
    type List = Cons<Plain, Cons<Shout, Nil>>;
    let value = "hi".to_owned();
    let context = Lang("sv");

    let listed = <List as EncodeWithSet<String, Lang>>::encode_with(1, &value, &context);
    let single = <Shout as EncodeWithSet<String, Lang>>::encode_with(0, &value, &context);

    assert_eq!(listed.unwrap(), b"sv:HI");
    assert_eq!(single.unwrap(), b"sv:HI");
}

#[test]
fn out_of_range_index_names_the_first_format() {
    type Both = (Plain, Shout);
    type List = Cons<Plain, Cons<Shout, Nil>>;
    let value = "hi".to_owned();
    let context = Lang("sv");

    let tuple = <Both as EncodeWithSet<String, Lang>>::encode_with(2, &value, &context);
    let list = <List as EncodeWithSet<String, Lang>>::encode_with(2, &value, &context);
    let single = <Shout as EncodeWithSet<String, Lang>>::encode_with(1, &value, &context);
    let empty = <Nil as EncodeWithSet<String, Lang>>::encode_with(0, &value, &context);

    for error in [tuple, list].map(Result::unwrap_err) {
        assert!(matches!(error.kind(), FormatErrorKind::Unsupported));
        assert_eq!(error.format(), Plain::ID);
    }
    assert_eq!(single.unwrap_err().format(), Shout::ID);
    assert_eq!(empty.unwrap_err().format(), FormatId::new("unknown"));
}
