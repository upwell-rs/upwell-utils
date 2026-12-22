//! Static format sets: type-level lists of formats.
//!
//! A set is chosen by type and searched by index, so a lookup dispatches statically, with no
//! runtime list of formats. [`FormatSet::find_reader`] and [`FormatSet::find_writer`] return the
//! index of the member that should read or write a [`Key`], and [`FormatSet::negotiate`] picks
//! one from an `Accept` header; [`EncodeSet`] and [`DecodeSet`] then encode or decode with it.

use std::marker::PhantomData;

use crate::negotiate::negotiate_offers;
use crate::{Decode, Encode, Format, FormatError, FormatId, Key, Limits, media_type_matches};

/// The id reported when an index names no member of a set.
const NO_FORMAT: FormatId = FormatId::new("unknown");

/// The error for an index that names no member of set `S`, naming the set's first format.
pub(crate) fn out_of_range<S: FormatSet + ?Sized>() -> FormatError {
    FormatError::unsupported(S::id(0).unwrap_or(NO_FORMAT)).with_reason("format index out of range")
}

/// Whether the format at `index` in set `S` claims `key`.
fn claims<S: FormatSet + ?Sized>(index: usize, key: Key<'_>) -> bool {
    match key {
        Key::Id(id) => S::id(index).is_some_and(|found| found.as_str() == id),
        Key::Extension(extension) => S::extensions(index).contains(&extension),
        Key::MediaType(media_type) => S::media_types(index)
            .iter()
            .any(|candidate| media_type_matches(candidate, media_type)),
    }
}

/// The media types the member at `index` of set `S` is offered for in negotiation: all of them
/// for a strict format, only the first for a lenient one.
fn offered<S: FormatSet + ?Sized>(index: usize) -> &'static [&'static str] {
    let media_types = S::media_types(index);

    if S::lenient(index) {
        media_types.get(..1).unwrap_or_default()
    } else {
        media_types
    }
}

/// An ordered, statically known list of formats. An earlier format wins a key that a later one
/// also claims.
///
/// [`Nil`], [`Cons`], tuples of up to six formats and every single [`Format`] are sets.
pub trait FormatSet: 'static {
    /// The number of formats in the set.
    const LEN: usize;

    /// The id of the format at `index`, or `None` when `index` is not below [`LEN`](Self::LEN).
    fn id(index: usize) -> Option<FormatId>;

    /// The file extensions of the format at `index`, empty when `index` is out of range.
    fn extensions(index: usize) -> &'static [&'static str];

    /// The media types of the format at `index`, empty when `index` is out of range.
    fn media_types(index: usize) -> &'static [&'static str];

    /// What the writer of the format at `index` can hold, or `None` when `index` is out of range.
    fn limits(index: usize) -> Option<Limits>;

    /// Whether the format at `index` is [lenient](Format::LENIENT). `false` out of range.
    fn lenient(index: usize) -> bool;

    /// The index of the format that should read `key`: the first lenient format claiming it, or
    /// else the first format claiming it. Whatever the strict formats read, it reads too.
    #[must_use]
    fn find_reader(key: Key<'_>) -> Option<usize> {
        let claimants = || (0..Self::LEN).filter(|&index| claims::<Self>(index, key));

        claimants()
            .find(|&index| Self::lenient(index))
            .or_else(|| claimants().next())
    }

    /// The index of the format that should write `key`: the first format claiming it that is not
    /// lenient, or else the first format claiming it. The output is the strictest form available.
    #[must_use]
    fn find_writer(key: Key<'_>) -> Option<usize> {
        let claimants = || (0..Self::LEN).filter(|&index| claims::<Self>(index, key));

        claimants()
            .find(|&index| !Self::lenient(index))
            .or_else(|| claimants().next())
    }

    /// The index of the format to write for an `Accept` header, or `None` when the set is empty
    /// or no format fits.
    ///
    /// Among formats with the same weight a strict one beats a lenient one, then the earlier one
    /// wins. A lenient format is offered only for the first of its media types: the others it
    /// claims for reading only, so `application/json` never gets JSON5 output. A missing header
    /// gives the first strict format. The free function `negotiate` says how the header is read.
    #[must_use]
    fn negotiate(accept: Option<&str>) -> Option<usize> {
        negotiate_offers(accept, Self::LEN, offered::<Self>, Self::lenient)
    }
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

    fn extensions(_index: usize) -> &'static [&'static str] {
        &[]
    }

    fn media_types(_index: usize) -> &'static [&'static str] {
        &[]
    }

    fn limits(_index: usize) -> Option<Limits> {
        None
    }

    fn lenient(_index: usize) -> bool {
        false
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

    fn extensions(index: usize) -> &'static [&'static str] {
        match index {
            0 => H::EXTENSIONS,
            _ => Tl::extensions(index - 1),
        }
    }

    fn media_types(index: usize) -> &'static [&'static str] {
        match index {
            0 => H::MEDIA_TYPES,
            _ => Tl::media_types(index - 1),
        }
    }

    fn limits(index: usize) -> Option<Limits> {
        match index {
            0 => Some(H::LIMITS),
            _ => Tl::limits(index - 1),
        }
    }

    fn lenient(index: usize) -> bool {
        match index {
            0 => H::LENIENT,
            _ => Tl::lenient(index - 1),
        }
    }
}

