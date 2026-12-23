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
fn find_reader_matches_each_key_kind() {
    assert_eq!(Pair::find_reader(Key::Id("beta")), Some(1));
    assert_eq!(Pair::find_reader(Key::Extension("a")), Some(0));
    assert_eq!(Pair::find_reader(Key::MediaType("Text/Beta; q=1")), Some(1));
}

#[test]
fn find_reader_returns_the_first_claimant() {
    assert_eq!(Pair::find_reader(Key::Extension("shared")), Some(0));
    assert_eq!(Pair::find_reader(Key::MediaType("text/shared")), Some(0));
    assert_eq!(
        <(Beta, Alpha)>::find_reader(Key::Extension("shared")),
        Some(0)
    );
    assert_eq!(<(Beta, Alpha)>::find_reader(Key::Id("alpha")), Some(1));
}

#[test]
fn find_reader_misses_return_none() {
    assert_eq!(Pair::find_reader(Key::Id("gamma")), None);
    assert_eq!(Pair::find_reader(Key::Extension("A")), None);
    assert_eq!(Nil::find_reader(Key::Id("alpha")), None);
    assert_eq!(Beta::find_reader(Key::Id("alpha")), None);
}

#[test]
fn a_single_format_is_a_set_of_one() {
    assert_eq!(Alpha::LEN, 1);
    assert_eq!(Alpha::find_reader(Key::Extension("a")), Some(0));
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

/// A lenient test format claiming the names of JSON.
struct Loose;

impl Format for Loose {
    const ID: FormatId = FormatId::new("loose");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
    const LENIENT: bool = true;
}

/// A strict test format claiming the names of JSON.
struct Strict;

impl Format for Strict {
    const ID: FormatId = FormatId::new("strict");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
}

#[test]
fn a_reader_prefers_a_lenient_format_and_a_writer_a_strict_one() {
    let key = Key::Extension("json");

    assert_eq!(<(Loose, Strict)>::find_reader(key), Some(0));
    assert_eq!(<(Loose, Strict)>::find_writer(key), Some(1));
    assert_eq!(<(Strict, Loose)>::find_reader(key), Some(1));
    assert_eq!(<(Strict, Loose)>::find_writer(key), Some(0));
    assert_eq!(<Cons<Strict, Cons<Loose, Nil>>>::find_reader(key), Some(1));
}

#[test]
fn a_lookup_falls_back_to_the_only_claimant() {
    assert_eq!(Loose::find_writer(Key::Extension("json")), Some(0));
    assert_eq!(Strict::find_reader(Key::Id("strict")), Some(0));
    assert_eq!(<(Loose, Strict)>::find_writer(Key::Id("loose")), Some(0));
    assert_eq!(<(Loose, Strict)>::find_reader(Key::Id("gamma")), None);
    assert_eq!(<(Loose, Strict)>::find_writer(Key::Id("gamma")), None);
}

#[test]
fn per_index_names_and_flags_follow_the_set() {
    assert_eq!(Pair::extensions(1), Beta::EXTENSIONS);
    assert_eq!(<(Alpha, Beta)>::media_types(0), Alpha::MEDIA_TYPES);
    assert_eq!(Beta::extensions(0), Beta::EXTENSIONS);
    assert!(Beta::extensions(1).is_empty());
    assert!(Nil::media_types(0).is_empty());
    assert_eq!(Pair::limits(1), Some(Limits::ANY));
    assert_eq!(<(Alpha, Beta)>::limits(2), None);
    assert_eq!(Nil::limits(0), None);
    assert!(<(Alpha, Loose)>::lenient(1));
    assert!(!<(Alpha, Loose)>::lenient(0));
    assert!(!<(Alpha, Loose)>::lenient(2));
    assert!(Pair::extensions(2).is_empty());
}

#[test]
fn negotiate_prefers_a_strict_format_then_the_earlier_one() {
    let json = Some("application/json");

    assert_eq!(<(Loose, Strict)>::negotiate(json), Some(1));
    assert_eq!(<(Strict, Loose)>::negotiate(json), Some(0));
    assert_eq!(<(Loose, Strict)>::negotiate(None), Some(1));
    assert_eq!(<(Alpha, Beta)>::negotiate(Some("text/shared")), Some(0));
    assert_eq!(
        <(Alpha, Beta)>::negotiate(Some("text/*;q=0.5, text/beta")),
        Some(1)
    );
    assert_eq!(Loose::negotiate(None), Some(0));
    assert_eq!(Nil::negotiate(None), None);
    assert_eq!(Pair::negotiate(Some("image/png")), None);
}

#[cfg(all(feature = "json", feature = "yaml"))]
#[test]
fn negotiate_finds_no_real_format_for_a_text_wildcard() {
    use crate::{Json, Yaml};

    assert_eq!(<(Json, Yaml)>::negotiate(Some("text/*")), None);
}

#[cfg(all(feature = "json", feature = "yaml"))]
#[test]
fn negotiate_honours_weights_over_real_formats() {
    use crate::{Json, Yaml};

    let accept = Some("application/yaml;q=0.5, application/json");

    assert_eq!(<(Json, Yaml)>::negotiate(accept), Some(0));
    assert_eq!(<(Yaml, Json)>::negotiate(accept), Some(1));
}

#[cfg(feature = "json")]
#[test]
fn a_lenient_json_is_read_by_extension_and_written_strictly() {
    use crate::Json;

    assert_eq!(
        <(Loose, Json)>::find_reader(Key::Extension("json")),
        Some(0)
    );
    assert_eq!(
        <(Loose, Json)>::find_writer(Key::Extension("json")),
        Some(1)
    );
    assert_eq!(
        <(Loose, Json)>::negotiate(Some("application/json")),
        Some(1)
    );
    assert_eq!(<(Loose, Json)>::negotiate(None), Some(1));
}

/// A lenient test format with its own media type first and a stricter one it only reads.
struct Multi;

impl Format for Multi {
    const ID: FormatId = FormatId::new("multi");
    const MEDIA_TYPES: &'static [&'static str] = &["application/multi", "application/json"];
    const LENIENT: bool = true;
}

