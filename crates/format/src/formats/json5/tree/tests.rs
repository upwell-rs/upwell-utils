use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::{DataError, Value};

fn read<T: DeserializeOwned>(text: &str) -> Result<T, DataError> {
    T::deserialize(Value::parse(text).expect("the text is valid JSON5"))
}

/// An enum with a variant of every shape.
#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Shape {
    Unit,
    Newtype(u8),
    Tuple(u8, u8),
    Struct { side: u8 },
}

#[test]
fn tree_keeps_numbers_strings_and_entry_order() {
    let tree = Value::parse("{b: [1, -2, 1.5, 'x'], a: null, c: true}").expect("valid JSON5");

    assert_eq!(
        tree,
        Value::Map(vec![
            (
                "b".to_owned(),
                Value::Seq(vec![
                    Value::U64(1),
                    Value::I64(-2),
                    Value::F64(1.5),
                    Value::String("x".to_owned()),
                ]),
            ),
            ("a".to_owned(), Value::Null),
            ("c".to_owned(), Value::Bool(true)),
        ])
    );
}

#[test]
fn tree_reads_an_enum_in_every_shape() {
    let shapes: Vec<Shape> =
        read("['Unit', {Unit: null}, {Newtype: 1}, {Tuple: [2, 3]}, {Struct: {side: 4}}]")
            .expect("every shape reads");

    assert_eq!(
        shapes,
        [
            Shape::Unit,
            Shape::Unit,
            Shape::Newtype(1),
            Shape::Tuple(2, 3),
            Shape::Struct { side: 4 },
        ]
    );
}

#[test]
fn tree_rejects_an_enum_object_without_exactly_one_entry() {
    assert!(read::<Shape>("{}").is_err());
    assert!(read::<Shape>("{Unit: null, Newtype: 1}").is_err());
    assert!(read::<Shape>("'Newtype'").is_err());
    assert!(read::<Shape>("1").is_err());
}

#[test]
fn tree_reads_null_and_absent_options_as_none() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Optional {
        set: Option<u8>,
        null: Option<u8>,
        #[serde(default)]
        absent: Option<u8>,
    }

    let read: Optional = read("{set: 1, null: null}").expect("the options read");

    assert_eq!(
        read,
        Optional {
            set: Some(1),
            null: None,
            absent: None,
        }
    );
}

#[test]
fn tree_reads_nan_and_infinity_into_floats() {
    let floats: Vec<f64> = read("[NaN, Infinity, -Infinity]").expect("the floats read");

    assert!(floats[0].is_nan());
    assert_eq!(floats[1..], [f64::INFINITY, f64::NEG_INFINITY]);
}

#[test]
fn tree_rejects_an_integer_out_of_range() {
    assert!(read::<u8>("256").is_err());
    assert!(read::<u8>("-1").is_err());
    assert!(read::<i8>("18446744073709551615").is_err());
}

#[test]
fn tree_reads_newtypes_tuples_and_units() {
    #[derive(Deserialize, PartialEq, Debug)]
    struct Port(u16);
    #[derive(Deserialize, PartialEq, Debug)]
    struct Empty;

    let read: (Port, (u8, char), (), Empty) =
        read("[80, [1, 'c'], null, null]").expect("the values read");

    assert_eq!(read, (Port(80), (1, 'c'), (), Empty));
}

#[test]
fn tree_rejects_extra_tuple_elements() {
    assert!(read::<(u8, u8)>("[1, 2, 3]").is_err());
}

#[test]
fn tree_parses_keys_into_their_types() {
    let numbered: BTreeMap<u8, bool> = read("{'1': true, '0x2': false}").expect("the keys read");
    let named: BTreeMap<Shape, u8> = read("{Unit: 1}").expect("the variant key reads");

    assert_eq!(numbered, BTreeMap::from([(1, true), (2, false)]));
    assert_eq!(named.get(&Shape::Unit), Some(&1));
    assert!(read::<BTreeMap<u8, bool>>("{x: true}").is_err());
}

#[test]
fn tree_reads_bytes_from_hex() {
    let bytes = read::<ByteBuf>("'00ff10'").expect("the bytes read");

    assert_eq!(bytes.0, [0x00, 0xff, 0x10]);
    assert!(read::<ByteBuf>("'0'").is_err());
    assert!(read::<ByteBuf>("'zz'").is_err());
}

/// Bytes read through `deserialize_byte_buf`, as `serde_bytes` reads them.
struct ByteBuf(Vec<u8>);

impl<'de> Deserialize<'de> for ByteBuf {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Bytes;

        impl serde::de::Visitor<'_> for Bytes {
            type Value = Vec<u8>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("bytes")
            }

            fn visit_byte_buf<E>(self, bytes: Vec<u8>) -> Result<Vec<u8>, E> {
                Ok(bytes)
            }
        }

        deserializer.deserialize_byte_buf(Bytes).map(Self)
    }
}
