//! [`Wire`], and the functions `wire!` writes its serde impls with.

use std::fmt;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserializer, Serialize, Serializer};

use super::{Any, Rule, Target};

/// A type that is written as another type, in the formats the rule `R` applies to.
///
/// Implement it once per rule, and list the rules in [`wire!`](crate::wire!), which gives the type
/// its serde impls. A type with one form everywhere implements `Wire`, which is `Wire<Any>`.
///
/// ```
/// use upwell_format::wire::Wire;
///
/// struct Tag(u32);
///
/// impl Wire for Tag {
///     type As = String;
///     type Error = &'static str;
///
///     fn to_wire(&self) -> String {
///         format!("#{}", self.0)
///     }
///
///     fn from_wire(text: String) -> Result<Self, Self::Error> {
///         text.strip_prefix('#')
///             .and_then(|number| number.parse().ok())
///             .map(Tag)
///             .ok_or("not a tag")
///     }
/// }
///
/// upwell_format::wire!(Tag);
/// ```
pub trait Wire<R: Rule = Any>: Sized {
    /// The type written in this one's place. It may itself hold types with a `Wire` impl.
    type As: Serialize + DeserializeOwned;

    /// Why a value read as [`As`](Self::As) is not one of this type;
    /// [`Infallible`](std::convert::Infallible) when every one is.
    ///
    /// The message ends up in the source of the [`FormatError`](crate::FormatError), so leave the
    /// value out of it when it may be secret. `Postcard` and the `edit` feature's `to_value`
    /// drop it: their errors carry no message.
    type Error: fmt::Display;

    /// The value to write in place of `self`.
    ///
    /// It is owned, so that one type is both written and read and the two cannot drift apart. The
    /// cost is a copy of what `self` owns on every write.
    fn to_wire(&self) -> Self::As;

    /// Turns a value that was read back into this type.
    ///
    /// # Errors
    ///
    /// Returns [`Error`](Self::Error) when `wire` does not describe a value of this type.
    fn from_wire(wire: Self::As) -> Result<Self, Self::Error>;
}

/// Writes `value` by rule `R`, for [`wire!`](crate::wire!).
pub fn write<R: Rule, T: Wire<R>, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
    value.to_wire().serialize(to)
}

/// Reads a `T` by rule `R`, for [`wire!`](crate::wire!).
pub fn read<'de, R: Rule, T: Wire<R>, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
    let wire = <T::As as serde::Deserialize>::deserialize(from)?;

    T::from_wire(wire).map_err(D::Error::custom)
}

/// The message for a `T` none of whose rules apply to `target`.
#[must_use]
pub fn no_rule<T>(target: Target) -> String {
    let name = std::any::type_name::<T>();

    match target.id() {
        Some(format) => format!("`{name}` has no wire rule for the format `{format}`"),
        None => format!("`{name}` has no wire rule for use outside a named format"),
    }
}