#[test]
fn a_lenient_format_is_offered_only_for_its_first_media_type() {
    assert_eq!(Multi::negotiate(Some("application/multi")), Some(0));
    assert_eq!(Multi::negotiate(Some("application/json")), None);
    assert_eq!(Multi::negotiate(Some("*/*")), Some(0));
    assert_eq!(Multi::negotiate(None), Some(0));
    assert_eq!(
        <(Multi, Strict)>::negotiate(Some("application/json")),
        Some(1)
    );
    assert_eq!(
        Multi::find_reader(Key::MediaType("application/json")),
        Some(0)
    );
    assert_eq!(
        Multi::find_writer(Key::MediaType("application/json")),
        Some(0)
    );
}

#[cfg(feature = "json5")]
#[test]
fn json5_alone_declines_json_but_answers_its_own_type() {
    use crate::Json5;

    assert_eq!(Json5::negotiate(Some("application/json")), None);
    assert_eq!(Json5::negotiate(Some("application/json5")), Some(0));
    assert_eq!(Json5::negotiate(Some("*/*")), Some(0));
    assert_eq!(Json5::negotiate(None), Some(0));
}

#[cfg(all(feature = "json", feature = "json5"))]
#[test]
fn json_still_answers_json_beside_json5() {
    use crate::{Json, Json5};

    assert_eq!(
        <(Json5, Json)>::negotiate(Some("application/json")),
        Some(1)
    );
    assert_eq!(
        <(Json, Json5)>::negotiate(Some("application/json")),
        Some(0)
    );
    assert_eq!(
        <(Json, Json5)>::negotiate(Some("application/json5")),
        Some(1)
    );
}

#[test]
fn an_out_of_range_error_names_the_first_format_of_the_set() {
    let errors = [
        <Pair as EncodeSet<str>>::encode(2, "x").expect_err("out of range"),
        <Pair as DecodeSet<String>>::decode(9, b"y").expect_err("out of range"),
        <(Alpha, Beta) as EncodeSet<str>>::encode(2, "x").expect_err("out of range"),
        <(Alpha, Beta) as DecodeSet<String>>::decode(2, b"y").expect_err("out of range"),
        <Alpha as EncodeSet<str>>::encode(1, "x").expect_err("out of range"),
        <Alpha as DecodeSet<String>>::decode(1, b"y").expect_err("out of range"),
    ];

    for error in errors {
        assert_eq!(error.reason(), Some("format index out of range"));
        assert_eq!(error.format(), Alpha::ID);
    }
}

/// A hand-written set of one format that lists an extension and a media type but has no id.
struct Anonymous;

impl FormatSet for Anonymous {
    const LEN: usize = 1;

    fn id(_index: usize) -> Option<FormatId> {
        None
    }

    fn extensions(_index: usize) -> &'static [&'static str] {
        &["anon"]
    }

    fn media_types(_index: usize) -> &'static [&'static str] {
        &["text/anon"]
    }

    fn limits(_index: usize) -> Option<Limits> {
        Some(Limits::ANY)
    }

    fn lenient(_index: usize) -> bool {
        false
    }
}

#[test]
fn a_format_without_an_id_is_not_found_by_extension_or_media_type() {
    for key in [Key::Extension("anon"), Key::MediaType("text/anon")] {
        assert_eq!(Anonymous::find_reader(key), None);
        assert_eq!(Anonymous::find_writer(key), None);
    }
}
