//! Tests for `Form`.

use serde::{Deserialize, Serialize};

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, Encode, Form, Format, FormatErrorKind};

/// A flat record of a text field and an integer field, the shape a form holds.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Signup {
    name: String,
    count: i32,
}

/// A record with one integer field, for input that holds text where the integer should be.
#[derive(Deserialize, PartialEq, Debug)]
struct Count {
    a: i32,
}

#[test]
fn form_round_trips() {
    let signup = Signup {
        name: "a b&c".to_owned(),
        count: 3,
    };

    let bytes = <Form as Encode<Signup>>::encode(&signup).expect("a flat record encodes");
    let decoded = <Form as Decode<Signup>>::decode(&bytes).expect("the encoded record decodes");

    assert_eq!(decoded, signup);
}

#[test]
fn form_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Form>(&[]);
}

#[test]
fn form_garbage_is_an_error_with_its_id() {
    let error = <Form as Decode<Count>>::decode(b"a=x").expect_err("\"x\" is not an integer");

    assert_eq!(error.format(), Form::ID);
    assert_eq!(error.kind(), FormatErrorKind::Data);
}
