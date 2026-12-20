//! Encoding with a per-call context.
//!
//! [`EncodeWith`] is [`Encode`] plus a context the caller hands in, such as the request parts an
//! HTTP framework has at hand when it picks a response body's format. Every [`Encode`] format
//! gets it for free, ignoring the context.
//!
//! # Coherence
//!
//! The blanket impl over [`Encode`] means a format that implements `Encode<T>` cannot also give
//! `EncodeWith<T, C>` behaviour of its own: the two impls would overlap. A format that reads the
//! context implements `EncodeWith` only, and then is not an [`Encode`] format for that `T`.

use crate::set::out_of_range;
use crate::{Cons, Encode, Format, FormatError, FormatSet, Nil};

/// Encodes a `T` into bytes in this format, given a per-call context `C`.
///
/// Implemented for every [`Encode<T>`](Encode) format, which ignores the context. A format that
/// reads the context implements this trait instead of [`Encode`]; see the [module docs](self).
#[allow(dead_code, reason = "the crate root exports it in the wiring step")]
pub trait EncodeWith<T: ?Sized, C: ?Sized>: Format {
    /// Encodes `value`, with `context` available to the format.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] when the value cannot be written in this format.
    fn encode_with(value: &T, context: &C) -> Result<Vec<u8>, FormatError>;
}

impl<T: ?Sized, C: ?Sized, F: Encode<T>> EncodeWith<T, C> for F {
    fn encode_with(value: &T, _context: &C) -> Result<Vec<u8>, FormatError> {
        F::encode(value)
    }
}

/// A [`FormatSet`] whose every member can encode a `T` given a context `C`.
#[allow(dead_code, reason = "the crate root exports it in the wiring step")]
pub trait EncodeWithSet<T: ?Sized, C: ?Sized>: FormatSet {
    /// Encodes `value` with the format at `index`, passing `context` on.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError::unsupported`] when `index` is out of range, otherwise the format's
    /// own error.
    fn encode_with(index: usize, value: &T, context: &C) -> Result<Vec<u8>, FormatError>;
}

impl<T: ?Sized, C: ?Sized> EncodeWithSet<T, C> for Nil {
    fn encode_with(_index: usize, _value: &T, _context: &C) -> Result<Vec<u8>, FormatError> {
        Err(out_of_range::<Self>())
    }
}

impl<T: ?Sized, C: ?Sized, H: EncodeWith<T, C>, Tl: EncodeWithSet<T, C>> EncodeWithSet<T, C>
    for Cons<H, Tl>
{
    fn encode_with(index: usize, value: &T, context: &C) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => H::encode_with(value, context),
            _ if index < Self::LEN => Tl::encode_with(index - 1, value, context),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

impl<T: ?Sized, C: ?Sized, F: EncodeWith<T, C>> EncodeWithSet<T, C> for F {
    fn encode_with(index: usize, value: &T, context: &C) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => F::encode_with(value, context),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

/// Implements [`EncodeWithSet`] for a tuple of formats, member `$index` being format `$format`.
macro_rules! tuple_encode_with {
    ($($format:ident : $index:tt),+) => {
        impl<T: ?Sized, Cx: ?Sized, $($format: EncodeWith<T, Cx>),+> EncodeWithSet<T, Cx>
            for ($($format,)+)
        {
            fn encode_with(index: usize, value: &T, context: &Cx) -> Result<Vec<u8>, FormatError> {
                match index {
                    $($index => $format::encode_with(value, context),)+
                    _ => Err(out_of_range::<Self>()),
                }
            }
        }
    };
}

tuple_encode_with!(A: 0);
tuple_encode_with!(A: 0, B: 1);
tuple_encode_with!(A: 0, B: 1, C: 2);
tuple_encode_with!(A: 0, B: 1, C: 2, D: 3);
tuple_encode_with!(A: 0, B: 1, C: 2, D: 3, E: 4);
tuple_encode_with!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);

#[cfg(test)]
mod tests;
