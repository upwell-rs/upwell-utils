//! Static format sets: type-level lists of formats.
//!
//! A set is chosen by type and searched by index, so a lookup dispatches statically, with no
//! runtime list of formats. [`FormatSet::find`] returns the index of the first member that
//! claims a [`Key`]; [`EncodeSet`] and [`DecodeSet`] then encode or decode with that member.

use std::marker::PhantomData;

use crate::{Decode, Encode, Format, FormatError, FormatId, Key};

/// The id reported when an index names no member of a set.
const NO_FORMAT: FormatId = FormatId::new("unknown");

/// An ordered, statically known list of formats. An earlier format wins a key that a later one
/// also claims.
///
/// [`Nil`], [`Cons`], tuples of up to six formats and every single [`Format`] are sets.
pub trait FormatSet: 'static {
    /// The number of formats in the set.
    const LEN: usize;

    /// The id of the format at `index`, or `None` when `index` is not below [`LEN`](Self::LEN).
    fn id(index: usize) -> Option<FormatId>;

    /// The index of the first format that claims `key`, or `None` when none does.
    fn find(key: Key<'_>) -> Option<usize>;
}

/// A [`FormatSet`] whose every member can encode a `T`.
pub trait EncodeSet<T: ?Sized>: FormatSet {
    /// Encodes `value` with the format at `index`.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError::unsupported`] when `index` is out of range, otherwise the format's
    /// own error.
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError>;
}

/// A [`FormatSet`] whose every member can decode a `T`.
pub trait DecodeSet<T>: FormatSet {
    /// Decodes `bytes` with the format at `index`.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError::unsupported`] when `index` is out of range, otherwise the format's
    /// own error.
    fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError>;
}

/// The empty set, terminating a [`Cons`] list.
#[derive(Clone, Copy, Debug)]
pub struct Nil;

/// Format `H` followed by the set `Tl`, such as `Cons<Json, Cons<Toml, Nil>>`.
pub struct Cons<H, Tl>(PhantomData<fn() -> (H, Tl)>);

impl FormatSet for Nil {
    const LEN: usize = 0;

    fn id(_index: usize) -> Option<FormatId> {
        None
    }

    fn find(_key: Key<'_>) -> Option<usize> {
        None
    }
}

impl<T: ?Sized> EncodeSet<T> for Nil {
    fn encode(_index: usize, _value: &T) -> Result<Vec<u8>, FormatError> {
        Err(FormatError::unsupported(NO_FORMAT))
    }
}

impl<T> DecodeSet<T> for Nil {
    fn decode(_index: usize, _bytes: &[u8]) -> Result<T, FormatError> {
        Err(FormatError::unsupported(NO_FORMAT))
    }
}

impl<H: Format, Tl: FormatSet> FormatSet for Cons<H, Tl> {
    const LEN: usize = 1 + Tl::LEN;

    fn id(index: usize) -> Option<FormatId> {
        match index {
            0 => Some(H::ID),
            _ => Tl::id(index - 1),
        }
    }

    fn find(key: Key<'_>) -> Option<usize> {
        if key.matches::<H>() {
            return Some(0);
        }

        Tl::find(key).map(|index| index + 1)
    }
}

impl<T: ?Sized, H: Encode<T>, Tl: EncodeSet<T>> EncodeSet<T> for Cons<H, Tl> {
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => H::encode(value),
            _ => Tl::encode(index - 1, value),
        }
    }
}

impl<T, H: Decode<T>, Tl: DecodeSet<T>> DecodeSet<T> for Cons<H, Tl> {
    fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
        match index {
            0 => H::decode(bytes),
            _ => Tl::decode(index - 1, bytes),
        }
    }
}

/// A single format is a set of one.
impl<F: Format> FormatSet for F {
    const LEN: usize = 1;

    fn id(index: usize) -> Option<FormatId> {
        (index == 0).then_some(F::ID)
    }

    fn find(key: Key<'_>) -> Option<usize> {
        key.matches::<F>().then_some(0)
    }
}

impl<T: ?Sized, F: Encode<T>> EncodeSet<T> for F {
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => F::encode(value),
            _ => Err(FormatError::unsupported(F::ID)),
        }
    }
}

impl<T, F: Decode<T>> DecodeSet<T> for F {
    fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
        match index {
            0 => F::decode(bytes),
            _ => Err(FormatError::unsupported(F::ID)),
        }
    }
}

/// Implements the set traits for a tuple of formats, member `$index` being format `$format`.
macro_rules! tuple_set {
    ($len:literal; $($format:ident : $index:tt),+) => {
        impl<$($format: Format),+> FormatSet for ($($format,)+) {
            const LEN: usize = $len;

            fn id(index: usize) -> Option<FormatId> {
                match index {
                    $($index => Some($format::ID),)+
                    _ => None,
                }
            }

            fn find(key: Key<'_>) -> Option<usize> {
                $(
                    if key.matches::<$format>() {
                        return Some($index);
                    }
                )+

                None
            }
        }

        impl<T: ?Sized, $($format: Encode<T>),+> EncodeSet<T> for ($($format,)+) {
            fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
                match index {
                    $($index => $format::encode(value),)+
                    _ => Err(FormatError::unsupported(NO_FORMAT)),
                }
            }
        }

        impl<T, $($format: Decode<T>),+> DecodeSet<T> for ($($format,)+) {
            fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
                match index {
                    $($index => $format::decode(bytes),)+
                    _ => Err(FormatError::unsupported(NO_FORMAT)),
                }
            }
        }
    };
}

tuple_set!(1; A: 0);
tuple_set!(2; A: 0, B: 1);
tuple_set!(3; A: 0, B: 1, C: 2);
tuple_set!(4; A: 0, B: 1, C: 2, D: 3);
tuple_set!(5; A: 0, B: 1, C: 2, D: 3, E: 4);
tuple_set!(6; A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);

#[cfg(test)]
mod tests;
