//! `Wire` types in every place of every format.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Money, Tag, money};
use crate::formats::testing::round_trip;
use crate::{Decode, Encode};

/// Every place a type can sit in that all map-rooted formats can write.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Order {
    total: Money,
    tag: Option<Tag>,
    tags: Vec<Tag>,
    lines: Vec<Money>,
    by_tag: BTreeMap<Tag, Money>,
}

fn order() -> Order {
    Order {
        total: money(1250),
        tag: Some(Tag(1)),
        tags: vec![Tag(2), Tag(3)],
        lines: vec![money(1000), money(250)],
        by_tag: BTreeMap::from([(Tag(4), money(5))]),
    }
}

/// A record with one converted field.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Price {
    price: Money,
}

/// A record that flattens [`Price`] into itself.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Flat {
    #[serde(flatten)]
    inner: Price,
}

/// An internally tagged enum with a converted field.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Tagged {
    Sale { price: Money },
}

/// An untagged enum with a converted field.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Untagged {
    Sale { price: Money },
}

/// Checks the shapes serde buffers before it reads them, where it always claims to be text.
fn buffered_shapes_round_trip<F>()
where
    F: Encode<Flat> + Decode<Flat>,
    F: Encode<Tagged> + Decode<Tagged>,
    F: Encode<Untagged> + Decode<Untagged>,
{
    round_trip::<F, _>(&Flat {
        inner: Price { price: money(1) },
    });
    round_trip::<F, _>(&Tagged::Sale { price: money(2) });
    round_trip::<F, _>(&Untagged::Sale { price: money(3) });
}

/// Tests that format `$format`, of feature `$feature`, carries `Wire` types in every place.
macro_rules! composes {
    ($($name:ident: $feature:literal, $format:ident $(, $root:ident)?;)+) => {
        $(
            #[cfg(feature = $feature)]
            #[test]
            fn $name() {
                round_trip::<crate::$format, _>(&order());
                buffered_shapes_round_trip::<crate::$format>();
                $(
                    round_trip::<crate::$format, _>(&$root![money(1), money(2)]);
                    round_trip::<crate::$format, _>(&Some(money(1)));
                )?
            }
        )+
    };
}

composes! {
    json_composes: "json", Json, vec;
    sonic_json_composes: "sonic-rs", SonicJson, vec;
    json5_composes: "json5", Json5, vec;
    yaml_composes: "yaml", Yaml, vec;
    ron_composes: "ron", Ron, vec;
    toml_composes: "toml", Toml;
    cbor_composes: "cbor", Cbor, vec;
    msgpack_composes: "msgpack", MessagePack, vec;
}

/// XML cannot read text in a flattened field or a tagged or untagged enum, of any type.
#[cfg(feature = "xml")]
#[test]
fn xml_composes() {
    round_trip::<crate::Xml, _>(&order());
}

/// Postcard cannot read a flattened field or a tagged or untagged enum of any type.
#[cfg(feature = "postcard")]
#[test]
fn postcard_composes() {
    round_trip::<crate::Postcard, _>(&order());
    round_trip::<crate::Postcard, _>(&vec![money(1), money(2)]);
}

#[cfg(feature = "form")]
#[test]
fn form_carries_a_field() {
    let bytes = crate::Form::encode(&Price { price: money(5) }).expect("the price encodes");

    assert_eq!(bytes, b"price=5+SEK");
    round_trip::<crate::Form, _>(&Price { price: money(5) });
}
