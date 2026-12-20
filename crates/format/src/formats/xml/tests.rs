use serde::{Deserialize, Serialize};

use crate::{Decode, Encode, Format, FormatError, Xml};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Record {
    name: String,
    count: i64,
}

fn decode_error(input: &[u8]) -> FormatError {
    <Xml as Decode<Record>>::decode(input).expect_err("the input does not decode to a record")
}

#[test]
fn xml_round_trips() {
    let record = Record {
        name: "widget".to_owned(),
        count: -7,
    };

    let bytes = <Xml as Encode<Record>>::encode(&record).expect("a record encodes");
    let decoded = <Xml as Decode<Record>>::decode(&bytes).expect("the encoded record decodes");

    assert_eq!(decoded, record);
}

#[test]
fn xml_garbage_is_an_error_with_its_id() {
    let error = decode_error(b"<a><b></a>");

    assert_eq!(error.format(), Xml::ID);
}
