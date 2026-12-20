use serde::{Deserialize, Serialize};

use crate::{Cbor, Decode, Encode, Format};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

#[test]
fn cbor_round_trips() {
    let point = Point { x: 3, y: -4 };

    let bytes = <Cbor as Encode<Point>>::encode(&point).expect("a point encodes");
    let decoded = <Cbor as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[test]
fn cbor_garbage_is_an_error_with_its_id() {
    let error = <Cbor as Decode<Point>>::decode(&[0xff, 0xff, 0xff])
        .expect_err("the bytes are not a point");

    assert_eq!(error.format(), Cbor::ID);
}
