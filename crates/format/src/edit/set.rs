//! Static edit sets: a [`FormatSet`] whose formats all [`Edit`], dispatched by index like
//! [`EncodeSet`](crate::EncodeSet).

use super::{Edit, Edits};
use crate::set::out_of_range;
use crate::{Cons, FormatError, FormatSet, Nil};

/// A [`FormatSet`] whose formats all [`Edit`]: the format at an index edits a document of its
/// own.
///
/// [`Nil`], [`Cons`] of editing formats, tuples of up to six and every single [`Edit`] format
/// are edit sets. The index usually comes from [`FormatSet::find_writer`].
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot edit its documents",
    note = "every format of the set must implement `upwell_format::edit::Edit`"
)]
pub trait EditSet: FormatSet {
    /// Applies `edits` to `text` with the format at `index`, as [`Edits::apply`] does.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError::unsupported`] when `index` is out of range, otherwise the editor's
    /// error, with no source.
    fn edit(index: usize, text: &str, edits: &Edits) -> Result<String, FormatError>;
}

impl EditSet for Nil {
    fn edit(_index: usize, _text: &str, _edits: &Edits) -> Result<String, FormatError> {
        Err(out_of_range::<Self>())
    }
}

impl<H: Edit, Tl: EditSet> EditSet for Cons<H, Tl> {
    fn edit(index: usize, text: &str, edits: &Edits) -> Result<String, FormatError> {
        match index {
            0 => edits.apply::<H>(text),
            _ if index < Self::LEN => Tl::edit(index - 1, text, edits),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

/// A single editing format is an edit set of one.
impl<F: Edit> EditSet for F {
    fn edit(index: usize, text: &str, edits: &Edits) -> Result<String, FormatError> {
        match index {
            0 => edits.apply::<F>(text),
            _ => Err(out_of_range::<Self>()),
        }
    }
}

/// Implements [`EditSet`] for a tuple of editing formats, member `$index` being format
/// `$format`.
macro_rules! tuple_edit_set {
    ($($format:ident : $index:tt),+) => {
        impl<$($format: Edit),+> EditSet for ($($format,)+) {
            fn edit(index: usize, text: &str, edits: &Edits) -> Result<String, FormatError> {
                match index {
                    $($index => edits.apply::<$format>(text),)+
                    _ => Err(out_of_range::<Self>()),
                }
            }
        }
    };
}

tuple_edit_set!(A: 0);
tuple_edit_set!(A: 0, B: 1);
tuple_edit_set!(A: 0, B: 1, C: 2);
tuple_edit_set!(A: 0, B: 1, C: 2, D: 3);
tuple_edit_set!(A: 0, B: 1, C: 2, D: 3, E: 4);
tuple_edit_set!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);

#[cfg(test)]
mod tests;
