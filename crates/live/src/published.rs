//! [`Published`]: one value with the generation and metadata it was published with.

use std::fmt;
use std::sync::Arc;

/// One published value, with the generation it was published at and the metadata published
/// with it.
///
/// A cell holds one `Published` at a time and swaps it whole, so a reader that loads it sees a
/// value and the metadata of the same publish. It is `Sized` even when `T` is not, because it
/// holds the value as an `Arc<T>`.
pub struct Published<T: ?Sized, M = ()> {
    pub(crate) generation: u64,
    value: Arc<T>,
    meta: M,
}

impl<T: ?Sized, M> Published<T, M> {
    /// A record of `value` and `meta` at `generation`.
    ///
    /// `u64::MAX` is the last generation: a cell at it can still take a
    /// [`publish`](crate::Publisher::publish) of nothing newer, but
    /// [`replace`](crate::Publisher::replace) panics.
    pub fn new(generation: u64, value: Arc<T>, meta: M) -> Self {
        Self {
            generation,
            value,
            meta,
        }
    }

    /// The generation this record was published at.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The published value.
    pub fn value(&self) -> &Arc<T> {
        &self.value
    }

    /// The metadata published with the value.
    pub fn meta(&self) -> &M {
        &self.meta
    }
}

impl<T: ?Sized + fmt::Debug, M> fmt::Debug for Published<T, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Published")
            .field("generation", &self.generation)
            .field("value", &&*self.value)
            .finish_non_exhaustive()
    }
}
