//! Tests for `Xml`.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::formats::testing::{Record, decode_failure, round_trip};
use crate::{Decode, Encode, Format, FormatErrorKind, Xml};

#[test]
fn xml_round_trips() {
    round_trip::<Xml, Record>(&Record {
        name: "widget".to_owned(),
        count: -7,
    });
}

#[test]
fn xml_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Xml>(&[]);
}

#[test]
fn xml_garbage_is_an_error_with_its_id() {
    let error = decode_failure::<Xml, Record>(b"<a><b></a>");

    assert_eq!(error.format(), Xml::ID);
    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn xml_truncated_input_is_syntax() {
    let error = decode_failure::<Xml, Record>(b"<root><name>widget</name>");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[test]
fn xml_missing_field_is_data() {
    let error = decode_failure::<Xml, Record>(b"<root><name>widget</name></root>");

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[test]
fn xml_map_root_round_trips() {
    let map = BTreeMap::from([("a".to_owned(), 1_i64), ("b".to_owned(), -2)]);

    let bytes = <Xml as Encode<BTreeMap<String, i64>>>::encode(&map).expect("a map encodes");
    let decoded =
        <Xml as Decode<BTreeMap<String, i64>>>::decode(&bytes).expect("the encoded map decodes");

    assert_eq!(decoded, map);
}

#[test]
fn xml_writes_floats_with_no_fraction_as_integers() {
    #[derive(Serialize)]
    struct Ratio {
        value: f64,
    }

    let bytes = <Xml as Encode<Ratio>>::encode(&Ratio { value: 1.0 }).expect("a ratio encodes");

    assert_eq!(bytes, b"<root><value>1</value></root>");
    const { assert!(!Xml::LIMITS.integral_floats) };
}

#[test]
fn xml_deep_nesting_is_syntax() {
    let input = format!("<root>{}{}</root>", "<a>".repeat(200), "</a>".repeat(200));

    let error = <Xml as Decode<serde_json::Value>>::decode(input.as_bytes())
        .expect_err("200 levels is past quick-xml's limit");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.reason(), Some("nesting is too deep"));
}
