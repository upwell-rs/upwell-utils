//! The types the `wire` tests convert.
#![allow(
    dead_code,
    unused_imports,
    unused_macros,
    reason = "each feature combination uses a different part of the fixtures"
)]

mod codecs;
mod composes;
mod convert;
mod rules;

use std::convert::Infallible;

use super::{Binary, Text, Wire};

/// One form everywhere, usable as a map key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Tag(u32);

impl Wire for Tag {
    type As = String;
    type Error = &'static str;

    fn to_wire(&self) -> String {
        format!("t{}", self.0)
    }

    fn from_wire(text: String) -> Result<Self, Self::Error> {
        text.strip_prefix('t')
            .and_then(|number| number.parse().ok())
            .map(Tag)
            .ok_or("not a tag")
    }
}

crate::wire!(Tag);

/// Text in the text formats, a pair in the binary ones.
#[derive(Debug, Clone, PartialEq)]
struct Money {
    cents: i64,
    currency: String,
}

impl Wire<Text> for Money {
    type As = String;
    type Error = &'static str;

    fn to_wire(&self) -> String {
        format!("{} {}", self.cents, self.currency)
    }

    fn from_wire(text: String) -> Result<Self, Self::Error> {
        let (cents, currency) = text.split_once(' ').ok_or("no currency")?;

        Ok(Self {
            cents: cents.parse().map_err(|_| "not a number")?,
            currency: currency.to_owned(),
        })
    }
}

impl Wire<Binary> for Money {
    type As = (i64, String);
    type Error = Infallible;

    fn to_wire(&self) -> Self::As {
        (self.cents, self.currency.clone())
    }

    fn from_wire((cents, currency): Self::As) -> Result<Self, Infallible> {
        Ok(Self { cents, currency })
    }
}

crate::wire!(Money: Text, Binary);

fn money(cents: i64) -> Money {
    Money {
        cents,
        currency: "SEK".to_owned(),
    }
}
