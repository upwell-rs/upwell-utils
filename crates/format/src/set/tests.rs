use super::*;
use crate::FormatErrorKind;

/// A test format sharing the "shared" extension and media type with Beta.
struct Alpha;

impl Format for Alpha {
    const ID: FormatId = FormatId::new("alpha");
    const EXTENSIONS: &'static [&'static str] = &["a", "shared"];
    const MEDIA_TYPES: &'static [&'static str] = &["text/alpha", "text/shared"];
}

/// A test format sharing the "shared" extension and media type with Alpha.
struct Beta;

impl Format for Beta {
    const ID: FormatId = FormatId::new("beta");
    const EXTENSIONS: &'static [&'static str] = &["b", "shared"];
    const MEDIA_TYPES: &'static [&'static str] = &["text/beta", "text/shared"];
}

macro_rules! tagged_format {
    ($name:ident, $tag:literal) => {
        impl Encode<str> for $name {
            fn encode(value: &str) -> Result<Vec<u8>, FormatError> {
                Ok(format!("{}:{value}", $tag).into_bytes())
            }
        }

        impl Decode<String> for $name {
            fn decode(bytes: &[u8]) -> Result<String, FormatError> {
                Ok(format!("{}<{}>", $tag, String::from_utf8_lossy(bytes)))
            }
        }
    };
}

tagged_format!(Alpha, "alpha");
tagged_format!(Beta, "beta");

type Pair = Cons<Alpha, Cons<Beta, Nil>>;

#[test]
fn find_matches_each_key_kind() {
    assert_eq!(Pair::find(Key::Id("beta")), Some(1));
    assert_eq!(Pair::find(Key::Extension("a")), Some(0));
    assert_eq!(Pair::find(Key::MediaType("Text/Beta; q=1")), Some(1));
}

#[test]
fn find_returns_the_first_claimant() {
    assert_eq!(Pair::find(Key::Extension("shared")), Some(0));
    assert_eq!(Pair::find(Key::MediaType("text/shared")), Some(0));
    assert_eq!(<(Beta, Alpha)>::find(Key::Extension("shared")), Some(0));
    assert_eq!(<(Beta, Alpha)>::find(Key::Id("alpha")), Some(1));
}

#[test]
fn find_misses_return_none() {
    assert_eq!(Pair::find(Key::Id("gamma")), None);
    assert_eq!(Pair::find(Key::Extension("A")), None);
    assert_eq!(Nil::find(Key::Id("alpha")), None);
    assert_eq!(Beta::find(Key::Id("alpha")), None);
}

#[test]
fn a_single_format_is_a_set_of_one() {
    assert_eq!(Alpha::LEN, 1);
    assert_eq!(Alpha::find(Key::Extension("a")), Some(0));
    assert_eq!(Alpha::id(0), Some(Alpha::ID));
    assert_eq!(Alpha::id(1), None);
}

#[test]
fn len_and_id_agree_across_shapes() {
    assert_eq!(Nil::LEN, 0);
    assert_eq!(Pair::LEN, 2);
    assert_eq!(<(Alpha, Beta)>::LEN, 2);
    assert_eq!(Pair::id(1), Some(Beta::ID));
    assert_eq!(<(Alpha, Beta)>::id(1), Some(Beta::ID));
    assert_eq!(Pair::id(2), None);
    assert_eq!(<(Alpha, Beta)>::id(2), None);
    assert_eq!(Nil::id(0), None);
}

#[test]
fn encode_and_decode_use_the_format_at_the_index() {
    assert_eq!(
        <Pair as EncodeSet<str>>::encode(1, "x").expect("index 1 is Beta"),
        b"beta:x"
    );
    assert_eq!(
        <(Alpha, Beta) as EncodeSet<str>>::encode(0, "x").expect("index 0 is Alpha"),
        b"alpha:x"
    );
    assert_eq!(
        <Beta as EncodeSet<str>>::encode(0, "x").expect("a single format encodes at index 0"),
        b"beta:x"
    );
    assert_eq!(
        <Pair as DecodeSet<String>>::decode(1, b"y").expect("index 1 is Beta"),
        "beta<y>"
    );
}

#[test]
fn an_out_of_range_index_is_unsupported() {
    let errors = [
        <Pair as EncodeSet<str>>::encode(2, "x").expect_err("index 2 is out of range"),
        <(Alpha, Beta) as EncodeSet<str>>::encode(2, "x").expect_err("index 2 is out of range"),
        <Alpha as EncodeSet<str>>::encode(1, "x").expect_err("index 1 is out of range"),
        <Nil as EncodeSet<str>>::encode(0, "x").expect_err("Nil has no index"),
        <Pair as DecodeSet<String>>::decode(2, b"y").expect_err("index 2 is out of range"),
        <(Alpha, Beta) as DecodeSet<String>>::decode(2, b"y").expect_err("index 2 is out of range"),
        <Alpha as DecodeSet<String>>::decode(1, b"y").expect_err("index 1 is out of range"),
        <Nil as DecodeSet<String>>::decode(0, b"y").expect_err("Nil has no index"),
    ];

    for error in errors {
        assert_eq!(error.kind(), FormatErrorKind::Unsupported);
    }
}