impl<T: ?Sized, H: Encode<T>, Tl: EncodeSet<T>> EncodeSet<T> for Cons<H, Tl> {
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => H::encode(value),
            _ if index < Self::LEN => Tl::encode(index - 1, value),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

impl<T, H: Decode<T>, Tl: DecodeSet<T>> DecodeSet<T> for Cons<H, Tl> {
    fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
        match index {
            0 => H::decode(bytes),
            _ if index < Self::LEN => Tl::decode(index - 1, bytes),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

/// A single format is a set of one.
impl<F: Format> FormatSet for F {
    const LEN: usize = 1;

    fn id(index: usize) -> Option<FormatId> {
        (index == 0).then_some(F::ID)
    }

    fn extensions(index: usize) -> &'static [&'static str] {
        if index == 0 { F::EXTENSIONS } else { &[] }
    }

    fn media_types(index: usize) -> &'static [&'static str] {
        if index == 0 { F::MEDIA_TYPES } else { &[] }
    }

    fn limits(index: usize) -> Option<Limits> {
        (index == 0).then_some(F::LIMITS)
    }

    fn lenient(index: usize) -> bool {
        index == 0 && F::LENIENT
    }
}

impl<T: ?Sized, F: Encode<T>> EncodeSet<T> for F {
    fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
        match index {
            0 => F::encode(value),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

impl<T, F: Decode<T>> DecodeSet<T> for F {
    fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
        match index {
            0 => F::decode(bytes),
            _ => Err(out_of_range::<Self>()),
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

            fn extensions(index: usize) -> &'static [&'static str] {
                match index {
                    $($index => $format::EXTENSIONS,)+
                    _ => &[],
                }
            }

            fn media_types(index: usize) -> &'static [&'static str] {
                match index {
                    $($index => $format::MEDIA_TYPES,)+
                    _ => &[],
                }
            }

            fn limits(index: usize) -> Option<Limits> {
                match index {
                    $($index => Some($format::LIMITS),)+
                    _ => None,
                }
            }

            fn lenient(index: usize) -> bool {
                match index {
                    $($index => $format::LENIENT,)+
                    _ => false,
                }
            }
        }

        impl<T: ?Sized, $($format: Encode<T>),+> EncodeSet<T> for ($($format,)+) {
            fn encode(index: usize, value: &T) -> Result<Vec<u8>, FormatError> {
                match index {
                    $($index => $format::encode(value),)+
                    _ => Err(out_of_range::<Self>()),
                }
            }
        }

        impl<T, $($format: Decode<T>),+> DecodeSet<T> for ($($format,)+) {
            fn decode(index: usize, bytes: &[u8]) -> Result<T, FormatError> {
                match index {
                    $($index => $format::decode(bytes),)+
                    _ => Err(out_of_range::<Self>()),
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
