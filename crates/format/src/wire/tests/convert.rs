//! What the conversions write, and how they fail.

use std::convert::Infallible;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Money, Tag, money};
use crate::formats::testing::round_trip;
use crate::wire::{Wire, within};
use crate::{Decode, Encode, Format, FormatError, FormatErrorKind, FormatId};

#[cfg(all(feature = "json", feature = "cbor"))]
#[test]
fn text_and_binary_formats_write_their_own_form() {
    let json = crate::Json::encode(&vec![money(5)]).expect("the list encodes");
    let cbor = crate::Cbor::encode(&vec![money(5)]).expect("the list encodes");

    assert_eq!(json, br#"["5 SEK"]"#);
    assert_eq!(
        <crate::Cbor as Decode<Vec<(i64, String)>>>::decode(&cbor).expect("the pairs decode"),
        [(5, "SEK".to_owned())]
    );
}

#[cfg(all(feature = "json", feature = "yaml"))]
mod format_rules {
    //! Types with a rule for one named format.

    use std::convert::Infallible;

    use crate::formats::testing::round_trip;
    use crate::wire::{Any, Wire};
    use crate::{Decode, Encode, FormatErrorKind, Json, Pretty, Yaml};

    /// `on` or `off` in YAML, a bool in every other format.
    #[derive(Debug, PartialEq)]
    struct Flag(bool);

    impl Wire<Yaml> for Flag {
        type As = String;
        type Error = &'static str;

        fn to_wire(&self) -> String {
            if self.0 { "on" } else { "off" }.to_owned()
        }

        fn from_wire(text: String) -> Result<Self, Self::Error> {
            match text.as_str() {
                "on" => Ok(Self(true)),
                "off" => Ok(Self(false)),
                _ => Err("neither on nor off"),
            }
        }
    }

    impl Wire for Flag {
        type As = bool;
        type Error = Infallible;

        fn to_wire(&self) -> bool {
            self.0
        }

        fn from_wire(on: bool) -> Result<Self, Infallible> {
            Ok(Self(on))
        }
    }

    crate::wire!(Flag: Yaml, Any);

    /// Written in YAML only.
    #[derive(Debug)]
    struct YamlOnly;

    impl Wire<Yaml> for YamlOnly {
        type As = ();
        type Error = Infallible;

        fn to_wire(&self) {}

        fn from_wire((): ()) -> Result<Self, Infallible> {
            Ok(Self)
        }
    }

    crate::wire!(YamlOnly: Yaml);

    #[test]
    fn a_rule_for_one_format_leaves_the_others_to_the_next_rule() {
        let flags = vec![Flag(true), Flag(false)];

        let yaml = Yaml::encode(&flags).expect("the flags encode");
        let yaml = String::from_utf8(yaml).expect("YAML is text");

        assert!(yaml.contains("on") && yaml.contains("off"), "{yaml}");
        assert_eq!(
            Json::encode(&flags).expect("the flags encode"),
            b"[true,false]"
        );
        round_trip::<Yaml, _>(&flags);
        round_trip::<Pretty<Yaml>, _>(&flags);
        round_trip::<Pretty<Json>, _>(&flags);
    }

    #[test]
    fn a_format_without_a_rule_is_a_data_error() {
        let error = Json::encode(&vec![YamlOnly]).expect_err("JSON has no rule");
        let source = std::error::Error::source(&error)
            .expect("the error has a source")
            .to_string();

        assert_eq!(error.kind(), FormatErrorKind::Data);
        assert!(
            source.contains("YamlOnly") && source.contains("`json`"),
            "{source}"
        );
        assert!(Yaml::encode(&YamlOnly).is_ok());
    }

    #[test]
    fn reading_a_format_without_a_rule_is_a_data_error() {
        let error = <Json as Decode<YamlOnly>>::decode(b"null").expect_err("JSON has no rule");

        assert_eq!(error.kind(), FormatErrorKind::Data);
    }

    #[cfg(feature = "edit")]
    #[test]
    fn an_edit_uses_the_rule_of_the_format_it_is_made_within() {
        use crate::edit::Edits;
        use crate::wire::within;

        let mut plain = Edits::new();
        let mut yaml = Edits::new();

        plain
            .set(&["flag"], &Flag(true))
            .expect("the flag is recorded");
        within::<Yaml, _>(|| yaml.set(&["flag"], &Flag(true)).map(|_| ()))
            .expect("the flag is recorded");

        assert_eq!(
            plain.apply::<Yaml>("flag: x\n").expect("the edit applies"),
            "flag: true\n"
        );
        assert_eq!(
            yaml.apply::<Yaml>("flag: x\n").expect("the edit applies"),
            "flag: on\n"
        );
    }
}

#[cfg(feature = "json")]
#[test]
fn a_value_the_type_refuses_is_a_data_error_that_does_not_show_it() {
    let error =
        <crate::Json as Decode<Vec<Tag>>>::decode(br#"["secret"]"#).expect_err("it is not a tag");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert!(!error.to_string().contains("secret"));
    assert!(std::error::Error::source(&error).is_some_and(|e| e.to_string().contains("not a tag")));
}

/// `.json` is written by the strict parser and read by the lenient one, so both must use one rule.
#[cfg(all(feature = "json", feature = "json5"))]
mod json_handoff {
    use crate::wire::{Any, Wire};
    use crate::{DecodeSet, EncodeSet, FormatSet, Json, Json5, Key};

    /// A bool under rule `R`, text under `Any`.
    macro_rules! switch {
        ($name:ident, $rule:ty) => {
            /// A switch whose first rule is the one the macro was given.
            #[derive(Debug, PartialEq)]
            struct $name(bool);

            impl Wire<$rule> for $name {
                type As = bool;
                type Error = std::convert::Infallible;

                fn to_wire(&self) -> bool {
                    self.0
                }

                fn from_wire(on: bool) -> Result<Self, Self::Error> {
                    Ok(Self(on))
                }
            }

            impl Wire for $name {
                type As = String;
                type Error = std::str::ParseBoolError;

                fn to_wire(&self) -> String {
                    self.0.to_string()
                }

                fn from_wire(text: String) -> Result<Self, Self::Error> {
                    text.parse().map(Self)
                }
            }

            crate::wire!($name: $rule, Any);
        };
    }

    switch!(ByJson, Json);
    switch!(ByJson5, Json5);

    fn hands_off<T>(value: &T)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        type Set = (Json, Json5);

        for key in [Key::Extension("json"), Key::MediaType("application/json")] {
            let writer = Set::find_writer(key).expect("a format writes JSON");
            let reader = Set::find_reader(key).expect("a format reads JSON");
            let bytes = <Set as EncodeSet<T>>::encode(writer, value).expect("the value encodes");
            let read = <Set as DecodeSet<T>>::decode(reader, &bytes).expect("it reads back");

            assert_ne!(writer, reader);
            assert_eq!(&read, value);
        }
    }

    #[test]
    fn a_json_rule_survives_the_json5_reader() {
        hands_off(&ByJson(true));
    }

    #[test]
    fn a_json5_rule_survives_the_strict_writer() {
        hands_off(&ByJson5(true));
    }
}

/// A serde library called directly names no format, so serde's own answer decides.
#[cfg(all(feature = "json", feature = "postcard"))]
#[test]
fn text_and_binary_follow_serde_outside_a_format() {
    let text = serde_json::to_string(&money(5)).expect("the money is written");
    let binary = postcard::to_allocvec(&money(5)).expect("the money is written");
    let pair = postcard::to_allocvec(&(5_i64, "SEK")).expect("the pair is written");

    assert_eq!(text, r#""5 SEK""#);
    assert_eq!(binary, pair);
    assert_eq!(
        serde_json::from_str::<Money>(&text).expect("the text reads back"),
        money(5)
    );
    assert_eq!(
        postcard::from_bytes::<Money>(&binary).expect("the pair reads back"),
        money(5)
    );
}

/// A generic type, whose parameter converts by its own rules.
#[derive(Debug, PartialEq)]
struct Page<T>(Vec<T>, u32);

impl<T: Serialize + DeserializeOwned + Clone> Wire for Page<T> {
    type As = (Vec<T>, u32);
    type Error = Infallible;

    fn to_wire(&self) -> Self::As {
        (self.0.clone(), self.1)
    }

    fn from_wire((items, next): Self::As) -> Result<Self, Infallible> {
        Ok(Self(items, next))
    }
}

crate::wire!([T: Serialize + DeserializeOwned + Clone] Page<T>);

#[cfg(feature = "json")]
#[test]
fn a_generic_type_converts() {
    let page = Page(vec![money(1)], 2);

    assert_eq!(
        crate::Json::encode(&page).expect("the page encodes"),
        br#"[["1 SEK"],2]"#
    );
    round_trip::<crate::Json, _>(&page);
}

/// A format from outside the crate names itself with `within`, and its `BINARY` counts.
#[cfg(feature = "json")]
#[test]
fn a_foreign_format_drives_serde_within_itself() {
    /// A binary format that writes JSON itself.
    struct Boxed;

    impl Format for Boxed {
        const ID: FormatId = FormatId::new("boxed");
        const BINARY: bool = true;
    }

    impl<T: Serialize + ?Sized> Encode<T> for Boxed {
        fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
            within::<Self, _>(|| serde_json::to_vec(value))
                .map_err(|e| FormatError::data(Self::ID).with_source(e))
        }
    }

    assert_eq!(
        Boxed::encode(&vec![money(1)]).expect("the list encodes"),
        br#"[[1,"SEK"]]"#
    );
}
